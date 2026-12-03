//! フランジャー（`%flanger`・`%fl_rate`・`%fl_fb`）。ごく短く遅らせた音を揺らして重ねる。
//!
//! 合成の部品 [`Flanger`] と、トラックのチェーンに入れるエフェクト [`FlangerFx`] を置く。
//! 遅延線を持つので、作るとき（[`FlangerFx::new`]）にだけメモリを確保する。

use crate::mixer::dsp::DelayLine;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// ステレオのフランジャー（トラックごと）。ごく短く遅らせた音を、LFO で遅れを揺らしながら
/// 元の音に足す（櫛形の谷が動き、ジェット機のような音になる）。左右で LFO を 1/4 周ずらす。
pub struct Flanger {
    lines: [DelayLine; 2],
    phase: f32,
}

impl Flanger {
    /// 遅れの範囲（秒）。
    const MIN_SECS: f32 = 0.0005;
    const MAX_SECS: f32 = 0.005;

    pub fn new(sample_rate: u32) -> Self {
        let len = (Self::MAX_SECS * sample_rate.max(1) as f32) as usize + 4;
        Flanger {
            lines: [DelayLine::new(len), DelayLine::new(len)],
            phase: 0.0,
        }
    }

    /// `mix` は 0〜1、`rate` は揺れの速さ（Hz）、`feedback` は 0〜0.9（響きの強さ）。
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
        for (side, line) in self.lines.iter_mut().enumerate() {
            let lfo = m::sin((self.phase + 0.25 * side as f32) * tau);
            let secs = Self::MIN_SECS + (Self::MAX_SECS - Self::MIN_SECS) * (0.5 + 0.5 * lfo);
            let d = line.tap_frac(secs * sample_rate);
            line.push(x[side] + d * feedback);
            out[side] = x[side] * (1.0 - 0.5 * mix) + d * (0.5 * mix);
        }
        self.phase += rate / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        out
    }

    pub fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.phase = 0.0;
    }
}

/// チェーンに入れるフランジャー。`flanger`（0〜100）がかかり具合、`fl_rate` は値 × 0.1Hz、
/// `fl_fb` は 0〜90（帰還、値 / 100）。一度でも使ったら通し続ける（遅延線の中身を保つため）。
pub(crate) struct FlangerFx {
    dsp: Flanger,
    on: bool,
    mix: f32,
    rate: f32,
    feedback: f32,
}

impl FlangerFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        FlangerFx {
            dsp: Flanger::new(sample_rate),
            on: false,
            mix: 0.0,
            rate: 0.0,
            feedback: 0.0,
        }
    }
}

impl Effect for FlangerFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        self.mix = p.get(param::FLANGER) / 100.0;
        self.on |= self.mix > 0.0;
        if self.on {
            self.rate = p.get(param::FL_RATE) * 0.1;
            self.feedback = p.get(param::FL_FB) / 100.0;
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
impl crate::mixer::param::ReadsParams for FlangerFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::FLANGER),
        crate::mixer::param::id8(param::FL_RATE),
        crate::mixer::param::id8(param::FL_FB),
    ];
}
