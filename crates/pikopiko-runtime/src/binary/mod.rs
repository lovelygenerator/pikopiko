//! イベント列バイナリ（形式 1）と、それを鳴らす [`Sequencer`]。
//!
//! PC 側の `pikopiko::binary::encode` が MML から作ったバイト列を、ランタイムで
//! そのまま再生する。形式の詳細は `docs/binary-format.md`。
//!
//! - ヒープを使わない。トラック数の上限は const generics（`Sequencer<'a, N>`）で決める。
//! - 入力は [`Sequencer::new`] でひととおり検査する。壊れたバイト列でもパニックしない。
//! - 同じバイト列とサンプルレートなら、`pikopiko::Player` と同じサンプル列を出す。
//!
//! ## ファイルの分け方
//!
//! マイコンで使う人が「形式の定義」と「再生の手順」を別々に読めるように、役目ごとの非公開の
//! 部品に分けてある。公開している形（定数・命令の番号・[`DecodeError`]・[`Header`]・
//! [`Sequencer`] と作る処理・設定の読み書き）はこのファイルに置き、パスは変えない。
//!
//! | 部品 | 役目 |
//! | --- | --- |
//! | `header` | ヘッダーと表を読んで検査する（[`Sequencer::new`] の前半） |
//! | `tables` | 音量エンベロープ・ビブラート・デチューン・アルペジオの表を引く |
//! | `validate` | 命令を 1 つずつ長さと範囲を確かめながら読み飛ばし、トラックを検査する |
//! | `state` | トラックごとの読み位置と状態（`Cursor`）、曲データを借りない進み具合（`Extra`） |
//! | `transport` | 鳴らし直し・一時停止・テンポ倍率・シーク・マーカーへの移動・通知 |
//! | `render` | 音を作る処理（1 サンプルずつ命令を実行し、エンベロープと音程エフェクトを進める） |
//!
//! 部品の項目は `pub(super)` にし、名前は下の `use 部品::*` と各部品の `use super::*` で共有する。

use crate::defaults::{MAX_TEMPO_MILLI, MIN_TEMPO_MILLI, PPQ, TEMPO, TEMPO_MILLI, VOLUME};
use crate::duty::DutyChannel;
use crate::envelope::{EnvChannel, Envelope};
use crate::notice::{JumpAt, NoticeMask, NoticeQueue, SeqNotice};
use crate::pitch::{Detune, DetuneSteps, PitchChannel, PitchFx, Vibrato, PACKED_STEP_LEN};
use crate::{Synth, WAVE_LEN};

mod header;
mod render;
mod state;
mod tables;
mod transport;
mod validate;

use header::*;
use state::*;
use tables::*;
use validate::*;

/// 形式の版（ヘッダーの先頭バイトの上位 4 ビット）。
///
/// 版は「古い読み手では読めない」形の変更だけで上げる。表の追加は拡張ヘッダー
/// （[`FLAG_EXTENSIONS`]）、命令の追加は拡張命令の番号（[`ext::ESCAPE`]）で版を上げずに足せる。
pub const VERSION: u8 = 1;

/// 1曲のエンベロープの数の上限。
pub const MAX_ENVELOPES: usize = 255;

/// 1曲のビブラートの数の上限（選択の引数が 1 バイトのため）。
pub const MAX_VIBRATOS: usize = 255;

/// 1曲のデチューンの数の上限。
pub const MAX_DETUNES: usize = 255;

/// 1曲のアルペジオの数の上限。
pub const MAX_ARPS: usize = 255;

/// 1曲の波形（`@wave`）の数の上限。
pub const MAX_WAVES: usize = 255;

/// 1 曲の FM 音源の音色（`@fm`）の数の上限。
pub const MAX_FM_PATCHES: usize = 255;

/// 1曲の音色エンベロープ（`@duty`）の数の上限。
pub const MAX_DUTIES: usize = 255;

/// ビブラート表の1件のバイト数（遅れ、速さ、深さ）。
pub const VIBRATO_ENTRY_LEN: usize = 3;

/// ヘッダーの flags：ループ点がある。
pub const FLAG_LOOP: u8 = 1;

/// ヘッダーの flags：1 フレームが 1/50 秒（曲の `#frame 50`）。
pub const FLAG_FRAME_50: u8 = 2;

/// ヘッダーの flags：マーカーと拍子の表がある。
pub const FLAG_MARKERS: u8 = 4;

/// ヘッダーの flags：拡張ヘッダー（長さ付きのブロックの列）がある。
///
/// 将来の表などを版を上げずに足すための口。ブロックは「番号 1 バイト・長さ（可変長整数）・中身」で、
/// 番号の最上位ビットが立っているものは「必須」。知らない必須ブロックがあれば読まずに断り、
/// 知らない必須でないブロックは読み飛ばす。定義済みのブロックは波形表（[`EXT_BLOCK_WAVES`]）と音色エンベロープ表（[`EXT_BLOCK_DUTIES`]）と
/// 音源の割り当て表（[`EXT_BLOCK_SYNTHS`]）と FM 音色表（[`EXT_BLOCK_FM_PATCHES`]）と録音の表（[`EXT_BLOCK_PCM_BANK`]）。
pub const FLAG_EXTENSIONS: u8 = 8;

/// 拡張ヘッダーのブロックの数の上限。
pub const MAX_EXTENSIONS: usize = 255;

/// 拡張ヘッダーのブロック番号のうち、「必須」を表すビット。
pub const EXT_BLOCK_REQUIRED: u8 = 0x80;

/// 拡張ヘッダーの波形表のブロック番号（必須）。中身は「波形の数（可変長整数、1〜255）」と、
/// 波形ごとの [`WAVE_LEN`] バイト（符号つき 8 ビット）。波形（`@wave`）を使う曲だけに置く。
pub const EXT_BLOCK_WAVES: u8 = EXT_BLOCK_REQUIRED | 1;

/// 拡張ヘッダーの音色エンベロープ表（`@duty`）のブロック番号（必須）。中身は「エンベロープの数
/// （可変長整数、1〜255）」と、音量エンベロープ表と同じ形の件（段の数・ループ・余韻・段のバイト）。
/// 値は音色の番号（0〜15）。`@duty` を使う曲だけに置く。波形表のブロックがあれば、その後ろに置く。
pub const EXT_BLOCK_DUTIES: u8 = EXT_BLOCK_REQUIRED | 2;

/// 拡張ヘッダーの音源の割り当て表のブロック番号（必須）。1 曲で音源を組み合わせた曲（範囲つきの
/// `#synth`）だけに置く。中身は「音源の数（可変長整数、1〜[`MAX_SYNTHS`]）」、音源ごとに「名前の長さ
/// （可変長整数、1〜[`MAX_SYNTH_NAME`]）と名前（UTF-8）」、続けてトラックごとの音源の番号（トラック数の
/// バイト。0〜音源の数 − 1、どの音源にも属さないトラックは [`crate::rack::NO_SYNTH`]）。
///
/// 音源の中のチャンネルは、その音源に属するトラックを番号の順に並べた位置（[`crate::rack::Rack`] の
/// 対応表と同じ規則。[`Sequencer::route_rack`] で束に写せる）。音源のオプション（クロックなど）は
/// 入れない（ほかの曲と同じく、鳴らす側が音源を作るときに決める）。ほかのブロックがあれば、その後ろに置く。
pub const EXT_BLOCK_SYNTHS: u8 = EXT_BLOCK_REQUIRED | 3;

/// 拡張ヘッダーの FM 音色表（`@fm`）のブロック番号（必須）。中身は「音色の数（可変長整数、1〜255）」と、
/// 音色ごとの [`crate::PATCH_LEN`] バイト（並びは [`crate::PATCH_LEN`] を参照）。`@fm` を使う曲だけに置く。
/// 波形表・音色エンベロープ表・音源の割り当て表があれば、その後ろに置く。
pub const EXT_BLOCK_FM_PATCHES: u8 = EXT_BLOCK_REQUIRED | 4;

/// 拡張ヘッダーの録音の表のブロック番号（必須）。録音を鳴らす音源 `pcm` で `#sample` の録音があるとき、
/// その音源ごとに 1 つ置く。中身は「音源の番号（u8。音源の割り当て表の番号、表がなければ 0）」と、
/// `synth::pcm` の録音の表のバイト列そのもの（速さ・録音の数・録音ごとのスロット・元の高さ・長さ・ループ・
/// 中身）。[`Sequencer::pcm_bank_of`] で取り出して `PcmSynth` に貸す（コピーしない）。大きさは 1 つ
/// [`MAX_PCM_BANK`] バイトまで。ほかのブロックがあれば、その後ろに置く。
pub const EXT_BLOCK_PCM_BANK: u8 = EXT_BLOCK_REQUIRED | 5;

/// 録音の表のブロックの大きさの上限（バイト）。
pub const MAX_PCM_BANK: usize = 1 << 20;

/// 音源の割り当て表の音源の数の上限（[`crate::rack::MAX_SYNTHS`] と同じ）。
pub const MAX_SYNTHS: usize = crate::rack::MAX_SYNTHS;

/// 音源の割り当て表の音源の名前の長さ（バイト）の上限。
pub const MAX_SYNTH_NAME: usize = 64;

/// 1曲のマーカーの数の上限。
pub const MAX_MARKERS: usize = 255;

/// トラック数の上限（チャンネル番号は 5 ビット）。
pub const MAX_TRACKS: usize = 26;

/// 後方参照（REF）の入れ子の深さの上限。
pub const MAX_REF_DEPTH: usize = 4;

/// 相対音程の基準の初期値。
pub const INITIAL_KEY: u8 = 60;

/// 命令（上位3ビット）。下位5ビットは引数。
pub mod op {
    /// 相対音程で鳴らす（引数 = 差 + 16、-16〜+15）。
    pub const NOTE_REL: u8 = 0;
    /// 相対音程で鳴らし、直前と同じ長さだけ待つ。
    pub const NOTE_WAIT: u8 = 1;
    /// 待つ（引数 + 1 単位）。
    pub const WAIT: u8 = 2;
    /// 音量（引数 0〜15）。
    pub const VOLUME: u8 = 3;
    /// 音を止め、引数の単位だけ待つ（0 なら待たない）。
    pub const OFF_WAIT: u8 = 4;
    /// 音色（引数 0〜30、31 なら次の1バイト）。
    pub const TONE: u8 = 5;
    /// 相対音程でレガート（音を切らずに高さだけ変える）。
    pub const LEGATO_REL: u8 = 6;
    /// 拡張命令（引数は [`ext`](crate::binary::ext) の番号）。
    pub const EXT: u8 = 7;
}

/// 拡張命令の番号。
pub mod ext {
    /// 絶対音程で鳴らす（続く1バイト = MIDIノート番号）。
    pub const NOTE_ABS: u8 = 0;
    /// 絶対音程でレガート。
    pub const LEGATO_ABS: u8 = 1;
    /// 音源のパラメータ（続く可変長整数 = 番号（今のランタイムは 0〜255 だけ）、可変長整数 = 値）。
    pub const PARAM: u8 = 2;
    /// テンポ（可変長整数 = BPM）。
    pub const TEMPO: u8 = 3;
    /// 長く待つ（可変長整数 = 単位数）。
    pub const WAIT_LONG: u8 = 4;
    /// 後方参照（可変長整数 = この命令の先頭から戻るバイト数、可変長整数 = バイト数）。
    pub const REF: u8 = 5;
    /// ループ点（可変長整数 = 復元ブロックのバイト数、続いて復元ブロック）。
    pub const LOOP: u8 = 6;
    /// 復元ブロックの中だけで使う：以降の命令の対象チャンネル（続く1バイト）。
    pub const CHANNEL: u8 = 7;
    /// 以降の音に使う音量エンベロープ（続く1バイト = エンベロープ表の番号）。
    pub const ENVELOPE: u8 = 8;
    /// 以降の音に使うビブラート（続く1バイト = ビブラート表の番号 + 1、0 なら解除）。
    pub const VIBRATO: u8 = 9;
    /// 以降の音に使うデチューン（続く1バイト = デチューン表の番号 + 1、0 なら解除）。
    pub const DETUNE: u8 = 10;
    /// 鳴らした音のポルタメント（続く 2 バイト = セント差（`i16` リトルエンディアン）、
    /// 可変長整数 = かけるフレーム数（既定で 1/60 秒））。音の直後に置く。
    pub const PORTAMENTO: u8 = 11;
    /// 次の音から使うアルペジオ（1バイト：表の番号 + 1、0 は解除）。
    pub const ARP: u8 = 12;
    /// 小数のテンポ（可変長整数 = 1/1000 BPM、1000〜999990）。
    pub const TEMPO_FINE: u8 = 13;
    /// 波形メモリを書く（1バイト：波形表の番号）。このトラックの音源のチャンネルの波形メモリを、
    /// 拡張ヘッダーの波形表の波形で書き換える（`Synth::set_wave`）。
    pub const WAVE: u8 = 14;
    /// 以降の音に使う音色エンベロープ（`@duty`。続く 1 バイト = 音色エンベロープ表の番号 + 1、0 なら解除）。
    /// 解除（0）のあとに、戻す音色の `TONE` をエンコーダが続けて書く（`Sequencer` は最後に書いた音色を
    /// 覚えない）。
    pub const DUTY: u8 = 15;
    /// FM 音源の音色を書く（`@fm`。1 バイト：FM 音色表の番号）。このトラックの音源のチャンネルの音色を、
    /// 拡張ヘッダーの FM 音色表の音色で書き換える（`Synth::set_patch`）。
    pub const PATCH: u8 = 16;
    /// 拡張命令の拡張（続く 1 バイトが命令番号）。17〜30 は空き、31 はこれ。
    /// 今は定義済みの拡張命令がなく、エンコーダは書かず、デコーダは断る。
    pub const ESCAPE: u8 = 31;
}

/// 拡張命令のバイト。
pub const fn ext_byte(e: u8) -> u8 {
    (op::EXT << 5) | e
}

/// 読めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// 途中で切れている。
    Truncated,
    /// 版が違う。
    Version(u8),
    /// トラック数が 0、または `Sequencer` の上限を超えている。
    Tracks(u8),
    /// 時間の単位や長さが不正。
    Header,
    /// 不正な命令（トラック番号とバイト位置）。
    BadOp { track: u8, at: u32 },
    /// 後方参照が範囲外、命令の途中を指している、または深すぎる。
    BadRef { track: u8, at: u32 },
    /// ループ点の位置が不正（2つ以上、参照の中、ヘッダーと食い違う）。
    BadLoop { track: u8 },
    /// 検査の手順が多すぎる（巨大な入れ子の参照）。
    TooComplex,
}

impl crate::text::Localized for DecodeError {
    fn text_key(&self) -> &'static str {
        match self {
            DecodeError::Truncated => "err-decode-truncated",
            DecodeError::Version(_) => "err-decode-version",
            DecodeError::Tracks(_) => "err-decode-tracks",
            DecodeError::Header => "err-decode-header",
            DecodeError::BadOp { .. } => "err-decode-bad-op",
            DecodeError::BadRef { .. } => "err-decode-bad-ref",
            DecodeError::BadLoop { .. } => "err-decode-bad-loop",
            DecodeError::TooComplex => "err-decode-too-complex",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::Int;
        match *self {
            DecodeError::Version(v) => f("version", Int(v as i64)),
            DecodeError::Tracks(n) => f("count", Int(n as i64)),
            DecodeError::BadOp { track, at } | DecodeError::BadRef { track, at } => {
                f("track", Int(track as i64));
                f("at", Int(at as i64));
            }
            DecodeError::BadLoop { track } => f("track", Int(track as i64)),
            _ => {}
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text::table::CATALOGS
    }
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

/// ヘッダーの中身。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Header {
    /// 音源の番号（0 = basic、1 = ay-3-8912、2 = ym2149、255 = そのほか）。情報のみ。
    pub synth: u8,
    pub tracks: u8,
    /// 1単位あたりの tick 数（[`Header::ppq`] の tick）。
    pub unit: u32,
    /// 曲の長さ（単位）。
    pub length: u32,
    /// ループ点（単位）。
    pub loop_at: Option<u32>,
    /// 形式の版（今は 1 だけ）。
    pub version: u8,
    /// 4分音符あたりの tick 数（いつも 10080）。
    pub ppq: u32,
    /// 音量エンベロープの数。
    pub envelopes: u8,
    /// ビブラートの数。
    pub vibratos: u8,
    /// デチューンの数。
    pub detunes: u8,
    /// アルペジオの数。
    pub arps: u8,
    /// 波形（`@wave`）の数。
    pub waves: u8,
    /// 音色エンベロープ（`@duty`）の数。
    pub duties: u8,
    /// 拡張ヘッダーのブロックの数（flags のビット 3 が立っていなければ 0）。
    pub extensions: u8,
    /// 音源の割り当て表（[`EXT_BLOCK_SYNTHS`]）の音源の数。表がなければ 0（全部のトラックが 1 つの音源の
    /// チャンネルで、トラックの番号がそのままチャンネルの番号）。
    pub synths: u8,
    /// FM 音源の音色（`@fm`、[`EXT_BLOCK_FM_PATCHES`]）の数。
    pub fm_patches: u8,
    /// 録音の表（[`EXT_BLOCK_PCM_BANK`]）の大きさの合計（バイト）。表がなければ 0。
    pub pcm_bank: u32,
    /// 1 秒あたりのフレーム数（50 か 60。flags のビット 1 が立っていれば 50）。
    pub frame_hz: u8,
    /// マーカーの数（flags のビット 2 が立っていなければ 0）。
    pub markers: u8,
    /// 拍子（1 小節の拍の数、拍の音符）。flags のビット 2 が立っていなければ 4/4。
    pub meter: (u8, u8),
}

impl Header {
    /// 1 拍の tick 数。
    pub fn beat_ticks(&self) -> u64 {
        (self.ppq as u64 * 4 / self.meter.1.max(1) as u64).max(1)
    }

    /// 1 小節の tick 数。
    pub fn bar_ticks(&self) -> u64 {
        self.beat_ticks() * self.meter.0.max(1) as u64
    }
}

/// 各表の先頭（件数の後ろ）のバイト位置と、検査で使う上限。
#[derive(Debug, Clone, Copy)]
struct Tables {
    env: usize,
    vib: usize,
    det: usize,
    arp: usize,
    envelopes: u8,
    vibratos: u8,
    detunes: u8,
    arps: u8,
    /// 波形表の先頭（個数の後ろ）のバイト位置と個数。
    wave: usize,
    waves: u8,
    /// 音色エンベロープ表の先頭（個数の後ろ）のバイト位置と個数。
    duty: usize,
    duties: u8,
    /// 音源の割り当て表の、音源の名前の並びの先頭（個数の後ろ）と、トラックごとの番号の先頭と、音源の数
    /// （表がなければ 0）。
    synth_names: usize,
    synth_map: usize,
    synths: u8,
    /// FM 音色表の先頭（個数の後ろ）のバイト位置と個数。
    fm: usize,
    fms: u8,
    /// 音源ごとの録音の表のバイト位置（始まりと終わり。表がなければ同じ位置）。
    pcm: [(usize, usize); MAX_SYNTHS],
    /// マーカー表の先頭（件数の後ろ）のバイト位置。
    markers: usize,
}

/// 音源の番号。
pub mod synth_id {
    pub const BASIC: u8 = 0;
    pub const AY_3_8912: u8 = 1;
    pub const YM2149: u8 = 2;
    pub const OTHER: u8 = 255;
}

/// 可変長整数（LEB128、最大 5 バイト = 32 ビット）を読む。
pub fn read_varint(data: &[u8], pos: &mut usize) -> Option<u32> {
    let mut v: u32 = 0;
    for i in 0..5 {
        let b = *data.get(*pos)?;
        *pos += 1;
        let part = (b & 0x7f) as u32;
        if i == 4 && part > 0x0f {
            return None;
        }
        v |= part << (7 * i);
        if b & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// テンポ倍率の固定小数点の単位（`pikopiko::Player` と同じ）。
const SCALE_ONE: u64 = 1000;

/// テンポ倍率の範囲（1/1000 単位。0.01〜100 倍）。
pub const TEMPO_SCALE_MIN: u32 = 10;

pub const TEMPO_SCALE_MAX: u32 = 100_000;

/// ためておける通知の数（あふれたら古いものから捨てる）。
pub const NOTICE_CAPACITY: usize = 16;

/// Plays an event-stream binary without a heap (for microcontrollers). `TRACKS` is the maximum number of tracks (default 8).
///
/// イベント列バイナリを鳴らすシーケンサー。ヒープを使わない。
/// `TRACKS` は扱えるトラック数の上限（既定 8）。
pub struct Sequencer<'a, const TRACKS: usize = 8> {
    data: &'a [u8],
    header: Header,
    /// エンベロープ表の先頭のバイト位置。
    tables: Tables,
    cursors: [Cursor; TRACKS],
    sample_rate: u32,
    tick: u64,
    acc: u64,
    /// テンポ（1/1000 BPM）。
    tempo: u32,
    started: bool,
    finished: bool,
    looping: bool,
    loop_limit: Option<u32>,
    loops_done: u32,
    audible: u32,
    volume: f32,
    /// 検査した曲データの指紋（長さと FNV-1a）。[`Sequencer::bind`] が同じデータか確かめるのに使う。
    fingerprint: (u32, u32),
    x: Extra,
}

/// 曲データの指紋。長さと FNV-1a（32bit）。
fn fingerprint(data: &[u8]) -> (u32, u32) {
    let mut h: u32 = 0x811c_9dc5;
    for &b in data {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    (data.len() as u32, h)
}

impl<'a, const TRACKS: usize> Sequencer<'a, TRACKS> {
    /// Reads the header of `data` and prepares to play it at `sample_rate` Hz. The binary is borrowed, not copied.
    ///
    /// バイト列を検査して、再生の準備をする。
    pub fn new(data: &'a [u8], sample_rate: u32) -> Result<Self, DecodeError> {
        let mut ranges = [(0usize, 0usize); TRACKS];
        let (header, tables) = read_header(data, &mut ranges)?;
        let mut cursors = [Cursor::EMPTY; TRACKS];
        let mut budget: u32 = 10_000_000;
        for t in 0..header.tracks as usize {
            let (start, end) = ranges[t];
            let found = validate_track(data, t as u8, (start, end), &tables, &mut budget)?;
            if header.loop_at.is_some() && found.is_none() {
                return Err(DecodeError::BadLoop { track: t as u8 });
            }
            let c = &mut cursors[t];
            c.start = start;
            c.end = end;
            c.env = EnvChannel::with_frame_hz(header.frame_hz);
            c.duty = DutyChannel::with_frame_hz(header.frame_hz);
            c.pitch = PitchChannel::with_frame_hz(header.frame_hz);
            if let Some((units, pos, block)) = found {
                if Some(units) != header.loop_at.map(|l| l as u64) {
                    return Err(DecodeError::BadLoop { track: t as u8 });
                }
                c.loop_pos = Some(pos);
                c.loop_block = block;
            }
            c.rewind();
        }
        let mut s = Sequencer {
            data,
            header,
            tables,
            cursors,
            sample_rate: sample_rate.max(1),
            tick: 0,
            acc: 0,
            tempo: TEMPO_MILLI,
            started: false,
            finished: false,
            looping: false,
            loop_limit: None,
            loops_done: 0,
            audible: u32::MAX,
            volume: 1.0,
            fingerprint: fingerprint(data),
            x: Extra::NEW,
        };
        s.finished = s.length_ticks() == 0;
        s.reset_points(0);
        Ok(s)
    }

    /// 拡張ヘッダーの、音源 `synth`（音源の割り当て表の番号。表がなければ 0）の録音の表
    /// （[`EXT_BLOCK_PCM_BANK`]）のバイト列。表がなければ `None`。
    /// `pikopiko_runtime::synth::pcm::PcmSynth::new` にそのまま貸せる（曲のバイト列の中を指す）。
    pub fn pcm_bank_of(&self, synth: u8) -> Option<&'a [u8]> {
        let (a, b) = *self.tables.pcm.get(usize::from(synth))?;
        if a == b {
            return None;
        }
        self.data.get(a..b)
    }

    /// 最初の録音の表（音源の番号の小さいもの）。`pcm` を 1 つだけ使う曲の近道。
    pub fn pcm_bank(&self) -> Option<&'a [u8]> {
        (0..MAX_SYNTHS as u8).find_map(|i| self.pcm_bank_of(i))
    }

    /// 音源の割り当て表の音源 `synth`（0〜）の名前。表がない・範囲の外なら `None`
    /// （そのときの音源は [`Header::synth`] の番号か、使う側の決めた音源）。
    ///
    /// 名前は曲のバイト列の中を指すので、[`Sequencer::unbind`] した後は読めない（作る前に読む）。
    pub fn synth_name(&self, synth: u8) -> Option<&'a str> {
        if synth >= self.tables.synths {
            return None;
        }
        let data = self.data;
        let mut p = self.tables.synth_names;
        for i in 0..=synth {
            let len = read_varint(data, &mut p)? as usize;
            let name = data.get(p..p.checked_add(len)?)?;
            if i == synth {
                return core::str::from_utf8(name).ok();
            }
            p += len;
        }
        None
    }

    /// トラック `track` の音源の番号（割り当て表の順）。表がない曲は、どのトラックも 0。どの音源にも
    /// 属さないトラックとトラックの範囲の外は `None`。
    pub fn track_synth(&self, track: usize) -> Option<u8> {
        if track >= usize::from(self.header.tracks) {
            return None;
        }
        if self.tables.synths == 0 {
            return Some(0);
        }
        match *self.data.get(self.tables.synth_map + track)? {
            crate::rack::NO_SYNTH => None,
            s => Some(s),
        }
    }

    /// 音源 `synth` のチャンネルの数（その音源に属するトラックの数）。音源を作るときのチャンネルの数に使う。
    pub fn synth_channels(&self, synth: u8) -> usize {
        (0..usize::from(self.header.tracks))
            .filter(|&t| self.track_synth(t) == Some(synth))
            .count()
    }

    /// 割り当て表のとおりに、音源の束 `rack` へトラックを割り当てる（トラックの順に [`crate::rack::Rack::route`]、
    /// どの音源にも属さないトラックは [`crate::rack::Rack::skip`]）。音源は先に表の順で
    /// [`crate::rack::Rack::push`] しておく（[`Sequencer::synth_name`] で名前を見て作り、チャンネルの数は
    /// [`Sequencer::synth_channels`]）。表がない曲は、全部のトラックを音源 0 に割り当てる。確保しない。
    pub fn route_rack<T, B>(
        &self,
        rack: &mut crate::rack::Rack<T, B>,
    ) -> Result<(), crate::rack::RackError>
    where
        T: core::ops::DerefMut,
        T::Target: crate::Synth,
        B: AsMut<[[f32; 2]]>,
    {
        for t in 0..usize::from(self.header.tracks) {
            match self.track_synth(t) {
                Some(s) => rack.route(s)?,
                None => rack.skip()?,
            };
        }
        Ok(())
    }

    /// 曲データへの参照を外す。再生の進み具合（位置、テンポ、ループ回数、各トラックの状態）はそのまま持つ。
    ///
    /// 戻り値は `'static` で、曲データを借りていないので、曲データを自分で持つ構造体の中に入れておける
    /// （自己参照にならない）。鳴らす前に必ず [`Sequencer::bind`] で曲データを付け直すこと。
    /// 外したままの `render` は何も鳴らさない（無音）。
    pub fn unbind(self) -> Sequencer<'static, TRACKS> {
        self.with_data(&[])
    }

    /// 曲データを付け直す（[`Sequencer::unbind`] の逆）。進み具合は変わらない。
    ///
    /// `data` は [`Sequencer::new`] で検査したものと同じバイト列でなければならない。
    /// 長さまたは内容が違えば `None` を返す（再検査はしない。ヒープも使わない）。
    pub fn bind<'b>(self, data: &'b [u8]) -> Option<Sequencer<'b, TRACKS>> {
        if fingerprint(data) != self.fingerprint {
            return None;
        }
        Some(self.with_data(data))
    }

    /// 曲データへの参照だけを `data` に替えた同じ状態（[`Sequencer::unbind`] と [`Sequencer::bind`] が使う）。
    /// 借用の長さが変わるので `..self` では書けず、ほかの項目を 1 つずつ写す（写し忘れはコンパイルが止める）。
    fn with_data<'b>(self, data: &'b [u8]) -> Sequencer<'b, TRACKS> {
        Sequencer {
            data,
            header: self.header,
            tables: self.tables,
            cursors: self.cursors,
            sample_rate: self.sample_rate,
            tick: self.tick,
            acc: self.acc,
            tempo: self.tempo,
            started: self.started,
            finished: self.finished,
            looping: self.looping,
            loop_limit: self.loop_limit,
            loops_done: self.loops_done,
            audible: self.audible,
            volume: self.volume,
            fingerprint: self.fingerprint,
            x: self.x,
        }
    }

    pub fn header(&self) -> &Header {
        &self.header
    }

    fn length_ticks(&self) -> u64 {
        self.header.length as u64 * self.header.unit as u64
    }

    /// 現在の位置（tick。4分音符あたり [`Header::ppq`]）。
    pub fn position(&self) -> u64 {
        self.tick
    }

    /// 鳴り終えたか。曲の終わりの後も、音源の余韻（[`crate::Synth::tail_frames`]）を鳴らしている間は `false`
    /// （終わりの通知 [`SeqNotice::Finished`] もそのときに出る）。
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn loops_done(&self) -> u32 {
        self.loops_done
    }

    /// 終わりまで来たらループ点（なければ頭）に戻るか。
    pub fn set_looping(&mut self, on: bool) {
        self.looping = on;
    }

    /// ループで戻る回数の上限（`None` で無限）。
    pub fn set_loop_limit(&mut self, n: Option<u32>) {
        self.loop_limit = n;
    }

    /// 鳴らすチャンネルのビットマスク（ミュートとソロ用）。
    pub fn set_audible(&mut self, mask: u32) {
        self.audible = mask;
    }

    /// 全体の音量（1.0 が等倍）。
    pub fn set_volume(&mut self, v: f32) {
        self.volume = if v.is_finite() && v > 0.0 { v } else { 0.0 };
    }

    /// 鳴らすチャンネルのビットマスク（[`Sequencer::set_audible`]）。
    pub fn audible(&self) -> u32 {
        self.audible
    }

    /// 全体の音量（[`Sequencer::set_volume`]）。
    pub fn volume(&self) -> f32 {
        self.volume
    }
}
