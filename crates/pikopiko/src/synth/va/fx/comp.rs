//! コンプレッサー（`%comp`・`%comp_attack`・`%comp_release`）。大きい音を抑えて粒をそろえる。
//!
//! 合成の部品 [`Compressor`] と、トラックのチェーンに入れるエフェクト [`CompFx`] を置く。

use crate::synth::va::dsp::coef;
use crate::synth::va::engine::param;
use crate::synth::va::fx::{Effect, Params};
use crate::synth::va::m;

/// コンプレッサー（トラックごと、左右で同じだけ下げる）。大きい音を抑えて音の粒をそろえ、
/// 抑えた分を持ち上げる（メイクアップ）。
#[derive(Clone, Copy)]
pub struct Compressor {
    /// 音の大きさの追従値（ピーク）。
    env: f32,
}

impl Compressor {
    pub const fn new() -> Self {
        Compressor { env: 0.0 }
    }

    /// `threshold_db` を超えた分を `ratio` 分の 1 にする。`attack`・`release` は追従の係数
    /// （[`coef`]）。`makeup_db` は最後に持ち上げる量。
    pub fn process(
        &mut self,
        x: [f32; 2],
        threshold_db: f32,
        ratio: f32,
        attack: f32,
        release: f32,
        makeup_db: f32,
    ) -> [f32; 2] {
        let peak = x[0].abs().max(x[1].abs());
        let k = if peak > self.env { attack } else { release };
        self.env += (peak - self.env) * k;
        let mut gain_db = makeup_db;
        if self.env > 1e-6 {
            let level = 20.0 * m::log10(self.env);
            if level > threshold_db {
                gain_db -= (level - threshold_db) * (1.0 - 1.0 / ratio);
            }
        }
        let g = m::powf(10.0, gain_db / 20.0);
        [x[0] * g, x[1] * g]
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// チェーンに入れるコンプレッサー。`comp`（0〜100）のかかり具合だけで、しきい値（0〜-30dB）と
/// 比（1〜8）を決め、抑えた分の半分を持ち上げる（細かい数値を選ばなくても使えるように）。
/// `comp_attack` はミリ秒、`comp_release` は 1/100 秒。
///
/// 一度でも使ったら、その後は 0 に戻しても通し続ける（[`EqFx`](super::eq::EqFx) と同じ理由）。
pub(crate) struct CompFx {
    dsp: Compressor,
    on: bool,
    threshold_db: f32,
    ratio: f32,
    attack: f32,
    release: f32,
    makeup_db: f32,
}

impl CompFx {
    pub(crate) const fn new() -> Self {
        CompFx {
            dsp: Compressor::new(),
            on: false,
            threshold_db: 0.0,
            ratio: 1.0,
            attack: 1.0,
            release: 1.0,
            makeup_db: 0.0,
        }
    }
}

impl Effect for CompFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get(param::COMP) / 100.0;
        self.on |= amount > 0.0;
        if self.on {
            self.threshold_db = -30.0 * amount;
            self.ratio = 1.0 + 7.0 * amount;
            self.makeup_db = -self.threshold_db * (1.0 - 1.0 / self.ratio) * 0.5;
            self.attack = coef(p.get(param::COMP_ATTACK) / 1000.0, sample_rate);
            self.release = coef(p.get(param::COMP_RELEASE) / 100.0, sample_rate);
        }
        self.on
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        self.dsp.process(
            x,
            self.threshold_db,
            self.ratio,
            self.attack,
            self.release,
            self.makeup_db,
        )
    }

    fn clear(&mut self) {
        // 処理に使う値は、次に使うときに update が求め直す
        self.dsp.clear();
        self.on = false;
    }
}
