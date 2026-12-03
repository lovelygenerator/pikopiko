//! コンプレッサー（`%comp`・`%comp_attack`・`%comp_release`・`%comp_ratio`・`%comp_knee`・
//! `%comp_makeup`・`%comp_mix`）。大きい音を抑えて粒をそろえる。`comp_mix` で原音と混ぜると
//! 並列コンプ（強くつぶした音を原音に足し、アタックを残したまま余韻と密度を持ち上げる）になる。
//!
//! 合成の部品 [`Compressor`] と、トラックのチェーンに入れるエフェクト [`CompFx`] を置く。

use crate::mixer::dsp::coef;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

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
    /// （[`coef`]）。`makeup_db` は最後に持ち上げる量。`knee_db` は、しきい値をはさんでこの幅の間を
    /// なめらかにかけ始める（ソフトニー。0 なら、しきい値で急にかかり始める）。
    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        x: [f32; 2],
        threshold_db: f32,
        ratio: f32,
        knee_db: f32,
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
            gain_db -= reduction_db(level - threshold_db, ratio, knee_db);
        }
        let g = m::powf(10.0, gain_db / 20.0);
        [x[0] * g, x[1] * g]
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// しきい値を `over` dB 超えた音を、比 `ratio`・ニーの幅 `knee` dB で下げる量（dB、0 以上）。
/// ニーの中（しきい値の前後 `knee / 2`）では、下げる量が 0 から 2 次曲線でなめらかに増える。
fn reduction_db(over: f32, ratio: f32, knee: f32) -> f32 {
    let slope = 1.0 - 1.0 / ratio;
    if knee > 0.0 && 2.0 * over.abs() <= knee {
        let t = over + knee * 0.5;
        slope * t * t / (2.0 * knee)
    } else if over > 0.0 {
        slope * over
    } else {
        0.0
    }
}

/// チェーンに入れるコンプレッサー。`comp`（0〜100）のかかり具合でしきい値（0〜-30dB）を決め、比は
/// `comp_ratio`（0 なら `comp` から 1〜8）、ニーは `comp_knee`、抑えた分のうち `comp_makeup` %
/// （既定 50）を持ち上げる（`comp` だけでも使えるように、ほかは既定で今までと同じ）。
/// `comp_attack` はミリ秒（0 は即時：追従値がその 1 サンプルで山に追いつき、同じサンプルから下げる。
/// 持ち上げの大きい並列コンプで、無音からの頭が持ち上げだけ掛かって飛び出すのを防ぐ）、`comp_release` は 1/100 秒。
///
/// 一度でも使ったら、その後は 0 に戻しても通し続ける（[`EqFx`](super::eq::EqFx) と同じ理由）。
pub(crate) struct CompFx {
    dsp: Compressor,
    on: bool,
    threshold_db: f32,
    ratio: f32,
    knee_db: f32,
    attack: f32,
    release: f32,
    makeup_db: f32,
    /// コンプの音の割合（0〜1。`comp_mix` / 100）。1 なら原音を混ぜず、今までと同じ計算になる。
    mix: f32,
}

impl CompFx {
    pub(crate) const fn new() -> Self {
        CompFx {
            dsp: Compressor::new(),
            on: false,
            threshold_db: 0.0,
            ratio: 1.0,
            knee_db: 0.0,
            attack: 1.0,
            release: 1.0,
            makeup_db: 0.0,
            mix: 1.0,
        }
    }
}

impl Effect for CompFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get(param::COMP) / 100.0;
        self.on |= amount > 0.0;
        if self.on {
            self.threshold_db = -30.0 * amount;
            let ratio = p.get_hi(param::COMP_RATIO);
            self.ratio = if ratio > 0.0 {
                (ratio / 10.0).max(1.0)
            } else {
                1.0 + 7.0 * amount
            };
            self.knee_db = p.get_hi(param::COMP_KNEE);
            let makeup = p.get_hi(param::COMP_MAKEUP) / 100.0;
            self.makeup_db = -self.threshold_db * (1.0 - 1.0 / self.ratio) * makeup;
            self.attack = coef(p.get(param::COMP_ATTACK) / 1000.0, sample_rate);
            self.release = coef(p.get(param::COMP_RELEASE) / 100.0, sample_rate);
            self.mix = p.get_hi(param::COMP_MIX) / 100.0;
        }
        self.on
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let wet = self.dsp.process(
            x,
            self.threshold_db,
            self.ratio,
            self.knee_db,
            self.attack,
            self.release,
            self.makeup_db,
        );
        // 既定（100%）では原音を混ぜず、今までとサンプル単位で同じ音にする
        if self.mix >= 1.0 {
            return wet;
        }
        let dry = 1.0 - self.mix;
        [
            x[0] * dry + wet[0] * self.mix,
            x[1] * dry + wet[1] * self.mix,
        ]
    }

    fn clear(&mut self) {
        // 処理に使う値は、次に使うときに update が求め直す
        self.dsp.clear();
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for CompFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::COMP),
        crate::mixer::param::id8(param::COMP_ATTACK),
        crate::mixer::param::id8(param::COMP_RELEASE),
        crate::mixer::param::id16(param::COMP_RATIO),
        crate::mixer::param::id16(param::COMP_KNEE),
        crate::mixer::param::id16(param::COMP_MAKEUP),
        crate::mixer::param::id16(param::COMP_MIX),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ニーが 0 なら今までと同じ角のある形。ニーの中では下げる量がなめらかに増え、ニーの外では同じ。
    #[test]
    fn soft_knee_is_smooth_and_matches_outside() {
        assert_eq!(reduction_db(-1.0, 4.0, 0.0), 0.0);
        assert_eq!(reduction_db(8.0, 4.0, 0.0), 6.0);
        // ニー 6dB：しきい値の 3dB 下から始まり、3dB 上で角のある形と同じ
        assert_eq!(reduction_db(-3.0, 4.0, 6.0), 0.0);
        assert!((reduction_db(3.0, 4.0, 6.0) - 2.25).abs() < 1e-6);
        assert!(reduction_db(0.0, 4.0, 6.0) > 0.0);
        assert_eq!(reduction_db(8.0, 4.0, 6.0), 6.0);
        // 下げる量はしきい値をまたいで増えていく（途切れない）
        let mut prev = 0.0;
        for i in -40..=40 {
            let r = reduction_db(i as f32 * 0.1, 4.0, 6.0);
            assert!(r >= prev);
            prev = r;
        }
    }
}
