//! 2 次の IIR フィルター（RBJ の双二次）。ボコーダーの帯域分割・高域抜き出し用。

use pikopiko_runtime::kit::m;
use std::f32::consts::PI;

/// 係数（`a0` で割った後）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct Coef {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Coef {
    fn normalized(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Coef {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }

    /// 帯域通過（中心でのゲインが 1）。`hz` は中心周波数、`q` は鋭さ。
    pub(crate) fn band_pass(sample_rate: f32, hz: f32, q: f32) -> Self {
        let w = 2.0 * PI * hz / sample_rate;
        let alpha = m::sin(w) / (2.0 * q);
        let c = m::cos(w);
        Self::normalized(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
    }

    /// 帯域通過（中心でのゲインが 1）。幅をオクターブで指定する（RBJ の式）。
    /// Q で指定する形と違い、高い周波数（双一次変換で縮むところ）でもオクターブの幅が保たれるので、
    /// 対数で等間隔に並べた帯域の重なりが周波数によって変わらない。
    pub(crate) fn band_pass_octaves(sample_rate: f32, hz: f32, octaves: f32) -> Self {
        let w = 2.0 * PI * hz / sample_rate;
        let alpha = m::sin(w) * m::sinh(std::f32::consts::LN_2 / 2.0 * octaves * w / m::sin(w));
        let c = m::cos(w);
        Self::normalized(alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * c, 1.0 - alpha)
    }

    /// 高域通過。`hz` はカットオフ。
    pub(crate) fn high_pass(sample_rate: f32, hz: f32, q: f32) -> Self {
        let w = 2.0 * PI * hz / sample_rate;
        let alpha = m::sin(w) / (2.0 * q);
        let c = m::cos(w);
        Self::normalized(
            (1.0 + c) / 2.0,
            -(1.0 + c),
            (1.0 + c) / 2.0,
            1.0 + alpha,
            -2.0 * c,
            1.0 - alpha,
        )
    }
}

/// 状態つきの 1 段（転置直接形 II）。
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Biquad {
    z1: f32,
    z2: f32,
}

impl Biquad {
    #[inline]
    pub(crate) fn tick(&mut self, c: &Coef, x: f32) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }

    pub(crate) fn reset(&mut self) {
        *self = Biquad::default();
    }
}
