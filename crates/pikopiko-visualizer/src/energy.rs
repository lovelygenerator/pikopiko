//! 演奏中の音から求める「曲の盛り上がり」（エネルギー）。
//!
//! 短期のラウドネス・音の急な変化・明るさ・低音の脈動を混ぜ、ゆっくりした時定数でなめらかにする。
//! 数秒かけて盛り上がり、静まるときはもっとゆっくり下がる——背景やカメラのような、曲の大きな流れに合わせて
//! 動かすものに向く（1 拍ごとの動きは [`BeatTracker`](crate::BeatTracker) や [`Frame`] の `hits` を使う）。
//!
//! 楽譜を持っているなら、これから先の盛り上がりも分かる楽譜側の曲線のほうが先読みできて向く
//! （本体の `composer::energy`）。こちらは楽譜がないとき（外部の音源を鳴らすとき）や、実際に出た音で
//! 確かめたいときに使う。入力はどれも 0〜1 で、時間は呼び出し側が渡す（内部で時計を読まない）。

use crate::{lufs_fraction, Frame, Levels};

/// 短期ラウドネスを 0〜1 にするときの下端と上端（LUFS）。
const LOUDNESS_LOW: f32 = -40.0;
const LOUDNESS_HIGH: f32 = -10.0;

/// エネルギーの混ぜ方と速さ。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct EnergyConfig {
    /// 上がるときの時定数（秒）。
    pub attack: f32,
    /// 下がるときの時定数（秒）。
    pub release: f32,
    /// 短期ラウドネスの重み。
    pub w_loudness: f32,
    /// 音の急な変化（[`Frame::flux`]）の重み。
    pub w_flux: f32,
    /// 音の明るさ（[`Frame::centroid`]）の重み。
    pub w_brightness: f32,
    /// 低音の脈動（[`Frame::pulse`]）の重み。
    pub w_pulse: f32,
}

crate::with_setters!(impl EnergyConfig {
    with_attack => attack: f32,
    with_release => release: f32,
    with_w_loudness => w_loudness: f32,
    with_w_flux => w_flux: f32,
    with_w_brightness => w_brightness: f32,
    with_w_pulse => w_pulse: f32,
});

impl Default for EnergyConfig {
    fn default() -> Self {
        Self {
            attack: 0.8,
            release: 2.0,
            w_loudness: 0.5,
            w_flux: 0.2,
            w_brightness: 0.15,
            w_pulse: 0.15,
        }
    }
}

/// [`Energy::update`] に渡す入力（どれも 0〜1。範囲外・NaN は端に止める・0 にする）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub struct EnergyInput {
    /// 短期ラウドネスの位置（[`lufs_fraction`]）。
    pub loudness: f32,
    /// 音の急な変化。
    pub flux: f32,
    /// 音の明るさ。
    pub brightness: f32,
    /// 低音の脈動。
    pub pulse: f32,
}

crate::with_setters!(impl EnergyInput {
    with_loudness => loudness: f32,
    with_flux => flux: f32,
    with_brightness => brightness: f32,
    with_pulse => pulse: f32,
});

/// 演奏中の音から求めるエネルギー（0〜1）。
#[derive(Debug, Clone)]
pub struct Energy {
    config: EnergyConfig,
    value: f32,
}

impl Energy {
    /// 設定から作る（時定数が 0 以下なら極小さい値に直す。重みが全部 0 なら常に 0）。
    pub fn new(config: EnergyConfig) -> Self {
        Self {
            config: EnergyConfig {
                attack: config.attack.max(1e-3),
                release: config.release.max(1e-3),
                ..config
            },
            value: 0.0,
        }
    }

    /// いまのエネルギー（0〜1）。
    pub fn value(&self) -> f32 {
        self.value
    }

    /// 入力を混ぜた目標値へ、`dt` 秒ぶん近づける。返す値は [`Energy::value`] と同じ。
    pub fn update(&mut self, input: EnergyInput, dt: f32) -> f32 {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let c = &self.config;
        let unit = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.0
            }
        };
        let total = c.w_loudness + c.w_flux + c.w_brightness + c.w_pulse;
        let target = if total > 0.0 {
            (unit(input.loudness) * c.w_loudness
                + unit(input.flux) * c.w_flux
                + unit(input.brightness) * c.w_brightness
                + unit(input.pulse) * c.w_pulse)
                / total
        } else {
            0.0
        };
        let tau = if target > self.value {
            c.attack
        } else {
            c.release
        };
        self.value += (target - self.value) * (1.0 - (-dt / tau).exp());
        if self.value < 0.002 && target == 0.0 {
            self.value = 0.0;
        }
        self.value
    }

    /// [`Analyzer`](crate::Analyzer) の [`Frame`] と [`Loudness`](crate::Loudness) の [`Levels`] から入力を作って進める。
    pub fn update_from(&mut self, frame: &Frame<'_>, levels: &Levels, dt: f32) -> f32 {
        self.update(
            EnergyInput {
                loudness: lufs_fraction(levels.short_term, LOUDNESS_LOW, LOUDNESS_HIGH),
                flux: frame.flux,
                brightness: frame.centroid,
                pulse: frame.pulse,
            },
            dt,
        )
    }

    /// 音が止まったとき、入力なしで下げる（[`Energy::update`] に全部 0 を渡すのと同じ）。
    pub fn relax(&mut self, dt: f32) {
        self.update(EnergyInput::default(), dt);
    }
}

impl Default for Energy {
    fn default() -> Self {
        Self::new(EnergyConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOUD: EnergyInput = EnergyInput {
        loudness: 1.0,
        flux: 1.0,
        brightness: 1.0,
        pulse: 1.0,
    };

    fn run(e: &mut Energy, input: EnergyInput, secs: f32) {
        for _ in 0..(secs * 60.0) as usize {
            e.update(input, 1.0 / 60.0);
        }
    }

    #[test]
    fn it_rises_over_seconds_and_falls_more_slowly() {
        let mut e = Energy::default();
        run(&mut e, LOUD, 0.4);
        let early = e.value();
        assert!(early > 0.2 && early < 0.7, "すぐには満ちない: {early}");
        run(&mut e, LOUD, 6.0);
        assert!(e.value() > 0.98, "十分な時間で満ちる: {}", e.value());

        // 上がるのにかかった時間より、下がるのに時間がかかる
        let mut up = Energy::default();
        let mut up_secs = 0.0;
        while up.update(LOUD, 1.0 / 60.0) < 0.5 {
            up_secs += 1.0 / 60.0;
        }
        let mut down_secs = 0.0;
        while e.update(EnergyInput::default(), 1.0 / 60.0) > 0.5 {
            down_secs += 1.0 / 60.0;
        }
        assert!(down_secs > up_secs, "上がり {up_secs} 下がり {down_secs}");
    }

    #[test]
    fn weights_decide_the_mix() {
        let mut e = Energy::default();
        run(
            &mut e,
            EnergyInput {
                loudness: 1.0,
                ..EnergyInput::default()
            },
            10.0,
        );
        // ラウドネスの重みは 0.5
        assert!((e.value() - 0.5).abs() < 0.02, "{}", e.value());
    }

    #[test]
    fn it_settles_to_zero_and_ignores_bad_numbers() {
        let mut e = Energy::default();
        run(&mut e, LOUD, 3.0);
        assert!(e.value() > 0.5);
        for _ in 0..1200 {
            e.relax(1.0 / 60.0);
        }
        assert_eq!(e.value(), 0.0);

        e.update(
            EnergyInput {
                loudness: f32::NAN,
                flux: f32::INFINITY,
                brightness: -3.0,
                pulse: 9.0,
            },
            f32::NAN,
        );
        assert!(e.value().is_finite() && (0.0..=1.0).contains(&e.value()));
    }

    #[test]
    fn all_zero_weights_stay_at_zero() {
        let mut e = Energy::new(EnergyConfig {
            w_loudness: 0.0,
            w_flux: 0.0,
            w_brightness: 0.0,
            w_pulse: 0.0,
            ..EnergyConfig::default()
        });
        run(&mut e, LOUD, 2.0);
        assert_eq!(e.value(), 0.0);
    }
}
