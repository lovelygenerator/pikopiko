//! トラックのミキサーとエフェクトが使う DSP の部品。どれも作るときにだけメモリを確保し、1 サンプルごとの処理では確保しない。
//!
//! 何のためにあるか：エフェクト（`fx`）と、音源（`va` など）が共有する、音源によらない部品をここに置く。発振器・LFO など
//! 音源だけの部品は音源の側（`synth::va` の `dsp`）にある。式を変えると、ミキサーを通るすべての音が変わる
//! （`tests/va/determinism.rs` のハッシュが見張る）。

use super::m;

/// 決定的なノイズ(xorshift32)。
#[derive(Clone, Copy)]
pub struct Noise(u32);

impl Noise {
    pub const fn new(seed: u32) -> Self {
        Noise(if seed == 0 { 0x9E37_79B9 } else { seed })
    }

    pub fn next(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// ステートバリアブルフィルター(TPT 方式)。音源共通の部品。
pub use pikopiko_runtime::kit::dsp::{Svf, SvfOut};

/// 時定数 `secs` 秒の指数的な変化の、1サンプルあたりの係数。
pub fn coef(secs: f32, sample_rate: f32) -> f32 {
    if secs <= 0.0 {
        1.0
    } else {
        1.0 - m::exp(-1.0 / (secs * sample_rate))
    }
}

/// [`coef`] の値を覚えておき、引数（ビット列）が前と同じなら計算し直さずに返す。
///
/// 時間のパラメータは曲の途中でめったに変わらないのに、係数は毎サンプル使う。同じ引数には同じ値を返すので、
/// 毎サンプル [`coef`] を呼んでいたときと音は 1 ビットも変わらない（`exp` を計算する回数だけが減る）。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CoefCache {
    /// 前に計算した引数（`secs`・`sample_rate` のビット列）。まだ計算していなければ `None`。
    key: Option<(u32, u32)>,
    value: f32,
}

impl CoefCache {
    /// まだ何も覚えていない状態。
    pub(crate) const NEW: Self = CoefCache {
        key: None,
        value: 0.0,
    };

    /// `coef(secs, sample_rate)` と同じ値。引数が前と違うときだけ計算し直す。
    #[inline(always)]
    pub(crate) fn get(&mut self, secs: f32, sample_rate: f32) -> f32 {
        let key = (secs.to_bits(), sample_rate.to_bits());
        if self.key != Some(key) {
            self.value = coef(secs, sample_rate);
            self.key = Some(key);
        }
        self.value
    }
}

/// 4 点のエルミート補間：`y[1]` と `y[2]` の間の位置 `f`（0〜1）の値。直線補間より高い音域が
/// 落ちにくい。遅延線の読み出し（[`DelayLine::tap_frac`]）とグラニュラーの読み出しが使う。
#[inline(always)]
pub fn hermite(y: [f32; 4], f: f32) -> f32 {
    let c1 = 0.5 * (y[2] - y[0]);
    let c2 = y[0] - 2.5 * y[1] + 2.0 * y[2] - 0.5 * y[3];
    let c3 = 0.5 * (y[3] - y[0]) + 1.5 * (y[1] - y[2]);
    ((c3 * f + c2) * f + c1) * f + y[1]
}

/// 2 倍のレートへの上げ下げに使う半帯域のローパス（31 タップ、カイザー窓 β = 8）。
/// 2 倍のレートで 0.2（元のレートの約 0.4 = 48kHz なら 19kHz）まで -0.4dB 以内で通し、
/// 0.3（元のレートの 0.6）より上を -27dB 以下に削る。左右対称で、遅れは元のレートで約 15 サンプル。
const HALFBAND: [f32; HALFBAND_LEN] = [
    -4.962_988e-5,
    0.0,
    6.422_54e-4,
    0.0,
    -2.734_441e-3,
    0.0,
    8.020_324e-3,
    0.0,
    -1.922_764e-2,
    0.0,
    4.153_67e-2,
    0.0,
    -9.122_481e-2,
    0.0,
    3.130_455e-1,
    4.999_834e-1,
    3.130_455e-1,
    0.0,
    -9.122_481e-2,
    0.0,
    4.153_67e-2,
    0.0,
    -1.922_764e-2,
    0.0,
    8.020_324e-3,
    0.0,
    -2.734_441e-3,
    0.0,
    6.422_54e-4,
    0.0,
    -4.962_988e-5,
];
const HALFBAND_LEN: usize = 31;

/// 履歴（新しい値が先頭）に `x` を入れ、半帯域のローパスを通した値を返す。
fn halfband(hist: &mut [f32; HALFBAND_LEN], x: f32) -> f32 {
    hist.copy_within(0..HALFBAND_LEN - 1, 1);
    hist[0] = x;
    hist.iter().zip(&HALFBAND).map(|(h, c)| h * c).sum()
}

/// 2 倍のレートで非線形な処理（歪み・折り返し）をかける部品（1 チャンネル分）。間に 0 を挟んで
/// 2 倍にし（大きさを保つため 2 倍する）、半帯域のローパスで補い、2 つとも処理し、半帯域のローパスで
/// 削ってから 1 つおきに取る。処理で生まれた高い倍音のうち、元のレートの半分より上にあるものが
/// 折り返さずに削られる。遅れは元のレートで約 15 サンプル。歪み（`tdrive_os`）・サチュレーション
/// （`sat_os`）・ウェーブフォルダー（`fold_os`）・フィルターの前の歪み（`fdrive_os`）・テープの飽和
/// （`tape_os`）が使う。
#[derive(Clone, Copy)]
pub struct Oversample2x {
    up: [f32; HALFBAND_LEN],
    down: [f32; HALFBAND_LEN],
}

impl Default for Oversample2x {
    fn default() -> Self {
        Self::NEW
    }
}

impl Oversample2x {
    pub const NEW: Oversample2x = Oversample2x {
        up: [0.0; HALFBAND_LEN],
        down: [0.0; HALFBAND_LEN],
    };

    /// 1 サンプル `x` を、2 倍のレートで `f` に通して返す。
    #[inline(always)]
    pub fn process(&mut self, x: f32, mut f: impl FnMut(f32) -> f32) -> f32 {
        let u0 = halfband(&mut self.up, x * 2.0);
        let u1 = halfband(&mut self.up, 0.0);
        let s0 = f(u0);
        let s1 = f(u1);
        halfband(&mut self.down, s0);
        halfband(&mut self.down, s1)
    }
}

/// 遅延線(リングバッファ)。
pub struct DelayLine {
    buf: Vec<f32>,
    pos: usize,
}

impl DelayLine {
    pub fn new(len: usize) -> Self {
        DelayLine {
            buf: vec![0.0; len.max(1)],
            pos: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    /// `delay` サンプル前の値。
    pub fn tap(&self, delay: usize) -> f32 {
        let n = self.buf.len();
        let d = delay.min(n - 1);
        self.buf[(self.pos + n - d) % n]
    }

    /// `delay` サンプル前の値を、前後 2 つずつの 4 点から補う（エルミート補間。端数のある遅れ）。
    /// 直線補間と違い、遅れを揺らしても高い音域がこもったり揺れたりしにくい（コーラス・フランジャー・
    /// テープの揺れなど、読み出し位置を動かすエフェクトのため）。
    pub fn tap_frac(&self, delay: f32) -> f32 {
        let d = delay.max(0.0);
        let i = d as usize;
        let frac = d - i as f32;
        let newer = if i == 0 { self.tap(0) } else { self.tap(i - 1) };
        hermite([newer, self.tap(i), self.tap(i + 1), self.tap(i + 2)], frac)
    }

    pub fn push(&mut self, x: f32) {
        self.pos = (self.pos + 1) % self.buf.len();
        self.buf[self.pos] = x;
    }

    pub fn clear(&mut self) {
        self.buf.fill(0.0);
    }

    /// 中の値すべて（読み出しだけ。尾が聞こえないほど小さくなったかを走査するのに使う）。
    pub(crate) fn raw(&self) -> &[f32] {
        &self.buf
    }
}

/// 櫛形フィルター（帰還つきの遅延線。Freeverb 型）。帰還の経路で高音を落とす（`damp`）ことができる。
///
/// 何のためにあるか：残響を作るリバーブ（センドのリバーブと、逆再生リバーブの膨らみ）が同じ形の櫛形フィルターを
/// 使うので、式を 1 か所に置く（式を変えると両方の音が変わる）。遅れは遅延線の長さ（サンプル数）。
pub(crate) struct Comb {
    pub(crate) line: DelayLine,
    /// 高音を落とす 1 次のローパスの状態（[`Comb::process`] だけが使う）。
    pub(crate) store: f32,
}

impl Comb {
    /// 遅れ `len` サンプルの櫛形フィルターを作る。
    pub(crate) fn new(len: usize) -> Self {
        Comb {
            line: DelayLine::new(len),
            store: 0.0,
        }
    }

    /// 1 サンプル通す。`feedback` は帰還量、`damp`（0〜1）は帰還の高音の落とし方。遅延線の出口の値を返す。
    pub(crate) fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let n = self.line.len();
        let out = self.line.tap(n - 1);
        self.store = out * (1.0 - damp) + self.store * damp;
        self.line.push(x + self.store * feedback);
        out
    }

    /// 高音を落とさずに 1 サンプル通す（[`Comb::process`] の `damp` が 0 の形。`store` は使わない）。
    pub(crate) fn process_plain(&mut self, x: f32, feedback: f32) -> f32 {
        let n = self.line.len();
        let out = self.line.tap(n - 1);
        self.line.push(x + out * feedback);
        out
    }

    /// 状態を空にする。
    pub(crate) fn clear(&mut self) {
        self.line.clear();
        self.store = 0.0;
    }
}

/// オールパスフィルター（Freeverb 型。帰還量 0.5）。音の大きさを変えずに位相を散らし、残響を密にする。
/// [`Comb`] と同じく、センドのリバーブと逆再生リバーブが共有する。
pub(crate) struct Allpass {
    pub(crate) line: DelayLine,
}

impl Allpass {
    /// 遅れ `len` サンプルのオールパスを作る。
    pub(crate) fn new(len: usize) -> Self {
        Allpass {
            line: DelayLine::new(len),
        }
    }

    /// 1 サンプル通す。
    pub(crate) fn process(&mut self, x: f32) -> f32 {
        let n = self.line.len();
        let buf = self.line.tap(n - 1);
        self.line.push(x + buf * 0.5);
        buf - x
    }
}

/// フィルターの係数を更新する間隔(サンプル)。音源のフィルターとエフェクトのフィルターが同じ間隔で更新する。
pub(crate) const FILTER_UPDATE: u32 = 16;

/// `cutoff`・`hpf` の値(0〜127)から周波数(Hz)。0 = 20Hz、127 = 約20kHz で、指数的に変わる。
/// 音源のフィルターと EQ が同じ目盛りを使う。
pub(crate) fn cutoff_hz(v: f32) -> f32 {
    20.0 * m::exp2(v * 10.0 / 127.0)
}

#[cfg(test)]
mod delay_tests {
    use super::*;

    /// 端数の遅れで読んでも、高い音域が落ちにくい：48kHz で 10kHz のサイン波を 0.5 サンプルの端数で
    /// 読んだときの大きさが、直線補間（約 -3dB）より元に近い（-1dB 以内）。整数の遅れは元のまま。
    #[test]
    fn fractional_tap_keeps_high_frequencies() {
        let mut line = DelayLine::new(64);
        let (sr, hz) = (48_000.0f32, 10_000.0f32);
        let (mut peak, mut peak_int) = (0.0f32, 0.0f32);
        for i in 0..4_800 {
            line.push(m::sin(core::f32::consts::TAU * hz * i as f32 / sr));
            if i > 100 {
                peak = peak.max(line.tap_frac(10.5).abs());
                peak_int = peak_int.max(line.tap_frac(10.0).abs());
            }
        }
        let db = 20.0 * peak.log10();
        assert!(db > -1.0, "{db:.2} dB");
        assert!((peak_int - 1.0).abs() < 1e-3, "{peak_int}");
    }
}
