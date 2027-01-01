//! サチュレーション（`%sat`、0〜100）。音源全体を `tanh` でやわらかく歪ませ、音を太く・前に出す。
//!
//! `tanh(x·k) / tanh(k)`（k = 1 + sat/20）で、小さい音はほぼそのまま、大きい音ほど丸める。
//! 0 なら何もしない。`%sat_os` が 1 なら 2 倍のレートで計算して、高い音の折り返しを減らす
//! （[`Oversample2x`]。遅れが約 15 サンプル増える）。

use crate::mixer::dsp::Oversample2x;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// チェーンに入れるサチュレーション。
pub(crate) struct SaturateFx {
    /// 歪ませる強さ（`tanh` に入れる前の倍率）。
    k: f32,
    /// `tanh(k)`（[`Effect::update`] で `k` と一緒に求める。毎サンプル求め直さない）。
    tanh_k: f32,
    /// 2 倍のレートで計算するか（`sat_os`）と、その上げ下げ（左右）。
    os: bool,
    over: [Oversample2x; 2],
}

impl SaturateFx {
    pub(crate) const fn new() -> Self {
        SaturateFx {
            k: 1.0,
            tanh_k: 0.761_594_2,
            os: false,
            over: [Oversample2x::NEW; 2],
        }
    }
}

impl Effect for SaturateFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        let sat = p.get(param::SAT);
        if sat > 0.0 {
            self.k = 1.0 + sat / 20.0;
            self.tanh_k = m::tanh(self.k);
            self.os = p.get_hi(param::SAT_OS) > 0.0;
        }
        sat > 0.0
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let (k, tanh_k) = (self.k, self.tanh_k);
        let shape = |v: f32| m::tanh(v * k) / tanh_k;
        if self.os {
            [
                self.over[0].process(x[0], shape),
                self.over[1].process(x[1], shape),
            ]
        } else {
            [shape(x[0]), shape(x[1])]
        }
    }

    fn clear(&mut self) {
        self.over = [Oversample2x::NEW; 2];
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for SaturateFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::SAT),
        crate::mixer::param::id16(param::SAT_OS),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 最初の `tanh_k` が、最初の `k`（1.0）から求めた値とビット単位で同じ（音を変えない）。
    #[test]
    fn initial_tanh_k_matches_k() {
        let fx = SaturateFx::new();
        assert_eq!(m::tanh(fx.k).to_bits(), fx.tanh_k.to_bits());
    }
}
