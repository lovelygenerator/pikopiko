//! FDN の残響：ホール（`rev_type` 4）・ルーム（0）・プレート（1）。8 本の遅延線を互いに混ぜ合わせて
//! 戻す FDN（フィードバック・ディレイ・ネットワーク）に、入力の拡散と遅れのゆらぎを足したもの。
//! 3 つは同じ形で、遅延線の長さ・残響の長さ・ゆらぎの深さ（[`Space`]）だけが違う。
//!
//! ## なぜこの形か
//!
//! ルーム・プレートの Freeverb 型（[`super::reverb::Reverb`]）は、櫛形フィルターを並べて足すだけで、
//! 遅れが短く（最長 37ms）帰還も 0.98 までなので、2〜3 秒を超える長いホールの響きを作ると、
//! 櫛の歯の色（金属的な鳴り）が目立つ。kawaii・future bass のパッドやベルの奥行きには、長くて
//! なめらかな残響が要る。FDN は遅延線の出力を直交行列で混ぜて全部の線に戻すので、反射の密度が
//! 時間とともに増え、長くしても色が付きにくい。さらに遅れをゆっくりゆらして、決まった共鳴
//! （同じ高さで鳴り続ける成分）をぼかす。
//!
//! ## 守っている約束
//!
//! - 残響の長さは `rev_size`（0〜1）から決める：-60dB に減るまで [`Space::rt60`] 秒（ホールは
//!   1.2〜6 秒。ルーム・プレートは前の Freeverb 型と同じ長さ）。
//!   遅延線ごとに、その長さに合った帰還の量を掛けるので、どの線も同じ速さで減る。
//! - `rev_damp`（0〜1）は残響の高音の減り方：帰還の中の 1 次ローパスの切れ目を 16kHz〜1kHz に動かす。
//! - 混ぜる行列はハウスホルダー行列（`x - 2/N Σx`）。直交なので、帰還の量が 1 未満なら必ず減っていく
//!   （自己発振しない）。
//! - 遅れのゆらぎは曲の頭からのサンプル数だけで決め、16 サンプルごとに `m::sin` で求めて間は直線で結ぶ（どの機種でも、無音で処理を飛ばしても同じ音）。
//! - 遅延線は作るときに確保し、`process` で確保しない。

use crate::mixer::dsp::DelayLine;
use crate::mixer::m;

/// 遅延線の長さ（44.1kHz のときのサンプル数、約 35〜75ms）。互いに割り切れない数にして、
/// 反射が同じ時刻に重ならないようにする。
const LINES: [usize; 8] = [1557, 1801, 2053, 2311, 2557, 2803, 3061, 3323];
/// 入力の拡散に使うオールパスの長さ（44.1kHz のときのサンプル数）と係数。
const DIFFUSERS: [(usize, f32); 4] = [(142, 0.75), (107, 0.75), (379, 0.625), (277, 0.625)];
/// 遅れのゆらぎの深さ（44.1kHz のときのサンプル数）。
const MOD_DEPTH: f32 = 6.0;
/// 遅れのゆらぎの速さ（Hz）。線ごとに少しずつ変えて、そろって動かないようにする。
const MOD_RATES: [f32; 8] = [0.31, 0.37, 0.43, 0.53, 0.59, 0.67, 0.73, 0.83];
/// ゆらぎを求め直す間隔（サンプル）。
const MOD_STEP: u32 = 16;
/// 入力の大きさ。ルーム（`rev_type` 0）と同じくらいの音量になるように合わせた値。
const INPUT_GAIN: f32 = 0.35;
/// 出力の大きさ。
const OUTPUT_GAIN: f32 = 0.6;
/// 左右の出力に足すときの線ごとの符号（左右で違う組み合わせにして広がりを出す）。
const SIGN_L: [f32; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0];
const SIGN_R: [f32; 8] = [1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0];

/// `size`（0〜1）のときの、ホールの残響が -60dB に減るまでの時間（秒）。余韻の見積もりにも使う。
pub fn hall_rt60(size: f32) -> f32 {
    1.2 + 4.8 * size.clamp(0.0, 1.0)
}

/// 前の Freeverb 型（`rev_type` 5・6）と同じ残響の長さ（秒）。`comb` は最も長い櫛形フィルターの
/// 遅れ（44.1kHz のサンプル数）。ルーム・プレートを FDN にしても、`rev_size` の長さの感じを変えない。
fn freeverb_rt60(size: f32, comb: f32) -> f32 {
    let fb = super::reverb::reverb_feedback(size.clamp(0.0, 1.0));
    3.0 * comb / 44_100.0 / -m::log10(fb)
}

/// 残響の部屋の形（遅延線の長さ・残響の長さ・ゆらぎ・入出力の大きさ）。
#[derive(Clone, Copy)]
pub struct Space {
    /// 遅延線の長さに掛ける倍率（[`LINES`] に対して。小さいほど狭い部屋）。
    pub scale: f32,
    /// 遅れのゆらぎの深さ（44.1kHz のサンプル数）。
    pub mod_depth: f32,
    /// 入力と出力の大きさ（種類を変えても音量がそろうように合わせた値）。
    pub input_gain: f32,
    pub output_gain: f32,
    /// `size`（0〜1）から、-60dB に減るまでの時間（秒）。
    pub rt60: fn(f32) -> f32,
}

impl Space {
    /// 遅延線の最も長い遅れ（秒、ゆらぎを含む）。余韻の見積もりに使う。
    pub fn longest_secs(&self) -> f32 {
        (3323.0 * self.scale + self.mod_depth + 2.0) / 44_100.0
    }
}

/// ホール（`rev_type` 4）。
pub const HALL_SPACE: Space = Space {
    scale: 1.0,
    mod_depth: MOD_DEPTH,
    input_gain: INPUT_GAIN,
    output_gain: OUTPUT_GAIN,
    rt60: hall_rt60,
};
/// ルーム（`rev_type` 0）：遅延線を短く（約 12〜26ms）、長さは前のルームと同じ。
pub const ROOM_SPACE: Space = Space {
    scale: 0.35,
    mod_depth: 3.0,
    input_gain: 0.35,
    output_gain: 0.183,
    rt60: |size| freeverb_rt60(size, 1617.0 + 23.0),
};
/// プレート（`rev_type` 1）：遅延線をさらに短く密に（約 8〜18ms）、長さは前のプレートと同じ。
pub const PLATE_SPACE: Space = Space {
    scale: 0.24,
    mod_depth: 2.0,
    input_gain: 0.35,
    output_gain: 0.67,
    rt60: |size| freeverb_rt60(size, 1087.0 + 23.0),
};

/// 入力の拡散に使うオールパス 1 段。
struct Diffuser {
    line: DelayLine,
    gain: f32,
}

impl Diffuser {
    fn process(&mut self, x: f32) -> f32 {
        let n = self.line.len();
        let delayed = self.line.tap(n - 1);
        let v = x + self.gain * delayed;
        self.line.push(v);
        delayed - self.gain * v
    }
}

/// ホールの残響（ステレオの出力）。
pub struct Hall {
    lines: [DelayLine; 8],
    /// 遅れの中心（サンプル）。
    base: [f32; 8],
    /// 帰還の中の高音を落とす 1 次ローパスの状態。
    damp: [f32; 8],
    diffusers: [Diffuser; 4],
    /// ゆらぎ：今の区間（[`MOD_STEP`] サンプルずつ）の頭の値と終わりの値。
    mod_a: [f32; 8],
    mod_b: [f32; 8],
    /// `mod_a`・`mod_b` を求めた区間の番号（まだなら `u64::MAX`）。
    mod_block: u64,
    sample_rate: f32,
    /// 前に求めた帰還の量と、そのときの `size`（変わったときだけ求め直す）。
    gains: [f32; 8],
    gains_size: f32,
    /// 前に求めたローパスの係数と、そのときの `damp`。
    coef: f32,
    coef_damp: f32,
    /// 部屋の形。
    space: Space,
}

impl Hall {
    /// ホール（[`HALL_SPACE`]）。
    pub fn new(sample_rate: u32) -> Self {
        Self::with_space(sample_rate, HALL_SPACE)
    }

    /// 部屋の形 `space` の残響。
    pub fn with_space(sample_rate: u32, space: Space) -> Self {
        let scale = sample_rate as f32 / 44_100.0;
        let depth = space.mod_depth * scale;
        let lines =
            LINES.map(|t| DelayLine::new((t as f32 * space.scale * scale + depth) as usize + 4));
        let base = LINES.map(|t| t as f32 * space.scale * scale);
        let diffusers = DIFFUSERS.map(|(t, gain)| Diffuser {
            line: DelayLine::new(((t as f32 * scale) as usize).max(1)),
            gain,
        });
        Hall {
            lines,
            base,
            damp: [0.0; 8],
            diffusers,
            mod_a: [0.0; 8],
            mod_b: [0.0; 8],
            mod_block: u64::MAX,
            sample_rate: sample_rate as f32,
            gains: [0.0; 8],
            gains_size: -1.0,
            coef: 0.0,
            coef_damp: -1.0,
            space,
        }
    }

    /// 帰還の量とローパスの係数を、`size`・`damp` が変わったときだけ求め直す。
    fn update(&mut self, size: f32, damp: f32) {
        if size != self.gains_size {
            let rt60 = (self.space.rt60)(size) * self.sample_rate;
            for (g, &len) in self.gains.iter_mut().zip(&self.base) {
                // len サンプルごとに 10^(-3 * len / rt60) 倍：rt60 サンプルで -60dB
                *g = m::powf(10.0, -3.0 * len / rt60);
            }
            self.gains_size = size;
        }
        if damp != self.coef_damp {
            let hz = 1000.0 * m::powf(16.0, 1.0 - damp.clamp(0.0, 1.0));
            self.coef = 1.0 - m::exp(-core::f32::consts::TAU * hz / self.sample_rate);
            self.coef_damp = damp;
        }
    }

    /// 区間の頭 `n`（サンプル）でのゆらぎの値。位相は `n` だけから求める（前の処理に左右されない）。
    fn mod_at(&self, i: usize, n: u64) -> f32 {
        let depth = self.space.mod_depth * self.sample_rate / 44_100.0;
        // 位相（0〜1）は f64 で求める：長い曲でも f32 の桁落ちで速さがずれない
        let x = MOD_RATES[i] as f64 * n as f64 / self.sample_rate as f64 + i as f64 / 8.0;
        let phase = (x - (x as u64) as f64) as f32;
        depth * m::sin(core::f32::consts::TAU * phase)
    }

    /// 時刻 `t`（曲の頭からのサンプル数）での遅れのゆらぎ（[`MOD_STEP`] サンプルごとの値を直線で結ぶ）。
    ///
    /// `t` だけで決まるので、無音で処理を飛ばしたときと毎サンプル処理したときで同じ音になる。
    fn modulation(&mut self, i: usize, t: u64) -> f32 {
        let block = t / MOD_STEP as u64;
        if block != self.mod_block {
            let n = block * MOD_STEP as u64;
            for j in 0..8 {
                self.mod_a[j] = self.mod_at(j, n);
                self.mod_b[j] = self.mod_at(j, n + MOD_STEP as u64);
            }
            self.mod_block = block;
        }
        let frac = (t % MOD_STEP as u64) as f32 / MOD_STEP as f32;
        self.mod_a[i] + (self.mod_b[i] - self.mod_a[i]) * frac
    }

    /// 1 サンプル。`size`・`damp` は 0〜1、`t` は曲の頭からのサンプル数（ゆらぎの位置）。
    pub fn process(&mut self, input: f32, size: f32, damp: f32, t: u64) -> [f32; 2] {
        self.update(size, damp);
        let mut x = input * self.space.input_gain;
        for d in &mut self.diffusers {
            x = d.process(x);
        }
        // 各線の出力（遅れをゆらして読む）に高音の減りと帰還の量を掛ける
        let mut out = [0.0f32; 8];
        for (i, o) in out.iter_mut().enumerate() {
            let d = self.modulation(i, t);
            let y = self.lines[i].tap_frac(self.base[i] + d);
            self.damp[i] += self.coef * (y - self.damp[i]);
            *o = self.damp[i] * self.gains[i];
        }
        // ハウスホルダー行列で混ぜて戻す
        let sum: f32 = out.iter().sum::<f32>() * (2.0 / 8.0);
        for (line, &o) in self.lines.iter_mut().zip(&out) {
            line.push(o - sum + x);
        }
        let mut l = 0.0;
        let mut r = 0.0;
        for i in 0..8 {
            l += SIGN_L[i] * out[i];
            r += SIGN_R[i] * out[i];
        }
        [l * self.space.output_gain, r * self.space.output_gain]
    }

    /// シマーへ渡す残響に掛ける倍率。出力の大きさ（`output_gain`）は種類ごとに音量をそろえるための
    /// 値なので、シマーの戻りの強さ（残響の中の大きさで決まる）がホールと同じになるよう割り戻す。
    pub fn shimmer_scale(&self) -> f32 {
        HALL_SPACE.output_gain / self.space.output_gain
    }

    /// 状態の数値を、尾の見張りに渡す。
    pub(crate) fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        for l in &self.lines {
            f(l.raw());
        }
        for d in &self.diffusers {
            f(d.line.raw());
        }
        f(&self.damp);
    }

    /// 中身を 0 にする（ゆらぎは時刻だけで決まるので状態を持たない）。
    pub fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        for d in &mut self.diffusers {
            d.line.clear();
        }
        self.damp = [0.0; 8];
    }
}
