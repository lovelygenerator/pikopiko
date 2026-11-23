//! 係数を計算し終えた EQ の設定（[`EqSettings`]）。

use super::band::Band;
use super::biquad::Coeffs;
use super::MAX_BANDS;
use crate::kit::m;
use core::f32::consts::PI;

/// 係数を計算し終えた EQ の設定。[`super::OutputEq`] に渡して使う。
///
/// 三角関数を使う係数の計算はここ（[`EqSettings::new`]）で済ませる。オーディオスレッドの外
/// （ゲームのスレッドなど）で作り、出来上がった値を渡す使い方を想定している。
/// 大きさの決まった `Copy` の値なので、ロックフリーのキューでそのまま送れ、確保もしない。
///
/// 係数はサンプルレートごとに違うので、出力のサンプルレートで作る。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EqSettings {
    stages: [Coeffs; MAX_BANDS],
    len: u8,
    sample_rate: u32,
}

impl EqSettings {
    /// 何もしない設定（バンドなし）。
    pub const fn flat(sample_rate: u32) -> Self {
        EqSettings {
            stages: [Coeffs::IDENTITY; MAX_BANDS],
            len: 0,
            sample_rate,
        }
    }

    /// バンドを書いた順に直列につないだ設定を作る。バンドが [`MAX_BANDS`] より多ければ `None`。
    ///
    /// 範囲の外の値は範囲に収め、NaN を含むバンドは何もしないバンドにする（[`Band`]）。
    pub fn new(bands: &[Band], sample_rate: u32) -> Option<Self> {
        if bands.len() > MAX_BANDS {
            return None;
        }
        let mut s = EqSettings::flat(sample_rate);
        for (stage, band) in s.stages.iter_mut().zip(bands) {
            *stage = band.coeffs(sample_rate);
        }
        s.len = bands.len() as u8;
        Some(s)
    }

    /// バンドの数。
    pub fn band_count(&self) -> usize {
        self.len as usize
    }

    /// 何もしない設定か（バンドがない）。何もしない設定では処理を省ける。
    pub fn is_flat(&self) -> bool {
        self.len == 0
    }

    /// 係数を作ったサンプルレート。
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub(super) fn stages(&self) -> &[Coeffs] {
        &self.stages[..self.len as usize]
    }

    /// 周波数 `hz` での増減（dB）。全部のバンドを通した値。
    ///
    /// 音を鳴らさずに設定の形を確かめる（テスト、エディタのグラフ、AI への数値の報告）ための関数で、
    /// 再生には使わない。`hz` はサンプルレートの半分までが意味を持つ。
    pub fn gain_db_at(&self, hz: f32) -> f32 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        let w = 2.0 * PI * hz / self.sample_rate as f32;
        let (c1, s1) = (m::cos(w), m::sin(w));
        let (c2, s2) = (m::cos(2.0 * w), m::sin(2.0 * w));
        let mut power = 1.0f32;
        for c in self.stages() {
            let nr = c.b0 + c.b1 * c1 + c.b2 * c2;
            let ni = c.b1 * s1 + c.b2 * s2;
            let dr = 1.0 + c.a1 * c1 + c.a2 * c2;
            let di = c.a1 * s1 + c.a2 * s2;
            power *= (nr * nr + ni * ni) / (dr * dr + di * di);
        }
        10.0 * m::log10(power)
    }
}
