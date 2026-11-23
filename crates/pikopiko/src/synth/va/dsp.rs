//! 音作りの部品。どれも作るときにだけメモリを確保し、1サンプルごとの処理では確保しない。

use crate::synth::va::m;

/// PolyBLEP の補正項。波形の段差の前後を滑らかにして、折り返しノイズを減らす。
pub fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// 鋸歯状波(-1〜1)。`phase` は 0〜1、`dt` は 1サンプルあたりの位相の進み。
pub fn saw(phase: f32, dt: f32) -> f32 {
    2.0 * phase - 1.0 - poly_blep(phase, dt)
}

/// パルス波(矩形波)。`duty` は 1 周期のうち +1 でいる割合(0〜1、0.5 で普通の矩形波)。
/// 直流分を引いて中心を 0 にそろえる(`duty` が 0.5 なら直流分は 0)。
pub fn pulse(phase: f32, dt: f32, duty: f32) -> f32 {
    let v = if phase < duty { 1.0 } else { -1.0 };
    let p2 = phase + (1.0 - duty);
    let p2 = if p2 >= 1.0 { p2 - 1.0 } else { p2 };
    v + poly_blep(phase, dt) - poly_blep(p2, dt) - (2.0 * duty - 1.0)
}

/// 位相を進めて 0〜1 に戻す。
pub fn advance(phase: &mut f32, dt: f32) {
    *phase += dt;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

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

    /// `delay` サンプル前の値を、間の値で補う(端数のある遅れ。コーラス用)。
    pub fn tap_frac(&self, delay: f32) -> f32 {
        let d = delay.max(0.0);
        let i = d as usize;
        let frac = d - i as f32;
        let a = self.tap(i);
        let b = self.tap(i + 1);
        a + (b - a) * frac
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

/// LFO(ゆっくり周期的に揺れる値、-1〜1)。位相は 0〜1。
#[derive(Clone)]
pub struct Lfo {
    phase: f32,
    held: f32,
    rand: Noise,
}

/// LFO の波形。
pub mod lfo_wave {
    pub const SINE: u32 = 0;
    pub const TRIANGLE: u32 = 1;
    pub const SAW_DOWN: u32 = 2;
    pub const SQUARE: u32 = 3;
    /// 1 周期ごとに乱数を取り直して保つ(サンプル&ホールド)。
    pub const RANDOM: u32 = 4;
}

impl Lfo {
    pub const fn new(seed: u32) -> Self {
        Lfo {
            phase: 0.0,
            held: 0.0,
            rand: Noise::new(seed),
        }
    }

    /// 位相を頭に戻す(音ごとにそろえるとき)。
    pub fn restart(&mut self, wave: u32) {
        self.phase = 0.0;
        if wave == lfo_wave::RANDOM {
            self.held = self.rand.next();
        }
    }

    /// 今の値を返し、`hz` の速さで 1 サンプル進める。
    pub fn next(&mut self, wave: u32, hz: f32, sample_rate: f32) -> f32 {
        let v = self.value(wave);
        self.advance(wave, hz, sample_rate);
        v
    }

    /// 今の位相での値（-1〜1）。状態は変えない。
    fn value(&self, wave: u32) -> f32 {
        let p = self.phase;
        match wave {
            lfo_wave::TRIANGLE => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            lfo_wave::SAW_DOWN => 1.0 - 2.0 * p,
            lfo_wave::SQUARE => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            lfo_wave::RANDOM => self.held,
            lfo_wave::SINE => m::sin(p * core::f32::consts::TAU),
            // 範囲外(パラメータの検査で起きない)
            _ => 0.0,
        }
    }

    /// 値を求めずに、`hz` の速さで 1 サンプル進める（[`Lfo::next`] と同じ位相・保持値になる）。
    /// 値が使われないあいだ、位相だけを進めて、正弦波の計算などを省くのに使う。
    pub fn advance(&mut self, wave: u32, hz: f32, sample_rate: f32) {
        self.phase += (hz / sample_rate).max(0.0);
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            if wave == lfo_wave::RANDOM {
                self.held = self.rand.next();
            }
        }
    }
}

#[cfg(test)]
mod lfo_tests {
    use super::*;

    /// `advance` は `next` と同じ位相・保持値になる（値が使われないあいだ、`next` の代わりに呼べる）。
    #[test]
    fn advance_keeps_the_same_state_as_next() {
        for wave in [
            lfo_wave::SINE,
            lfo_wave::TRIANGLE,
            lfo_wave::SAW_DOWN,
            lfo_wave::SQUARE,
            lfo_wave::RANDOM,
        ] {
            let (mut a, mut b) = (Lfo::new(7), Lfo::new(7));
            for i in 0..200_000u32 {
                // 速さも途中で変える（同期の切り替え・テンポの変化）
                let hz = 0.3 + (i / 1_000 % 40) as f32 * 0.5;
                let v = a.next(wave, hz, 44_100.0);
                b.advance(wave, hz, 44_100.0);
                assert_eq!(a.phase.to_bits(), b.phase.to_bits(), "{wave} {i}");
                assert_eq!(a.held.to_bits(), b.held.to_bits(), "{wave} {i}");
                // 次のサンプルで値を求めれば、同じ値になる
                if i % 997 == 0 {
                    assert_eq!(a.value(wave).to_bits(), b.value(wave).to_bits());
                    let _ = v;
                }
            }
        }
    }
}
