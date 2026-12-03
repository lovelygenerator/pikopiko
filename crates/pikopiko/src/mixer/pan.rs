//! 定位（パン）の掛け方。トラックのミキサー（`%pan`）とゲーム全体のミキサーのクリップ（`ClipOptions::pan`）が共有する。
//!
//! 何のためにあるか：モノの音を左右へ振ったときに、聞こえる大きさが位置によらず同じになるよう、等パワーの法則
//! （左右の 2 乗の和が一定）で振る。中央の大きさは今までと同じに保つ（中央で左右とも等倍、片側へ寄せきると寄せた側が
//! √2 倍・反対側が 0）。中央を -3dB にする一般的な形を、全体を +3dB 持ち上げたものにあたる（中央の曲や音色の大きさを
//! 変えないため）。
//!
//! ステレオの音（`va` のユニゾンの広がりなど）は、左右の音を「中」（左右の共通の成分 `(l + r) / 2`）と「横」
//! （左右の差 `(l - r) / 2`）に分け、中は等パワー、横は今までのバランス方式（片側へ寄せるともう片側だけが下がる）で振る。
//! モノの音（横が 0）は等パワーだけになり、広がりの成分は今までどおりに振られる。音を見分けないので、音色や広がりの値が
//! 変わっても大きさが跳ばない。
//!
//! 中央（位置 0）では計算をせず、音をそのまま返す（中央の音はサンプル単位で今までと同じ）。三角関数は機種をまたいで
//! 同じ値になるよう `libm`（`pikopiko_runtime::kit::m`）で求める。メモリは確保しない。

use pikopiko_runtime::kit::m;

/// 1 つの位置の左右の係数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pan {
    /// 中央か（係数を掛けずにそのまま返す）。
    center: bool,
    /// 中（モノの成分）に掛ける等パワーの係数（左・右）。
    mid: [f32; 2],
    /// 横（広がりの成分）に掛けるバランス方式の係数（左・右）。
    side: [f32; 2],
}

impl Pan {
    /// 中央。
    pub(crate) const CENTER: Pan = Pan {
        center: true,
        mid: [1.0, 1.0],
        side: [1.0, 1.0],
    };

    /// 位置 `x`（-1 = 左、0 = 中央、1 = 右。範囲外は収め、有限でなければ中央）の係数。
    pub(crate) fn at(x: f32) -> Pan {
        let x = if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if x == 0.0 {
            return Pan::CENTER;
        }
        // 左は sin((1 - x)π/4)、右は sin((1 + x)π/4)（cos と sin の組と同じ値。寄せきったときに反対側がちょうど 0 になる
        // よう、どちらも sin で求める）。√2 を掛けて中央を等倍にする
        let q = core::f32::consts::FRAC_PI_4;
        let k = core::f32::consts::SQRT_2;
        Pan {
            center: false,
            mid: [k * m::sin((1.0 - x) * q), k * m::sin((1.0 + x) * q)],
            side: [(1.0 - x).min(1.0), (1.0 + x).min(1.0)],
        }
    }

    /// `%pan` の目盛り（0 = 左、8 = 中央、16 = 右）の係数。
    pub(crate) fn of_track(pan: f32) -> Pan {
        Pan::at((pan - 8.0) / 8.0)
    }

    /// 左右の音 `[l, r]` を振る。
    #[inline]
    pub(crate) fn apply(&self, [l, r]: [f32; 2]) -> [f32; 2] {
        if self.center {
            return [l, r];
        }
        let mid = (l + r) * 0.5;
        let side = (l - r) * 0.5;
        [
            mid * self.mid[0] + side * self.side[0],
            mid * self.mid[1] - side * self.side[1],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_is_untouched() {
        assert_eq!(Pan::at(0.0).apply([0.3, -0.7]), [0.3, -0.7]);
        assert_eq!(Pan::of_track(8.0), Pan::CENTER);
        assert_eq!(Pan::at(f32::NAN), Pan::CENTER);
    }

    #[test]
    fn mono_keeps_its_power() {
        for i in -8..=8 {
            let x = i as f32 / 8.0;
            let [l, r] = Pan::at(x).apply([0.5, 0.5]);
            // 2 乗の和は中央と同じ（0.5² × 2）
            assert!((l * l + r * r - 0.5).abs() < 1e-5, "{x}: {l} {r}");
        }
        let [l, r] = Pan::at(-1.0).apply([0.5, 0.5]);
        assert!((l - 0.5 * core::f32::consts::SQRT_2).abs() < 1e-6 && r.abs() < 1e-6);
        let [l, r] = Pan::at(2.0).apply([0.5, 0.5]);
        assert!(l.abs() < 1e-6 && (r - 0.5 * core::f32::consts::SQRT_2).abs() < 1e-6);
    }

    #[test]
    fn side_follows_the_balance() {
        // 横だけの音（左右が逆）は、今までのバランス方式で振られる
        let [l, r] = Pan::at(0.5).apply([0.4, -0.4]);
        assert!((l - 0.4 * 0.5).abs() < 1e-6, "{l}");
        assert!((r + 0.4).abs() < 1e-6, "{r}");
    }
}
