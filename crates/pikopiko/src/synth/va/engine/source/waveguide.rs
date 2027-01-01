//! 物理モデルの弦（音色 `@17`）：遅延線のループ（デジタル導波管）で、はじいた・打った弦の振動を作る。
//!
//! **何のためか**：ギター・ベース・ハープ・琴・打弦のような音を、発振器の波形ではなく弦の振動そのもので
//! 鳴らす。弾いた瞬間の明るさが時間とともに丸くなる・高い倍音ほど早く消える・弾き直すと鳴っている
//! 弦に重なる・減衰が二段になってゆっくりうなる、といった振る舞いが、パラメータを合わせ込まなくても
//! 弦の仕組みから出る。
//!
//! **作り**（1 本の弦 = 振れる向きの違う 2 つのループ）：
//!
//! ```text
//! 励振（弾いた瞬間の形）──┬──────────────┐
//!                          ▼              ▼（2 つ目の振動面：少し短く、ゆっくり消える）
//!   ┌──▶ 遅延線 ──▶ 端数の遅れ（Thiran）──▶ 非調和性（オールパスの縦続）──▶ 損失（ローパス＋利得）──┐
//!   └─────────────────────────────────────────────────────────────────────────────────────────────┘
//! ```
//!
//! - **音程**：ループ 1 周の遅れが 1 周期（`sr / f`）になるよう、整数の遅延・Thiran のオールパス・
//!   非調和性のオールパス・損失フィルターの、その音の周波数での遅れを足し合わせて決める。端数を直線の
//!   補間で作るとループの中で高域が削られ、高い音ほど音程が狂ってすぐ消えるので、振幅を変えない
//!   オールパスを使い、その係数は音の周波数で遅れがちょうど合うように求める。
//! - **減衰**：低域が 60dB 下がる時間 `str_decay` と、高域（5kHz）の時間の割合 `str_damp` を秒で決め、
//!   1 周あたりの利得に直してから 1 次のローパスの係数を解く。低い音も高い音も同じ設定で同じ
//!   「消え方の時間」になる。`str_key` を上げると、高い音ほど短くする（実際の弦に近い）。
//! - **非調和性**（`str_inh`）：同じ係数の 1 次オールパスを [`DISP_STAGES`] 段つなぐ。高い周波数ほど遅れが
//!   小さくなるので、倍音が少しずつ高くずれる（弦の硬さ。ピアノ・金属弦・ベースの低音の張り）。基音の
//!   遅れの分はループを縮めて音程を保つ。0 なら段を通さない（計算しない）。
//! - **2 つの振動面**（`str_beat`）：実際の弦は 2 方向に振れ、それぞれ長さと減衰がわずかに違う。2 つ目の
//!   ループを少し短く（`str_beat` のセント）、ゆっくり消えるようにして、励振の一部を入れる。最初は速く
//!   消える面が目立ち、後で遅い面が残るので減衰が二段になり、2 つの面の差でゆっくりうなる。0 なら
//!   1 つだけ（計算は半分）。
//! - **励振**（`str_exc`）：ピック（ノイズの塊）・指（弾く位置に頂点を持つ三角の変位）・ハンマー（短い山）。
//!   硬さ `str_hard` で高域を削り、弾く位置 `str_pos` のくし形を掛ける。強さ `v` が小さいほど柔らかく
//!   する量が `str_vel`。
//! - **離したとき**：ダンパーで止める（減衰の時間を `release` の時間まで縮める）。
//!
//! **状態の置き場所**：遅延線と励振の形は大きい（いちばん低い音 [`STRING_MIN_HZ`] の 1 周期分）ので、
//! トラックの [`Channel`] には持たせず、ヒープの [`StringBank`] に置く。音源を作るとき
//! （`VaSynth::new`）に、曲の中で `@17` を選ぶトラックにだけ作る（`SynthConfig::track_tones`）。
//! `render()` では確保しない。単音・和音の 2 音目から先・ポリフォニックの音は、それぞれ別の枠
//! （[`MONO_SLOT`]・[`chord_slot`]・[`poly_slot`]）を使う。エンジンからは物理モデルの口
//! （`physical.rs` の `Physical`・`Resonator`）を通して呼ぶ。
//!
//! 三角関数・指数関数は `m`（`libm`）だけ。励振のノイズは種の決まった乱数で、同じ曲は毎回同じ音。

use super::*;

/// 遅延線が表せるいちばん低い音（Hz）。5 弦ベースの B0（約 30.9Hz）とピアノの A0（27.5Hz）を含む。
/// これより低い音は、この高さの長さで鳴らす（音程はずれる）。
pub(in crate::synth::va::engine) const STRING_MIN_HZ: f32 = 25.0;

/// 係数（端数の遅れ・損失・非調和性）を決め直す間隔（サンプル）。ビブラート・ベンドでも毎サンプルは
/// 決め直さない。
const UPDATE: u32 = 32;

/// 減衰の時間を 60dB で測るための定数：`10^(-3/x) = 2^(-LOG2_1000/x)`。
const LOG2_1000: f32 = 9.965_784;

/// 高域の減衰の時間を決める周波数（Hz。サンプルレートの 0.45 倍で止める）。
const DAMP_REF_HZ: f32 = 5000.0;

/// 励振の大きさ（形の最大値）。
const EXCITE_PEAK: f32 = 0.5;

/// 弦の音を出すときに掛ける倍率。はじいた音は伸ばした音より平均の音量が小さいので、撥弦の音色の
/// 目安の音量（`report::tone` の `pluck`）の範囲に入るように決めた（`%gain` 既定のとき）。
const OUTPUT_GAIN: f32 = 4.0;

/// 非調和性のオールパスの段の数（`str_inh` が 0 より大きいとき）。
pub(in crate::synth::va::engine) const DISP_STAGES: usize = 8;

/// 非調和性のオールパスの係数の大きさの上限（1 に近いほど低い周波数で遅れが変わる）。
const DISP_MAX: f32 = 0.98;

/// 非調和性の段の遅れが、1 周期のこの割合を超えないようにする（高い音でループが短くなりすぎない）。
const DISP_SHARE: f32 = 0.4;

/// 非調和性の係数 B（弦の硬さ。`f_n = n·f₀·√(1+B·n²)`）：`str_inh` 0〜100 を 1e-5〜1e-3 に
/// （対数で。50 で 1e-4 ＝ピアノの低音くらい、100 で金属的）。
fn inharmonicity_b(inh: f32) -> f32 {
    1e-5 * m::exp(inh / 100.0 * core::f32::consts::LN_10 * 2.0)
}

/// ブリッジミュート（`mute`）が 1 のときの、低域の減衰の時間（秒）と、高域をさらに速く消す量
/// （`2^-x` 倍の時間）と、弾く硬さを下げる割合（手のひらで弦に触れると、音が短く・丸くなる）。
const MUTE_T60: f32 = 0.12;
const MUTE_DAMP: f32 = 5.0;
const MUTE_SOFTEN: f32 = 0.5;
/// `vel_tone` が 100 のとき、一番弱い音で弾く硬さを下げる量（`str_hard` の目盛り）。残りはフィルターで閉じる。
const STR_SOFTEN: f32 = 60.0;

/// ハーモニクス（`nharm`）：弦に触れておく時間（秒。少なくとも 4 周期）。触れている間は、触れた位置で
/// 節にならない倍音がループの中で消え、指を離した後は残った倍音が鳴り続ける。
const TOUCH_SECS: f32 = 0.03;

/// フィードバック（`fbk`）の戻す道。アンプとスピーカーの音は、弦の倍音を含んだまま広い帯域で弦に
/// 戻る（中心 `FB_SPEAKER_HZ`・幅の広い `Svf`）。弦が 2 倍の倍音へ移りやすいよう、その帯域を
/// `FB_OCTAVE` だけ足して少し強める（狭い帯域だけを戻すと、ほかの倍音が消えてサイン波のような音になる）。
const FB_SPEAKER_HZ: f32 = 1500.0;
const FB_SPEAKER_K: f32 = 1.6;
const FB_K: f32 = 0.3;
const FB_OCTAVE: f32 = 0.5;

/// `fbk` 100 で戻す量（ループの 1 周の損失の何倍を戻すか。1 を超えると音が育つ）と、戻す音を飽和させる
/// 大きさ（育った音はおよそ「倍率 × この大きさ」で落ち着く。アンプが鳴り切った状態。飽和が弦の中で
/// 倍音を作る）。
const FB_MARGIN: f32 = 3.0;
const FB_LEVEL: f32 = 0.06;

/// 飽和の片寄り（`tanh(x + b) − tanh(b)`。0 で対称）。
const FB_BIAS: f32 = 0.4;
/// `m::tanh(FB_BIAS)` の値（毎サンプル求め直さないため。同じビット列であることをテストが見張る）。
const TANH_FB_BIAS: f32 = 0.379_948_97;

/// 戻す量のゆらぎ（弾き手とアンプの距離がわずかに変わる）：深さ（戻す量の ±割合）、行き先を変える
/// 間隔（秒。この間で乱数で決める）、なめらかにする時定数（秒。2 段）。およそ毎秒 0.5〜3 回の
/// 不規則なゆらぎになる。
const FB_WOBBLE: f32 = 0.35;
const FB_WOBBLE_GAP: (f32, f32) = (0.15, 0.6);
const FB_WOBBLE_SECS: f32 = 0.12;

/// 2 つ目の振動面の、減衰の時間の倍率（ゆっくり消える）と、励振の割合。
const PLANE2_DECAY: f32 = 1.6;
const PLANE2_MIX: f32 = 0.35;

/// 1 つのループ（振動面）の、遅延線以外の状態（係数と、フィルターの直前の値）。
#[derive(Clone, Copy, Default)]
struct Plane {
    /// 次に書く遅延線の位置。
    w: usize,
    /// 整数の遅延（サンプル）。
    nint: usize,
    /// 1 周期の長さ（サンプル。ハーモニクスで触れる位置を決める）。
    period: f32,
    /// 端数の遅れのオールパス：係数と、直前の入力・出力。
    ap: f32,
    ap_x1: f32,
    ap_y1: f32,
    /// 非調和性のオールパス：係数（0 は段を通さない）と、段ごとの直前の入力・出力。
    disp: f32,
    /// 非調和性の係数を決めたときの周波数と `str_inh`（大きく変わらなければ決め直さない。決めるのに
    /// 二分法で三角関数を何十回も呼ぶため）。
    disp_key: (f32, u32),
    disp_x1: [f32; DISP_STAGES],
    disp_y1: [f32; DISP_STAGES],
    /// 1 周あたりの低域の利得（フィードバックの量を決めるのに使う）。
    gain: f32,
    /// 損失のローパス（`y = lb·x − la·y₁`）の係数と、直前の出力。
    lb: f32,
    la: f32,
    ls: f32,
}

impl Plane {
    /// ループを 1 サンプル回す。`e` はこの面に入れる励振。`touch` は弦に触れている間（ハーモニクス）の
    /// `(n, 強さ)`：ループから 1 周期の `1/n` ずつずらした `n` か所を読んで平均すると、n の倍数の倍音だけが
    /// 残る（触れた位置で節になる倍音）。
    #[inline(always)]
    fn step(&mut self, buf: &mut [f32], mask: usize, e: f32, touch: Option<(u32, f32)>) -> f32 {
        let mut x = buf[self.w.wrapping_sub(self.nint) & mask];
        if let Some((n, mix)) = touch {
            let gap = self.period / n as f32;
            let mut sum = x;
            for k in 1..n {
                let off = self.nint + (gap * k as f32).round() as usize;
                sum += buf[self.w.wrapping_sub(off) & mask];
            }
            x += (sum / n as f32 - x) * mix;
        }
        let mut y = self.ap * x + self.ap_x1 - self.ap * self.ap_y1;
        self.ap_x1 = x;
        self.ap_y1 = y;
        if self.disp != 0.0 {
            let a = self.disp;
            for (x1, y1) in self.disp_x1.iter_mut().zip(self.disp_y1.iter_mut()) {
                let o = a * y + *x1 - a * *y1;
                *x1 = y;
                *y1 = o;
                y = o;
            }
        }
        let mut l = self.lb * y - self.la * self.ls;
        if l.abs() < 1e-20 {
            // 消えかけの値を 0 にする（非正規化数で計算が遅くならないように）
            l = 0.0;
        }
        self.ls = l;
        let v = l + e;
        buf[self.w] = v;
        self.w = (self.w + 1) & mask;
        v
    }
}

/// 1 本の弦：2 つの振動面の遅延線と状態、励振の形。
#[derive(Clone)]
struct StringSlot {
    bufs: [Box<[f32]>; 2],
    planes: [Plane; 2],
    exc: Box<[f32]>,
    /// 励振の形を読む位置と長さ。
    exc_pos: usize,
    exc_len: usize,
    /// 係数を決めてからのサンプル数と、決めたか。
    count: u32,
    ready: bool,
    /// 2 つ目の振動面を回すか（`str_beat` が 0 より大きいとき）。
    two: bool,
    /// ブリッジミュートの強さ（0〜1。弾いたときの強さで決める）。
    mute: f32,
    /// ハーモニクス：弦に触れている残りのサンプル数と、触れる位置（`1/n`）・強さ。
    touch_left: u32,
    touch_n: u32,
    touch_mix: f32,
    /// 弾いてからのサンプル数（フィードバックが育ち始める時間を測る）。
    age: u32,
    /// フィードバックの戻す道の帯域（2 倍の倍音・スピーカーの広い帯域）と、直前の弦の音。
    fb: Svf,
    fb_wide: Svf,
    last: f32,
    /// フィードバックのゆらぎ：乱数、今の行き先とそれを変えるまでの残りのサンプル数、2 段で
    /// なめらかにした値。
    wobble_noise: Noise,
    wobble_target: f32,
    wobble_left: u32,
    wobble: [f32; 2],
}

/// 1 トラックの弦の枠（[`PHYS_SLOTS`] 本）。遅延線の長さはサンプルレートで決まる 2 のべき。
/// （`Channel` が `Clone` なので複製できるが、音声スレッドでは複製しない。）
#[derive(Clone)]
pub(in crate::synth::va::engine) struct StringBank {
    mask: usize,
    slots: Box<[StringSlot]>,
    /// 弾いた回数（励振のノイズの種に混ぜ、同じ音を続けても毎回同じ波形にならないようにする）。
    plucks: u32,
}

/// 励振の種類（`str_exc`）。0（ピック）は `match` の残り（`_`）で受ける。
#[cfg(test)]
const EXC_PICK: u32 = 0;
const EXC_FINGER: u32 = 1;
const EXC_HAMMER: u32 = 2;

/// 物理モデルの弦が読むパラメータ（弾き方・減衰・ずれ・ハーモニクス・フィードバック・ブリッジミュート）。
impl ReadsParams for StringBank {
    const USES: &'static [usize] = &[
        id8(param::RELEASE),
        id8(param::MUTE),
        id8(param::MUTE_VEL),
        id8(param::NHARM),
        id8(param::NHARM_MIX),
        id8(param::FBK),
        id8(param::FBK_TIME),
        id16(param::STR_DECAY),
        id16(param::STR_DAMP),
        id16(param::STR_HARD),
        id16(param::STR_POS),
        id16(param::STR_EXC),
        id16(param::STR_VEL),
        id16(param::VEL_TONE),
        id16(param::TONE_LEN),
        id16(param::STR_INH),
        id16(param::STR_BEAT),
        id16(param::STR_KEY),
    ];
}

impl StringBank {
    /// サンプルレート `sr` で、[`STRING_MIN_HZ`] の 1 周期が入る長さの遅延線を全部の枠に確保する
    /// （2 つの振動面と励振の形）。
    pub(in crate::synth::va::engine) fn new(sr: f32) -> Self {
        let len = ((sr / STRING_MIN_HZ) as usize + 4).next_power_of_two();
        let zeros = || vec![0.0; len].into_boxed_slice();
        let slots = (0..PHYS_SLOTS)
            .map(|slot| StringSlot {
                bufs: [zeros(), zeros()],
                planes: [Plane::default(); 2],
                exc: zeros(),
                exc_pos: 0,
                exc_len: 0,
                count: 0,
                ready: false,
                two: false,
                mute: 0.0,
                touch_left: 0,
                touch_n: 1,
                touch_mix: 0.0,
                age: 0,
                fb: Svf::default(),
                fb_wide: Svf::default(),
                last: 0.0,
                wobble_noise: Noise::new(0x5EED_0000 ^ slot as u32),
                wobble_target: 0.0,
                wobble_left: 0,
                wobble: [0.0; 2],
            })
            .collect();
        StringBank {
            mask: len - 1,
            slots,
            plucks: 0,
        }
    }

    /// 全部の弦を止める（遅延線は次に鳴らすときに空にするので、ここでは消さない）。
    pub(in crate::synth::va::engine) fn reset(&mut self) {
        for s in self.slots.iter_mut() {
            s.planes = [Plane::default(); 2];
            s.exc_len = 0;
            s.exc_pos = 0;
            s.ready = false;
            s.touch_left = 0;
            s.fb = Svf::default();
            s.fb_wide = Svf::default();
            s.last = 0.0;
            s.wobble = [0.0; 2];
        }
        self.plucks = 0;
    }

    /// 遅延線が表せる最大の遅れ（サンプル）。
    fn max_delay(&self) -> f32 {
        (self.mask - 3) as f32
    }

    /// 枠 `slot` の弦を弾く。鳴っている弦なら（`fresh` が偽）、今の振動に励振を足す（本物の弦を
    /// 弾き直したときと同じ）。励振の形はここで 1 周期分を作っておき、`sample` が少しずつ足す。
    pub(in crate::synth::va::engine) fn pluck(
        &mut self,
        slot: usize,
        p: &Excite,
        pv: ParamView<'_>,
        sr: f32,
    ) {
        self.plucks = self.plucks.wrapping_add(1);
        let max = self.max_delay();
        let seed = p.seed
            ^ (slot as u32).wrapping_mul(0x9E37_79B9)
            ^ self.plucks.wrapping_mul(0x85EB_CA6B);
        let Some(s) = self.slots.get_mut(slot) else {
            return;
        };
        if p.fresh {
            for b in &mut s.bufs {
                b.fill(0.0);
            }
            s.planes = [Plane::default(); 2];
            s.fb = Svf::default();
            s.fb_wide = Svf::default();
            s.last = 0.0;
        }
        let period = (sr / p.freq.max(1.0)).clamp(2.5, max);
        let n = (period.round() as usize).clamp(2, s.exc.len());
        // 硬さ：強さが小さいほど柔らかく（`str_vel` が効き方）
        let vel = f32::from(p.vel.min(15)) / 15.0;
        // ブリッジミュートは手のひらで弦に触れるので、弾く音も丸くなる
        let mute = mute_amount(pv, p.vel);
        let hard = (pv.raw(param::STR_HARD).min(100) as f32
            - pv.raw(param::STR_VEL).min(100) as f32 * (1.0 - vel)
            - STR_SOFTEN * softness(pv.raw(param::VEL_TONE), vel))
        .max(0.0)
            / 100.0
            * (1.0 - MUTE_SOFTEN * mute);
        // 弾く位置（駒からの距離。弦の長さに対する割合）
        let beta = 0.02 + pv.unit(param::STR_POS) * 0.48;
        let d = ((beta * n as f32).round() as usize).clamp(1, n / 2);
        let e = &mut s.exc[..n];
        match pv.raw(param::STR_EXC) {
            EXC_FINGER => {
                // 指：弾く位置に頂点を持つ三角の変位（位置で消える倍音は形そのものに入っている）
                finger(e, d);
                lowpass(e, hard, sr);
                remove_dc(e);
                start_at_zero(e);
            }
            EXC_HAMMER => {
                // ハンマー：短い山（硬いほど・強いほど細い）。弾く位置のくし形を掛ける
                hammer(e, hard, sr);
                lowpass(e, hard, sr);
                comb(e, d, core::iter::repeat(0.0));
            }
            _ => {
                // ピック：ノイズの塊を硬さのローパスに通し、直流を除き、くし形を掛ける。くし形の頭の
                // 部分が使う末尾の元の値は、同じ種で列を作り直して得る（確保しない）
                for (v, x) in e.iter_mut().zip(shaped(seed, hard, sr)) {
                    *v = x;
                }
                let mean = e.iter().sum::<f32>() / n as f32;
                for v in e.iter_mut() {
                    *v -= mean;
                }
                comb(e, d, shaped(seed, hard, sr).skip(n - d).map(|x| x - mean));
                start_at_zero(e);
            }
        }
        let peak = e.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        if peak > 0.0 {
            let g = EXCITE_PEAK / peak;
            for v in e.iter_mut() {
                *v *= g;
            }
        }
        s.exc_pos = 0;
        s.exc_len = n;
        s.ready = false;
        s.two = pv.raw(param::STR_BEAT) > 0;
        s.mute = mute;
        s.age = 0;
        // ハーモニクス：弦の 1/(nharm+1) の位置に、弾いた直後の短い間だけ触れる。触れる位置の読み出しが
        // 遅延線に収まらない低い音（1 周期が遅延線の半分を超える）では触れない
        let harm = pv.raw(param::NHARM).min(3);
        s.touch_n = harm + 1;
        s.touch_mix = pv.unit(param::NHARM_MIX);
        s.touch_left = if harm > 0 && 2.0 * period < max {
            (TOUCH_SECS * sr).max(4.0 * period) as u32
        } else {
            0
        };
    }

    /// 枠 `slot` の弦の 1 サンプル。`freq` は今の音の高さ（ビブラート・ベンドを含む）、`gate` は
    /// 鍵を押しているか（離していればダンパーで止める）。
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
        let max = self.max_delay();
        let Some(s) = self.slots.get_mut(slot) else {
            return 0.0;
        };
        if !s.ready || s.count >= UPDATE {
            let beat = pv.raw(param::STR_BEAT).min(100) as f32 * 0.05;
            let mute = s.mute;
            let damping = Damping {
                decay_k: 1.0,
                gate,
                mute,
            };
            coefs(&mut s.planes[0], freq, damping, pv, sr, max);
            if s.two {
                // 2 つ目の振動面：`str_beat` セントだけ高く（短く）、ゆっくり消える
                let f2 = freq * m::exp2(beat / 1200.0);
                let damping = Damping {
                    decay_k: PLANE2_DECAY,
                    ..damping
                };
                coefs(&mut s.planes[1], f2, damping, pv, sr, max);
            }
            if pv.raw(param::FBK) > 0 {
                // 2 倍の倍音を少し強め（弦がアンプの音に引っ張られて倍音へ移る）、ほかは広い帯域で戻す
                s.fb.set((freq * 2.0).min(0.45 * sr), FB_K, sr);
                // 弾き手が動くと、弦に戻る音の色も変わる（スピーカーの帯域の中心をゆらぎで ±半オクターブ）
                let center = FB_SPEAKER_HZ * m::exp2(0.5 * s.wobble[1]);
                s.fb_wide.set(center.min(0.45 * sr), FB_SPEAKER_K, sr);
            }
            s.ready = true;
            s.count = 0;
        }
        s.count += 1;
        let e = if s.exc_pos < s.exc_len {
            let v = s.exc[s.exc_pos];
            s.exc_pos += 1;
            v
        } else {
            0.0
        };
        s.age = s.age.saturating_add(1);
        // フィードバック：鍵を押している間、弦の音（スピーカーの広い帯域と、少し強めた 2 倍の倍音）を
        // 飽和させてループへ戻す。戻す量は `fbk_time` かけて 2 乗で立ち上げ、損失を超えたところ（その
        // 6 割ほどの時間）から音が育つ（弦が消えきる前に育ち始める）。離せば戻さない
        let fbk = pv.raw(param::FBK);
        let e = if fbk > 0 && gate {
            let time = (pv.raw(param::FBK_TIME) as f32 * 0.001).max(0.05);
            let a = (s.age as f32 / sr / time).min(1.0);
            let octave = FB_OCTAVE * (1.0 - 0.5 * s.wobble[1]);
            let band = s.fb_wide.process(s.last).bp * FB_SPEAKER_K
                + octave * s.fb.process(s.last).bp * FB_K;
            // ゆらぎ：不規則な間隔で新しい行き先を引き、2 段の 1 次の平滑でなめらかにする
            if s.wobble_left == 0 {
                s.wobble_target = s.wobble_noise.next();
                let r = 0.5 + 0.5 * s.wobble_noise.next();
                let (lo, hi) = FB_WOBBLE_GAP;
                s.wobble_left = ((lo + (hi - lo) * r) * sr) as u32;
            }
            s.wobble_left -= 1;
            let k = 1.0 / (FB_WOBBLE_SECS * sr);
            s.wobble[0] += (s.wobble_target - s.wobble[0]) * k;
            s.wobble[1] += (s.wobble[0] - s.wobble[1]) * k;
            // ループの 1 周の損失（1 − 利得）の FB_MARGIN 倍を戻す：音の高さや減衰の設定によらず、
            // 同じ `fbk` で同じように育つ
            let loss = (1.0 - s.planes[0].gain).max(1e-4);
            let g = fbk.min(100) as f32 / 100.0
                * a
                * a
                * FB_MARGIN
                * loss
                * (1.0 + FB_WOBBLE * s.wobble[1]);
            // 飽和は少し片寄らせる（真空管のアンプのように偶数の倍音も出る。対称な飽和では奇数の倍音
            // しか出ず、細い音になる）
            let x = band / FB_LEVEL;
            let sat = m::tanh(x + FB_BIAS) - TANH_FB_BIAS;
            e + g * FB_LEVEL * sat
        } else {
            e
        };
        let touch = if s.touch_left > 0 {
            s.touch_left -= 1;
            Some((s.touch_n, s.touch_mix))
        } else {
            None
        };
        let [b0, b1] = &mut s.bufs;
        let v = if s.two {
            s.planes[0].step(b0, mask, e * (1.0 - PLANE2_MIX), touch)
                + s.planes[1].step(b1, mask, e * PLANE2_MIX, touch)
        } else {
            s.planes[0].step(b0, mask, e, touch)
        };
        s.last = v;
        v * OUTPUT_GAIN
    }
}

/// 硬さ（0〜1）から、励振を丸める 1 次のローパスの係数（0 で約 200Hz、1 でサンプルレートの近く）。
fn hard_coef(hard: f32, sr: f32) -> f32 {
    let fc = (200.0 * m::exp2(hard * 7.0)).min(0.45 * sr);
    1.0 - m::exp(-core::f32::consts::TAU * fc / sr)
}

/// ノイズを硬さのローパスに通した列（同じ種なら何度作っても同じ列）。
fn shaped(seed: u32, hard: f32, sr: f32) -> impl Iterator<Item = f32> {
    let k = hard_coef(hard, sr);
    let mut noise = Noise::new(seed);
    let mut y = 0.0;
    // ローパスが落ち着くまで、少し先に回しておく（出だしだけ小さくならないように）
    for _ in 0..8 {
        y += (noise.next() - y) * k;
    }
    core::iter::repeat_with(move || {
        y += (noise.next() - y) * k;
        y
    })
}

/// 励振の形を、硬さの 1 次のローパスに通す。
///
/// 形はループの中で巡るので、ローパスも巡らせる（1 周目で末尾の状態を求め、2 周目をその続きから始める）。
/// 0 から始めると形の末尾と頭がつながらず、柔らかく弾く設定でも 1 周期ごとに鋭い段差が残る。
fn lowpass(e: &mut [f32], hard: f32, sr: f32) {
    let k = hard_coef(hard, sr);
    let mut y = e.iter().fold(0.0, |y, v| y + (*v - y) * k);
    for v in e.iter_mut() {
        y += (*v - y) * k;
        *v = y;
    }
}

/// 巡る形を回して、0 をまたぐ所（いちばんゆるやかにまたぐ所）から始める。
///
/// 直流を除いた形の頭は 0 でないので、そのまま足すと、止まっている弦が 1 サンプルで跳び、硬さと関係のない
/// 「プチッ」という音になる。ループの中では形が巡るので、始める所を変えても音色（倍音の大きさ）は変わらない。
fn start_at_zero(e: &mut [f32]) {
    let n = e.len();
    let step = |i: usize| (e[i] - e[(i + n - 1) % n]).abs();
    let start = (0..n)
        .filter(|&i| (e[(i + n - 1) % n] < 0.0) != (e[i] < 0.0))
        .min_by(|&a, &b| step(a).total_cmp(&step(b)));
    if let Some(i) = start {
        e.rotate_left(i);
    }
}

/// 直流を除く（ループに直流が残ると、消えずに残る）。
fn remove_dc(e: &mut [f32]) {
    let mean = e.iter().sum::<f32>() / e.len().max(1) as f32;
    for v in e.iter_mut() {
        *v -= mean;
    }
}

/// 弾く位置のくし形 `e[i] − e[(i − d) mod n]`（ループは 1 周期で巡るので、くし形も巡らせる）。
/// 後ろから引けば元の値を使える。頭の `d` 個が使う末尾 `d` 個の元の値は `tail` で渡す（巡る形なので
/// 直流も消える）。
fn comb(e: &mut [f32], d: usize, tail: impl Iterator<Item = f32>) {
    let n = e.len();
    for i in (d..n).rev() {
        e[i] -= e[i - d];
    }
    for (v, x) in e[..d].iter_mut().zip(tail) {
        *v -= x;
    }
}

/// 指の励振：弾く位置 `d` に頂点を持つ三角の変位（弦をつまんで離した形）。
fn finger(e: &mut [f32], d: usize) {
    let n = e.len();
    for (i, v) in e.iter_mut().enumerate() {
        *v = if i < d {
            i as f32 / d as f32
        } else {
            (n - i) as f32 / (n - d) as f32
        };
    }
}

/// ハンマーの励振：弦を打つ短い山（二乗余弦）。硬いほど細い（0.5〜4ms）。1 周期の 3 分の 1 より
/// 長くしない（くし形の末尾の元の値が 0 のままになるように）。
fn hammer(e: &mut [f32], hard: f32, sr: f32) {
    let n = e.len();
    let width = ((0.0005 + 0.0035 * (1.0 - hard)) * sr).max(2.0);
    let w = (width as usize).clamp(2, (n / 3).max(2));
    for (i, v) in e.iter_mut().enumerate() {
        *v = if i < w {
            0.5 - 0.5 * m::cos(core::f32::consts::TAU * i as f32 / w as f32)
        } else {
            0.0
        };
    }
}

/// 低域が 60dB 下がる時間（秒）。`str_decay` 0〜255 を 0.1 秒〜約 25 秒に（32 ごとに 2 倍）。
pub(in crate::synth::va::engine) fn decay_secs(pv: ParamView<'_>) -> f32 {
    0.1 * m::exp2(pv.raw(param::STR_DECAY).min(255) as f32 / 32.0) * tone_len(pv)
}

/// 高域（[`DAMP_REF_HZ`]）が 60dB 下がる時間の、低域に対する割合。`str_damp` 100 で 1（同じ速さ）、
/// 12.5 下げるごとに半分。
pub(in crate::synth::va::engine) fn damp_ratio(pv: ParamView<'_>) -> f32 {
    let damp = pv.raw(param::STR_DAMP).min(100) as f32;
    m::exp2(-(100.0 - damp) / 12.5)
}

/// 音域による減衰の時間の倍率：`str_key` 50 で、C4 から 1 オクターブ上がるごとに半分（下がると倍）。
fn key_ratio(freq: f32, pv: ParamView<'_>) -> f32 {
    let key = pv.raw(param::STR_KEY).min(100) as f32;
    if key == 0.0 {
        return 1.0;
    }
    let oct = m::ln(freq / 261.63) * core::f32::consts::LOG2_E;
    m::exp2(-oct * key / 50.0)
}

/// 1 次のオールパス `(a + z⁻¹)/(1 + a·z⁻¹)` の、角周波数 `w` での遅れ（サンプル）。
fn allpass_delay(a: f32, w: f32) -> f32 {
    let num = m::atan2(-m::sin(w), a + m::cos(w));
    let den = m::atan2(-a * m::sin(w), 1.0 + a * m::cos(w));
    -(num - den) / w
}

/// 非調和性のオールパスの係数（0 は段を通さない）。
///
/// 弦の硬さの式では n 倍音が `n·f₀·√(1+B·n²)/√(1+B)` に上がる。ループでは、高い周波数ほど 1 周の遅れが
/// 小さければ倍音が上がる。目安の倍音 n（10 倍音）で、基音との遅れの差がちょうど
/// `P·(1 − 1/s)`（P は 1 周期、s はその倍音のずれの比）になる係数を二分法で探す。段の遅れが 1 周期の
/// [`DISP_SHARE`] を超える係数は使わない（届かなければ、超えない範囲でいちばん強い係数）。
fn disp_coef(freq: f32, sr: f32, inh: u32) -> f32 {
    if inh == 0 {
        return 0.0;
    }
    let b = inharmonicity_b(inh as f32);
    let w0 = core::f32::consts::TAU * freq / sr;
    let period = sr / freq;
    // 目安の倍音は 10 倍音（サンプルレートの 0.3 倍を超えるなら、その下の倍音）。1 次のオールパスの
    // 縦続は弦の式と曲がり方が違い、高い倍音で合わせると低い倍音がずれすぎる。10 倍音で合わせると、
    // 2〜12 倍音が式の ±10% に入る（低音から 880Hz まで、式と比べて確かめた）
    let n = (0.3 * sr / freq).floor().clamp(2.0, 10.0);
    let s = ((1.0 + b * n * n) / (1.0 + b)).sqrt();
    let target = period * (1.0 - 1.0 / s);
    let wn = (n * w0 * s).min(0.95 * core::f32::consts::PI);
    let stages = DISP_STAGES as f32;
    let cap = DISP_SHARE * period;
    let (mut lo, mut hi) = (0.0f32, DISP_MAX);
    for _ in 0..20 {
        let x = 0.5 * (lo + hi);
        let at0 = stages * allpass_delay(-x, w0);
        let drop = at0 - stages * allpass_delay(-x, wn);
        if drop <= target && at0 <= cap {
            lo = x;
        } else {
            hi = x;
        }
    }
    if lo < 1e-4 {
        return 0.0;
    }
    -lo
}

/// 減衰の時間を変えるもの：振動面ごとの倍率（2 つ目の面は長め）、鍵を押しているか（離せば
/// ダンパー）、ブリッジミュートの強さ（0〜1）。
#[derive(Clone, Copy)]
struct Damping {
    decay_k: f32,
    gate: bool,
    mute: f32,
}

/// 音の高さ・鍵・パラメータから、1 つの振動面の整数の遅延・端数の遅れのオールパス・非調和性の
/// オールパス・損失のローパスの係数を決める。`damping` は減衰の時間を変えるもの。
fn coefs(st: &mut Plane, freq: f32, damping: Damping, pv: ParamView<'_>, sr: f32, max: f32) {
    let Damping {
        decay_k,
        gate,
        mute,
    } = damping;
    let freq = freq.clamp(sr / max, sr / 2.5);
    let mut t_lo = decay_secs(pv) * key_ratio(freq, pv) * decay_k;
    let mut t_hi = t_lo * damp_ratio(pv);
    if mute > 0.0 {
        // ブリッジミュート：手のひらで弦の損失を増やす（低域の時間を MUTE_T60 へ、高域はさらに速く）
        let lo = m::exp(m::ln(t_lo) * (1.0 - mute) + m::ln(MUTE_T60) * mute);
        t_hi = (t_hi * lo / t_lo * m::exp2(-MUTE_DAMP * mute)).min(lo);
        t_lo = lo;
    }
    if !gate {
        // ダンパー：音量の余韻（`release` × 10ms の時定数の 4 分の 1）と同じ時間で 60dB 下がる
        let damper = (pv.raw(param::RELEASE) as f32 * 0.01 / 4.0 * 6.9 * tone_len(pv)).max(0.005);
        t_lo = t_lo.min(damper);
        t_hi = t_hi.min(damper);
    }
    // 1 周あたりの利得（低域と高域）と、その比を 1 次のローパスで作る
    let g = m::exp2(-LOG2_1000 / (t_lo * freq));
    let g_hi = m::exp2(-LOG2_1000 / (t_hi * freq));
    let r = (g_hi / g).min(1.0);
    let w_ref = core::f32::consts::TAU * DAMP_REF_HZ.min(0.45 * sr) / sr;
    let a = if r >= 0.9999 {
        0.0
    } else {
        // |H(w)|² = (1+a)² / (1 + 2a·cos w + a²) = r² を a について解く（|a| < 1 の根）
        let c = m::cos(w_ref);
        let r2 = r * r;
        let qa = 1.0 - r2;
        let qb = 1.0 - r2 * c;
        let disc = (qb * qb - qa * qa).max(0.0);
        ((-qb + disc.sqrt()) / qa).clamp(-0.999, 0.0)
    };
    st.lb = g * (1.0 + a);
    st.la = a;
    st.gain = g;
    let w0 = core::f32::consts::TAU * freq / sr;
    let period = sr / freq;
    // 非調和性：目安の倍音で弦の式（√(1+B·n²)）のずれになる係数を求める。係数は `str_inh` が変わった
    // ときと、周波数が 1% 以上動いたときだけ探し直す（ビブラートでは探し直さない）。基音での段の遅れは
    // 音程に効くので、毎回その周波数で測る
    let inh = pv.raw(param::STR_INH).min(100);
    let (key_f, key_inh) = st.disp_key;
    if key_inh != inh || (freq - key_f).abs() > key_f * 0.01 {
        let disp = disp_coef(freq, sr, inh);
        if disp == 0.0 && st.disp != 0.0 {
            st.disp_x1 = [0.0; DISP_STAGES];
            st.disp_y1 = [0.0; DISP_STAGES];
        }
        st.disp = disp;
        st.disp_key = (freq, inh);
    }
    let disp_delay = if st.disp != 0.0 {
        DISP_STAGES as f32 * allpass_delay(st.disp, w0)
    } else {
        0.0
    };
    // 音の周波数での損失フィルターの遅れ（位相の遅れ ÷ 角周波数）
    let loss_delay = bore::lowpass_delay(-a, w0);
    let total = (period - loss_delay - disp_delay).clamp(2.5, max);
    let nint = ((total - 0.5) as usize).max(1);
    let d = total - nint as f32;
    // 1 次のオールパスの遅れが周波数 w0 でちょうど d になる係数
    let den = m::sin(w0 * (1.0 + d) * 0.5);
    st.ap = if den.abs() > 1e-6 {
        m::sin(w0 * (1.0 - d) * 0.5) / den
    } else {
        (1.0 - d) / (1.0 + d)
    };
    st.nint = nint;
    st.period = period;
}

#[cfg(test)]
mod tests;
