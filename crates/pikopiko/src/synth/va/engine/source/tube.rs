//! ノイズ（息）で鳴らす管（音色 `@18`）。作りの違う 2 つを `tube_mode` で選ぶ。
//!
//! **何のためか**：フルート・尺八風の管の音と、砂や風のようにざらついた共鳴音を、発振器の波形ではなく
//! 「息が管の中で共鳴する」仕組みで鳴らす。
//!
//! - **管とジェット**（`tube_mode` 1、既定）：管の遅延線と、歌口で息の流れ（ジェット）が管の音に
//!   揺さぶられる遅れと 3 次の非線形（物理モデルのフルートの古典的な作り）。息の流れが管の中で自分で
//!   振動を続けるので、安定した音の芯に息の音が乗る。フルート・尺八向け。読むのは `tube_breath`
//!   （息の音の量）・`tube_blow`（吹く強さ）・`tube_jet`（ジェットの長さの割合。大きいと高い音域へ跳ぶ）・
//!   `tube_dark`（管の出口の反射の暗さ）。
//! - **共鳴の束**（`tube_mode` 0）：息のノイズを、音の高さの倍音に並べた鋭い共鳴（2 次のレゾネーター、
//!   最大 [`BANK_MAX`] 本）に通す。自分で振動を続ける仕組みがないので、決まった高さの芯はなく、倍音の
//!   周りに集まったノイズの音になる（砂や風のような共鳴音向け。フルートには向かない）。読むのは
//!   `tube_q`（鋭さ）・`tube_odd`（奇数の倍音だけ）・`tube_air`（共鳴を通らない空気の音の量）。
//!
//! それぞれの作りは自分のパラメータだけを読む（もう一方のパラメータを書いても音は変わらない）。鍵を
//! 離すと息を止める。
//!
//! **状態の置き場所**：案 b の遅延線は大きいので、弦（`waveguide.rs`）と同じく、曲の中で `@18` を選ぶ
//! トラックにだけ、音源を作るときにヒープへ確保する（[`TubeBank`]）。枠の割り当て（単音・和音・
//! ポリフォニック）も弦と同じ。`render()` では確保しない。三角関数・指数関数は `m` だけ、ノイズは
//! 種の決まった乱数で、同じ曲は毎回同じ音。

use super::bore::*;
use super::*;
use crate::mixer::fx::drive::DcBlock;

/// 案 a の共鳴の本数の上限。
pub(in crate::synth::va::engine) const BANK_MAX: usize = 12;

/// 案 b の管が表せるいちばん低い音（Hz）。
const TUBE_MIN_HZ: f32 = 25.0;

/// 息を吹き始める・止めるときの時定数（秒）。
const BREATH_ATTACK: f32 = 0.03;
const BREATH_RELEASE: f32 = 0.05;

/// 案 b の定数（物理モデルのフルートでよく使われる値）：ジェットの戻り、管の端の反射（反射の
/// ローパスの係数は `tube_dark` で 0.45〜0.85）。
const JET_REFLECTION: f32 = 0.5;
const END_REFLECTION: f32 = 0.5;

/// 案 b の息：吹く圧をノイズで揺らす深さ（`tube_breath` 100 のとき）と、歌口から漏れる息の音の量。
/// 本物のフルートの、安定した音の芯に息の音が乗った混ざり方になるよう、聴いて測って決めた。
const BREATH_MOD: f32 = 0.6;
const BREATH_LEAK: f32 = 0.03;

/// 案 b が書いた高さで鳴る範囲：音の高さ（48kHz のときの Hz）ごとの、反射のローパスの係数の下限と上限。
///
/// 反射が明るすぎる低い音では管の高い共鳴（約 1.5 倍・3.5 倍の高さ）が、暗すぎる高い音では息の雑音だけが残り、
/// 書いた高さが鳴らない。`tube_dark` は 1 サンプルあたりの暗さなので、音の高さでこの範囲が動く。音色集の笛の
/// 値で半音ごとに鳴らし、どの笛も書いた高さで鳴る範囲を測って決めた。間は対数の高さで直線につなぐ。
const SPEAKS: [(f32, f32, f32); 12] = [
    (131.0, 0.935, 0.95),
    (165.0, 0.905, 0.92),
    (208.0, 0.87, 0.90),
    (262.0, 0.81, 0.88),
    (330.0, 0.78, 0.87),
    (415.0, 0.72, 0.86),
    (523.0, 0.64, 0.84),
    (831.0, 0.60, 0.82),
    (1046.0, 0.60, 0.79),
    (1318.0, 0.58, 0.72),
    (1661.0, 0.56, 0.67),
    (2093.0, 0.50, 0.60),
];

/// 案 b で低い音を吹く強さの上限と、ジェットの割合の下限。低い音は強く吹くほど、ジェットが短いほど上の音域へ
/// 裏返るので、本物の笛と同じく弱めに、唇を歌口から離して吹く。[`LOW_HZ`] より下ではこの値、[`HIGH_HZ`] より上では
/// 制限しない。弱すぎる（約 0.55 以下）と、いちばん低い音が鳴り出さずに息の音だけになる。
const LOW_BLOW: f32 = 0.70;
const LOW_JET: f32 = 0.42;
const LOW_HZ: f32 = 450.0;
const HIGH_HZ: f32 = 700.0;

/// 出すときの倍率（`%gain` 既定で、ほかの音色とおおよそ同じ大きさになる値）。
const GAIN_A: f32 = 3.2;
const GAIN_B: f32 = 1.2;

/// 2 次のレゾネーター（零点を ±1 に置き、中心の周波数で大きさがほぼ 1）。
#[derive(Clone, Copy, Default)]
struct Reso {
    a1: f32,
    a2: f32,
    b0: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Reso {
    fn set(&mut self, hz: f32, q: f32, sr: f32) {
        let w = core::f32::consts::TAU * hz / sr;
        let r = m::exp(-core::f32::consts::PI * (hz / q) / sr);
        self.a1 = 2.0 * r * m::cos(w);
        self.a2 = r * r;
        self.b0 = (1.0 - r * r) * 0.5;
    }

    #[inline(always)]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * (x - self.x2) + self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = if y.abs() < 1e-20 { 0.0 } else { y };
        self.y1
    }
}

/// 1 本の管の状態。
#[derive(Clone)]
struct TubeSlot {
    /// 案 b：管とジェットの遅延線。
    bore: Box<[f32]>,
    jet: Box<[f32]>,
    w: usize,
    /// 案 b：反射のローパスの直前の値と、直流を除くフィルター。
    lp: f32,
    dc: DcBlock,
    /// 案 a：共鳴の束と、使う本数・それぞれの大きさ。
    bank: [Reso; BANK_MAX],
    amp: [f32; BANK_MAX],
    count: usize,
    /// 息の強さ（0〜1。吹き始め・止めで動く）。
    breath: f32,
    noise: Noise,
    /// 係数を決めてからのサンプル数と、決めたか。
    since: u32,
    ready: bool,
    /// 案 a の共鳴を並べたときの周波数・鋭さ・奇数だけか（変わらなければ並べ直さない。共鳴ごとに
    /// 三角関数・指数関数を呼ぶため）。
    bank_key: (f32, u32, u32),
    /// 案 b：今の管・ジェットの遅れ（サンプル）と、反射のローパスの係数。
    bore_delay: f32,
    jet_delay: f32,
    pole: f32,
    /// 案 b：裏返らないように抑えた吹く強さ（0〜1）。
    blow: f32,
}

/// 1 トラックの管の枠（弦と同じ数・同じ割り当て）。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct TubeBank {
    mask: usize,
    slots: Box<[TubeSlot]>,
}

/// 係数を決め直す間隔（サンプル）。
const UPDATE: u32 = 32;

/// ノイズで鳴らす管が読むパラメータ。
impl ReadsParams for TubeBank {
    const USES: &'static [usize] = &[
        id16(param::TUBE_MODE),
        id16(param::TUBE_BREATH),
        id16(param::TUBE_Q),
        id16(param::TUBE_ODD),
        id16(param::TUBE_JET),
        id16(param::TUBE_BLOW),
        id16(param::TUBE_AIR),
        id16(param::TUBE_DARK),
    ];
}

impl TubeBank {
    /// サンプルレート `sr` で全部の枠を確保する（案 b の遅延線は [`TUBE_MIN_HZ`] の 1 周期分）。
    pub(in crate::synth::va::engine) fn new(sr: f32) -> Self {
        let len = ((sr / TUBE_MIN_HZ) as usize + 4).next_power_of_two();
        let slots = (0..PHYS_SLOTS)
            .map(|slot| TubeSlot {
                bore: vec![0.0; len].into_boxed_slice(),
                jet: vec![0.0; len].into_boxed_slice(),
                w: 0,
                lp: 0.0,
                dc: DcBlock::default(),
                bank: [Reso::default(); BANK_MAX],
                amp: [0.0; BANK_MAX],
                count: 0,
                breath: 0.0,
                noise: Noise::new(0x7B0E_0000 ^ slot as u32),
                since: 0,
                ready: false,
                bank_key: (0.0, u32::MAX, 0),
                bore_delay: 2.0,
                jet_delay: 1.0,
                pole: 0.7,
                blow: 0.6,
            })
            .collect();
        TubeBank {
            mask: len - 1,
            slots,
        }
    }

    /// 全部の管を止める（遅延線は次に鳴らすときに空にする）。
    pub(in crate::synth::va::engine) fn reset(&mut self) {
        for s in self.slots.iter_mut() {
            s.breath = 0.0;
            s.ready = false;
        }
    }

    /// 枠 `slot` で吹き始める。`fresh` なら（鳴っていない管から）遅延線と共鳴を空にする。
    pub(in crate::synth::va::engine) fn start(&mut self, slot: usize, fresh: bool, seed: u32) {
        let Some(s) = self.slots.get_mut(slot) else {
            return;
        };
        if fresh {
            s.bore.fill(0.0);
            s.jet.fill(0.0);
            s.lp = 0.0;
            s.dc = DcBlock::default();
            s.bank = [Reso::default(); BANK_MAX];
            s.breath = 0.0;
            s.noise = Noise::new(slot_seed(seed, slot, 0x7B0E));
        }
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
        let mode_b = pv.raw(param::TUBE_MODE) == 1;
        if !s.ready || s.since >= UPDATE {
            if mode_b {
                coefs_b(s, freq, pv, sr, mask);
            } else {
                coefs_a(s, freq, pv, sr);
            }
            s.ready = true;
            s.since = 0;
        }
        s.since += 1;
        // 息の強さ：吹き始めは BREATH_ATTACK、止めると BREATH_RELEASE で動く
        blow(&mut s.breath, gate, BREATH_ATTACK, BREATH_RELEASE, sr);
        let n = s.noise.next();
        if mode_b {
            let breath_noise = pv.unit(param::TUBE_BREATH);
            sample_b(s, n, breath_noise, mask) * GAIN_B
        } else {
            // 案 a：息のノイズを共鳴の束に通す（大きさは `coefs_a` でそろえてある）
            let x = n * s.breath;
            let mut y = 0.0;
            for (r, &a) in s.bank[..s.count].iter_mut().zip(&s.amp[..s.count]) {
                y += r.process(x) * a;
            }
            // 共鳴を通らない空気の音（`tube_air`）を足す
            let air = pv.unit(param::TUBE_AIR);
            (y + x * air * 0.08) * GAIN_A
        }
    }
}

/// 案 a の鋭さ：`tube_q` 0〜100 を Q 8〜400 に（対数）。
fn q_of(pv: ParamView<'_>) -> f32 {
    let q = pv.unit(param::TUBE_Q);
    8.0 * m::exp(q * m::ln(50.0))
}

/// 案 a：音の高さの倍音に共鳴を並べる（奇数だけ、または全部。サンプルレートの 0.45 倍まで）。
/// 大きさは倍音の番号の逆数（柔らかい管の音）に、共鳴の帯域の幅で決まる倍率を掛けて、鋭さと音の高さを
/// 変えても音量がおおよそ同じ。
fn coefs_a(s: &mut TubeSlot, freq: f32, pv: ParamView<'_>, sr: f32) {
    let key = (freq, pv.raw(param::TUBE_Q), pv.raw(param::TUBE_ODD));
    if s.bank_key == key {
        return;
    }
    s.bank_key = key;
    let q = q_of(pv);
    let odd = pv.raw(param::TUBE_ODD) > 0;
    let mut count = 0;
    let mut k = 1u32;
    while count < BANK_MAX {
        let hz = freq * k as f32;
        if hz > 0.45 * sr {
            break;
        }
        s.bank[count].set(hz, q, sr);
        // 共鳴を通るノイズの強さは帯域の幅（hz / q）に比べて決まるので、√(q · 440 / hz) を掛けて
        // 鋭さと音の高さによらずそろえ、倍音の番号の逆数で柔らかくする
        s.amp[count] = m::exp(0.5 * m::ln(q * 440.0 / hz)) / k as f32;
        count += 1;
        k += if odd { 2 } else { 1 };
    }
    s.count = count;
}

/// 音の高さ `hz`（48kHz のときの Hz）で書いた高さが鳴る、反射のローパスの係数の下限と上限（[`SPEAKS`]）。
fn speaking_poles(hz: f32) -> (f32, f32) {
    let (first, last) = (SPEAKS[0], SPEAKS[SPEAKS.len() - 1]);
    if hz <= first.0 {
        return (first.1, first.2);
    }
    for pair in SPEAKS.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if hz < b.0 {
            let t = m::ln(hz / a.0) / m::ln(b.0 / a.0);
            return (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t);
        }
    }
    (last.1, last.2)
}

/// 案 b：管の遅れとジェットの遅れ（管の `tube_jet` の割合）を決める。
fn coefs_b(s: &mut TubeSlot, freq: f32, pv: ParamView<'_>, sr: f32, mask: usize) {
    // 管の動きは 1 サンプルあたりの角度で決まるので、範囲は 48kHz に直した高さで引く
    let hz = freq * 48_000.0 / sr;
    let (lo, hi) = speaking_poles(hz);
    let pole = (0.45 + pv.unit(param::TUBE_DARK) * 0.4).clamp(lo, hi);
    let high = (m::ln(hz / LOW_HZ) / m::ln(HIGH_HZ / LOW_HZ)).clamp(0.0, 1.0);
    s.blow = pv
        .unit(param::TUBE_BLOW)
        .min(LOW_BLOW + (1.0 - LOW_BLOW) * high);
    let jet = pv.unit(param::TUBE_JET).max(LOW_JET * (1.0 - high));
    let w0 = core::f32::consts::TAU * freq / sr;
    let lp_delay = lowpass_delay(pole, w0);
    let max = (mask - 3) as f32;
    let jet_ratio = 0.15 + jet * 0.4;
    // 鳴る音の 1 周期は、管とジェットを通って戻る道（反転が 2 回）の半分：(管 + ジェット) / 2。
    // これが 1 周期になるよう、管の長さを 2P / (1 + 割合) にする（反射のローパスの遅れも差し引く）
    // ジェットが長いほど、非線形の遅れで音が高くずれる（割合 0.27 から 0.1 増すごとに約 44 セント）。
    // 高い音ほど、遅延線の直線の補間のせいで高くずれる（1kHz で約 16 セント、周波数の 2 乗に比べて）。
    // どれも測って決めた。その分だけ管を長くする
    let khz = hz / 1000.0;
    // 低い音では、直流を除くフィルターの位相の進みで高くずれる（A4 から 1 オクターブ下がるごとに約 21 セント）
    let low = 21.0 * core::f32::consts::LOG2_E * m::ln((440.0 / hz).max(1.0));
    let sharp = (jet_ratio - 0.27) * 440.0 + 16.0 * khz * khz + low;
    let period = (sr / freq - lp_delay) * m::exp2(sharp / 1200.0);
    let bore = (2.0 * period / (1.0 + jet_ratio)).clamp(2.0, max);
    s.bore_delay = bore;
    s.jet_delay = (bore * jet_ratio).clamp(1.0, max);
    s.pole = pole;
}

/// 案 b の 1 サンプル（歌口のジェットと管）。
#[inline(always)]
fn sample_b(s: &mut TubeSlot, n: f32, breath_noise: f32, mask: usize) -> f32 {
    let pole = s.pole;
    // 吹く圧：0.6〜1.2。息のノイズで揺らす
    let pressure = (0.6 + 0.6 * s.blow) * s.breath;
    let breath = pressure * (1.0 + n * breath_noise * BREATH_MOD);
    // 管の出口の反射：ローパスを通して符号を反転し、直流を除く
    let bore_out = read_delay(&s.bore, s.w, s.bore_delay, mask);
    s.lp = (1.0 - pole) * bore_out + pole * s.lp;
    let refl = -s.lp;
    let dc = s.dc.process(refl, DC_POLE);
    // 歌口：息と管の音の差がジェットの遅れを通って、3 次の非線形で管へ入る
    let diff = breath - JET_REFLECTION * dc;
    s.jet[s.w] = diff;
    let jet = read_delay(&s.jet, s.w, s.jet_delay, mask);
    let jet_out = (jet * (jet * jet - 1.0)).clamp(-1.0, 1.0);
    let into = jet_out + END_REFLECTION * dc;
    s.bore[s.w] = into;
    s.w = (s.w + 1) & mask;
    // 歌口から漏れる息の音（管を通らない）を少し足す
    0.3 * bore_out + n * s.breath * breath_noise * BREATH_LEAK
}

#[cfg(test)]
mod tests {
    use super::testing::{default_params, power_at};
    use super::*;

    const SR: f32 = 48_000.0;

    fn params(mode: u32) -> [u32; param::COUNT] {
        let mut p = default_params();
        p[usize::from(param::TUBE_MODE)] = mode;
        p
    }

    fn run(p: &[u32; param::COUNT], f: f32, secs: f32) -> Vec<f32> {
        let mut b = TubeBank::new(SR);
        b.start(0, true, 1);
        (0..(secs * SR) as usize)
            .map(|_| b.sample(0, f, true, ParamView::of::<TubeBank>(p), SR))
            .collect()
    }

    /// 高さ `hz` の前後 1%（約 17 セント）でいちばん大きい成分。長い区間では数セントずれただけで `power_at` が
    /// 小さく出るので、許す音程のずれの中で探す。
    fn power_around(seg: &[f32], hz: f32) -> f64 {
        [0.99, 0.995, 1.0, 1.005, 1.01]
            .iter()
            .map(|d| power_at(seg, SR, hz * d))
            .fold(0.0, f64::max)
    }

    /// どちらの案も鳴り、音の高さの成分が、半音ずれた高さより大きい（息が音程に集まる）。
    #[test]
    fn both_modes_sound_at_the_pitch() {
        for mode in [0u32, 1] {
            let p = params(mode);
            let f = 440.0;
            let out = run(&p, f, 1.0);
            let seg = &out[12_000..];
            let peak = seg.iter().fold(0.0f32, |a, v| a.max(v.abs()));
            assert!(peak > 0.05 && peak < 2.0, "案 {mode}：最大 {peak}");
            let at = power_around(seg, f);
            let off = power_around(seg, f * 1.06);
            assert!(at > off * 10.0, "案 {mode}：{at} {off}");
        }
    }

    /// 案 a：`tube_odd` で偶数の倍音が消える（閉じた管）。
    #[test]
    fn odd_mode_removes_even_partials() {
        let mut p = params(0);
        p[usize::from(param::TUBE_Q)] = 80;
        let f = 300.0;
        let all = run(&p, f, 1.0);
        p[usize::from(param::TUBE_ODD)] = 1;
        let odd = run(&p, f, 1.0);
        let ratio = |o: &[f32]| power_at(&o[12_000..], SR, 2.0 * f) / power_at(&o[12_000..], SR, f);
        assert!(
            ratio(&odd) < ratio(&all) * 0.05,
            "{} {}",
            ratio(&odd),
            ratio(&all)
        );
    }

    /// 案 b：明るさ・吹く強さの端の値でも、C3〜C6 の全部の半音が書いた高さで鳴る（上の音域へ裏返らず、
    /// 息の雑音だけにもならない）。
    #[test]
    fn every_note_speaks_at_the_written_pitch() {
        for (dark, blow, jet) in [(0, 85, 30), (45, 65, 30), (88, 55, 30), (35, 62, 33)] {
            let mut p = params(1);
            p[usize::from(param::TUBE_DARK)] = dark;
            p[usize::from(param::TUBE_BLOW)] = blow;
            p[usize::from(param::TUBE_JET)] = jet;
            p[usize::from(param::TUBE_BREATH)] = 20;
            for key in 48..=84u8 {
                let f = key_freq(key, 0);
                let out = run(&p, f, 0.8);
                let seg = &out[16_000..];
                let at = |k: f32| power_around(seg, f * k);
                let other = at(1.54).max(at(3.53));
                assert!(
                    at(1.0) > other,
                    "鍵盤 {key}（dark {dark} blow {blow}）：{} {other}",
                    at(1.0)
                );
            }
        }
    }

    /// 案 b：既定の吹き方で、C3〜C6 の音程が ±15 セント以内（管とジェットの長さから決める）。
    #[test]
    fn bore_and_jet_play_in_tune() {
        let p = params(1);
        for f in [130.81f32, 261.63, 523.25, 1046.5] {
            let out = run(&p, f, 1.0);
            let seg = &out[24_000..];
            let (mut best, mut bp) = (0.0f32, 0.0f64);
            let mut hz = f * 0.7;
            while hz < f * 1.4 {
                let pw = power_at(seg, SR, hz);
                if pw > bp {
                    bp = pw;
                    best = hz;
                }
                hz *= 1.0 + 1.0 / 3462.0;
            }
            let cents = 1200.0 * (best / f).log2();
            assert!(cents.abs() < 15.0, "{f} Hz：{best} Hz（{cents} セント）");
        }
    }
}
