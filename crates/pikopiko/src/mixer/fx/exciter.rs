//! エキサイター（`%exc`・`%exc_freq`）。高域を歪ませて作った倍音を足し、音に艶と抜けを出す。
//!
//! ## 何のためにあるか
//!
//! EQ で高域を持ち上げると、元の音にない成分は増えない。エキサイターは高域だけを取り出して
//! 歪ませ（新しい倍音を作り）、元の音に足す。こもったシンセ・ベースの上の帯域に、きらめきを足せる。
//!
//! ## 形と単位
//!
//! - `exc_freq`：倍音を作る帯域の下限（`cutoff` と同じ 0〜127 の目盛り。既定 90 ≒ 2.7kHz）。
//! - `exc`：足す量（0〜100。0 は使わない）。
//! - ハイパスの出力を `soft`（有理式の丸め）で歪ませ、もう一度ハイパスで低い成分（直流・歪みの低い偶数次）を
//!   落としてから、量を掛けて足す。元の音は変えない。左右は別々にかける。
//!
//! ## 守っている約束
//!
//! - `exc` が 0 のあいだは音を 1 サンプルも変えない。一度でも使ったら 0 に戻しても通す。
//! - 四則演算とフィルターだけで、メモリを確保しない。

use crate::mixer::dsp::Svf;
use crate::mixer::fx::{Effect, Params, Quiet, SilenceGate};
use crate::mixer::{dsp::cutoff_hz, param};

/// 歪ませる前の増幅。大きいほど倍音が増える。
const DRIVE: f32 = 6.0;
/// 足す量の最大（`exc` 100 のとき）。
const MAX_MIX: f32 = 0.6;

/// 有理式の丸め（`tanh` もどき。四則演算だけ）。
fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

pub(crate) struct ExciterFx {
    hp_in: [Svf; 2],
    hp_out: [Svf; 2],
    amount: f32,
    on: bool,
    silence: SilenceGate,
}

impl ExciterFx {
    pub(crate) fn new() -> Self {
        ExciterFx {
            hp_in: [Svf::default(); 2],
            hp_out: [Svf::default(); 2],
            amount: 0.0,
            on: false,
            silence: SilenceGate::default(),
        }
    }
}

impl Effect for ExciterFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get_hi(param::EXC) / 100.0;
        if amount <= 0.0 && !self.on {
            return false;
        }
        self.on = true;
        self.amount = amount * MAX_MIX;
        let hz = cutoff_hz(p.get_hi(param::EXC_FREQ));
        for f in self.hp_in.iter_mut().chain(&mut self.hp_out) {
            f.set(hz, core::f32::consts::SQRT_2, sample_rate);
        }
        true
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        match self.silence.tick(x, sample_rate) {
            Quiet::Skip => return x,
            Quiet::Flush => {
                for f in self.hp_in.iter_mut().chain(&mut self.hp_out) {
                    f.clear();
                }
                return x;
            }
            Quiet::Run => {}
        }
        let mut out = x;
        for (c, o) in out.iter_mut().enumerate() {
            let band = self.hp_in[c].process(x[c]).hp;
            let harmonics = self.hp_out[c].process(soft(band * DRIVE)).hp;
            *o += harmonics * self.amount;
        }
        out
    }

    fn clear(&mut self) {
        for f in self.hp_in.iter_mut().chain(&mut self.hp_out) {
            f.clear();
        }
        self.on = false;
        self.silence.reset();
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for ExciterFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::EXC),
        crate::mixer::param::id16(param::EXC_FREQ),
    ];
}
