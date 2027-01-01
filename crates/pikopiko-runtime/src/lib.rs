//! # pikopiko-runtime
//!
//! ## Overview (English)
//!
//! The runtime layer of pikopiko: `#![no_std]`, no heap. It plays songs compiled on a PC (the
//! event-stream binary) on microcontrollers and Wasm, and holds the synths that also run there. The
//! PC `Player` in `pikopiko` runs on the same parts.
//!
//! - [`Synth`]: the synth interface (pitch, volume, tone and parameters per channel; sample output).
//! - [`binary::Sequencer`]: plays the event-stream binary.
//! - [`interrupt`]: sound effects over the background music.
//! - [`rack::Rack`]: up to four synths as one.
//! - Synths (by feature): `ay`, `buzzer`, `sn76489`, `apu2a03`, `scc`, `dmg`, `fm4`, `pcm`, `sfx`.
//!
//! The documentation below is written in Japanese; the main items start with an English summary.
//! The binary format is described in English in `docs/en/binary-format.md`.
//!
//! pikopiko のランタイム層。`#![no_std]` で、ヒープも使わない。マイコンや Wasm の上で、
//! PC 側でコンパイル済みの曲（イベント列バイナリ）を鳴らすための部品と、マイコンでも動く音源を持つ。
//! PC 側の `pikopiko` の再生（`Player`）も、同じ部品の上で動く。
//!
//! - [`Synth`]：音源の抽象（チャンネルへの音の高さ・音量・音色・パラメータの設定と、サンプル生成）
//! - [`binary`]：イベント列バイナリの形式と、それを再生する [`binary::Sequencer`]
//! - [`interrupt`]：効果音の割り込み（BGM のチャンネルを効果音に貸し、終わったら BGM の状態に戻して返す）
//! - [`envelope`]：ソフトウェアの音量エンベロープ（`@env 名前`）
//! - [`pitch`]：音程エフェクト（ビブラート `@vib`、デチューン `@detune`）と、周波数の比 [`pitch::pitch_ratio`]、
//!   整数だけで求める周波数 [`pitch::hz_q16`]・比 [`pitch::ratio_q32`]（チップの音源の音程の変換）
//! - [`rack`]：複数の音源（最大 4 つ）を 1 つの [`Synth`] として扱う束 [`rack::Rack`]
//! - [`key_to_hz`]：MIDI ノート番号から周波数（表を引くので、どの環境でも同じ値になる）
//! - [`synth`]：マイコンでも動く音源（機能で選ぶ）
//!   - `synth::ay`：AY-3-8912 / YM2149（`ay` 機能、既定で入る）
//!   - `synth::buzzer`：圧電ブザー（`buzzer` 機能、既定で入る）
//!   - `synth::sn76489`：TI SN76489（`sn76489` 機能）
//!   - `synth::apu2a03`：ファミコンの 2A03（`apu2a03` 機能）
//!   - `synth::scc`：コナミの SCC（`scc` 機能）
//!   - `synth::dmg`：ゲームボーイ（`dmg` 機能）
//!   - `synth::fm4`：16 ビット機向けの 4 オペレーター FM 音源（`fm4` 機能。架空のチップ）
//!   - `synth::pcm`：録音を鳴らす 8 ビットの PCM 音源（`pcm` 機能）
//!   - `synth::sfx`：効果音音源 `sfx` の合成エンジンと、イベント列バイナリを鳴らす音源 `SfxSynth`（`sfx` 機能）
//! - [`kit`]：音源が共通に使う部品（シード固定の乱数。`libm` 機能で決定的な数学関数とフィルター）
//! - `output`：鳴らし終えた音にかける出力の EQ（`libm` 機能）。実機の出力回路の再現や、
//!   機器ごとの帯域の補正に使う
//!
//! MML の解析はここでは行わない。解析とバイナリへの変換は PC 側の `pikopiko` クレートが行う。

#![cfg_attr(not(feature = "testing"), no_std)]
#![deny(unsafe_code)]
// docs.rs では、機能が要る項目に「必要な機能」を表示する
#![cfg_attr(docsrs, feature(doc_cfg))]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod binary;
pub mod duty;
pub mod envelope;
#[cfg(test)]
mod error_texts;
pub mod interrupt;
pub mod notice;
#[cfg(feature = "libm")]
pub mod output;
pub mod pitch;
pub mod rack;
#[doc(hidden)]
pub mod setters;
pub mod text;

pub mod kit;
pub mod synth;

/// パラメータ番号の 1 ページの大きさ。`Synth::set_param` は 0〜255、256 以降は
/// `Synth::set_param_hi`（互換を保つため、既存の 1 バイトの口はそのまま残してある）。
pub const PARAM_PAGE: u16 = 256;

/// 番号 `id`（0〜511）のパラメータを設定する。256 未満は `set_param`、以上は `set_param_hi`。
pub fn set_param_id<S: Synth + ?Sized>(synth: &mut S, ch: usize, id: u16, value: u32) {
    match u8::try_from(id) {
        Ok(p) => synth.set_param(ch, p, value),
        Err(_) => synth.set_param_hi(ch, (id - PARAM_PAGE) as u8, value),
    }
}

/// 番号 `id` のパラメータの今の値。256 未満は `param`、以上は `param_hi`。
pub fn param_id<S: Synth + ?Sized>(synth: &S, ch: usize, id: u16) -> Option<u32> {
    match u8::try_from(id) {
        Ok(p) => synth.param(ch, p),
        Err(_) => synth.param_hi(ch, (id - PARAM_PAGE) as u8),
    }
}

/// 波形メモリ（`@wave`、[`Synth::set_wave`]）の 1 つ分の長さ（サンプル数）。
pub const WAVE_LEN: usize = 32;

/// FM 音源の音色（`@fm`、[`Synth::set_patch`]）の先頭の 2 つの値（アルゴリズム・帰還）の名前と上限。
/// 下限はどれも 0。
///
/// 音色の並び（名前・順・上限）の正本はこの表と [`PATCH_OP_FIELDS`] だけにする。MML の `@fm` の定義の
/// 検査（名前と範囲の診断）、バイト列の読み書き、音源が範囲に収める処理は、どれもこの 2 つの表を読む
/// （並びを足したり変えたりするとき、書き写した場所の直し漏れが起きないように）。
pub const PATCH_HEAD_FIELDS: [(&str, u8); 2] = [("ALG", 7), ("FB", 7)];

/// FM 音源の音色の、1 つのオペレーターの値の名前と上限（下限はどれも 0）。順は FM 音源の音色表の
/// 一般的な順（OPN 系）。音色の中ではオペレーター 1〜4 の順にこの並びをくり返す。
pub const PATCH_OP_FIELDS: [(&str, u8); 10] = [
    ("AR", 31),
    ("DR", 31),
    ("SR", 31),
    ("RR", 15),
    ("SL", 15),
    ("TL", 127),
    ("KS", 3),
    ("ML", 15),
    ("DT", 7),
    ("AM", 1),
];

/// FM 音源の音色のオペレーターの数。
pub const PATCH_OPS: usize = 4;

/// FM 音源の音色（`@fm`、[`Synth::set_patch`]）の 1 つ分の長さ（バイト。42）。
///
/// 並びは [`PATCH_HEAD_FIELDS`]（アルゴリズム・帰還）に続けて、オペレーター 1〜4 の順に
/// [`PATCH_OP_FIELDS`] の 10 バイトずつ。`i` 番目の値の名前と上限は [`patch_field`]。
pub const PATCH_LEN: usize = PATCH_HEAD_FIELDS.len() + PATCH_OPS * PATCH_OP_FIELDS.len();

/// FM 音源の音色のバイト列の `i` 番目（0〜[`PATCH_LEN`] − 1）の値の名前と上限（下限は 0）。
/// 範囲の外は `None`。
pub const fn patch_field(i: usize) -> Option<(&'static str, u8)> {
    let head = PATCH_HEAD_FIELDS.len();
    if i < head {
        Some(PATCH_HEAD_FIELDS[i])
    } else if i < PATCH_LEN {
        Some(PATCH_OP_FIELDS[(i - head) % PATCH_OP_FIELDS.len()])
    } else {
        None
    }
}

/// A synth: the thing that makes sound. It is called on the audio thread, so no method may allocate, lock, do I/O or panic.
///
/// 音を作る実体。オーディオスレッドで呼ばれるので、どのメソッドでも
/// メモリ確保、ロック、I/O、パニックをしてはいけない。
pub trait Synth: Send {
    /// チャンネル数（= 曲のトラック数）。
    fn channels(&self) -> usize;
    /// 電源を入れ直した状態（全チャンネル消音、音色とパラメータは既定値）に戻す。
    fn reset(&mut self);
    /// 音色を切り替える（`@n`）。
    fn set_tone(&mut self, ch: usize, tone: u8);

    /// 再生を始める前に、曲がこの音色を使うことを知らせる。音源は、使う音色のための大きな表などを
    /// ここで作っておける（`render()` で作ると、確保しない約束を破り、音声スレッドが止まるため）。
    /// 既定は何もしない。**ほかのメソッドと違い、確保してよい**ので、音声スレッドでは呼ばない。
    /// 知らせなくても、その音色の `set_tone` で作る音源なら音は正しい（その 1 回だけ時間がかかる）。
    fn prepare_tone(&mut self, _tone: u8) {}

    /// 再生を始める前に、曲がチャンネル `ch` でパラメータ `param`（添字。256 番以降もそのままの番号）を
    /// `value` にすることを知らせる。0 でない値だけを知らせる。音源は、使うと分かったエフェクトの大きな
    /// バッファ（録音・長い遅延線）を、使うチャンネルにだけここで作っておける（使わない曲・チャンネルで
    /// メモリを取らない）。既定は何もしない。[`Synth::prepare_tone`] と同じく**確保してよい**ので、
    /// 音声スレッドでは呼ばない。
    fn prepare_param(&mut self, _ch: usize, _param: u16, _value: u32) {}

    /// チャンネルの波形メモリを書き換える（`@wave`。32 個の符号つき 8 ビット）。
    ///
    /// 波形メモリを持つ音源（SCC・ゲームボーイの波形チャンネル）だけが使う。持たない音源・持たない
    /// チャンネルでは何もしない（既定の実装）。`wave` が [`WAVE_LEN`] 個より短ければ残りは 0、長ければ
    /// 先頭の [`WAVE_LEN`] 個だけを使う。確保しない。
    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        let _ = (ch, wave);
    }

    /// チャンネルの FM 音源の音色を書き換える（`@fm`。[`PATCH_LEN`] バイト、並びは [`PATCH_LEN`] を参照）。
    ///
    /// FM 音源（`fm4`）だけが使う。持たない音源では何もしない（既定の実装）。`patch` が [`PATCH_LEN`]
    /// バイトより短ければ何もしない。範囲の外の値は音源が範囲に収める。鳴っている音は次に鳴らすときから
    /// 新しい音色になる。確保しない。
    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        let _ = (ch, patch);
    }

    /// チャンネル `ch` と波形メモリを共有しているほかのチャンネル（今の設定で）。共有していなければ
    /// `None`（既定の実装）。
    ///
    /// 何のためにあるか：SCC の `%share=1` のように、2 つのチャンネルが 1 つの波形メモリを使う音源で、
    /// 効果音の割り込み（[`interrupt::Interrupt`]）が借りたチャンネルを返すとき、共有している相手の
    /// チャンネルに BGM が後から書いた波形・音色まで戻すため（片方だけを戻すと、相手の波形が効果音か
    /// 古い値のまま残る）。確保しない。
    fn wave_partner(&self, ch: usize) -> Option<usize> {
        let _ = ch;
        None
    }
    /// パラメータを設定する（`%名前=値`）。`param` は音源のパラメータ一覧の添字。
    fn set_param(&mut self, ch: usize, param: u8, value: u32);
    /// 256 番以降のパラメータを設定する（番号は 256 を引いた値）。`param` が 256 個を超える
    /// 音源（`va`）だけが実装する。内蔵音源は 256 個以内なので、既定は何もしない。
    /// 呼び出し側は [`set_param_id`] を使えば、番号の大小を意識しなくてよい。
    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        let _ = (ch, param, value);
    }
    /// [`Synth::param`] の 256 番以降版（番号は 256 を引いた値）。既定は `None`。
    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        let _ = (ch, param);
        None
    }
    /// 音を鳴らす。そのチャンネルがすでに鳴っていれば、音の高さだけを変える（レガート）。
    fn note_on(&mut self, ch: usize, key: u8, vel: u8);
    fn note_off(&mut self, ch: usize);
    /// 鳴っている音の音量（0〜15）だけを変える。音の高さや波形の位相は変えない。
    /// ソフトウェアの音量エンベロープ（`@env 名前`）が、音の途中で音量を変えるのに使う。
    /// 鳴っていないチャンネルでは何もしない。
    fn set_volume(&mut self, ch: usize, vel: u8);
    /// 音の高さを `cents_q8`（セント × 256）だけずらす。0 でずれなし。ビブラート、デチューン、
    /// ポルタメント（`@vib` `@detune` `{ }`）が毎フレーム呼ぶ。
    /// 鳴っている音には今すぐ、次の `note_on` にも（変えられるまで）効く。波形の位相は変えない。
    /// 周波数は [`pitch::hz_q16`]`(key, cents_q8)`（Q16.16 の整数。`key_to_hz(key) ×` [`pitch::pitch_ratio`]`(cents_q8)`
    /// と 0.01 セント未満で一致）を目安にし、音源が表せる範囲（例：AY の周期レジスタ）に丸めてよい。マイコンでも
    /// 鳴らす音源は、毎フレーム呼ばれるので `f64` の計算を避け、`hz_q16` から整数で求める。
    fn set_pitch(&mut self, ch: usize, cents_q8: i32);
    /// 次の1フレーム。`audible` はビットごとのチャンネルのマスクで、0 のチャンネルは
    /// 内部状態だけ進めて出力に混ぜない（ミュートとソロ用）。
    fn next(&mut self, audible: u32) -> [f32; 2];
    /// 次の `out.len()` フレームをまとめて作る。結果は [`Synth::next`] を `out.len()` 回続けて呼んだときと
    /// サンプル単位（ビット単位）で同じでなければならない。間に別のメソッドは呼ばれない（音色・パラメータ・
    /// 音の高さ・テンポはこのブロックの間変わらない）。既定は `next` を続けて呼ぶ。
    ///
    /// 何のためにあるか：トラックの多い音源は、1 フレームごとに全部のトラックの状態を渡り歩くとキャッシュに
    /// 載りきらない。音源がトラックごとに何フレームかまとめて作れば、同じ音のまま速くなる。再生役は、
    /// 音源を呼ぶ間に何も起きないフレームが続くときにこれを使う。`next` と同じくメモリを確保しない。
    fn next_block(&mut self, audible: u32, out: &mut [[f32; 2]]) {
        for o in out.iter_mut() {
            *o = self.next(audible);
        }
    }
    /// [`Synth::next_block`] に、フレームごとに外から足す音（[`Synth::mix_input`]）を付けたもの。結果は、
    /// フレームごとに `mix_input(input[i])` を呼んでから `next` を呼び、`mix_input` が受け取らなかった
    /// （`false` を返した）ときは `input[i]` を出力に足したものとビット単位で同じでなければならない。
    /// `input` の長さは `out` と同じ。既定はそのとおりに 1 フレームずつ呼ぶ。
    ///
    /// 何のためにあるか：再生役は、曲の中の録音（ショット）を音源の仕上げの前に入れてもらうので、ショットを
    /// 使う曲でも [`Synth::next_block`] と同じくまとめて作れるようにする。
    fn next_block_with(&mut self, audible: u32, input: &[[f32; 2]], out: &mut [[f32; 2]]) {
        for (o, &x) in out.iter_mut().zip(input) {
            let taken = self.mix_input(x);
            let [l, r] = self.next(audible);
            *o = if taken { [l, r] } else { [l + x[0], r + x[1]] };
        }
    }
    /// 次の 1 フレームを、トラックごとに分けて出す（トラックのミキサーに入る前の音）。`out[トラック]` に左右を書き、
    /// 対応していれば `true` を返す。既定は `false`（何も書かない。音源の中で混ぜた `next()` だけを使う）。
    ///
    /// 何のためにあるか：PC では、音源によらない共通のトラックのミキサーが、トラックごとの音を受けて
    /// トラックのエフェクト・パン・送り・マスターをかける。音源はミキサーの前までの音を出すだけにできる。
    /// 実機の仕様で中で混ぜる音源（`ay`・`buzzer` など）は実装しなくてよい。`audible` は [`Synth::next`] と同じ意味で、
    /// 0 のトラックにも状態を進めた音を書いてよい（鳴らすかどうかはミキサーが決める）。`out` の長さは
    /// [`Synth::channels`] 以上で、多い分には触らない。`next` と同じくメモリを確保しない。`next` と同じフレームに
    /// 両方を呼ばない（どちらか一方が 1 フレーム進める）。
    fn next_tracks(&mut self, _audible: u32, _out: &mut [[f32; 2]]) -> bool {
        false
    }
    /// 今のテンポを知らせる。`bpm_milli` は曲のテンポに再生中のテンポ倍率を掛けた値で、
    /// 1/1000 BPM 単位の整数（138 BPM なら 138000）。拍に合わせる処理（ディレイなど）を持つ
    /// 音源が使う。`reset` の後と、テンポかテンポ倍率が変わったときに呼ばれる。
    /// 既定は何もしない（内蔵音源はテンポを使わない）。
    fn set_tempo(&mut self, bpm_milli: u32) {
        let _ = bpm_milli;
    }
    /// 和音を鳴らす（`'c e g'4`）。`keys` は 2〜8 音で、書いた順（低い順とは限らない）。
    /// `legato` は、曲で和音の前に `&` を書いて前の音（単音か和音）につないだとき `true`（その前の `note_off` は来ない）。`&` がなければ、隙間なく続く和音でも先に `note_off` が来る。
    /// 同時に鳴らせる数（`SynthSpec::polyphony`）を超える和音は、検査で先に止まるので来ない。
    ///
    /// 既定の実装は、`legato` なら `note_off` を補ってから、1 音目だけを `note_on` で鳴らす
    /// （単音の音源は、鳴らし直す単音と同じ呼び出しになる）。
    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        if legato {
            self.note_off(ch);
        }
        if let Some(&key) = keys.first() {
            self.note_on(ch, key, vel);
        }
    }
    /// チャンネル `ch` のパラメータ `param` の今の値（`set_param` で書いた値、書いていなければ
    /// 初めの値）。効果音の割り込みで、効果音が書き換える前の値を覚えて戻すのに使う
    /// （[`interrupt`]）。初めの値が `#synth` のオプションで決まるもの（AY の `%pan` など）も
    /// そのまま戻せる。読めない音源は `None`（既定。そのときはパラメータの既定値に戻す）。
    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let _ = (ch, param);
        None
    }
    /// チャンネル `ch` の今の音色が音の高さを持たないか（ノイズだけの音色など）。移調
    /// （[`transposed_key`]）はこのチャンネルを飛ばす。既定は `false`（高さがある）。
    fn is_unpitched(&self, ch: usize) -> bool {
        let _ = ch;
        false
    }
    /// チャンネル `ch` で鳴らせる音の高さの範囲（MIDI ノート番号、両端を含む）。移調で範囲の外に
    /// 出る音は、オクターブ単位で内側へ折り返す（[`transposed_key`]）。既定は 0〜127。
    fn key_range(&self, ch: usize) -> (u8, u8) {
        let _ = ch;
        (0, 127)
    }
    /// 曲が終わった後も鳴らし続けたいフレーム数（リバーブやディレイの余韻）。
    /// 曲の終わりで全チャンネルに `note_off` を呼んだ後に一度だけ問い合わせ、その数だけ
    /// `next` を呼んでから再生を終える。既定は 0（すぐ終える）。
    fn tail_frames(&self) -> u32 {
        0
    }
    /// 音を作ってから `next` が返すまでの遅れのフレーム数（先読みのリミッターなど）。
    /// 再生側は、曲を始める（巻き戻す）ときに、この数だけ先に進めて出力を捨てる。すると音は
    /// 曲の時刻どおりに聞こえ、遅れた分は曲の終わりの余韻に回る（`tail_frames` に含める）。
    /// 既定は 0（遅れなし）。
    fn latency_frames(&self) -> u32 {
        0
    }
    /// 曲の最後のリミッター（先読みつき）を掛けるか（既定は掛ける）。複数の曲・録音を混ぜてから最後に 1 回だけ
    /// リミッターを掛ける再生側（ゲーム全体のミキサー）は、鳴らす曲の側のリミッターを外す（先読みの遅れが重なり、
    /// 曲ごとに下げた音を足すと結局また上限を超えるため）。外すと `latency_frames` も減る。
    /// 既定は何もしない（リミッターを持たない音源）。
    fn set_master_limiter(&mut self, _on: bool) {}
    /// トラック `track` の音を、曲の全体の仕上げ（マスターのエフェクト・リミッター）へ混ぜずに、出口の枠 `slot`
    /// へ分けて出すか（`None` で全体へ戻す）。分けた音は [`Synth::outs`] で読む。受け付けたら `true`。
    /// 分けた音にも曲の全体の音量は掛ける（つないでも、つながないときと同じ大きさで出るように）。
    ///
    /// 何のためにあるか：曲の出口（MML の `#out`）を、使う側（ゲーム全体のミキサー）のバスへつなぐため。出口は
    /// 音を鳴らさない隠れたトラックで、ほかのトラックの音を受けてエフェクトを掛ける。つなぐと、その音が
    /// 曲の全体を通らずに外へ出る。リバーブ・ディレイなどへの送りは今までどおり曲の全体へ戻る。
    /// `slot` は 0〜7（1 曲の出口の上限は 8）。既定は `false`（トラックのミキサーを持たない音源は分けられない。
    /// 音は全体に混ざったまま）。メモリを確保しない。
    fn route_out(&mut self, _track: usize, _slot: Option<u8>) -> bool {
        false
    }
    /// 直前の 1 フレーム（[`Synth::next`]）で出口の枠へ分けた音（左右）。`[枠]` で、分けていない枠は 0。
    /// 分けられない音源は空（既定）。
    fn outs(&self) -> &[[f32; 2]] {
        &[]
    }
    /// トラック `track` の音を、全体へ混ぜずにバスへの送りの枠 `slot`（0〜31）へ分けて出すか（`None` で全体へ戻す）。
    /// 分けた音は [`Synth::bus_sends`] で読む。受け付けたら `true`。
    ///
    /// 何のためにあるか：PC で音源を組み合わせた曲（範囲つきの `#synth`）の、音源をまたぐバス（`#bus`・`#out`）。
    /// 曲全体のミキサーが、音源ごとのトラックのミキサーから送り元のトラックの音を受け取り、バスのエフェクトに通す。
    /// 分ける音はトラックの音（`fader`・パン・サイドチェインの後）で、[`Synth::route_out`] と違い**全体の音量の前**
    /// （バスのエフェクトに入る大きさを、音源が 1 つの曲と同じにするため）。リバーブ・ディレイなどへの送りは
    /// 今までどおり音源の全体へ戻る。既定は `false`（トラックのミキサーを持たない音源）。メモリを確保しない。
    fn route_bus(&mut self, _track: usize, _slot: Option<u8>) -> bool {
        false
    }
    /// 直前の 1 フレームでバスへの送りの枠へ分けた音（左右）。`[枠]` で、分けていない枠は 0。分けられない音源は空（既定）。
    fn bus_sends(&self) -> &[[f32; 2]] {
        &[]
    }
    /// 効果音の割り込みが借りているチャンネルのマスク（ビットごと）を知らせる。
    /// [`interrupt::Interrupt`] が、効果音を鳴らし始めたときと止めたときに呼ぶ。`reset` の後は 0 とみなす。
    /// 1 音しか出せない音源（ブザーなど）が、効果音を BGM より優先して鳴らすのに使う。
    /// 既定は何もしない（チャンネルごとに音を出せる音源は、借りたチャンネルで効果音を鳴らすだけでよい）。
    fn set_sfx_mask(&mut self, mask: u32) {
        let _ = mask;
    }
    /// 曲の中のショット（`@shot 名前 duck = …` を `!名前` で鳴らしたもの）が鳴ったことを知らせる。
    /// サイドチェイン（キックで他の音を沈める）を持つ音源が、キックの音色と同じに沈めるのに使う。
    /// 既定は何もしない。
    fn shot_duck(&mut self) {}
    /// 次の [`Synth::next`] の出力に、仕上げ（全体の音量・歪み・リミッターなど）の前で `frame` を足すよう頼む。
    /// 再生側が、曲の中のショット（前もって音にした短い音）を混ぜるときに、`next` の前に毎フレーム呼ぶ。
    /// 足すなら `true` を返す（再生側は `next` の出力に足さない）。既定は `false`（再生側が `next` の
    /// 出力に足す）。リミッターを持つ音源は、足すと出力が上限を超えて割れるのを防げる。
    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        let _ = frame;
        false
    }
}

/// MIDI ノート番号ごとの周波数（Hz）。A4 (69) = 440Hz の平均律。
pub const KEY_HZ: [f64; 128] = [
    8.175798915643707,
    8.661957218027252,
    9.177023997418988,
    9.722718241315029,
    10.300861153527183,
    10.913382232281373,
    11.562325709738575,
    12.249857374429663,
    12.978271799373287,
    13.75,
    14.567617547440307,
    15.433853164253883,
    16.351597831287414,
    17.323914436054505,
    18.354047994837977,
    19.445436482630058,
    20.601722307054366,
    21.826764464562746,
    23.12465141947715,
    24.499714748859326,
    25.956543598746574,
    27.5,
    29.13523509488062,
    30.86770632850775,
    32.70319566257483,
    34.64782887210901,
    36.70809598967594,
    38.890872965260115,
    41.20344461410875,
    43.653528929125486,
    46.2493028389543,
    48.999429497718666,
    51.91308719749314,
    55.0,
    58.27047018976124,
    61.7354126570155,
    65.40639132514966,
    69.29565774421802,
    73.41619197935188,
    77.78174593052023,
    82.4068892282175,
    87.30705785825097,
    92.4986056779086,
    97.99885899543733,
    103.82617439498628,
    110.0,
    116.54094037952248,
    123.47082531403103,
    130.8127826502993,
    138.59131548843604,
    146.8323839587038,
    155.56349186104046,
    164.81377845643496,
    174.61411571650194,
    184.9972113558172,
    195.99771799087463,
    207.65234878997256,
    220.0,
    233.08188075904496,
    246.94165062806206,
    261.6255653005986,
    277.1826309768721,
    293.6647679174076,
    311.1269837220809,
    329.6275569128699,
    349.2282314330039,
    369.9944227116344,
    391.99543598174927,
    415.3046975799451,
    440.0,
    466.1637615180899,
    493.8833012561241,
    523.2511306011972,
    554.3652619537442,
    587.3295358348151,
    622.2539674441618,
    659.2551138257398,
    698.4564628660078,
    739.9888454232688,
    783.9908719634985,
    830.6093951598903,
    880.0,
    932.3275230361799,
    987.7666025122483,
    1046.5022612023945,
    1108.7305239074883,
    1174.6590716696303,
    1244.5079348883237,
    1318.5102276514797,
    1396.9129257320155,
    1479.9776908465376,
    1567.981743926997,
    1661.2187903197805,
    1760.0,
    1864.6550460723597,
    1975.533205024496,
    2093.004522404789,
    2217.4610478149766,
    2349.31814333926,
    2489.0158697766474,
    2637.02045530296,
    2793.825851464031,
    2959.955381693075,
    3135.9634878539946,
    3322.437580639561,
    3520.0,
    3729.3100921447194,
    3951.066410048992,
    4186.009044809578,
    4434.922095629953,
    4698.63628667852,
    4978.031739553295,
    5274.04091060592,
    5587.651702928062,
    5919.91076338615,
    6271.926975707989,
    6644.875161279122,
    7040.0,
    7458.620184289437,
    7902.132820097988,
    8372.018089619156,
    8869.844191259906,
    9397.272573357044,
    9956.06347910659,
    10548.081821211836,
    11175.303405856126,
    11839.8215267723,
    12543.853951415975,
];

/// 再生中の移調：`key` を `semitones` 半音ずらした音の高さを返す。
///
/// 音の高さを持たないチャンネル（[`Synth::is_unpitched`]）は、そのまま返す。ずらした先が音源の範囲
/// （[`Synth::key_range`]）の外なら、オクターブ単位で内側へ折り返す（鳴らさずに曲が欠けるより、
/// 1 オクターブずれて鳴るほうを選ぶ）。範囲が 1 オクターブより狭いときは、最後に範囲へ押し込む。
/// 整数の計算だけで、`pikopiko::Player` と [`binary::Sequencer`] が同じ関数を使うので音は同じになる。
pub fn transposed_key<C: Synth + ?Sized>(synth: &C, ch: usize, key: u8, semitones: i8) -> u8 {
    transpose_key(synth, ch, key, semitones).0
}

/// [`transposed_key`] と同じ計算で、音域の外へ出て折り返した（または押し込んだ）かも返す。
/// 折り返しの通知（`Notice::Transposed`・`SeqNotice::Transposed`）の判定に使う。
pub fn transpose_key<C: Synth + ?Sized>(
    synth: &C,
    ch: usize,
    key: u8,
    semitones: i8,
) -> (u8, bool) {
    if semitones == 0 || synth.is_unpitched(ch) {
        return (key, false);
    }
    let (lo, hi) = synth.key_range(ch);
    let lo = lo as i32;
    let hi = (hi as i32).max(lo);
    let mut k = key as i32 + semitones as i32;
    while k > hi && k - 12 >= lo {
        k -= 12;
    }
    while k < lo && k + 12 <= hi {
        k += 12;
    }
    let wrapped = k != key as i32 + semitones as i32;
    (k.clamp(lo, hi).clamp(0, 127) as u8, wrapped)
}

/// MIDI ノート番号から周波数（Hz）。128 以上は 127 として扱う。
pub fn key_to_hz(key: u8) -> f64 {
    KEY_HZ[(key as usize).min(127)]
}

/// 0 以上の値を四捨五入して整数にする（`core` に `f64::round` がないため）。
pub fn round_u32(x: f64) -> u32 {
    if x.is_nan() || x <= 0.0 {
        0
    } else if x >= u32::MAX as f64 {
        u32::MAX
    } else {
        (x + 0.5) as u32
    }
}

/// 直流成分を取り除く1次のハイパスフィルタ（約 20Hz）。決定的。
#[derive(Debug, Clone, Copy)]
pub struct DcBlocker {
    x1: f32,
    y1: f32,
    r: f32,
}

impl DcBlocker {
    pub fn new(sample_rate: u32) -> Self {
        let sr = if sample_rate == 0 { 1 } else { sample_rate };
        let r = 1.0 - (2.0 * core::f32::consts::PI * 20.0 / sr as f32);
        DcBlocker {
            x1: 0.0,
            y1: 0.0,
            r: r.clamp(0.5, 0.99999),
        }
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let y = x - self.x1 + self.r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }
}

/// 既定値。展開（PC 側）とシーケンサー（ランタイム）で同じ値を使う。
pub mod defaults {
    /// 4分音符あたりのtick数（全音符 = 40320 tick で、
    /// 7 連符・9 連符も整数の tick で表せる）。
    pub const PPQ: u32 = 10080;
    /// 既定のテンポ（BPM）。
    pub const TEMPO: u16 = 120;
    /// 既定のテンポ（1/1000 BPM）。テンポは内部ではこの単位の整数で持つ。
    pub const TEMPO_MILLI: u32 = TEMPO as u32 * 1000;
    /// テンポの上限（1/1000 BPM、999.99 BPM）。
    pub const MAX_TEMPO_MILLI: u32 = 999_990;
    /// テンポの下限（1/1000 BPM、1 BPM）。
    pub const MIN_TEMPO_MILLI: u32 = 1000;
    pub const VOLUME: u8 = 12;
}

#[cfg(test)]
mod tests {
    #[test]
    fn patch_fields_cover_the_patch() {
        use super::{patch_field, PATCH_LEN};
        assert_eq!(PATCH_LEN, 42);
        assert_eq!(patch_field(0), Some(("ALG", 7)));
        assert_eq!(patch_field(1), Some(("FB", 7)));
        assert_eq!(patch_field(2), Some(("AR", 31)));
        assert_eq!(patch_field(7), Some(("TL", 127)));
        assert_eq!(patch_field(12), Some(("AR", 31)));
        assert_eq!(patch_field(PATCH_LEN - 1), Some(("AM", 1)));
        assert_eq!(patch_field(PATCH_LEN), None);
    }

    use super::*;

    #[test]
    fn table() {
        assert_eq!(key_to_hz(69), 440.0);
        assert!((key_to_hz(60) - 261.625_565_300_598_6).abs() < 1e-9);
        assert_eq!(key_to_hz(200), KEY_HZ[127]);
        assert_eq!(round_u32(2.5), 3);
        assert_eq!(round_u32(-1.0), 0);
    }
}
