//! EQ の 1 バンドの種類と、その係数の作り方。
//!
//! 2 次のフィルターは広く使われている RBJ の式（Audio EQ Cookbook）、1 次のフィルターは
//! 双一次変換で作る。どちらも三角関数は [`crate::kit::m`]（`libm`）だけを使い、
//! 機種をまたいで同じ係数になるようにしている。

use super::biquad::Coeffs;
use crate::kit::m;
use core::f32::consts::PI;

/// 周波数の下限（Hz）。これより低いと係数の誤差が大きくなる。
pub const MIN_HZ: f32 = 10.0;
/// 周波数の上限（サンプルレートに対する比）。ナイキスト周波数（0.5）に近いと形が崩れるので手前で止める。
pub const MAX_HZ_RATIO: f32 = 0.45;
/// Q の範囲。0.707 前後がなだらか、大きいほど鋭い。
pub const Q_RANGE: (f32, f32) = (0.1, 18.0);
/// 増減の範囲（dB）。出力の補正に使う範囲としては十分で、これより大きいと割れやすい。
pub const GAIN_DB_RANGE: (f32, f32) = (-24.0, 24.0);

/// EQ の 1 バンド。周波数は Hz、増減は dB。
///
/// 値は範囲に収めて使う（周波数は [`MIN_HZ`]〜サンプルレート × [`MAX_HZ_RATIO`]、
/// Q は [`Q_RANGE`]、増減は [`GAIN_DB_RANGE`]）。NaN を含むバンドは何もしないバンドになる
/// （出力を壊さないことを優先し、誤りにはしない）。
///
/// 1 次（`…1`）は 1 オクターブで 6dB、2 次は 12dB で落ちる。実機の出力回路
/// （コンデンサと抵抗 1 組）の再現には 1 次を、はっきり切りたいときは 2 次を使う。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Band {
    /// 1 次のハイパス（低い音を削る）。`hz` は -3dB の点。
    LowCut1 { hz: f32 },
    /// 2 次のハイパス。`q` が 0.707 で山のない形（バターワース）。
    LowCut { hz: f32, q: f32 },
    /// 1 次のローパス（高い音を削る）。`hz` は -3dB の点。
    HighCut1 { hz: f32 },
    /// 2 次のローパス。`q` が 0.707 で山のない形。
    HighCut { hz: f32, q: f32 },
    /// 低い音をまとめて増減する棚形。`hz` は増減が半分になる点。
    LowShelf { hz: f32, gain_db: f32 },
    /// 高い音をまとめて増減する棚形。`hz` は増減が半分になる点。
    HighShelf { hz: f32, gain_db: f32 },
    /// `hz` を中心に山か谷を作る（ピーキング）。
    Peak { hz: f32, gain_db: f32, q: f32 },
}

impl Band {
    /// 値がすべて有限か（NaN・無限大のバンドは何もしないバンドにする）。
    fn is_finite(&self) -> bool {
        match *self {
            Band::LowCut1 { hz } | Band::HighCut1 { hz } => hz.is_finite(),
            Band::LowCut { hz, q } | Band::HighCut { hz, q } => hz.is_finite() && q.is_finite(),
            Band::LowShelf { hz, gain_db } | Band::HighShelf { hz, gain_db } => {
                hz.is_finite() && gain_db.is_finite()
            }
            Band::Peak { hz, gain_db, q } => hz.is_finite() && gain_db.is_finite() && q.is_finite(),
        }
    }

    /// このバンドの係数を作る。`sample_rate` が 0 か、値に NaN があれば何もしない係数を返す。
    pub(super) fn coeffs(&self, sample_rate: u32) -> Coeffs {
        if sample_rate == 0 || !self.is_finite() {
            return Coeffs::IDENTITY;
        }
        let fs = sample_rate as f32;
        let c = match *self {
            Band::LowCut1 { hz } => first_order(hz, fs, false),
            Band::HighCut1 { hz } => first_order(hz, fs, true),
            Band::LowCut { hz, q } => second_order(hz, q, fs, false),
            Band::HighCut { hz, q } => second_order(hz, q, fs, true),
            Band::LowShelf { hz, gain_db } => shelf(hz, gain_db, fs, false),
            Band::HighShelf { hz, gain_db } => shelf(hz, gain_db, fs, true),
            Band::Peak { hz, gain_db, q } => peak(hz, gain_db, q, fs),
        };
        if c.is_finite() {
            c
        } else {
            Coeffs::IDENTITY
        }
    }
}

/// 周波数を範囲に収める。サンプルレートがとても低く上限が下限を下回るときは上限を優先する
/// （`clamp` は上限 < 下限でパニックするので使わない）。
fn clamp_hz(hz: f32, fs: f32) -> f32 {
    hz.max(MIN_HZ).min(fs * MAX_HZ_RATIO)
}

fn clamp_q(q: f32) -> f32 {
    q.clamp(Q_RANGE.0, Q_RANGE.1)
}

/// dB を振幅の比の平方根（RBJ の `A`）にする。
fn shelf_a(gain_db: f32) -> f32 {
    m::powf(10.0, gain_db.clamp(GAIN_DB_RANGE.0, GAIN_DB_RANGE.1) / 40.0)
}

/// 1 次のローパス・ハイパス（双一次変換）。
fn first_order(hz: f32, fs: f32, lowpass: bool) -> Coeffs {
    let k = m::tan(PI * clamp_hz(hz, fs) / fs);
    let a1 = (k - 1.0) / (k + 1.0);
    let (b0, b1) = if lowpass {
        let b = k / (1.0 + k);
        (b, b)
    } else {
        let b = 1.0 / (1.0 + k);
        (b, -b)
    };
    Coeffs {
        b0,
        b1,
        b2: 0.0,
        a1,
        a2: 0.0,
    }
}

/// 角周波数の cos・sin。
fn w0(hz: f32, fs: f32) -> (f32, f32) {
    let w = 2.0 * PI * clamp_hz(hz, fs) / fs;
    (m::cos(w), m::sin(w))
}

/// `a0` で割ってそろえる。
fn normalize(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Coeffs {
    Coeffs {
        b0: b0 / a0,
        b1: b1 / a0,
        b2: b2 / a0,
        a1: a1 / a0,
        a2: a2 / a0,
    }
}

/// 2 次のローパス・ハイパス。
fn second_order(hz: f32, q: f32, fs: f32, lowpass: bool) -> Coeffs {
    let (cos, sin) = w0(hz, fs);
    let alpha = sin / (2.0 * clamp_q(q));
    let (b0, b1) = if lowpass {
        ((1.0 - cos) / 2.0, 1.0 - cos)
    } else {
        ((1.0 + cos) / 2.0, -(1.0 + cos))
    };
    normalize(b0, b1, b0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha)
}

/// 棚形（傾き S = 1。いちばん急で、山や谷が出ない形）。
fn shelf(hz: f32, gain_db: f32, fs: f32, high: bool) -> Coeffs {
    let a = shelf_a(gain_db);
    let (cos, sin) = w0(hz, fs);
    // S = 1 のとき alpha = sin / 2 × √2
    let alpha = sin / 2.0 * core::f32::consts::SQRT_2;
    let two_sqrt_a_alpha = 2.0 * m::powf(a, 0.5) * alpha;
    let (ap, am) = (a + 1.0, a - 1.0);
    if high {
        normalize(
            a * (ap + am * cos + two_sqrt_a_alpha),
            -2.0 * a * (am + ap * cos),
            a * (ap + am * cos - two_sqrt_a_alpha),
            ap - am * cos + two_sqrt_a_alpha,
            2.0 * (am - ap * cos),
            ap - am * cos - two_sqrt_a_alpha,
        )
    } else {
        normalize(
            a * (ap - am * cos + two_sqrt_a_alpha),
            2.0 * a * (am - ap * cos),
            a * (ap - am * cos - two_sqrt_a_alpha),
            ap + am * cos + two_sqrt_a_alpha,
            -2.0 * (am + ap * cos),
            ap + am * cos - two_sqrt_a_alpha,
        )
    }
}

/// ピーキング。
fn peak(hz: f32, gain_db: f32, q: f32, fs: f32) -> Coeffs {
    let a = shelf_a(gain_db);
    let (cos, sin) = w0(hz, fs);
    let alpha = sin / (2.0 * clamp_q(q));
    normalize(
        1.0 + alpha * a,
        -2.0 * cos,
        1.0 - alpha * a,
        1.0 + alpha / a,
        -2.0 * cos,
        1.0 - alpha / a,
    )
}

#[cfg(test)]
mod tests {
    use super::{Band, Coeffs};

    #[test]
    fn nan_and_zero_rate_give_identity() {
        assert_eq!(
            Band::Peak {
                hz: f32::NAN,
                gain_db: 6.0,
                q: 1.0
            }
            .coeffs(48_000),
            Coeffs::IDENTITY
        );
        assert_eq!(Band::LowCut1 { hz: 100.0 }.coeffs(0), Coeffs::IDENTITY);
    }

    #[test]
    fn zero_gain_peak_and_shelf_are_flat() {
        for b in [
            Band::Peak {
                hz: 1000.0,
                gain_db: 0.0,
                q: 1.0,
            },
            Band::LowShelf {
                hz: 200.0,
                gain_db: 0.0,
            },
            Band::HighShelf {
                hz: 5000.0,
                gain_db: 0.0,
            },
        ] {
            let c = b.coeffs(48_000);
            // 分子と分母が同じ形になる（b1 = a1、b2 = a2、b0 = 1）
            assert!((c.b0 - 1.0).abs() < 1e-5, "{b:?} {c:?}");
            assert!((c.b1 - c.a1).abs() < 1e-5, "{b:?} {c:?}");
            assert!((c.b2 - c.a2).abs() < 1e-5, "{b:?} {c:?}");
        }
    }
}
