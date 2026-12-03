//! ディエッサー（`%deess`・`%deess_freq`・`%deess_th`）。耳に刺さる高域（ハイハット・シンバル・
//! 歯擦音のような「シャー」）が大きいときだけ、その帯域を絞る。
//!
//! ## 何のためにあるか
//!
//! EQ で高域を削ると、いつも暗くなる。刺さるのは高域が大きいときだけなので、帯域の大きさを測って
//! その分だけ下げる（コンプを高域だけにかける形）。シンセのリードの高い倍音やスーパーソウの
//! きしみを抑えるのにも使う。
//!
//! ## 形と単位
//!
//! - `deess_freq`：絞る帯域の下限（`cutoff` と同じ 0〜127 の目盛り。既定 100 ≒ 6kHz）。
//! - `deess_th`：しきい値（1〜100、既定 30。`th / 100 × 0.5` の振幅）。高域の包絡がこれを超えた分だけ下げる。
//! - `deess`：効き（0〜100。0 は使わない）。100 でしきい値を超えた分をほぼ全部下げる。
//! - 高域（ハイパスの出力）だけを `1 − g` 倍で引く（`g` は下げる量）。低域は触らない。左右は同じ `g`。
//!
//! ## 守っている約束
//!
//! - `deess` が 0 のあいだは音を 1 サンプルも変えない。一度でも使ったら 0 に戻しても通す（状態を切らない）。
//! - メモリを確保しない。

use crate::mixer::dsp::Svf;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::{dsp::cutoff_hz, param};

const ENV_ATTACK: f32 = 0.0005;
const ENV_RELEASE: f32 = 0.030;

fn coef(secs: f32, sample_rate: f32) -> f32 {
    1.0 - m::exp(-1.0 / (secs.max(1.0e-5) * sample_rate))
}

pub(crate) struct DeessFx {
    hp: [Svf; 2],
    env: f32,
    amount: f32,
    th: f32,
    k_env: [f32; 2],
    on: bool,
}

impl DeessFx {
    pub(crate) fn new() -> Self {
        DeessFx {
            hp: [Svf::default(); 2],
            env: 0.0,
            amount: 0.0,
            th: 0.1,
            k_env: [0.0; 2],
            on: false,
        }
    }
}

impl Effect for DeessFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get_hi(param::DEESS) / 100.0;
        if amount <= 0.0 && !self.on {
            return false;
        }
        self.on = true;
        self.amount = amount;
        self.th = (p.get_hi(param::DEESS_TH) / 100.0 * 0.5).max(1.0e-4);
        let hz = cutoff_hz(p.get_hi(param::DEESS_FREQ));
        for f in &mut self.hp {
            f.set(hz, core::f32::consts::SQRT_2, sample_rate);
        }
        self.k_env = [
            coef(ENV_ATTACK, sample_rate),
            coef(ENV_RELEASE, sample_rate),
        ];
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let h = [self.hp[0].process(x[0]).hp, self.hp[1].process(x[1]).hp];
        let level = h[0].abs().max(h[1].abs());
        let c = if level > self.env {
            self.k_env[0]
        } else {
            self.k_env[1]
        };
        self.env += (level - self.env) * c;
        // しきい値を超えた分の割合だけ高域を下げる
        let over = if self.env > self.th {
            1.0 - self.th / self.env
        } else {
            0.0
        };
        let cut = (over * self.amount).min(1.0);
        [x[0] - h[0] * cut, x[1] - h[1] * cut]
    }

    fn clear(&mut self) {
        for f in &mut self.hp {
            f.clear();
        }
        self.env = 0.0;
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for DeessFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::DEESS),
        crate::mixer::param::id16(param::DEESS_FREQ),
        crate::mixer::param::id16(param::DEESS_TH),
    ];
}
