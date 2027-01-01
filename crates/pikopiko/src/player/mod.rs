//! Playback on a PC: the [`Player`] that turns a song into sound, its commands and notices.
//!
//! # 再生役（曲 → 音）
//!
//! 翻訳した曲（[`Song`]）を時間どおりに進めて音のサンプルを作る PC の再生役
//! [`Player`] と、その音を外へ出す口をまとめる。
//!
//! - [`Player`]（このモジュール）：`Song` のイベントを時間どおりにトラックごとのボイスへ送り、
//!   サンプルを作る。効果音の割り込み・マーカーへの移動・通知もここで扱う。
//! - [`voice`]：トラックごとの音の出し手（`Voice`）。音源（`Synth`）を包む。
//! - `mixer`（`mixer`・`cpal` 機能）：複数の曲を混ぜ、オーディオデバイスへ出す。
//! - `kira`（`kira` 機能）：kira のサウンドとして鳴らすアダプタ。
//!
//! モジュールの名前は、本体の中心の部品を役割の名前（〜するもの）でそろえるため `player` に
//! した（翻訳の `compiler`、作曲支援の `composer` と並ぶ。付属の処理 `export`・`report` は処理の
//! 名前のまま）。`Player` はこのモジュールの直下に置き、`pikopiko::player::player::Player` の
//! ように同じ名前が続かないようにしている。
//!
//! ここにある `render` 系の処理はオーディオスレッドから繰り返し呼ばれるので、メモリの確保・
//! ロック・入出力・パニックをしない（`tests/realtime.rs` などが見張る）。曲を作る処理は
//! [`crate::compiler`]、ファイルに書く処理は [`crate::export`] に置き、ここには混ぜない。

#[cfg(feature = "kira")]
pub mod kira;
pub mod voice;
pub mod watch;

use std::sync::Arc;

use crate::compiler::song::{EventKind, Song, DEFAULT_TEMPO_MILLI, MAX_OUTS};
use crate::player::voice::Voice;
use crate::synth::{self, Synth, SynthSpec, VoiceBank};
use crate::{msg, Diagnostic, Span};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::duty::DutyChannel;
use pikopiko_runtime::envelope::EnvChannel;
use pikopiko_runtime::interrupt::{self, Interrupt, MAX_SFX, MAX_SFX_TRACKS};
use pikopiko_runtime::pitch::PitchChannel;

pub use activity::TrackActivity;
pub use pikopiko_runtime::interrupt::SfxChannels;

// 再生役の部品。効果音の割り込み・ショット・再生の操作・音を作る処理に分け、名前はこのファイルの
// `use` を通して共有する（どれも `player` の中だけで使う）。このファイル自身には、公開している形
// （`Player`・`Command`・`Notice`・`SfxId` など）と、作る処理・曲全体の書き出しを置く。
mod activity;
mod render;
mod sfx;
mod shots;
mod solo;
mod transport;

use render::*;
use sfx::*;
use shots::*;
use transport::*;

/// 1 つの `Player` に登録できる効果音の数。
pub const MAX_REGISTERED_SFX: usize = 32;
/// `Player` の中の通知のキューの長さ。あふれたら古いものから捨てる。
pub const NOTICE_CAPACITY: usize = 64;

/// 登録した効果音の番号（[`Player::register_sfx`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SfxId(pub u8);

/// 効果音を登録・再生できなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SfxError {
    /// 効果音の曲の音源（`#synth`）が BGM と違う（束ねた BGM なら、その中のどの音源とも違う）。効果音が音源を束ねている、
    /// 前に登録した効果音と違う音源を借りようとした、も含む。
    SynthMismatch,
    /// 効果音の曲をイベント列バイナリにできない（和音を使っているなど）。
    Encode,
    /// 効果音の曲のトラックがない、または多すぎる（4 本まで）。
    BadTracks,
    /// 登録の数の上限（[`MAX_REGISTERED_SFX`]）を超えた。
    Full,
    /// 登録していない番号。
    Unknown,
    /// チャンネルの割り当てが正しくない（範囲外・重複・BGM のチャンネルより多い）。
    BadChannels,
    /// 借りたいチャンネルを優先度の高い効果音が使っているか、同時に鳴らせる数（4 つ）を超えた。
    Busy,
}

impl crate::text::Localized for SfxError {
    fn text_key(&self) -> &'static str {
        match self {
            SfxError::SynthMismatch => "err-player-sfx-synth-mismatch",
            SfxError::Encode => "err-player-sfx-encode",
            SfxError::BadTracks => "err-player-sfx-bad-tracks",
            SfxError::Full => "err-player-sfx-full",
            SfxError::Unknown => "err-player-sfx-unknown",
            SfxError::BadChannels => "err-player-sfx-bad-channels",
            SfxError::Busy => "err-player-sfx-busy",
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl std::fmt::Display for SfxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for SfxError {}

pub use pikopiko_runtime::notice::{JumpAt, NoticeMask};

/// 再生中に起きたことの通知（[`Player::poll_notice`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Notice {
    /// マーカー（`@mark 名前`）を通った。`index` は [`Song::markers`] の番号。
    Marker { index: u8 },
    /// 小節の頭を通った（0 始まりの小節の番号）。
    Bar(u32),
    /// 拍の頭を通った（小節の番号と、小節の中の拍の番号。どちらも 0 始まり）。
    Beat { bar: u32, beat: u8 },
    /// ループで戻った（戻った回数の合計）。
    Looped(u32),
    /// マーカーへ移動した（[`Command::JumpToMarker`]）。
    Jumped { marker: u8 },
    /// BGM が終わった（余韻や効果音はこの後も鳴ることがある）。
    Finished,
    /// 移調（[`Command::SetTranspose`]）で音源の音域の外に出た音を折り返した。移調を変えるたびに
    /// 最初の 1 回だけ（既定では受け取らない。[`NoticeMask::TRANSPOSE`]）。
    Transposed { track: u8 },
    /// 効果音が終わった（最後まで鳴った、止めた、取り替えられた）。
    SfxFinished(SfxId),
    /// 効果音を鳴らせなかった（優先度の高い効果音がチャンネルを使っている、など）。
    SfxRejected(SfxId),
}

/// 再生中の操作。オーディオスレッドへはロックフリーのキューなどで送る。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Command {
    /// 再生する（一時停止からの再開、終了後なら頭から）。
    Play,
    /// 一時停止。位置は保つ。
    Pause,
    /// 停止して再生範囲の先頭に戻る。
    Stop,
    /// 全体の音量（0.0〜、1.0 が等倍）。
    SetVolume(f32),
    /// テンポ倍率（0.01〜100.0、1.0 が等倍）。
    SetTempoScale(f32),
    /// 終わりまで来たら戻って繰り返すか。戻り先は曲のループ点（`*`）、なければ再生範囲の先頭。
    SetLooping(bool),
    /// ループ再生で戻る回数の上限。`None` なら無限。上限に達したら次の終わりで止まる。
    SetLoopLimit(Option<u32>),
    /// 指定tickへ移動する。
    Seek(u64),
    /// トラックの消音。
    SetMute { track: u8, muted: bool },
    /// 指定トラックだけを鳴らす。`None` で解除。
    SetSolo(Option<u8>),
    /// 再生範囲（tick）。`end` が `None` なら曲の終わりまで。設定すると `start` へ移動する。
    SetRange { start: u64, end: Option<u64> },
    /// 移調（半音、−24〜24 に丸める。0 で元の高さ）。送った後に始まる音から効き、鳴っている音は
    /// そのまま。音の高さを持たないチャンネルには効かない。音源の範囲の外に出る音は、オクターブ単位で
    /// 内側へ折り返す（`pikopiko_runtime::transposed_key`）。曲の中の `k` とは足し合わさる。
    SetTranspose(i8),
    /// 登録した効果音を、BGM のチャンネルを借りて鳴らす（[`Player::play_sfx`]）。
    /// 鳴らせなければ通知 [`Notice::SfxRejected`] を出す。
    PlaySfx {
        sfx: SfxId,
        channels: SfxChannels,
        priority: u8,
        /// 効果音の曲のループ点（なければ頭）へ戻って鳴らし続けるか（止めるまで鳴る）。
        looping: bool,
    },
    /// 効果音を止めてチャンネルを BGM に返す。
    StopSfx(SfxId),
    /// 鳴っている効果音をすべて止める。
    StopAllSfx,
    /// 受け取る通知を選ぶ。
    SetNotify(NoticeMask),
    /// マーカー（[`Song::markers`] の番号、[`Song::marker_index`] で引く）へ移動する。
    /// `at` で移動する時を選ぶ。待っている間にもう一度送ると、新しい方で置き換える。
    /// 再生範囲（`SetRange`）の外へは出ない。
    JumpToMarker { marker: u8, at: JumpAt },
    /// 待っている移動を取り消す。
    CancelJump,
}

/// テンポ倍率の固定小数点の単位。
const SCALE_ONE: u64 = 1000;

/// 同時に鳴らせるショットの数。
pub const MAX_SHOT_VOICES: usize = 8;
/// Plays a [`Song`] on a PC. Call [`Player::render`] from your audio callback; it does not allocate. Control it with [`Command`]s (pause, tempo, seek, markers, sound effects).
///
/// PC で曲を鳴らす再生役。オーディオコールバックから [`Player::render`] を呼ぶ（メモリを確保しない）。一時停止・テンポ・シーク・マーカー・効果音は [`Command`] で操作する。
pub struct Player {
    song: Arc<Song>,
    sample_rate: u32,
    synth: Routed,
    /// パラメータの番号ごとの（既定値、音源全体か）。音源の説明が分かるときだけ。
    param_info: Vec<(u8, u32, bool)>,
    /// 効果音を登録した BGM の音源の番号（[`Song::synths`] の添字。登録する効果音はすべてこの音源）。
    sfx_synth: Option<usize>,
    sfx: Vec<SfxEntry>,
    /// 効果音のシーケンサー（`sfx` と同じ添字）。
    sfx_seqs: Vec<Option<SfxSeq<'static>>>,
    /// 割り込みの枠ごとに鳴らしている効果音。
    sfx_playing: [Option<u8>; MAX_SFX],
    notices: Notices,
    /// 次に通るマーカーの番号。
    next_marker: usize,
    /// 次の拍の頭の tick。
    next_beat: u64,
    /// 待っている移動（マーカー、いつ、移動する tick（拍・小節のとき））。
    pending_jump: Option<(u8, JumpAt, u64)>,
    next_event: usize,
    tick: u64,
    /// tick の端数（単位は 1 / (60 * sample_rate * SCALE_ONE * 1000) tick）
    acc: u64,
    /// 曲のテンポ（1/1000 BPM）。
    tempo: u32,
    tempo_scale: u64,
    /// 最後に音源へ知らせたテンポ（`Synth::set_tempo`、1/1000 BPM）。
    tempo_sent: Option<u32>,
    /// 余韻の残りのフレーム数。
    tail_left: u32,
    /// `render` がブロックを回している間か（このときだけ、音源を呼ぶだけのフレームを貯める。`Routed::hold`）。
    holding: bool,
    /// 今のフレームの、ブロックの中の位置（貯めたフレームの置き場）。
    hold_at: usize,
    /// 今のフレームを貯めたか（`mix` が書き、`render_frames_inner` が読む）。
    held_now: bool,
    /// 音源の遅れ（`Synth::latency_frames`）を打ち消すために、まだ先に進めて捨てていないフレーム数。
    /// 曲を始める・巻き戻すときに音源の遅れの分だけ入れ、`render_frames` が先に消費する。
    preroll: u32,
    /// つないだ出口のビット（[`Player::route_out`]。0 なら出口の音を読まない）。
    outs_routed: u8,
    /// 直前のフレームで出口へ分けた音（`render_outs` が写す）。
    last_outs: [[f32; 2]; MAX_OUTS],
    state: State,
    volume: f32,
    looping: bool,
    loop_limit: Option<u32>,
    loops_done: u32,
    muted: Vec<bool>,
    solo: Option<u8>,
    /// トラックごとの、ソロにしたとき鳴らすチャンネル（バスの送り先・送り元を含む。`solo_masks`）。
    solo_masks: Vec<u32>,
    /// 鳴らすチャンネルのビットマスク（`muted`・`solo` から求めたもの。毎サンプル使うので、
    /// どちらかを変えたときだけ求め直す。[`Player::audible_mask`]）。
    audible: u32,
    range_start: u64,
    range_end: Option<u64>,
    /// 再生中の移調（半音、`Command::SetTranspose`）。
    transpose: i8,
    /// 今の移調で、折り返しをもう通知したか。
    fold_reported: bool,
    sounding: Vec<Option<Span>>,
    sounding_list: Vec<Span>,
    /// トラックごとの、最後に鳴らした音の高さと、音を鳴らした回数（[`TrackActivity`]）。
    track_key: Vec<u8>,
    track_ons: Vec<u32>,
    track_chord_len: Vec<u8>,
    track_chord_pcs: Vec<u16>,
    track_offs: Vec<u32>,
    /// トラックごとの音の状態と音量エンベロープの進み具合。
    env: Vec<EnvChannel>,
    /// トラックごとに選んでいるエンベロープ（`@env 名前`、次の音から使う）。
    env_selected: Vec<Option<u8>>,
    /// トラックごとに、いま鳴っている音のエンベロープ。
    env_current: Vec<Option<u8>>,
    /// トラックごとの音程エフェクト（ビブラート・デチューン）の進み具合。
    pitch: Vec<PitchChannel>,
    /// トラックごとに選んでいるビブラート・デチューン（`None` は解除。次の音から使う）。
    vib_selected: Vec<Option<u8>>,
    detune_selected: Vec<Option<u8>>,
    arp_selected: Vec<Option<u8>>,
    /// トラックごとに、いま鳴っている音のビブラート・デチューン。
    vib_current: Vec<Option<u8>>,
    detune_current: Vec<Option<u8>>,
    arp_current: Vec<Option<u8>>,
    /// トラックごとの音色エンベロープ（`@duty`）の進み具合と、選んでいるもの（次の音から使う）・
    /// いま鳴っている音のもの。`tone_set` は `@duty off` で戻す音色（最後に書いた音色）。
    duty: Vec<DutyChannel>,
    duty_selected: Vec<Option<u8>>,
    duty_current: Vec<Option<u8>>,
    tone_set: Vec<u8>,
    /// ショットの音（[`Song::shots`] と同じ添字、出力のサンプルレートで前もって作った）。
    shot_pcm: Vec<Arc<[[f32; 2]]>>,
    shot_voices: [ShotVoice; SHOT_SLOTS],
    shot_order: u32,
    /// ショットを消すときのフレーム数（2ms）。
    shot_fade: u32,
}

/// 曲が使う音色（曲の初めの音色と、`@n` で切り替える音色）を、重複なしで音源へ知らせる。
pub(crate) fn announce_tones(synth: &mut dyn Synth, song: &Song) {
    let mut seen = [false; 256];
    let mut tell = |t: u8| {
        if !core::mem::replace(&mut seen[usize::from(t)], true) {
            synth.prepare_tone(t);
        }
    };
    tell(song.default_tone);
    for e in &song.events {
        if let EventKind::Tone(t) = e.kind {
            tell(t);
        }
    }
}

/// 曲が 0 でない値にするパラメータを、トラックごとに重複なしで音源へ知らせる（大きなバッファの要る
/// エフェクトを使うトラックにだけ前もって作るため）。`all_channels` なら、どのチャンネルで鳴るか
/// 決まっていない曲（効果音）として、全部のチャンネルへ知らせる。
/// 音源の説明から、効果音の割り込みで使う「パラメータの番号・既定値・音源全体か」の並びを作る。
fn spec_param_info(spec: &SynthSpec) -> Vec<(u8, u32, bool)> {
    spec.params
        .iter()
        .enumerate()
        .take(256)
        .map(|(i, p)| (i as u8, p.default, p.scope == synth::Scope::Synth))
        .collect()
}

/// 曲 `song`（効果音）が 0 でない値にするパラメータを、チャンネル `ch` にだけ重複なしで知らせる
/// （束ねた BGM で、効果音の音源のトラックにだけ知らせるため）。
pub(crate) fn announce_params_on(synth: &mut dyn Synth, song: &Song, ch: usize) {
    let mut seen: Vec<u16> = Vec::new();
    for e in &song.events {
        if let EventKind::Param { id, value } = e.kind {
            if value == 0 || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            synth.prepare_param(ch, id, value);
        }
    }
}

pub(crate) fn announce_params(synth: &mut dyn Synth, song: &Song, all_channels: bool) {
    let mut seen: Vec<(usize, u16)> = Vec::new();
    for e in &song.events {
        if let EventKind::Param { id, value } = e.kind {
            let key = (usize::from(e.track), id);
            if value == 0 || seen.contains(&key) {
                continue;
            }
            seen.push(key);
            if all_channels {
                for ch in 0..synth.channels() {
                    synth.prepare_param(ch, id, value);
                }
            } else {
                synth.prepare_param(key.0, id, value);
            }
        }
    }
}

impl Player {
    /// Creates a player for `song` at `sample_rate` Hz, using the built-in synths. To use every synth the song may choose, use [`crate::synth::player`].
    ///
    /// 曲が指定した内蔵音源（`song.synths`）で再生する。内蔵にない音源なら `basic` で鳴らす。
    /// 音源を組み合わせた曲は、音源ごとに作って束ねる（[`synth::create_for_song`]）。
    pub fn new(song: Arc<Song>, sample_rate: u32) -> Self {
        let synth = synth::create_for_song(synth::BUILTIN, &song, sample_rate);
        // 効果音の割り込みが使う既定値は、音源が 1 つの曲だけ（組み合わせた曲は効果音を登録するときに効果音の音源から作る）
        let spec = synth::find(synth::BUILTIN, &song.primary_synth().name)
            .filter(|_| !song.has_synth_ranges());
        let mut p = Self::with_synth(song, sample_rate, synth);
        if let Some(spec) = spec {
            p.set_spec_info(spec);
        }
        p
    }

    /// 音源の説明 `spec` から実体を作って再生する（独自音源用）。
    ///
    /// 音源を組み合わせた曲では、`spec` と全部の音源（[`synth::all`]）から曲の音源を探して束ねる。
    pub fn with_spec(song: Arc<Song>, sample_rate: u32, spec: &SynthSpec) -> Self {
        if song.has_synth_ranges() {
            let mut list = vec![spec];
            list.extend_from_slice(synth::all());
            let synth = synth::create_for_song(&list, &song, sample_rate);
            return Self::with_synth(song, sample_rate, synth);
        }
        let synth = (spec.create)(song.primary_synth(), sample_rate, song.tracks.len());
        let mut p = Self::with_synth(song, sample_rate, synth);
        p.set_spec_info(spec);
        p
    }

    /// 効果音の割り込みで使う、パラメータの既定値と音源全体のパラメータを覚える。
    fn set_spec_info(&mut self, spec: &SynthSpec) {
        self.param_info = spec_param_info(spec);
    }

    /// トラックごとの音源を `make_voice(トラック番号)` で作る（`basic` 相当の構成）。
    ///
    /// 曲が音源で鳴らせないものを使っていれば、警告を一緒に返す（トラックごとに最初の 1 か所）。
    /// 再生はでき、その部分だけが効かない。
    ///
    /// - W0109：ビブラート・デチューン・アルペジオ・ポルタメントを使うトラックの音源が、
    ///   音の高さをずらせない（[`Voice::supports_pitch`] が `false`）
    /// - W0110：和音を使う（`Voice` は単音なので、和音の 1 音目だけが鳴る）
    pub fn with_voices(
        song: Arc<Song>,
        sample_rate: u32,
        mut make_voice: impl FnMut(u8) -> Box<dyn Voice>,
    ) -> (Self, Vec<Diagnostic>) {
        let n = song.tracks.len();
        let voices: Vec<Box<dyn Voice>> = (0..n).map(|i| make_voice(i as u8)).collect();
        let pitch: Vec<bool> = voices.iter().map(|v| v.supports_pitch()).collect();
        let warnings = voice_warnings(&song, &pitch);
        let bank = VoiceBank::new(voices, song.default_tone);
        (
            Self::with_synth(song, sample_rate, Box::new(bank)),
            warnings,
        )
    }

    /// 用意した音源の実体で再生する。
    pub fn with_synth(song: Arc<Song>, sample_rate: u32, mut synth: Box<dyn Synth>) -> Self {
        let n = song.tracks.len();
        let frame_hz = song.frame_hz;
        let default_tone = song.default_tone;
        let solo_masks = solo::solo_masks(&song);
        synth.reset();
        // 使う音色を、再生の前に音源へ知らせる（音色ごとの大きな表を、音声スレッドの外で作れるように）
        announce_tones(synth.as_mut(), &song);
        announce_params(synth.as_mut(), &song, false);
        let state = if song.length_ticks == 0 {
            State::Finished
        } else {
            State::Playing
        };
        let mut p = Player {
            song,
            sample_rate: sample_rate.max(1),
            synth: Routed::new(synth),
            param_info: Vec::new(),
            sfx_synth: None,
            sfx: Vec::new(),
            sfx_seqs: Vec::new(),
            sfx_playing: [None; MAX_SFX],
            notices: Notices::new(),
            next_marker: 0,
            next_beat: 0,
            pending_jump: None,
            next_event: 0,
            tick: 0,
            acc: 0,
            tempo: DEFAULT_TEMPO_MILLI,
            tempo_scale: SCALE_ONE,
            tempo_sent: None,
            tail_left: 0,
            holding: false,
            hold_at: 0,
            held_now: false,
            preroll: 0,
            outs_routed: 0,
            last_outs: [[0.0; 2]; MAX_OUTS],
            state,
            volume: 1.0,
            looping: false,
            loop_limit: None,
            loops_done: 0,
            muted: vec![false; n],
            solo: None,
            solo_masks,
            audible: sfx::audible_of(&vec![false; n], None),
            range_start: 0,
            range_end: None,
            transpose: 0,
            fold_reported: false,
            sounding: vec![None; n],
            sounding_list: Vec::with_capacity(n),
            track_key: vec![0; n],
            track_ons: vec![0; n],
            track_chord_len: vec![0; n],
            track_chord_pcs: vec![0; n],
            track_offs: vec![0; n],
            env: vec![EnvChannel::with_frame_hz(frame_hz); n],
            env_selected: vec![None; n],
            env_current: vec![None; n],
            pitch: vec![PitchChannel::with_frame_hz(frame_hz); n],
            vib_selected: vec![None; n],
            detune_selected: vec![None; n],
            arp_selected: vec![None; n],
            vib_current: vec![None; n],
            detune_current: vec![None; n],
            arp_current: vec![None; n],
            duty: vec![DutyChannel::with_frame_hz(frame_hz); n],
            duty_selected: vec![None; n],
            duty_current: vec![None; n],
            tone_set: vec![default_tone; n],
            shot_pcm: Vec::new(),
            shot_voices: [ShotVoice::EMPTY; SHOT_SLOTS],
            shot_order: 0,
            shot_fade: (sample_rate / 500).max(1),
        };
        p.shot_pcm = render_shots(&p.song, p.sample_rate);
        p.send_tempo();
        // 音源の遅れ（先読みのリミッター）は、最初の描画で先に進めて捨てて打ち消す
        p.preroll = p.synth.latency_frames();
        p
    }

    /// 今のテンポ（曲のテンポ × テンポ倍率）が変わっていれば、音源に知らせる。
    fn send_tempo(&mut self) {
        let bpm_milli =
            (self.tempo as u64 * self.tempo_scale / SCALE_ONE).min(u32::MAX as u64) as u32;
        if self.tempo_sent != Some(bpm_milli) {
            self.tempo_sent = Some(bpm_milli);
            self.synth.set_tempo(bpm_milli);
        }
    }

    pub fn song(&self) -> &Arc<Song> {
        &self.song
    }

    /// 曲の出口 `out`（[`Song::outs`] の添字、名前からは [`Song::out_index`]）を外へ出すか。
    /// 出すと、出口のトラックの音は曲の全体の仕上げ（マスターのエフェクト・リミッター）を通らず、
    /// [`Player::render_outs`] の出口の音に入る。出さなければ（既定）`#bus` と同じに全体へ混ざる。
    /// 出口のない番号・トラックのミキサーを持たない音源では何もせず `false`。メモリを確保しない。
    ///
    /// 出口の音は曲の最後のリミッターの先読み（[`Player::set_master_limiter`]）を通らないので、リミッターを
    /// 掛けたままつなぐと、出口の音が全体の音より先読みの分（数ミリ秒）だけ早く出る。ゲーム全体のミキサーは
    /// 曲のリミッターを外すので、ずれない。
    pub fn route_out(&mut self, out: usize, on: bool) -> bool {
        let Some(o) = self.song.outs.get(out).filter(|_| out < MAX_OUTS) else {
            return false;
        };
        let slot = on.then_some(out as u8);
        if !self.synth.route_out(o.track as usize, slot) {
            return false;
        }
        if on {
            self.outs_routed |= 1 << out;
        } else {
            self.outs_routed &= !(1 << out);
        }
        true
    }

    /// 曲の出口 `out` を外へ出しているか（[`Player::route_out`]）。
    pub fn is_out_routed(&self, out: usize) -> bool {
        out < MAX_OUTS && self.outs_routed & (1 << out) != 0
    }

    /// 曲の最後のリミッター（先読みつき）を掛けるか（既定は掛ける）。
    ///
    /// 複数の曲・録音を混ぜてから最後に 1 回だけリミッターを掛ける再生側（[`crate::mixer`] のミキサーは
    /// 鳴らす曲に自分でこれを呼ぶ）が外す。曲ごとに掛けると先読みの遅れが重なり、下げた音を足すと結局また
    /// 上限を超えるため。外すと先読みの分の遅れもなくなる（まだ捨てていない分の先送りを減らす）。
    /// リミッターを持たない音源（内蔵のチップなど）では何もしない。
    pub fn set_master_limiter(&mut self, on: bool) {
        let before = self.synth.latency_frames();
        self.synth.set_master_limiter(on);
        let after = self.synth.latency_frames();
        if after < before {
            self.preroll = self.preroll.saturating_sub(before - after);
        } else {
            self.preroll += after - before;
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// 現在の再生位置（tick）。
    pub fn position(&self) -> u64 {
        self.tick
    }

    /// 再生を終えたか。曲が終わっても、音源の余韻（`Synth::tail_frames`）や効果音・ショットを鳴らしている間は `false`。
    pub fn is_finished(&self) -> bool {
        self.state == State::Finished && !self.sfx_active() && !self.shots_active()
    }

    /// いま鳴っている音のソース位置（エディタの再生カーソルなどに使う）。
    pub fn sounding_spans(&self) -> &[Span] {
        &self.sounding_list
    }
}

/// Renders the whole song into a vector of stereo frames with the built-in synths (for WAV export and sound effects).
///
/// 曲全体をサンプル配列に事前レンダリングする（効果音、WAV出力用）。内蔵音源で鳴らす。
pub fn render_to_vec(song: &Song, sample_rate: u32) -> Vec<[f32; 2]> {
    let synth = synth::create_for_song(synth::BUILTIN, song, sample_rate);
    render_to_vec_with(song, sample_rate, synth)
}

/// ループ点（`*`、なければ先頭）へ `loops` 回戻りながら事前レンダリングする。
/// BGM の試聴用。`loops` が 0 なら [`render_to_vec`] と同じ。
pub fn render_to_vec_looped(song: &Song, sample_rate: u32, loops: u32) -> Vec<[f32; 2]> {
    let synth = synth::create_for_song(synth::BUILTIN, song, sample_rate);
    render_inner(song, sample_rate, synth, loops)
}

/// 用意した音源の実体で曲全体を事前レンダリングする（独自音源用）。
pub fn render_to_vec_with(song: &Song, sample_rate: u32, synth: Box<dyn Synth>) -> Vec<[f32; 2]> {
    render_inner(song, sample_rate, synth, 0)
}

/// 用意した音源の実体で、ループ点へ `loops` 回戻りながら事前レンダリングする（独自音源用）。
/// `loops` が 0 なら [`render_to_vec_with`] と同じ。
pub fn render_to_vec_looped_with(
    song: &Song,
    sample_rate: u32,
    synth: Box<dyn Synth>,
    loops: u32,
) -> Vec<[f32; 2]> {
    render_inner(song, sample_rate, synth, loops)
}

/// [`Player::with_voices`] の警告（W0109・W0110）。トラックごと・種類ごとに最初の 1 か所だけで、
/// 書いた位置の順に並べる。
/// `pitch[i]` はトラック `i` の音源が音の高さをずらせるか。
fn voice_warnings(song: &Song, pitch: &[bool]) -> Vec<Diagnostic> {
    use crate::compiler::diagnostic::codes;
    let n = song.tracks.len();
    let mut pitch_warned = vec![false; n];
    let mut chord_warned = vec![false; n];
    let mut out = Vec::new();
    for e in &song.events {
        let t = e.track as usize;
        if t >= n {
            continue;
        }
        let name = song.tracks[t].as_str();
        match e.kind {
            EventKind::Vibrato(Some(_))
            | EventKind::Detune(Some(_))
            | EventKind::Arp(Some(_))
            | EventKind::Portamento { .. }
                if !pitch.get(t).copied().unwrap_or(false) && !pitch_warned[t] =>
            {
                pitch_warned[t] = true;
                out.push(Diagnostic::warning(
                    codes::VOICE_WITHOUT_PITCH,
                    e.span,
                    msg!("W0109-voice", track = name),
                ));
            }
            EventKind::Chord { .. } if !chord_warned[t] => {
                chord_warned[t] = true;
                out.push(Diagnostic::warning(
                    codes::VOICE_CHORD,
                    e.span,
                    msg!("W0110-voice", track = name),
                ));
            }
            _ => {}
        }
    }
    // 曲の中の書いた順に並べる（イベントは時刻順なので、トラックをまたぐと前後する）
    out.sort_by_key(|d| (d.span.source, d.span.line, d.span.col));
    out
}
