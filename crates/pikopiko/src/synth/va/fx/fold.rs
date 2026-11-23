//! ウェーブフォルダー（`%fold`・`%fold_sym`）。波形が上限を超えたぶんを折り返して、
//! 倍音を足す。歪み（`%tdrive`）は頭を潰す方向だが、こちらは折り返すので倍音の出方が違い、
//! ダブステップ・ニューロの低音やウェストコースト系のリードに向く。
//!
//! しくみ：入力を `1 + 強さ × 7` 倍してから、正弦で折り返す（`sin(π/2 × g × (x + 偏り))`）。
//! `%fold_sym` は入力に直流の偏りを足してから折り返し（偶数次の倍音が出る）、出力の直流は
//! ハイパスで取り除く。折り返しでエイリアスが出るので、1 サンプル前との中点も同じ関数に通して
//! 平均する（軽い 2 倍のオーバーサンプリング。完全な帯域制限ではない）。
//!
//! 約束：`%fold` が 0 のあいだは何もせず、音を 1 サンプルも変えない。メモリを確保しない。
//! 三角関数は `m`（`libm`）だけ。

use crate::synth::va::engine::param;
use crate::synth::va::fx::{Effect, Params};
use crate::synth::va::m;

/// 入力にかける倍率の最大（強さ 100 のとき `1 + MAX_GAIN`）。
const MAX_GAIN: f32 = 7.0;
/// 非対称の偏りの最大（入力の振幅に対する割合）。
const MAX_BIAS: f32 = 0.5;
/// 出力の直流を取り除くハイパスの係数（1 に近いほど低い周波数まで通す）。
const DC_R: f32 = 0.995;

/// チェーンに入れるウェーブフォルダー。
pub(crate) struct FoldFx {
    gain: f32,
    bias: f32,
    prev: [f32; 2],
    dc_x: [f32; 2],
    dc_y: [f32; 2],
    on: bool,
}

impl FoldFx {
    pub(crate) fn new() -> Self {
        FoldFx {
            gain: 1.0,
            bias: 0.0,
            prev: [0.0; 2],
            dc_x: [0.0; 2],
            dc_y: [0.0; 2],
            on: false,
        }
    }

    /// 折り返しの関数（`x` は入力の 1 サンプル）。
    fn fold(&self, x: f32) -> f32 {
        m::sin(core::f32::consts::FRAC_PI_2 * self.gain * (x + self.bias))
    }
}

impl Effect for FoldFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        let amount = p.get(param::FOLD) / 100.0;
        if amount <= 0.0 {
            if self.on {
                self.clear();
            }
            return false;
        }
        self.on = true;
        self.gain = 1.0 + amount * MAX_GAIN;
        self.bias = p.get(param::FOLD_SYM) / 100.0 * MAX_BIAS;
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let mut out = [0.0; 2];
        for side in 0..2 {
            let mid = 0.5 * (self.prev[side] + x[side]);
            let folded = 0.5 * (self.fold(mid) + self.fold(x[side]));
            self.prev[side] = x[side];
            // 直流を取り除く（偏りを足したときに出る）
            let y = folded - self.dc_x[side] + DC_R * self.dc_y[side];
            self.dc_x[side] = folded;
            self.dc_y[side] = y;
            out[side] = y;
        }
        out
    }

    fn clear(&mut self) {
        self.prev = [0.0; 2];
        self.dc_x = [0.0; 2];
        self.dc_y = [0.0; 2];
        self.on = false;
    }
}
