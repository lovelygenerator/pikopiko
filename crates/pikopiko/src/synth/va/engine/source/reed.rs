//! リードで鳴らす管と自由リード（音色 `@26`）。作りの違う 2 つを `reed_mode` で選ぶ。
//!
//! **何のためか**：バグパイプ・イリアンパイプ・ショームのようなダブルリードの管楽器と、アコーディオン・
//! コンサーティーナ・ハーモニウムのような自由リードの楽器を、発振器の波形ではなく「振動するリードが
//! 息の流れを開け閉めする」仕組みで鳴らす。発振器の波形を重ねた音は、どの音も同じ形の波で鳴るので
//! 妙に均一に聞こえる。ここでは、吹く圧・リードの硬さ・管の共鳴・音の高さによって、開いている時間の
//! 割合や倍音の並びが音ごとに変わり、圧の揺らぎで鳴っている間も少しずつ動く。
//!
//! - **管とリード**（`reed_mode` 0、既定）：リードの振動で開く隙間を、口の圧と管の中の圧の差が押し閉じる
//!   （差が大きいほど閉じている時間が長く、音が鋭くなる）。隙間を通る流れ（ベルヌーイの式で圧の差の
//!   平方根に比べる）が管の遅延線へ入り、管の共鳴が倍音の並びを決め、管の中の圧がまたリードを押し返す。
//!   管の形 `reed_bore`：0 円錐（すべての倍音。チャンター・ショーム・オーボエ）、1 円筒（奇数の倍音が
//!   強い。ドローン・クラリネット風）。
//! - **自由リード**（`reed_mode` 1）：枠の隙間を通り抜けて振れるリード。息を入れると振れ幅が音の高さに
//!   応じた速さで育ち（低い音ほどゆっくり鳴り出す）、リードが隙間を抜けている間だけ流れが通る。管を持たず、
//!   リードの部屋の小さな共鳴（`reed_dark`）を通して出す。
//!
//! どちらも読むのは `reed_press`（吹く圧：大きいほど大きく鋭い）・`reed_stiff`（リードの硬さ：大きいほど
//! 閉じている時間が長く、ざらついた音）・`reed_breath`（流れの乱れの音）・`reed_wobble`（圧と高さの
//! ゆっくりした揺らぎ。袋・ふいご・吹く人の息）・`reed_dark`（管の損失や部屋の共鳴の暗さ）。強さ `v` は
//! 吹く圧を少し変える（強いほど鋭い）。音ごとに吹く圧が少しずつ違う（種の決まった乱数）。
//!
//! **音程**：リードの振動が高さを決める（ここでの「リード」は音の高さで振れる位相を持つ）。管は、その
//! 高さの倍音に共鳴が並ぶ長さにそろえるので、どの高さでも音程は狂わず、自分で別の高さへ跳ばない。
//!
//! **状態の置き場所**：管の遅延線は大きいので、管（`tube.rs`）と同じく、曲の中で `@26` を選ぶトラックに
//! だけ、音源を作るときにヒープへ確保する（[`ReedBank`]）。枠の割り当て（単音・和音・ポリフォニック）も
//! 同じ。`render()` では確保しない。三角関数・指数関数は `m` だけ、乱数は種の決まったもので、同じ曲は
//! 毎回同じ音。

use super::bore::*;
use super::*;
use crate::mixer::fx::drive::DcBlock;

/// 管が表せるいちばん低い音（Hz）。
const REED_MIN_HZ: f32 = 25.0;

/// 係数を決め直す間隔（サンプル）。
const UPDATE: u32 = 32;

/// 息を吹き始める・止めるときの時定数（秒）。
const PRESS_ATTACK: f32 = 0.012;
const PRESS_RELEASE: f32 = 0.04;

/// 管の端の反射の大きさ（1 周の損失）。
const BORE_LOSS: f32 = 0.9;

/// 圧の揺らぎ：ゆっくり動く乱数の速さ（Hz）と、`reed_wobble` 100 のときの圧と高さの深さ。
const WOBBLE_HZ: f32 = 5.0;
const WOBBLE_PRESS: f32 = 0.15;
const WOBBLE_PITCH: f32 = 0.004;

/// 音ごとの吹く圧のばらつき（`reed_wobble` 100 のとき、±この割合）。
const NOTE_SPREAD: f32 = 0.08;

/// 自由リード：負の向きに振れたときの流れの割合（隙間の形の違い。0 なら片側だけ）。
const FREE_ASYM: f32 = 0.35;

/// 出すときの倍率（`%gain` 既定で、ほかの音色とおおよそ同じ大きさになる値）。
const GAIN_BORE: f32 = 1.35;
const GAIN_FREE: f32 = 11.0;

/// 1 つの枠の状態。
#[derive(Clone)]
struct ReedSlot {
    /// 管の遅延線と書く位置。
    bore: Box<[f32]>,
    w: usize,
    /// 管の損失のローパスの直前の値と、直流を除くフィルター。
    lp: f32,
    dc: DcBlock,
    /// リードの位置での管の中の圧（直前のサンプル）。
    bore_p: f32,
    /// 吹く圧（0〜1。吹き始め・止めで動く）。
    press: f32,
    /// リードの振動の位相（0〜1）。
    phase: f32,
    /// 自由リードの振れ幅と、流れの直前の値、流れの直流を除くフィルター、リードの部屋の共鳴。
    swing: f32,
    flow_prev: f32,
    flow_dc: DcBlock,
    chamber: Svf,
    /// ゆっくり動く乱数（圧と高さの揺らぎ）。
    wob: f32,
    noise: Noise,
    /// この音の吹く圧の倍率（強さ `v` と、音ごとのばらつき）。
    note_press: f32,
    /// 係数を決めてからのサンプル数と、決めたか。
    since: u32,
    ready: bool,
    /// 管の遅れ（サンプル）・損失のローパスの係数・管の向き（円錐 1、円筒 -1）。
    bore_delay: f32,
    pole: f32,
    sign: f32,
}

/// 1 トラックのリードの枠（弦・管と同じ数・同じ割り当て）。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct ReedBank {
    mask: usize,
    slots: Box<[ReedSlot]>,
}

/// リードの音色が読むパラメータ。
impl ReadsParams for ReedBank {
    const USES: &'static [usize] = &[
        id16(param::REED_MODE),
        id16(param::REED_BORE),
        id16(param::REED_PRESS),
        id16(param::REED_STIFF),
        id16(param::REED_BREATH),
        id16(param::REED_WOBBLE),
        id16(param::REED_DARK),
    ];
}

impl ReedBank {
    /// サンプルレート `sr` で全部の枠を確保する（遅延線は [`REED_MIN_HZ`] の 1 周期分）。
    pub(in crate::synth::va::engine) fn new(sr: f32) -> Self {
        let len = ((sr / REED_MIN_HZ) as usize + 4).next_power_of_two();
        let slots = (0..PHYS_SLOTS)
            .map(|slot| ReedSlot {
                bore: vec![0.0; len].into_boxed_slice(),
                w: 0,
                lp: 0.0,
                dc: DcBlock::default(),
                bore_p: 0.0,
                press: 0.0,
                phase: 0.0,
                swing: 0.0,
                flow_prev: 0.0,
                flow_dc: DcBlock::default(),
                chamber: Svf::default(),
                wob: 0.0,
                noise: Noise::new(0x4EED_0000 ^ slot as u32),
                note_press: 1.0,
                since: 0,
                ready: false,
                bore_delay: 2.0,
                pole: 0.5,
                sign: 1.0,
            })
            .collect();
        ReedBank {
            mask: len - 1,
            slots,
        }
    }

    /// 全部の枠を止める（遅延線は次に鳴らすときに空にする）。
    pub(in crate::synth::va::engine) fn reset(&mut self) {
        for s in self.slots.iter_mut() {
            s.press = 0.0;
            s.swing = 0.0;
            s.ready = false;
        }
    }

    /// 枠 `slot` で吹き始める。鳴っていない枠（`e.fresh`）なら管とリードを静かな状態から始める。
    /// 吹く圧は強さ `v` と音ごとのばらつきで決める。
    pub(in crate::synth::va::engine) fn start(
        &mut self,
        slot: usize,
        e: &Excite,
        pv: ParamView<'_>,
    ) {
        let Some(s) = self.slots.get_mut(slot) else {
            return;
        };
        if e.fresh {
            s.bore.fill(0.0);
            s.lp = 0.0;
            s.dc = DcBlock::default();
            s.bore_p = 0.0;
            s.press = 0.0;
            s.phase = 0.0;
            s.swing = 0.0;
            s.flow_prev = 0.0;
            s.flow_dc = DcBlock::default();
            s.chamber.clear();
            s.wob = 0.0;
            s.noise = Noise::new(slot_seed(e.seed, slot, 0x4EED));
        }
        // 強さ（0〜15）で吹く圧を 0.85〜1 倍、音ごとに ±`NOTE_SPREAD`（`reed_wobble` に比べて）ずらす
        let vel = 0.85 + 0.15 * f32::from(e.vel.min(15)) / 15.0;
        let spread = s.noise.next() * NOTE_SPREAD * pv.unit(param::REED_WOBBLE);
        s.note_press = vel * (1.0 + spread);
        s.ready = false;
    }

    /// 枠 `slot` の 1 サンプル。`gate` は鍵を押しているか（離せば息を止める）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn sample(
        &mut self,
        slot: usize,
        freq: f32,
        gate: bool,
        pv: ParamView<'_>,
        sr: f32,
    ) -> f32 {
        let mask = self.mask;
        let Some(s) = self.slots.get_mut(slot) else {
            return 0.0;
        };
        let free = pv.raw(param::REED_MODE) == 1;
        if !s.ready || s.since >= UPDATE {
            coefs(s, freq, free, pv, sr, mask);
            s.ready = true;
            s.since = 0;
        }
        s.since += 1;
        // 吹く圧：吹き始めは PRESS_ATTACK、止めると PRESS_RELEASE で動く
        blow(&mut s.press, gate, PRESS_ATTACK, PRESS_RELEASE, sr);
        // ゆっくり動く乱数：一様な乱数を 1 次のローパスでならし、標準偏差がおおよそ 1 になるよう戻す
        let k = core::f32::consts::TAU * WOBBLE_HZ / sr;
        s.wob += (s.noise.next() - s.wob) * k;
        let wob = s.wob * wobble_norm(k);
        let wobble = pv.unit(param::REED_WOBBLE);
        let strength = 0.3 + 0.7 * pv.unit(param::REED_PRESS);
        let pm = strength * s.press * s.note_press * (1.0 + WOBBLE_PRESS * wobble * wob);
        s.phase += freq * (1.0 + WOBBLE_PITCH * wobble * wob) / sr;
        s.phase -= s.phase.floor();
        let stiff = pv.unit(param::REED_STIFF);
        let breath = pv.unit(param::REED_BREATH);
        let n = s.noise.next();
        if free {
            free_reed(s, pm, stiff, breath, n, freq, sr) * GAIN_FREE
        } else {
            beating_reed(s, pm, stiff, breath, n, mask) * GAIN_BORE
        }
    }
}

/// 一様な乱数（-1〜1、標準偏差 1/√3）を係数 `k` の 1 次のローパスに通したときの標準偏差の逆数。
#[inline(always)]
fn wobble_norm(k: f32) -> f32 {
    // ならした後の分散は (1/3)·k/(2−k)
    let var = k / (3.0 * (2.0 - k));
    1.0 / var.max(1e-12).sqrt()
}

/// 管の長さ・損失・自由リードの部屋を決める。
fn coefs(s: &mut ReedSlot, freq: f32, free: bool, pv: ParamView<'_>, sr: f32, mask: usize) {
    let dark = pv.unit(param::REED_DARK);
    if free {
        // リードの部屋の共鳴：暗いほど低い（3.5kHz〜1.5kHz）。鋭さは控えめ
        let hz = (1500.0 + 2000.0 * (1.0 - dark)).min(0.45 * sr);
        s.chamber.set(hz, 1.2, sr);
        return;
    }
    let pole = 0.2 + 0.6 * dark;
    let w0 = core::f32::consts::TAU * freq / sr;
    let lp_delay = lowpass_delay(pole, w0);
    let period = sr / freq;
    // 円錐は 1 周期で戻る（反転しない。すべての倍音に共鳴）。円筒は反転して半周期で戻る（奇数の倍音）
    let conical = pv.raw(param::REED_BORE) == 0;
    let (len, sign) = if conical {
        (period, 1.0)
    } else {
        (period * 0.5, -1.0)
    };
    s.bore_delay = (len - lp_delay).clamp(2.0, (mask - 3) as f32);
    s.pole = pole;
    s.sign = sign;
}

/// 管とリードの 1 サンプル。`pm` は口の圧、`n` は -1〜1 の乱数。
#[inline(always)]
fn beating_reed(s: &mut ReedSlot, pm: f32, stiff: f32, breath: f32, n: f32, mask: usize) -> f32 {
    // リードの開き：振動の山の近くで開き、硬いほど閉じている時間が長い。口と管の圧の差が押し閉じる
    let x = m::cos(core::f32::consts::TAU * s.phase);
    let close = -0.2 + 0.9 * stiff;
    let dp = pm - s.bore_p;
    let open = ((x - close) / (1.0 - close) - 0.5 * dp * stiff).clamp(0.0, 1.0);
    // 隙間を通る流れ（ベルヌーイ）。乱れの音は流れに乗る
    let flow = open * dp.max(0.0).sqrt() * (1.0 + breath * n * 0.5);
    // 管：戻ってきた圧（損失のローパスと向き）に流れを足して送り出す
    let back = read_delay(&s.bore, s.w, s.bore_delay, mask);
    s.lp = (1.0 - s.pole) * back + s.pole * s.lp;
    let p = s.sign * BORE_LOSS * s.lp + flow * 0.5;
    s.bore_p = p;
    let y = s.dc.process(p, DC_POLE);
    s.bore[s.w] = y;
    s.w = (s.w + 1) & mask;
    y
}

/// 自由リードの 1 サンプル。
#[inline(always)]
fn free_reed(
    s: &mut ReedSlot,
    pm: f32,
    stiff: f32,
    breath: f32,
    n: f32,
    freq: f32,
    sr: f32,
) -> f32 {
    // 振れ幅は圧の平方根へ、音の高さに比べた速さで近づく（低い音ほどゆっくり鳴り出す）
    let target = pm.max(0.0).sqrt();
    let rate = (freq / sr * 0.8).min(0.5);
    s.swing += (target - s.swing) * rate;
    let x = s.swing * m::sin(core::f32::consts::TAU * s.phase);
    // リードが枠の隙間を抜けている間だけ流れる（硬いほど隙間が深く、流れる時間が短い）。強く吹くほど
    // 振れ幅に比べて流れる時間が短くなり、鋭い音になる（大きい音ほど明るい楽器の動き）
    let gap = (0.1 + 0.5 * stiff) * target * (0.5 + target);
    let pos = (x - gap).max(0.0);
    let neg = (-x - gap).max(0.0);
    let flow = (pos * pos + FREE_ASYM * neg * neg) * target * (1.0 + breath * n * 0.5);
    // 流れ（直流を除く）と、流れの変化をリードの部屋の共鳴に通した音を混ぜる
    let d = flow - s.flow_prev;
    s.flow_prev = flow;
    let y = s.flow_dc.process(flow, DC_POLE);
    let ring = s.chamber.process(d).bp;
    y + ring * 2.0
}

#[cfg(test)]
mod tests {
    use super::testing::{default_params, power_at};
    use super::*;

    const SR: f32 = 48_000.0;

    fn params(mode: u32, bore: u32) -> [u32; param::COUNT] {
        let mut p = default_params();
        p[usize::from(param::REED_MODE)] = mode;
        p[usize::from(param::REED_BORE)] = bore;
        p
    }

    fn run(p: &[u32; param::COUNT], f: f32, secs: f32) -> Vec<f32> {
        let mut b = ReedBank::new(SR);
        let e = Excite {
            freq: f,
            vel: 12,
            fresh: true,
            seed: 1,
        };
        b.start(0, &e, ParamView::of::<ReedBank>(p));
        (0..(secs * SR) as usize)
            .map(|_| b.sample(0, f, true, ParamView::of::<ReedBank>(p), SR))
            .collect()
    }

    /// どの作りも C3〜C6 で鳴り、音の高さ（と倍音）が、少しずれた高さより大きい（音程が狂わない）。
    #[test]
    fn every_mode_sounds_in_tune() {
        for (mode, bore) in [(0u32, 0u32), (0, 1), (1, 0)] {
            let p = params(mode, bore);
            for f in [130.81f32, 261.63, 523.25, 1046.5] {
                let out = run(&p, f, 0.6);
                let seg = &out[12_000..];
                let peak = seg.iter().fold(0.0f32, |a, v| a.max(v.abs()));
                assert!(
                    peak > 0.05 && peak < 2.0,
                    "作り {mode}/{bore} {f}Hz：最大 {peak}"
                );
                let at = power_at(seg, SR, f);
                let off = power_at(seg, SR, f * 1.03);
                assert!(at > off * 10.0, "作り {mode}/{bore} {f}Hz：{at} {off}");
            }
        }
    }

    /// 円筒の管は、円錐の管より偶数の倍音（2 倍）が弱い。
    #[test]
    fn cylinder_weakens_even_partials() {
        let f = 220.0;
        let ratio = |bore| {
            let out = run(&params(0, bore), f, 0.6);
            power_at(&out[12_000..], SR, 2.0 * f) / power_at(&out[12_000..], SR, f)
        };
        let (cone, cyl) = (ratio(0), ratio(1));
        assert!(cyl < cone * 0.1, "円錐 {cone} 円筒 {cyl}");
    }

    /// 吹く圧を上げると、高い倍音が強くなる（音ごとに倍音の並びが変わる仕組み）。
    #[test]
    fn pressure_brightens() {
        let f = 330.0;
        for (mode, bore) in [(0u32, 0u32), (1, 0)] {
            let bright = |press| {
                let mut p = params(mode, bore);
                p[usize::from(param::REED_PRESS)] = press;
                let out = run(&p, f, 0.6);
                let seg = &out[12_000..];
                let hi: f64 = (5..10).map(|k| power_at(seg, SR, f * k as f32)).sum();
                hi / power_at(seg, SR, f)
            };
            assert!(bright(100) > bright(20), "作り {mode}");
        }
    }
}
