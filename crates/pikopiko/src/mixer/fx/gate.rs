//! ノイズゲート（`%gate_th`・`%gate_rel`・`%gate_hold`）。音が小さくなったら閉じて、余韻や雑音を切る。
//!
//! ## 何のためにあるか
//!
//! 歪ませた音やリバーブ前のトラックは、鳴り終わりの小さな残りが耳につく。しきい値より小さい間だけ
//! 音量を絞って、ぶつっと切らずに（`gate_rel` かけて）閉じる。ゲートリバーブのような短く切る音にも使う。
//!
//! ## 形と単位
//!
//! - `gate_th`：しきい値（0〜100。0 は使わない）。左右の大きいほうの包絡が `gate_th / 100 × 0.3`（振幅）より
//!   小さくなると閉じる。包絡は上がりが速く（約 1ms）、下がりが遅い（約 20ms）ので、波の谷では閉じない。
//! - `gate_rel`：閉じる速さ（10ms 単位、1〜100）。開くのは約 1ms で速い。
//! - `gate_hold`：ホールド（10ms 単位、0〜100。既定 0）。包絡がしきい値を下回っても、この時間だけ開いたままにしてから
//!   閉じ始める。短く途切れる音（刻み）でゲートがばたつくのを防ぐ。しきい値を上回るたびに数え直す。
//! - 左右は同じ利得でかける（定位を動かさない）。
//!
//! ## 守っている約束
//!
//! - `gate_hold` が 0 のときは、ホールドのない従来と 1 サンプルも違わない。
//! - `gate_th` が 0 のあいだは音を 1 サンプルも変えない。一度でも使ったら、0 に戻しても利得 1 へ戻るまで通す。
//! - メモリを確保しない。時定数は `m`（`libm`）だけで求める。

use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// しきい値 100 のときの振幅。
const TH_MAX: f32 = 0.3;
/// 包絡の上がり・下がりの時定数（秒）と、開く速さ（秒）。
const ENV_ATTACK: f32 = 0.001;
const ENV_RELEASE: f32 = 0.020;
const OPEN_SECS: f32 = 0.001;

fn coef(secs: f32, sample_rate: f32) -> f32 {
    1.0 - m::exp(-1.0 / (secs.max(1.0e-5) * sample_rate))
}

pub(crate) struct GateFx {
    env: f32,
    gain: f32,
    th: f32,
    k_env: [f32; 2],
    k_open: f32,
    k_close: f32,
    /// ホールドのサンプル数と、残り。
    hold: u32,
    hold_left: u32,
    on: bool,
}

impl GateFx {
    pub(crate) fn new() -> Self {
        GateFx {
            env: 0.0,
            gain: 1.0,
            th: 0.0,
            k_env: [0.0; 2],
            k_open: 0.0,
            k_close: 0.0,
            hold: 0,
            hold_left: 0,
            on: false,
        }
    }
}

impl Effect for GateFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let th = p.get_hi(param::GATE_TH) / 100.0 * TH_MAX;
        if th <= 0.0 && !self.on {
            return false;
        }
        self.on = true;
        self.th = th;
        self.k_env = [
            coef(ENV_ATTACK, sample_rate),
            coef(ENV_RELEASE, sample_rate),
        ];
        self.k_open = coef(OPEN_SECS, sample_rate);
        self.k_close = coef(p.get_hi(param::GATE_REL) * 0.01, sample_rate);
        self.hold = (p.get_hi(param::GATE_HOLD) * 0.01 * sample_rate) as u32;
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let level = x[0].abs().max(x[1].abs());
        let c = if level > self.env {
            self.k_env[0]
        } else {
            self.k_env[1]
        };
        self.env += (level - self.env) * c;
        let target = if self.env >= self.th {
            self.hold_left = self.hold;
            1.0
        } else if self.hold_left > 0 {
            self.hold_left -= 1;
            1.0
        } else {
            0.0
        };
        let k = if target > self.gain {
            self.k_open
        } else {
            self.k_close
        };
        self.gain += (target - self.gain) * k;
        [x[0] * self.gain, x[1] * self.gain]
    }

    fn clear(&mut self) {
        self.env = 0.0;
        self.gain = 1.0;
        self.hold_left = 0;
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for GateFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::GATE_TH),
        crate::mixer::param::id16(param::GATE_REL),
        crate::mixer::param::id16(param::GATE_HOLD),
    ];
}
