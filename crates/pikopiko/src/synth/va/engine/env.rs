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
//!
//! ## 守っている約束
//!
//! - フィルターのエンベロープは、新しいパラメータが既定値（`fattack`・`fsustain`・`frelease` が 0）なら、
//!   以前の計算（`v -= v * coef(fdecay)`）とビット単位で同じ値になる（`tests/va_determinism.rs` の
//!   ハッシュが見張る）。そのため `sustain` が 0 の減衰は以前と同じ式で計算し、余韻が 0 の
//!   ときは離しても減衰を続ける（[`ModEnv::step`] の `release` が `None`）。
//! - 状態は値と段だけで、確保しない。

use super::*;

/// エンベロープの段。音量のエンベロープの [`Stage`] とは別に持つ（離したあとも減衰を続ける場合が
/// あるので、段の意味が少し違う）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum EnvStage {
    /// 鳴らしていない（値はそのまま。汎用のエンベロープは 0 のまま）。
    Idle,
    Attack,
    Decay,
    Release,
}

/// ADSR の形のエンベロープ 1 本の状態。値は 0〜1。
#[derive(Clone, Copy, Debug)]
pub(super) struct ModEnv {
    pub(super) value: f32,
    pub(super) stage: EnvStage,
}

/// [`ModEnv::step`] に渡す、1 サンプルの進め方（パラメータから求めた係数）。
#[derive(Clone, Copy)]
pub(super) struct EnvRates {
    /// 立ち上がりで 1 サンプルに上がる量。0 以下なら即座に 1（[`ModEnv::start`] で決める）。
    pub(super) attack_step: f32,
    /// 減衰の係数（`dsp::coef`）。
    pub(super) decay_k: f32,
    /// 減衰の先の値（0〜1）。
    pub(super) sustain: f32,
    /// 余韻の係数。`None` なら離しても減衰を続ける（フィルターのエンベロープの `frelease` 0）。
    pub(super) release_k: Option<f32>,
}

impl EnvRates {
    /// パラメータ（10ms 単位の時間・% の保持）から係数を求める。`release` が `None` なら余韻なし
    /// （離しても減衰を続ける）。
    pub(super) fn new(
        attack: f32,
        decay: f32,
        sustain: f32,
        release: Option<f32>,
        sr: f32,
    ) -> Self {
        let a = attack * 0.01;
        Self {
            attack_step: if a > 0.0 { 1.0 / (a * sr) } else { 0.0 },
            decay_k: dsp::coef(decay * 0.01 / 4.0, sr),
            sustain: (sustain / 100.0).clamp(0.0, 1.0),
            release_k: release.map(|r| dsp::coef(r * 0.01 / 4.0, sr)),
        }
    }

    /// フィルターのエンベロープ（`fattack`・`fdecay`・`fsustain`・`frelease`）の係数。
    pub(super) fn filter(params: &[u32; param::COUNT], sr: f32) -> Self {
        let p = |i: u16| params[usize::from(i)] as f32;
        let release = p(param::FRELEASE);
        Self::new(
            p(param::FATTACK),
            params[param::FDECAY as usize] as f32,
            p(param::FSUSTAIN),
            (release > 0.0).then_some(release),
            sr,
        )
    }

    /// 汎用のエンベロープ `n`（0 か 1）の係数。
    pub(super) fn general(params: &[u32; param::COUNT], n: usize, sr: f32) -> Self {
        let ids = &MENV_PARAMS[n];
        let p = |i: u16| params[usize::from(i)] as f32;
        Self::new(p(ids[0]), p(ids[1]), p(ids[2]), Some(p(ids[3])), sr)
    }
}

/// 汎用のエンベロープ 2 本のパラメータの番号（立ち上がり・減衰・保持・余韻）。
pub(super) const MENV_PARAMS: [[u16; 4]; 2] = [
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

impl ModEnv {
    pub(super) const IDLE: Self = Self {
        value: 0.0,
        stage: EnvStage::Idle,
    };

    /// 新しい音で頭から始める。立ち上がりが 0 なら即座に 1 にして減衰へ、そうでなければ今の値から上げる。
    pub(super) fn start(&mut self, attack: f32) {
        if attack > 0.0 {
            self.stage = EnvStage::Attack;
        } else {
            self.value = 1.0;
            self.stage = EnvStage::Decay;
        }
    }

    /// 1 サンプル進める。`gate` は鍵を押している（音量のエンベロープが余韻に入っていない）か。
    /// 離されたら、余韻の係数があれば余韻へ、なければ減衰を続ける。
    pub(super) fn step(&mut self, rates: &EnvRates, gate: bool) {
        if !gate && rates.release_k.is_some() && self.stage != EnvStage::Idle {
            self.stage = EnvStage::Release;
        }
        match self.stage {
            EnvStage::Idle => {}
            EnvStage::Attack => {
                self.value += rates.attack_step;
                if rates.attack_step <= 0.0 || self.value >= 1.0 {
                    self.value = 1.0;
                    self.stage = EnvStage::Decay;
                }
            }
            EnvStage::Decay => {
                if rates.sustain == 0.0 {
                    // 以前のフィルターのエンベロープと同じ式（既定値で音を変えないため）
                    self.value -= self.value * rates.decay_k;
                } else {
                    self.value += (rates.sustain - self.value) * rates.decay_k;
                }
            }
            EnvStage::Release => {
                let k = rates.release_k.unwrap_or(rates.decay_k);
                self.value -= self.value * k;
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
        let rates = EnvRates::new(0.0, 20.0, 0.0, None, SR);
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
        let rates = EnvRates::new(10.0, 10.0, 50.0, Some(10.0), SR);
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
