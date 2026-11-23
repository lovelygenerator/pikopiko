//! 音作りの部品。

use super::m;
use core::f32::consts::PI;

/// 状態変数フィルター（TPT。係数が急に変わっても安定）。ローパス・バンドパス・ハイパスを同時に出す。
#[derive(Clone, Copy, Default, Debug)]
pub struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

/// [`Svf::process`] の出力。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvfOut {
    pub lp: f32,
    pub bp: f32,
    pub hp: f32,
}

impl Svf {
    /// 係数を決める。`cutoff_hz` は 10Hz〜サンプルレートの 0.45 倍に収める。
    /// `q_k` は 2（共振なし）から 0 に近づくほど強く共振する。
    pub fn set(&mut self, cutoff_hz: f32, q_k: f32, sample_rate: f32) {
        let fc = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let g = m::tan(PI * fc / sample_rate);
        self.k = q_k;
        self.a1 = 1.0 / (1.0 + g * (g + q_k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    /// 1 サンプル進める。
    pub fn process(&mut self, x: f32) -> SvfOut {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        SvfOut {
            lp: v2,
            bp: v1,
            hp: x - self.k * v1 - v2,
        }
    }

    /// 中の状態を消す（係数は残す）。
    pub fn clear(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    /// 中の状態（2 つの積分器）の絶対値の大きいほう。入力を止めたあと、フィルターの尾が
    /// 聞こえないほど小さくなったかを調べるのに使う。状態は変えない。
    pub fn max_abs(&self) -> f32 {
        self.ic1.abs().max(self.ic2.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::Svf;

    #[test]
    fn lowpass_passes_dc_and_highpass_removes_it() {
        let mut f = Svf::default();
        f.set(1000.0, 2.0, 48_000.0);
        let mut out = f.process(1.0);
        for _ in 0..10_000 {
            out = f.process(1.0);
        }
        assert!((out.lp - 1.0).abs() < 1e-3, "{out:?}");
        assert!(out.hp.abs() < 1e-3, "{out:?}");
        f.clear();
        assert_eq!(f.process(0.0).lp, 0.0);
    }
}
