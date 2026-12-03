//! レコードのクラックル（マスター `%mst_crk`）。入力に関係なく、まばらな粒（プチッ）を足す。
//!
//! 入力が無音でも鳴らすので、トラックではなくマスターのチェーンに置く。粒は短く減衰するパルスで、
//! 小さい粒は高域だけ（1 次のハイパス）、大きい粒（ポップ）は低域を含めて長く減衰する。
//!
//! 守っている約束：
//! - `%mst_crk` が 0 のあいだは何もせず、音を 1 サンプルも変えない。
//! - 粒の出方は、シード固定のノイズ（`dsp::Noise`、曲の頭の `clear` でシードに戻る）だけで決まり、
//!   波形は `m`（`libm`）の指数関数だけで作る。どの環境でも同じ音になる。
//! - 確保しない。左右は粒の大きさを別々の乱数で少しずらす（向きは同じ）。
//!
//! 目盛り：`%mst_crk`（0〜100）は粒の多さで、1 秒あたりの粒の数の目安は 50 で 10、100 で 40（その間は
//! 直線）。`%mst_crk_lvl`（0〜100）は粒の大きさ、`%mst_crk_big`（0〜100）は大きい粒の割合（%）。

use crate::mixer::dsp::Noise;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

const SEED: u32 = 0xC12A_C71E;
/// 小さい粒・大きい粒の減衰の時定数（秒）。
const SMALL_TAU: f32 = 0.0015;
const BIG_TAU: f32 = 0.008;
/// 小さい粒の高域だけを残すハイパスの高さ（Hz）。
const HP_HZ: f32 = 1_500.0;
/// 粒の大きさの最大（`%mst_crk_lvl` が 100 のとき）。
const AMP_MAX: f32 = 0.15;

/// チェーンに入れるクラックル。
pub(crate) struct CrackleFx {
    noise: Noise,
    /// 粒の波形の高さ（小さい粒・大きい粒、左右）。
    small: [f32; 2],
    big: [f32; 2],
    /// 小さい粒のハイパス用のローパスの状態。
    lp: [f32; 2],
    /// 1 サンプルあたりに粒が出る確率。
    rate: f32,
    level: f32,
    big_share: f32,
    small_decay: f32,
    big_decay: f32,
    hp_coef: f32,
}

impl CrackleFx {
    pub(crate) const fn new() -> Self {
        CrackleFx {
            noise: Noise::new(SEED),
            small: [0.0; 2],
            big: [0.0; 2],
            lp: [0.0; 2],
            rate: 0.0,
            level: 0.0,
            big_share: 0.0,
            small_decay: 0.0,
            big_decay: 0.0,
            hp_coef: 0.0,
        }
    }

    /// 0〜1 の一様な乱数。
    fn unit(&mut self) -> f32 {
        (self.noise.next() + 1.0) * 0.5
    }
}

impl Effect for CrackleFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let crk = p.get(param::MST_CRK);
        if crk <= 0.0 {
            return false;
        }
        let per_sec = if crk <= 50.0 {
            crk / 5.0
        } else {
            10.0 + (crk - 50.0) * 0.6
        };
        self.rate = per_sec / sample_rate;
        self.level = p.get(param::MST_CRK_LVL) / 100.0 * AMP_MAX;
        self.big_share = p.get(param::MST_CRK_BIG) / 100.0;
        self.small_decay = m::exp(-1.0 / (SMALL_TAU * sample_rate));
        self.big_decay = m::exp(-1.0 / (BIG_TAU * sample_rate));
        self.hp_coef = 1.0 - m::exp(-core::f32::consts::TAU * HP_HZ / sample_rate);
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        if self.unit() < self.rate {
            let sign = if self.noise.next() < 0.0 { -1.0 } else { 1.0 };
            let size = 0.3 + 0.7 * self.unit();
            let is_big = self.unit() < self.big_share;
            for side in 0..2 {
                let a = sign * self.level * size * (0.7 + 0.3 * self.unit());
                if is_big {
                    self.big[side] += a * 3.0;
                } else {
                    self.small[side] += a;
                }
            }
        }
        let mut out = x;
        for (side, o) in out.iter_mut().enumerate() {
            self.small[side] *= self.small_decay;
            self.big[side] *= self.big_decay;
            // 小さい粒は高域だけ（ハイパス = 元の値 − ローパス）
            self.lp[side] += (self.small[side] - self.lp[side]) * self.hp_coef;
            *o += (self.small[side] - self.lp[side]) + self.big[side];
        }
        out
    }

    fn clear(&mut self) {
        *self = Self::new();
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for CrackleFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::MST_CRK),
        crate::mixer::param::id8(param::MST_CRK_LVL),
        crate::mixer::param::id8(param::MST_CRK_BIG),
    ];
}
