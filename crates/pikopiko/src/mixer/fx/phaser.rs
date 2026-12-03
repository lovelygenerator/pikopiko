//! フェイザー（`%phaser`・`%ph_rate`・`%ph_fb`）。位相をずらした音を重ね、谷を動かしてうねらせる。
//!
//! 合成の部品 [`Phaser`] と、トラックのチェーンに入れるエフェクト [`PhaserFx`] を置く。

use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;
use core::f32::consts::PI;

/// フェイザーで重ねる 1 次オールパスの段数（左右それぞれ）。段数の半分だけ、うねる谷ができる。
const PHASER_STAGES: usize = 6;

/// ステレオのフェイザー（トラックごと）。1 次オールパスを重ねて位相をずらした音を元の音に足し、
/// LFO で谷の位置を動かしてうねらせる。左右で LFO を 1/4 周ずらして広げる。
#[derive(Clone)]
pub struct Phaser {
    /// オールパスの状態（左右 × 段）。
    state: [[f32; PHASER_STAGES]; 2],
    /// 前のサンプルの出力（帰還用、左右）。
    last: [f32; 2],
    phase: f32,
}

impl Phaser {
    /// 谷が動く範囲（Hz）。
    const LOW_HZ: f32 = 200.0;
    /// 上の端は LOW_HZ の 2^OCTAVES 倍（3200Hz）。
    const OCTAVES: f32 = 4.0;

    pub const fn new() -> Self {
        Phaser {
            state: [[0.0; PHASER_STAGES]; 2],
            last: [0.0; 2],
            phase: 0.0,
        }
    }

    /// `mix` は 0〜1（かかり具合）、`rate` は揺れの速さ（Hz）、`feedback` は 0〜0.9（谷の深さと鋭さ）。
    pub fn process(
        &mut self,
        x: [f32; 2],
        mix: f32,
        rate: f32,
        feedback: f32,
        sample_rate: f32,
    ) -> [f32; 2] {
        let tau = core::f32::consts::TAU;
        let mut out = [0.0; 2];
        for side in 0..2 {
            let lfo = m::sin((self.phase + 0.25 * side as f32) * tau);
            // 谷の位置は指数的に動かす（耳に均等に聞こえるように）
            let u = 0.5 + 0.5 * lfo;
            let hz = Self::LOW_HZ * m::exp2(u * Self::OCTAVES);
            let t = m::tan(PI * hz.min(sample_rate * 0.45) / sample_rate);
            let a = (t - 1.0) / (t + 1.0);
            let mut y = x[side] + self.last[side] * feedback;
            for s in &mut self.state[side] {
                // H(z) = (a + z⁻¹) / (1 + a z⁻¹)
                let o = a * y + *s;
                *s = y - a * o;
                y = o;
            }
            self.last[side] = y;
            out[side] = x[side] * (1.0 - 0.5 * mix) + y * (0.5 * mix);
        }
        self.phase += rate / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        out
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// チェーンに入れるフェイザー。`phaser`（0〜100）がかかり具合、`ph_rate` は値 × 0.1Hz、
/// `ph_fb` は 0〜90（帰還、値 / 100）。一度でも使ったら通し続ける（揺れの位相を保つため）。
pub(crate) struct PhaserFx {
    dsp: Phaser,
    on: bool,
    mix: f32,
    rate: f32,
    feedback: f32,
}

impl PhaserFx {
    pub(crate) const fn new() -> Self {
        PhaserFx {
            dsp: Phaser::new(),
            on: false,
            mix: 0.0,
            rate: 0.0,
            feedback: 0.0,
        }
    }
}

impl Effect for PhaserFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        self.mix = p.get(param::PHASER) / 100.0;
        self.on |= self.mix > 0.0;
        if self.on {
            self.rate = p.get(param::PH_RATE) * 0.1;
            self.feedback = p.get(param::PH_FB) / 100.0;
        }
        self.on
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        self.dsp
            .process(x, self.mix, self.rate, self.feedback, sample_rate)
    }

    fn clear(&mut self) {
        // 処理に使う値は、次に使うときに update が求め直す
        self.dsp.clear();
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for PhaserFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::PHASER),
        crate::mixer::param::id8(param::PH_RATE),
        crate::mixer::param::id8(param::PH_FB),
    ];
}
