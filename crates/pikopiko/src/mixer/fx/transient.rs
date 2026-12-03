//! トランジェントシェイパー（`%ts_atk`・`%ts_sus`）。音の立ち上がり（アタック）と
//! 余韻（サステイン）を別々に強める・弱める。コンプでは「立ち上がりだけ強める」ができないので、
//! ドラムやプラックの芯を整えるために置く。
//!
//! しくみ：速い包絡（約 3ms で追う）と遅い包絡（約 40ms で追う、どちらも波形の山をならした値）の比を見る。速い方が大きければ
//! 立ち上がりの最中、遅い方が大きければ余韻の最中とみなし、その区間の音量だけを `%ts_atk`・
//! `%ts_sus` で上下する。左右は同じ利得（左右の大きい方で測る）でかけるので、定位は動かない。
//!
//! 目盛り：`%ts_atk`・`%ts_sus` は 0〜200 で、100 が「何もしない」（0 で最大に弱める、200 で最大に強める）。
//! どちらも 100 のあいだは音を 1 サンプルも変えない（`update` が `false` を返す）。
//!
//! 約束：メモリを確保しない。包絡は `m`（`libm`）だけで求める。`clear` で状態を戻す。

use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// 包絡の追いかけの時定数（秒）。まず波形の山を拾う検出器（`PEAK_*`）で細かい揺れをならし、
/// その出力を速い・遅い 2 本の一次ローパス（上がりも下がりも同じ時定数）で追う。
/// 山の拾い方を 2 本で変えると、定常音でも「速い方が常に大きい」と誤って判断してしまう。
const PEAK_ATTACK: f32 = 0.0005;
const PEAK_RELEASE: f32 = 0.010;
const FAST_TIME: f32 = 0.003;
const SLOW_TIME: f32 = 0.040;
/// 比がこの値を超える分は効かせない（急な立ち上がりで利得が暴れないように）。
const MAX_RATIO_EXCESS: f32 = 3.0;
/// 利得を変える強さの最大（`%ts_*` が両端のときの倍率の係数）。
const GAIN_SCALE: f32 = 0.5;
/// 利得の範囲。
const GAIN_MIN: f32 = 0.1;
const GAIN_MAX: f32 = 4.0;
/// 0 割りを避ける小さな値。
const EPS: f32 = 1.0e-6;

/// チェーンに入れるトランジェントシェイパー。
pub(crate) struct TransientFx {
    peak: f32,
    fast: f32,
    slow: f32,
    attack: f32,
    sustain: f32,
    k_peak: [f32; 2],
    k_fast: f32,
    k_slow: f32,
    on: bool,
}

impl TransientFx {
    pub(crate) fn new() -> Self {
        TransientFx {
            peak: 0.0,
            fast: 0.0,
            slow: 0.0,
            attack: 0.0,
            sustain: 0.0,
            k_peak: [0.0; 2],
            k_fast: 0.0,
            k_slow: 0.0,
            on: false,
        }
    }
}

/// 時定数（秒）から、1 サンプルあたりの追いかけの係数を求める。
fn coef(secs: f32, sample_rate: f32) -> f32 {
    1.0 - m::exp(-1.0 / (secs.max(1.0e-5) * sample_rate))
}

impl Effect for TransientFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let atk = p.get(param::TS_ATK);
        let sus = p.get(param::TS_SUS);
        let neutral = atk == 100.0 && sus == 100.0;
        if neutral && !self.on {
            return false;
        }
        // 一度でも使ったら、100 に戻しても利得 1 で通す（状態を急に切らない）
        self.on = true;
        self.attack = (atk - 100.0) / 100.0;
        self.sustain = (sus - 100.0) / 100.0;
        self.k_peak = [
            coef(PEAK_ATTACK, sample_rate),
            coef(PEAK_RELEASE, sample_rate),
        ];
        self.k_fast = coef(FAST_TIME, sample_rate);
        self.k_slow = coef(SLOW_TIME, sample_rate);
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let level = x[0].abs().max(x[1].abs());
        let c = if level > self.peak {
            self.k_peak[0]
        } else {
            self.k_peak[1]
        };
        self.peak += (level - self.peak) * c;
        self.fast += (self.peak - self.fast) * self.k_fast;
        self.slow += (self.peak - self.slow) * self.k_slow;
        let ratio = self.fast / (self.slow + EPS);
        let gain = if ratio > 1.0 {
            // 立ち上がりの最中
            1.0 + self.attack * (ratio - 1.0).min(MAX_RATIO_EXCESS) * GAIN_SCALE
        } else {
            // 余韻の最中（遅い包絡が速い包絡より大きい）
            let falling = (self.slow / (self.fast + EPS) - 1.0).min(MAX_RATIO_EXCESS);
            1.0 + self.sustain * falling * GAIN_SCALE
        }
        .clamp(GAIN_MIN, GAIN_MAX);
        [x[0] * gain, x[1] * gain]
    }

    fn clear(&mut self) {
        self.peak = 0.0;
        self.fast = 0.0;
        self.slow = 0.0;
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for TransientFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::TS_ATK),
        crate::mixer::param::id8(param::TS_SUS),
    ];
}
