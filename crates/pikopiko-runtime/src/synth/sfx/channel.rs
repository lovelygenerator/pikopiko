//! `sfx` の音源のトラック 1 本分（[`SfxChannel`]）と、トラックを左右へ振る係数（[`PAN_GAINS`]）。
//!
//! 何のためにあるか：MML の音源 `#synth sfx` を、PC（`pikopiko` の音源。トラックのミキサーを通す）と
//! マイコン（[`SfxSynth`](super::SfxSynth)。ミキサーを持たない）の両方で鳴らす。トラック 1 本の音の作り方
//! （音色とパラメータ・鳴らし直すときの前の音の絞り込み・音量 `v`・音の高さのずれ）を 1 か所に置き、
//! 両方が同じ部品を呼ぶので、同じ曲ならトラックの音はサンプル単位で同じになる（書き写して片方だけ直す、
//! ということが起きない）。
//!
//! 約束：
//! - 整数だけで音を作り、最後に [`SfxChannel::next_sample`] で 1 回だけ `f32` にする（−2〜2 の範囲。
//!   鳴らし直した直後は前の音と足すので ±1 を超えることがある）。
//! - ヒープを使わない。1 本の大きさは約 4.6KB（合成エンジンの [`Voice`] を 2 つ持つ。前の音を絞るため）。
//! - パン（`%pan`、0〜16）の係数 [`PAN_GAINS`] は、PC のトラックのミキサーのパン（モノの音は等パワー、
//!   中央は等倍）と同じ値を表にしたもの（PC は `libm` の `sinf` で求める。表は同じ式で求めた値で、
//!   `pikopiko` の試験が突き合わせる）。マイコンで三角関数を計算しないため。

use super::params::{id, Category, SfxParams};
use super::voice::Voice;

/// 鳴らし直すときに、前の音を絞る時間（秒の 1/1000）。急に切るとプチノイズになるので、短く絞って消す。
pub const FADE_MS: u32 = 2;

/// 曲の終わりの後に鳴らし続ける長さの上限（秒）。`decay` などを最大にした効果音でも収まる長さ。
pub const MAX_TAIL_SECS: u32 = 10;

/// 前の音を絞るフレーム数（[`FADE_MS`] をサンプル数にしたもの。1 以上）。
pub const fn fade_frames(sample_rate: u32) -> u32 {
    let n = sample_rate.saturating_mul(FADE_MS) / 1000;
    if n == 0 {
        1
    } else {
        n
    }
}

/// パン（`%pan` の値 0〜16。0 = 左、8 = 中央、16 = 右）ごとの左右の係数。
///
/// PC のトラックのミキサーのパン（モノの音）と同じ値：左は `√2 × sin((1 − x)π/4)`、右は `√2 × sin((1 + x)π/4)`
/// （`x = (pan − 8) / 8`）を `libm` の `sinf` で求めて `f32` にしたもの。左右の 2 乗の和が一定（等パワー）で、
/// 中央は左右とも等倍、寄せきると寄せた側が √2 倍・反対側が 0。
pub const PAN_GAINS: [[f32; 2]; 17] = [
    [core::f32::consts::SQRT_2, 0.0],
    [1.4074037, 0.13861717],
    [1.3870399, 0.27589938],
    [1.353318, 0.4105245],
    [1.3065629, 0.5411961],
    [1.247225, 0.66665566],
    [1.1758757, 0.78569496],
    [1.0932019, 0.8971676],
    [1.0, 1.0],
    [0.8971676, 1.0932019],
    [0.78569496, 1.1758757],
    [0.66665566, 1.247225],
    [0.5411961, 1.3065629],
    [0.4105245, 1.353318],
    [0.27589938, 1.3870399],
    [0.13861717, 1.4074037],
    [0.0, core::f32::consts::SQRT_2],
];

/// パンの値の左右の係数（範囲の外は端に収める）。
pub fn pan_gains(pan: u16) -> [f32; 2] {
    PAN_GAINS[usize::from(pan).min(PAN_GAINS.len() - 1)]
}

/// The state of one track of the `sfx` synth: tone and parameters, the sounding voice and the previous one fading out, volume and pitch offset.
///
/// `sfx` の音源のトラック 1 本分の状態：音色とパラメータ・鳴っている音・鳴らし直したときに絞っている前の音・
/// 音量（`v`）・音の高さのずれ。
///
/// 音符 1 つで効果音を頭から 1 回鳴らし（ワンショット。`note_off` はない）、音符の高さで音程をずらす
/// （`o4 c` = 60 が `%freq` の高さ）。PC の音源とマイコンの [`SfxSynth`](super::SfxSynth) が同じものを使う。
/// 確保しない。
#[derive(Clone, Debug)]
pub struct SfxChannel {
    params: SfxParams,
    voice: Voice,
    /// 鳴らし直したときの前の音（[`FADE_MS`] で絞る）。
    old: Voice,
    old_fade: u32,
    key: u8,
    /// 音の高さのずれ（セント × 256。ビブラート・デチューン・ポルタメント）。
    cents_q8: i32,
    /// 音量（0〜15）。
    vel: u8,
}

impl Default for SfxChannel {
    fn default() -> Self {
        Self::new()
    }
}

impl SfxChannel {
    /// 電源を入れた状態（音色 `@0` のプリセット、無音、`v15`）。
    pub const fn new() -> Self {
        SfxChannel {
            params: Category::Coin.preset(),
            voice: Voice::new(),
            old: Voice::new(),
            old_fade: 0,
            key: 60,
            cents_q8: 0,
            vel: 15,
        }
    }

    /// 電源を入れた状態に戻す（[`SfxChannel::new`] と同じ。大きな構造体を作り直さずに書き換える）。
    pub fn reset(&mut self) {
        self.params = SfxParams::default();
        self.voice.stop();
        self.old.stop();
        self.old_fade = 0;
        self.key = 60;
        self.cents_q8 = 0;
        self.vel = 15;
    }

    /// 今のパラメータ（音色のプリセットに `%` を重ねたもの）。
    pub fn params(&self) -> &SfxParams {
        &self.params
    }

    /// 音色（`@n`）を選ぶ：すべてのパラメータがそのカテゴリのプリセットになる。知らない番号なら何もせず `false`。
    pub fn set_tone(&mut self, tone: u8) -> bool {
        match Category::from_index(tone) {
            Some(cat) => {
                self.params = cat.preset();
                true
            }
            None => false,
        }
    }

    /// 合成エンジンのパラメータ `i`（[`id`] の番号、[`id::COUNT`] 未満）を `value` にする（範囲に丸める）。
    /// 次に鳴らす音から効く。範囲の外の番号は何もしない。
    pub fn set_param(&mut self, i: usize, value: u32) {
        self.params.set(i, value);
    }

    /// 音符 `key` を音量 `vel`（0〜15）で頭から鳴らす。鳴っている音は `fade_len` フレームで絞って消す
    /// （波形が途切れないように）。
    pub fn note_on(&mut self, key: u8, vel: u8, sample_rate: u32, fade_len: u32) {
        if self.voice.is_active() {
            core::mem::swap(&mut self.voice, &mut self.old);
            self.old_fade = fade_len;
        }
        self.key = key;
        self.vel = vel;
        let off = self.offset_q8();
        self.voice.start(&self.params, sample_rate, off);
    }

    /// 鳴っている音の音量（0〜15）を変える（`@env`）。
    pub fn set_volume(&mut self, vel: u8) {
        self.vel = vel;
    }

    /// 音の高さのずれ（セント × 256）を変える。鳴っている音にもすぐ効く。
    pub fn set_pitch(&mut self, cents_q8: i32) {
        self.cents_q8 = cents_q8;
        let off = self.offset_q8();
        self.voice.set_pitch_offset(off);
    }

    /// パン（`%pan`、0〜16）。
    pub fn pan(&self) -> u16 {
        self.params.get(id::PAN)
    }

    /// 鳴り終わるまでの残りのフレーム数（上限。鳴っている音と、絞っている前の音の長いほう）。
    pub fn remaining(&self) -> u32 {
        self.voice.remaining().max(self.old_fade)
    }

    /// 1 サンプル進めて、パンの前の音（音量 `v` と前の音の絞り込みを含む）を返す。単位は合成エンジンの
    /// 16 ビットの値を 32768 で割ったもの。`fade_len` は [`SfxChannel::note_on`] に渡した長さ。
    pub fn next_sample(&mut self, fade_len: u32) -> f32 {
        let mut s = self.voice.next_sample() as i64;
        if self.old_fade > 0 {
            let o = self.old.next_sample() as i64;
            s += o * self.old_fade as i64 / fade_len.max(1) as i64;
            self.old_fade -= 1;
            if self.old_fade == 0 {
                self.old.stop();
            }
        }
        (s * self.vel.min(15) as i64 / 15) as f32 / 32768.0
    }

    /// 音符の高さとセントのずれを、1/256 半音のずれに（`o4 c` = 60 が 0）。
    fn offset_q8(&self) -> i32 {
        (self.key as i32 - 60) * 256 + self.cents_q8 / 100
    }
}
