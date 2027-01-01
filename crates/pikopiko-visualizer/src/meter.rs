//! レベルメーター：ピークの保持と、ゆっくり落ちる動き、クリップの印。

/// メーターの設定。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct MeterConfig {
    /// 下限（dB、負の値）。これより小さい音は位置 0 に置く。
    pub floor_db: f32,
    /// 1 秒あたりの落ちる量（フルスケールに対する割合）。
    pub fall_per_sec: f32,
}

crate::with_setters!(impl MeterConfig {
    with_floor_db => floor_db: f32,
    with_fall_per_sec => fall_per_sec: f32,
});

impl Default for MeterConfig {
    fn default() -> Self {
        MeterConfig {
            floor_db: -60.0,
            fall_per_sec: 1.2,
        }
    }
}

/// 線形の振幅（0〜1）を、メーターの位置（0〜1）にする。`floor_db` 〜 0 dB を直線に置く。
/// NaN・0 以下は 0、1 を超える値は 1。
pub fn level_fraction(v: f32, floor_db: f32) -> f32 {
    if v.is_nan() || v <= 0.0 {
        return 0.0;
    }
    let floor = if floor_db.is_finite() && floor_db < 0.0 {
        floor_db
    } else {
        MeterConfig::default().floor_db
    };
    let db = 20.0 * v.min(1.0).log10();
    ((db - floor) / -floor).clamp(0.0, 1.0)
}

/// The state of a left/right level meter (peak hold and a slow fall).
///
/// 左右のメーターの状態（ピークの保持と、ゆっくり落ちる動き）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meter {
    config: MeterConfig,
    held: [f32; 2],
    clipped: bool,
}

impl Default for Meter {
    fn default() -> Self {
        Meter::new(MeterConfig::default())
    }
}

impl Meter {
    pub fn new(config: MeterConfig) -> Self {
        Meter {
            config,
            held: [0.0; 2],
            clipped: false,
        }
    }

    /// 前の更新から `dt` 秒たち、その間のピーク（線形の振幅、左右）が `peak` だったとして進める。
    pub fn update(&mut self, peak: [f32; 2], dt: f32) {
        let fall = self.config.fall_per_sec * dt.max(0.0);
        for (h, p) in self.held.iter_mut().zip(peak) {
            let p = if p.is_finite() { p.max(0.0) } else { 0.0 };
            *h = p.max(*h - fall).clamp(0.0, 1.0);
            if p >= 1.0 {
                self.clipped = true;
            }
        }
    }

    /// 左右の保持している振幅（線形、0〜1）。
    pub fn held(&self) -> [f32; 2] {
        self.held
    }

    /// 左右の保持している値を、メーターの位置（0〜1）にしたもの。
    pub fn fractions(&self) -> [f32; 2] {
        [
            level_fraction(self.held[0], self.config.floor_db),
            level_fraction(self.held[1], self.config.floor_db),
        ]
    }

    /// 1 に達した（±1 で頭打ち）ことがあるか。[`Meter::reset_clip`] まで残る。
    pub fn clipped(&self) -> bool {
        self.clipped
    }

    pub fn reset_clip(&mut self) {
        self.clipped = false;
    }

    /// 動いている（まだ表示を更新し続ける）か。
    pub fn is_active(&self) -> bool {
        self.held.iter().any(|&h| h > 0.0005)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_fraction_maps_db_to_the_unit_range() {
        let f = |v| level_fraction(v, -60.0);
        assert_eq!(f(0.0), 0.0);
        assert_eq!(f(f32::NAN), 0.0);
        assert!((f(1.0) - 1.0).abs() < 1e-6);
        assert!((f(2.0) - 1.0).abs() < 1e-6, "1 を超えても 1");
        assert!((f(0.001) - 0.0).abs() < 1e-6, "-60dB は 0");
        // -6dB は真ん中より上（約 0.9）
        let half = f(0.5);
        assert!((0.88..0.92).contains(&half), "{half}");
        // 下限が不正でも既定の下限にする
        assert_eq!(level_fraction(0.5, 0.0), half);
        assert_eq!(level_fraction(0.5, f32::NAN), half);
    }

    #[test]
    fn meter_holds_the_peak_and_falls_slowly() {
        let mut m = Meter::default();
        m.update([0.8, 0.2], 0.016);
        assert_eq!(m.held(), [0.8, 0.2]);
        m.update([0.0, 0.0], 0.1);
        let h = m.held();
        assert!(h[0] < 0.8 && h[0] > 0.6, "{h:?}");
        assert!(h[1] < 0.2);
        for _ in 0..200 {
            m.update([0.0, 0.0], 0.05);
        }
        assert!(!m.is_active());
        assert!(!m.clipped());
    }

    #[test]
    fn clipping_is_remembered_until_reset() {
        let mut m = Meter::default();
        m.update([1.0, 0.1], 0.016);
        m.update([0.0, 0.0], 1.0);
        assert!(m.clipped());
        m.reset_clip();
        assert!(!m.clipped());
    }

    #[test]
    fn non_finite_peaks_are_ignored() {
        let mut m = Meter::default();
        m.update([f32::NAN, f32::INFINITY], 0.016);
        assert_eq!(m.held(), [0.0, 0.0]);
        assert!(!m.clipped());
    }

    #[test]
    fn fractions_follow_the_floor() {
        let mut m = Meter::new(MeterConfig {
            floor_db: -40.0,
            fall_per_sec: 1.0,
        });
        m.update([0.01, 1.0], 0.0);
        let f = m.fractions();
        assert!((f[0] - 0.0).abs() < 1e-6, "-40dB は下限");
        assert!((f[1] - 1.0).abs() < 1e-6);
    }
}
