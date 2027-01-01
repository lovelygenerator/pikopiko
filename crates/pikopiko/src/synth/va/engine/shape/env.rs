//! モジュレーション用のエンベロープ（[`ModEnv`]）：フィルターのエンベロープ（`fenv` の形。
//! `fattack`・`fdecay`・`fsustain`・`frelease`）と、汎用のエンベロープ 2 本（`menv1_*`・`menv2_*`。
//! モジュレーションのスロットのソース 9・10）が使う、ADSR の形の値（0〜1）。
//!
//! ## 何のためにあるか
//!
//! 以前のフィルターのエンベロープは「新しい音で 1 にして `fdecay` で 0 へ向かう」だけで、
//! ゆっくり開く（スウェル）・開いたまま保つ・離してから閉じる形が作れなかった。音量のエンベロープを
//! スロットのソースにしても音量と同じ形にしかならないので、形を自由に決められるエンベロープを足した。
//!
//! ## 形と単位
//!
//! - 立ち上がり：今の値から 1 まで直線で上がる（`attack` × 10ms で 0 → 1 の速さ）。0 なら即座に 1。
//!   今の値から上げるのは、前の音の残りがあるときに 0 へ飛ばない（フィルターが跳ねない）ため。
//!   音量のエンベロープと同じ考え方。
//! - 減衰：`sustain` へ指数で近づく（係数は `dsp::coef(decay × 10ms / 4)`、音量のエンベロープと同じ目盛り）。
//! - 余韻：音を離すと 0 へ指数で近づく（`release` × 10ms / 4）。
//! - 段ごとの曲がり具合（`facurve`・`fdcurve`・`frcurve`、`menv*_acurve` など）が既定（50）でないときは、
//!   その段だけ [`Curve`] で進める（`shape/curve.rs`。長さは変えず形だけを曲げる）。
//!
//! ## 守っている約束
//!
//! - フィルターのエンベロープは、新しいパラメータが既定値（`fattack`・`fsustain`・`frelease` が 0）なら、
//!   以前の計算（`v -= v * coef(fdecay)`）とビット単位で同じ値になる（`tests/va/determinism.rs` の
//!   ハッシュが見張る）。そのため `sustain` が 0 の減衰は以前と同じ式で計算し、余韻が 0 の
//!   ときは離しても減衰を続ける（[`ModEnv::step`] の `release` が `None`）。
//! - 状態は値と段だけで、確保しない。

use super::*;

/// エンベロープの段。音量のエンベロープの [`Stage`] とは別に持つ（離したあとも減衰を続ける場合が
/// あるので、段の意味が少し違う）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in crate::synth::va::engine) enum EnvStage {
    /// 鳴らしていない（値はそのまま。汎用のエンベロープは 0 のまま）。
    Idle,
    Attack,
    Decay,
    Release,
}

/// ADSR の形のエンベロープ 1 本の状態。値は 0〜1。
#[derive(Clone, Copy, Debug)]
pub(in crate::synth::va::engine) struct ModEnv {
    pub(in crate::synth::va::engine) value: f32,
    pub(in crate::synth::va::engine) stage: EnvStage,
}

/// [`ModEnv::step`] に渡す、1 サンプルの進め方（パラメータから求めた係数）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct EnvRates {
    /// 立ち上がりで 1 サンプルに上がる量。0 以下なら即座に 1（[`ModEnv::start`] で決める）。
    pub(in crate::synth::va::engine) attack_step: f32,
    /// 減衰の係数（`dsp::coef`）。
    pub(in crate::synth::va::engine) decay_k: f32,
    /// 減衰の先の値（0〜1）。
    pub(in crate::synth::va::engine) sustain: f32,
    /// 余韻の係数。`None` なら離しても減衰を続ける（フィルターのエンベロープの `frelease` 0）。
    pub(in crate::synth::va::engine) release_k: Option<f32>,
    /// 段ごとの曲がり具合の進め方（既定なら [`Curve::Default`] で、上の係数の今までの計算を使う）。
    pub(in crate::synth::va::engine) attack_curve: Curve,
    pub(in crate::synth::va::engine) decay_curve: Curve,
    pub(in crate::synth::va::engine) release_curve: Curve,
}

impl EnvRates {
    /// パラメータ（10ms 単位の時間・% の保持）から係数を求める。`release` が `None` なら余韻なし
    /// （離しても減衰を続ける）。`curves` は立ち上がり・減衰・余韻の曲がり具合（0〜100、50 = 今までの形）。
    pub(in crate::synth::va::engine) fn new(
        attack: f32,
        decay: f32,
        sustain: f32,
        release: Option<f32>,
        curves: [u32; 3],
        sr: f32,
    ) -> Self {
        let a = attack * 0.01;
        Self {
            attack_step: if a > 0.0 { 1.0 / (a * sr) } else { 0.0 },
            decay_k: dsp::coef(decay * 0.01 / 4.0, sr),
            sustain: (sustain / 100.0).clamp(0.0, 1.0),
            release_k: release.map(|r| dsp::coef(r * 0.01 / 4.0, sr)),
            attack_curve: Curve::attack(curves[0], a, sr),
            decay_curve: Curve::fall(curves[1], decay * 0.01, sr),
            release_curve: match release {
                Some(r) => Curve::fall(curves[2], r * 0.01, sr),
                None => Curve::Default,
            },
        }
    }

    /// フィルターのエンベロープ（`fattack`・`fdecay`・`fsustain`・`frelease`）の係数。
    pub(in crate::synth::va::engine) fn filter(pv: ParamView<'_>, sr: f32) -> Self {
        let release = pv.get(param::FRELEASE);
        Self::new(
            pv.get(param::FATTACK),
            pv.raw(param::FDECAY) as f32,
            pv.get(param::FSUSTAIN),
            (release > 0.0).then_some(release),
            [
                pv.raw(param::FACURVE),
                pv.raw(param::FDCURVE),
                pv.raw(param::FRCURVE),
            ],
            sr,
        )
    }

    /// 汎用のエンベロープ `n`（0 か 1）の係数。
    pub(in crate::synth::va::engine) fn general(pv: ParamView<'_>, n: usize, sr: f32) -> Self {
        let ids = &MENV_PARAMS[n];
        let p = |i: u16| pv.raw(i) as f32;
        let c = MENV_CURVES[n].map(|i| pv.raw(i));
        Self::new(p(ids[0]), p(ids[1]), p(ids[2]), Some(p(ids[3])), c, sr)
    }
}

/// [`EnvRates`] を覚えておき、読むパラメータとサンプリング周波数が前と同じなら求め直さずに返す。
///
/// 係数は毎サンプル使うが、パラメータはめったに変わらない。同じ値から同じ式で求めた係数を返すので、
/// 毎サンプル求め直していたときと音は 1 ビットも変わらない（`exp` を計算する回数だけが減る）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct EnvRatesCache {
    /// 前に求めたときの、読んだパラメータの生の値とサンプリング周波数のビット列。
    key: [u32; 8],
    /// 前に求めた係数。まだ求めていなければ `None`。
    rates: Option<EnvRates>,
}

impl EnvRatesCache {
    /// まだ何も覚えていない状態。
    pub(in crate::synth::va::engine) const NEW: Self = EnvRatesCache {
        key: [0; 8],
        rates: None,
    };

    /// [`EnvRates::filter`] と同じ値。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn filter(&mut self, pv: ParamView<'_>, sr: f32) -> EnvRates {
        let key = [
            pv.raw(param::FATTACK),
            pv.raw(param::FDECAY),
            pv.raw(param::FSUSTAIN),
            pv.raw(param::FRELEASE),
            pv.raw(param::FACURVE),
            pv.raw(param::FDCURVE),
            pv.raw(param::FRCURVE),
            sr.to_bits(),
        ];
        self.get(key, || EnvRates::filter(pv, sr))
    }

    /// [`EnvRates::general`] と同じ値。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn general(
        &mut self,
        pv: ParamView<'_>,
        n: usize,
        sr: f32,
    ) -> EnvRates {
        let [a, d, s, r] = MENV_PARAMS[n].map(|i| pv.raw(i));
        let [ac, dc, rc] = MENV_CURVES[n].map(|i| pv.raw(i));
        let key = [a, d, s, r, ac, dc, rc, sr.to_bits()];
        self.get(key, || EnvRates::general(pv, n, sr))
    }

    #[inline(always)]
    fn get(&mut self, key: [u32; 8], make: impl FnOnce() -> EnvRates) -> EnvRates {
        match self.rates {
            Some(rates) if self.key == key => rates,
            _ => {
                let rates = make();
                self.key = key;
                self.rates = Some(rates);
                rates
            }
        }
    }
}

/// フィルターのエンベロープが読むパラメータ。
pub(in crate::synth::va::engine) struct FilterEnv;

impl ReadsParams for FilterEnv {
    const USES: &'static [usize] = &[
        id8(param::FDECAY),
        id16(param::FATTACK),
        id16(param::FSUSTAIN),
        id16(param::FRELEASE),
        id16(param::FACURVE),
        id16(param::FDCURVE),
        id16(param::FRCURVE),
    ];
}

/// 汎用のエンベロープ 2 本が読むパラメータ。
pub(in crate::synth::va::engine) struct GeneralEnv;

impl ReadsParams for GeneralEnv {
    const USES: &'static [usize] = &[
        id16(param::MENV1_ATTACK),
        id16(param::MENV1_DECAY),
        id16(param::MENV1_SUSTAIN),
        id16(param::MENV1_RELEASE),
        id16(param::MENV2_ATTACK),
        id16(param::MENV2_DECAY),
        id16(param::MENV2_SUSTAIN),
        id16(param::MENV2_RELEASE),
        id16(param::MENV1_ACURVE),
        id16(param::MENV1_DCURVE),
        id16(param::MENV1_RCURVE),
        id16(param::MENV2_ACURVE),
        id16(param::MENV2_DCURVE),
        id16(param::MENV2_RCURVE),
    ];
}

/// 汎用のエンベロープ 2 本のパラメータの番号（立ち上がり・減衰・保持・余韻）。
pub(in crate::synth::va::engine) const MENV_PARAMS: [[u16; 4]; 2] = [
    [
        param::MENV1_ATTACK,
        param::MENV1_DECAY,
        param::MENV1_SUSTAIN,
        param::MENV1_RELEASE,
    ],
    [
        param::MENV2_ATTACK,
        param::MENV2_DECAY,
        param::MENV2_SUSTAIN,
        param::MENV2_RELEASE,
    ],
];

/// 汎用のエンベロープ 2 本の曲がり具合のパラメータの番号（立ち上がり・減衰・余韻）。
pub(in crate::synth::va::engine) const MENV_CURVES: [[u16; 3]; 2] = [
    [
        param::MENV1_ACURVE,
        param::MENV1_DCURVE,
        param::MENV1_RCURVE,
    ],
    [
        param::MENV2_ACURVE,
        param::MENV2_DCURVE,
        param::MENV2_RCURVE,
    ],
];

impl ModEnv {
    pub(in crate::synth::va::engine) const IDLE: Self = Self {
        value: 0.0,
        stage: EnvStage::Idle,
    };

    /// 新しい音で頭から始める。立ち上がりが 0 なら即座に 1 にして減衰へ、そうでなければ今の値から上げる。
    pub(in crate::synth::va::engine) fn start(&mut self, attack: f32) {
        if attack > 0.0 {
            self.stage = EnvStage::Attack;
        } else {
            self.value = 1.0;
            self.stage = EnvStage::Decay;
        }
    }

    /// 1 サンプル進める。`gate` は鍵を押している（音量のエンベロープが余韻に入っていない）か。
    /// 離されたら、余韻の係数があれば余韻へ、なければ減衰を続ける。
    pub(in crate::synth::va::engine) fn step(&mut self, rates: &EnvRates, gate: bool) {
        if !gate && rates.release_k.is_some() && self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
        match self.stage {
            EnvStage::Idle => {}
            EnvStage::Attack => {
                if rates.attack_curve == Curve::Default {
                    self.value += rates.attack_step;
                } else {
                    rates.attack_curve.rise(&mut self.value);
                }
                if rates.attack_step <= 0.0 || self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = EnvStage::Decay;
                }
            }
            EnvStage::Decay => {
                if rates.decay_curve != Curve::Default {
                    rates
                        .decay_curve
                        .descend(&mut self.value, 1.0, rates.sustain);
                } else if rates.sustain == 0.0 {
                    // 以前のフィルターのエンベロープと同じ式（既定値で音を変えないため）
                    self.value -= self.value * rates.decay_k;
                } else {
                    self.value += (rates.sustain - self.value) * rates.decay_k;
                }
            }
            EnvStage::Release => {
                if rates.release_curve != Curve::Default {
                    rates.release_curve.descend(&mut self.value, 1.0, 0.0);
                } else {
                    let k = rates.release_k.unwrap_or(rates.decay_k);
                    self.value -= self.value * k;
                }
                if self.value < 1e-5 {
                    self.value = 0.0;
                    self.stage = EnvStage::Idle;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// 既定値（立ち上がり 0・保持 0・余韻なし）では、以前の `v -= v * coef(fdecay)` と同じ値になる。
    #[test]
    fn default_matches_old_decay() {
        let rates = EnvRates::new(0.0, 20.0, 0.0, None, [50; 3], SR);
        let k = dsp::coef(20.0 * 0.01 / 4.0, SR);
        let mut env = ModEnv::IDLE;
        env.start(0.0);
        let mut old = 1.0f32;
        for i in 0..20_000 {
            // 途中で離しても（余韻なし）同じ
            env.step(&rates, i < 5_000);
            old -= old * k;
            assert_eq!(env.value.to_bits(), old.to_bits(), "{i}");
        }
    }

    /// 立ち上がり → 保持 → 余韻の形。
    #[test]
    fn adsr_shape() {
        let rates = EnvRates::new(10.0, 10.0, 50.0, Some(10.0), [50; 3], SR);
        let mut env = ModEnv::IDLE;
        env.start(10.0);
        // 100ms で 1 に届く
        for _ in 0..(SR as usize / 20) {
            env.step(&rates, true);
        }
        assert!(env.value > 0.45 && env.value < 0.55, "{}", env.value);
        for _ in 0..(SR as usize) {
            env.step(&rates, true);
        }
        assert!((env.value - 0.5).abs() < 0.01, "{}", env.value);
        for _ in 0..(SR as usize) {
            env.step(&rates, false);
        }
        assert_eq!(env.stage, EnvStage::Idle);
        assert_eq!(env.value, 0.0);
    }
}
