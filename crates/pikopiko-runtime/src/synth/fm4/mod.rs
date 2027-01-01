//! 16 ビット機向けの 4 オペレーター FM 音源 `fm4`（架空のチップ）。`#![no_std]` で、ヒープを使わない。
//! [`crate::Synth`] を実装する。
//!
//! 何のためにあるか：16 ビットの 2D ゲームの BGM に、FM 音源らしい音（硬いベース・金属的なベル・
//! エレクトリックピアノ・ブラス）を、マイコン・Web・Android のどこでも同じ音で鳴らすため。PSG は持たず、
//! 1 曲で音源を組み合わせて（`#synth fm4 A-F` と `#synth sn76489 G-J`）実機のような構成にする。
//!
//! なぜこの形か：
//! - 実機の互換は目指さず、FM 音源の一般的な流儀（OPN 系）にそろえた架空のチップ。パラメータの並びと範囲・
//!   8 つのアルゴリズム・エンベロープのレートの表・音程の量子化（11 ビットの F ナンバーと 3 ビットのブロック）
//!   を同じにし、既存の音色データや作り方の知識が使えるようにした。
//! - 整数だけで音を作る（波形は対数のサイン波の表と指数の表。書き込んだ整数の表で、実行中に浮動小数点で作らない）。機種によらず同じ音。
//! - 音は出力のサンプルレートで直接作る。音程の量子化はチップのクロックで計算した F ナンバーで決め、
//!   エンベロープはチップの時計（クロック ÷ 432）の拍で進める（出力のレートが変わっても、音程と時間の
//!   感じは同じ）。チップのレートで作って移し替えるより速く、折り返しの段差も出ない。
//!
//! 約束：
//! - チャンネルは 6 つまで（トラック A〜F）。1 チャンネルは 4 オペレーター。
//! - 音色は [`Patch`]。`@0`〜`@7` は内蔵の音色（[`patch::BUILTIN`]）。曲の中の `@fm 名前` は
//!   [`Synth::set_patch`]（[`crate::PATCH_LEN`] バイト）で届き、使う側は [`Fm4Synth::load_patch`] でも入れられる。
//! - 音量（`v`、0〜15）はキャリアの大きさだけを変える（1 段 3dB、`v0` は無音）。
//! - チャンネルの出力は 14 ビット（±8191）に収めてから混ぜる。`%bits`（[`param::BITS`]、9〜14）で
//!   下の桁を落とし、実機の DAC のような粗さにできる（既定 14 は落とさない）。
//! - LFO は音源全体で 1 つ（[`param::LFO`]、0 = 止める、1〜8 = 速さの段。約 4〜72Hz）。チャンネルごとに
//!   音量の揺れ（[`param::AMS`]、0〜3。音色の AM が 1 のオペレーターだけ）と音程の揺れ（[`param::PMS`]、
//!   0〜7）の深さを選ぶ。止めた LFO は揺れの 0 の位置で止まり、揺れない。LFO の形は三角波で、128 段で進む。
//! - SSG-EG はオペレーターごとのチャンネルの値（[`param::SSG1`]〜、0〜15。8 以上で効く。FM 音源の一般的な
//!   8 つの形）。音色（[`Patch`]）には入れない（音色の並びとイベント列バイナリの形を変えないため。MML の
//!   ドライバーでも音色とは別の命令で書く流儀がある）。
//! - オペレーターごとの音程のずれ（[`param::SD1`]〜、セント。FM 音源の「3 チャンネル目の特殊モード」の
//!   代わり）。架空のチップなので、3 チャンネル目に限らずどのチャンネルでも使える。ずらしたオペレーターは、
//!   ずらした高さで F ナンバーとブロック（とキーコード）を決める。全部 0 なら今までと同じ音。
//! - `next` で確保しない。

#![forbid(unsafe_code)]

mod op;
pub mod patch;
mod tables;

pub use op::OpParams;
pub use patch::Patch;

use super::common::{mix, spread, PAN_CENTER, PAN_MAX};
use crate::pitch::{hz_q16, hz_to_q16, key_range_where};
use crate::Synth;
use op::{Operator, OUT_MAX};
use tables::DETUNE;

/// 既定のクロック（Hz）。架空のチップなので切りのよい値にした（チップの 1 サンプルは 144 クロック）。
pub const DEFAULT_CLOCK_HZ: u32 = 8_000_000;

/// チャンネルの数。
pub const CHANNELS: usize = 6;

/// 内蔵の音色の数（`@0`〜）。
pub const TONES: usize = patch::BUILTIN.len();

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `fm4` 音源の説明と同じ順。
pub mod param {
    /// トラックのパン（0 = 左、8 = 中央、16 = 右）。
    pub const PAN: u8 = 0;
    /// LFO の速さ（音源全体。0 = 止める、1〜8 = 約 3.98・5.56・6.02・6.37・6.88・9.63・48.1・72.2Hz）。
    pub const LFO: u8 = 1;
    /// このチャンネルの音量の揺れの深さ（0〜3 = なし・約 1.4・5.9・11.8dB）。音色の AM が 1 のオペレーターだけが揺れる。
    pub const AMS: u8 = 2;
    /// このチャンネルの音程の揺れの深さ（0〜7 = なし・約 3.4・6.7・10・14・20・40・80 セント）。
    pub const PMS: u8 = 3;
    /// 出力の分解能（音源全体。9〜14 ビット。14 は落とさない）。
    pub const BITS: u8 = 4;
    /// オペレーター 1 の SSG-EG の形（0〜15。0〜7 は効かせない、8〜15 は FM 音源の一般的な 8 つの形）。
    /// オペレーター 2〜4 は続く番号（[`SSG1`] + 1〜3）。
    pub const SSG1: u8 = 5;
    /// オペレーター 1 の音程のずれ（0〜4800、2400 が 0 セント。1 = 1 セント）。オペレーター 2〜4 は
    /// 続く番号（[`SD1`] + 1〜3）。
    pub const SD1: u8 = 9;
    /// [`SD1`] の値で 0 セントになる値（中央）。
    pub const SD_CENTER: u32 = 2400;
}

/// LFO の速さ（ミリヘルツ）。添字が [`param::LFO`] の値（0 は止める）。FM 音源の一般的な 8 段と同じ速さ。
const LFO_MHZ: [u32; 9] = [0, 3_980, 5_560, 6_020, 6_370, 6_880, 9_630, 48_100, 72_200];

/// 音量の揺れ（減衰量 0〜126）を [`param::AMS`] の深さにする右ずらし（0 は揺らさない）。
const AMS_SHIFT: [u32; 4] = [8, 3, 1, 0];

/// 音程の揺れの最大の深さ（0.1 セント）。添字が [`param::PMS`] の値。
const PMS_DEPTH: [i32; 8] = [0, 34, 67, 100, 140, 200, 400, 800];

/// 出力の分解能の既定（ビット）。チャンネルの出力そのまま。
const BITS_MAX: u8 = 14;
/// 出力の分解能の最小（ビット）。
const BITS_MIN: u8 = 9;

/// LFO の段（0〜127）での音量の揺れ（減衰量、0〜126）：前半で上がり後半で下がる三角波。
fn lfo_am(step: u8) -> u16 {
    let s = u16::from(step & 127);
    if s < 64 {
        s * 2
    } else {
        (127 - s) * 2
    }
}

/// LFO の段（0〜127）での音程の揺れ（-32〜32）：0 から上がって下がり、負へ回る三角波。
fn lfo_pm(step: u8) -> i32 {
    let s = i32::from(step & 127);
    if s < 32 {
        s
    } else if s < 96 {
        64 - s
    } else {
        s - 128
    }
}

/// 各チャンネルの出力に掛ける倍率（6 チャンネルを足しても大きくなりすぎないように）。パンはほかの
/// チップの音源と同じバランス方式（[`super::common`]）。
const CHANNEL_GAIN: f32 = 0.35;

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Fm4Config {
    /// クロック周波数（Hz）。音程の量子化とエンベロープの速さが変わる。
    pub clock_hz: u32,
}

impl Fm4Config {
    /// 既定の設定（[`DEFAULT_CLOCK_HZ`]）。`Default` と同じで、`const` で使える。
    pub const fn new() -> Self {
        Self {
            clock_hz: DEFAULT_CLOCK_HZ,
        }
    }

    /// クロック周波数（Hz）。
    pub const fn with_clock_hz(mut self, clock_hz: u32) -> Self {
        self.clock_hz = clock_hz;
        self
    }
}

impl Default for Fm4Config {
    fn default() -> Self {
        Self::new()
    }
}

/// 1 チャンネルの状態。
#[derive(Debug, Clone, Copy)]
struct Channel {
    ops: [Operator; 4],
    patch: Patch,
    key: u8,
    pitch_q8: i32,
    /// 音量（`v`、0〜15）。
    vel: u8,
    pan: u8,
    /// オペレーター 1 の前の 2 サンプルの出力（帰還に使う）。
    fb: [i32; 2],
    /// 音量の揺れの深さ（[`param::AMS`]）。
    ams: u8,
    /// 音程の揺れの深さ（[`param::PMS`]）。
    pms: u8,
    /// 今の音の F ナンバーとブロック（音程の揺れの前）。オペレーターごと（[`param::SD1`] でずらした
    /// 高さ。ずらさなければ 4 つとも同じ）。
    fnum: [u16; 4],
    block: [u8; 4],
    /// オペレーターごとの音程のずれ（セント、±2400）。
    sd: [i16; 4],
}

impl Channel {
    const NEW: Self = Self {
        ops: [Operator::OFF; 4],
        patch: patch::BUILTIN[0],
        key: 60,
        pitch_q8: 0,
        vel: 15,
        pan: PAN_CENTER,
        fb: [0; 2],
        ams: 0,
        pms: 0,
        fnum: [0; 4],
        block: [0; 4],
        sd: [0; 4],
    };
}

/// The `fm4` synth: a fictional 4-operator FM chip with six channels, integer-only.
///
/// `fm4` の本体。モジュールの説明を参照。
pub struct Fm4Synth {
    clock: u32,
    sr: u32,
    used: usize,
    ch: [Channel; CHANNELS],
    /// エンベロープの拍を数える：出力 1 サンプルごとにクロックを足し、432 × サンプルレートで 1 拍。
    eg_acc: u64,
    eg_counter: u32,
    /// LFO の速さ（[`param::LFO`]）。
    lfo: u8,
    /// LFO の位相（32 ビットで 1 周期。上の 7 ビットが段）と、1 サンプルの増分。
    lfo_phase: u32,
    lfo_inc: u32,
    /// LFO の今の段（0〜127）。
    lfo_step: u8,
    /// 出力の分解能（[`param::BITS`]）。
    bits: u8,
}

impl Fm4Synth {
    /// `channels` は使うチャンネルの数（6 まで）。
    pub fn new(config: Fm4Config, sample_rate: u32, channels: usize) -> Self {
        let mut s = Self {
            clock: config.clock_hz.max(1),
            sr: sample_rate.max(1),
            used: channels.min(CHANNELS),
            ch: [Channel::NEW; CHANNELS],
            eg_acc: 0,
            eg_counter: 0,
            lfo: 0,
            lfo_phase: 0,
            lfo_inc: 0,
            lfo_step: 0,
            bits: BITS_MAX,
        };
        s.reset();
        s
    }

    /// クロック周波数（Hz）。
    pub fn clock_hz(&self) -> u32 {
        self.clock
    }

    /// チャンネル `ch` の音色を入れる（範囲の外の値は収める）。鳴っている音は、次に鳴らすときから変わる
    /// （エンベロープの値は今の音にもすぐ効く）。
    pub fn load_patch(&mut self, ch: usize, patch: &Patch) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.patch = patch.clamped();
            for (o, p) in c.ops.iter_mut().zip(c.patch.ops) {
                o.p = p;
            }
            Self::apply_volume(c);
        }
    }

    /// チャンネル `ch` の今の音色。
    pub fn patch(&self, ch: usize) -> Option<&Patch> {
        self.ch.get(ch).map(|c| &c.patch)
    }

    /// 周波数（Hz）を F ナンバー（11 ビット）とブロック（3 ビット）に直す（チップの音程の量子化）。
    /// 返すのは `(fnum, block)`。中では Q16.16 に直して `fnum_block_q16` と同じ整数の式で求める。
    pub fn fnum_block(&self, hz: f64) -> (u16, u8) {
        self.fnum_block_q16(hz_to_q16(hz))
    }

    /// Q16.16 の周波数（[`crate::pitch::hz_q16`]）を F ナンバーとブロックに直す。整数だけで計算する
    /// （ビブラートで毎フレーム呼ばれるので、マイコンで浮動小数点を使わない）。
    fn fnum_block_q16(&self, hz_q16: u64) -> (u16, u8) {
        let mut x = self.two_inc(hz_q16);
        let mut block = 0u8;
        while x >= 2048 << block && block < 7 {
            block += 1;
        }
        x >>= block;
        ((x as u16).min(2047), block)
    }

    /// チップの 1 サンプル（144 クロック）あたりの位相の増分（20 ビットで 1 周期）の 2 倍（= `fnum << block`）。
    /// 周波数 × 2^21 × 144 ÷ クロックを、Q16.16 の周波数から求める（2^21 ÷ 2^16 = 32）。切り捨て。
    fn two_inc(&self, hz_q16: u64) -> u64 {
        hz_q16.saturating_mul(144 * 32) / u64::from(self.clock)
    }

    /// F ナンバーとブロックから、エンベロープのキースケールとデチューンに使うキーコード（0〜31）。
    fn keycode(fnum: u16, block: u8) -> u8 {
        let b10 = (fnum >> 10) & 1;
        let b9 = (fnum >> 9) & 1;
        let b8 = (fnum >> 8) & 1;
        let b7 = (fnum >> 7) & 1;
        let n3 = (b10 & (b9 | b8 | b7)) | ((b10 ^ 1) & b9 & b8 & b7);
        (block << 2) | ((b10 as u8) << 1) | n3 as u8
    }

    /// チャンネルの音の高さから、オペレーターごとの F ナンバーとブロックを決め、位相の増分を作り直す。
    /// ずらさないオペレーターは、チャンネルの高さの値をそのまま使う（今までと同じ値）。
    fn update_pitch(&mut self, ch: usize) {
        let c = &self.ch[ch];
        let (key, pitch, sd) = (c.key, c.pitch_q8, c.sd);
        let plain = self.fnum_block_q16(hz_q16(key, pitch));
        let mut fnum = [0u16; 4];
        let mut block = [0u8; 4];
        for i in 0..4 {
            let (f, b) = if sd[i] == 0 {
                plain
            } else {
                self.fnum_block_q16(hz_q16(key, pitch.saturating_add(i32::from(sd[i]) << 8)))
            };
            fnum[i] = f;
            block[i] = b;
        }
        let c = &mut self.ch[ch];
        c.fnum = fnum;
        c.block = block;
        self.apply_incs(ch);
    }

    /// 今の F ナンバーに LFO の音程の揺れを足し、オペレーターごとの位相の増分とキーコードを決める。
    /// キーコード（エンベロープの速さとデチューン）は揺れの前の F ナンバーで決める。
    fn apply_incs(&mut self, ch: usize) {
        let (clock, sr) = (self.clock, self.sr);
        let pm = lfo_pm(self.lfo_step);
        let c = &mut self.ch[ch];
        let depth = PMS_DEPTH[usize::from(c.pms & 7)];
        for (i, o) in c.ops.iter_mut().enumerate() {
            let (fnum, block) = (c.fnum[i], c.block[i]);
            let kc = Self::keycode(fnum, block);
            // F ナンバーの揺れ：2^(セント/1200) − 1 ≒ セント × ln2 / 1200（0.1 セントの単位で 17312 ≒ 12000 / ln2）
            let delta = i32::from(fnum) * depth * pm / (32 * 17_312);
            let fnum = (i32::from(fnum) + delta).max(0) as u32;
            let base = (fnum << block) >> 1;
            let d = u32::from(DETUNE[usize::from(o.p.dt & 3)][usize::from(kc)]);
            let detuned = if o.p.dt >= 4 {
                base.saturating_sub(d)
            } else {
                base + d
            };
            let inc_chip = if o.p.ml == 0 {
                detuned / 2
            } else {
                detuned * u32::from(o.p.ml)
            };
            // 出力の 1 サンプルあたり（32 ビットで 1 周期）= チップの増分 × 2^12 × チップのレート ÷ 出力のレート
            let inc = u64::from(inc_chip) * 4096 * u64::from(clock) / (144 * u64::from(sr));
            // 2^32 を超える増分（出力のレートを超える高さ）は 1 周期を引いても同じ位相の並び
            o.inc = inc as u32;
            o.keycode = kc;
        }
    }

    /// LFO の速さを変える。止めると揺れの 0 の位置（段 0）に戻る。
    fn set_lfo(&mut self, rate: u8) {
        self.lfo = rate.min(8);
        self.lfo_inc = (u64::from(LFO_MHZ[usize::from(self.lfo)]) * (1u64 << 32)
            / (1000 * u64::from(self.sr))) as u32;
        if self.lfo == 0 && (self.lfo_phase != 0 || self.lfo_step != 0) {
            self.lfo_phase = 0;
            self.lfo_step = 0;
            self.reapply_pm();
        }
    }

    /// 音程の揺れを使うチャンネルの増分を作り直す（LFO の段が変わったとき）。
    fn reapply_pm(&mut self) {
        for i in 0..self.used {
            if self.ch[i].pms != 0 {
                self.apply_incs(i);
            }
        }
    }

    /// 音量（`v`）をキャリアの減衰に写す（1 段 4 単位 = 3dB）。
    fn apply_volume(c: &mut Channel) {
        let vol = (15 - c.vel.min(15)) * 4;
        let patch = c.patch;
        for (i, o) in c.ops.iter_mut().enumerate() {
            o.vol_tl = if patch.is_carrier(i) { vol } else { 0 };
        }
    }

    /// 1 チャンネルの 1 サンプル（±8191）。`am` は LFO の音量の揺れ（減衰量、0〜126。深さを掛ける前）。
    fn channel_sample(c: &mut Channel, am: u16) -> i32 {
        let am = (am >> AMS_SHIFT[usize::from(c.ams & 3)]) as u8;
        for o in &mut c.ops {
            o.am_att = if o.p.am != 0 { am } else { 0 };
        }
        let fb = c.patch.fb;
        let fb_mod = if fb == 0 {
            0
        } else {
            (c.fb[0] + c.fb[1]) >> (10 - u32::from(fb))
        };
        let [o1, o2, o3, o4] = &mut c.ops;
        let m = |x: i32| x >> 1;
        let s1 = o1.output(fb_mod);
        c.fb = [c.fb[1], s1];
        let out = match c.patch.alg {
            0 => {
                let s2 = o2.output(m(s1));
                let s3 = o3.output(m(s2));
                o4.output(m(s3))
            }
            1 => {
                let s2 = o2.output(0);
                let s3 = o3.output(m(s1 + s2));
                o4.output(m(s3))
            }
            2 => {
                let s2 = o2.output(0);
                let s3 = o3.output(m(s2));
                o4.output(m(s1 + s3))
            }
            3 => {
                let s2 = o2.output(m(s1));
                let s3 = o3.output(0);
                o4.output(m(s2 + s3))
            }
            4 => {
                let s2 = o2.output(m(s1));
                let s3 = o3.output(0);
                s2 + o4.output(m(s3))
            }
            5 => o2.output(m(s1)) + o3.output(m(s1)) + o4.output(m(s1)),
            6 => o2.output(m(s1)) + o3.output(0) + o4.output(0),
            _ => s1 + o2.output(0) + o3.output(0) + o4.output(0),
        };
        if c.vel == 0 {
            return 0;
        }
        out.clamp(-OUT_MAX, OUT_MAX)
    }

    /// 1 サンプル進め、チャンネルごとの音（パンと倍率の前。鳴らさないチャンネルは 0）を返す。
    fn channel_out(&mut self, audible: u32) -> [f32; CHANNELS] {
        // LFO（段が変わったときだけ音程を作り直す）
        if self.lfo != 0 {
            self.lfo_phase = self.lfo_phase.wrapping_add(self.lfo_inc);
            let step = (self.lfo_phase >> 25) as u8;
            if step != self.lfo_step {
                self.lfo_step = step;
                self.reapply_pm();
            }
        }
        let am = lfo_am(self.lfo_step);
        let drop = u32::from(BITS_MAX - self.bits.clamp(BITS_MIN, BITS_MAX));
        // エンベロープの拍（チップの時計で 432 クロックごと）
        self.eg_acc += u64::from(self.clock);
        let beat = 432 * u64::from(self.sr);
        while self.eg_acc >= beat {
            self.eg_acc -= beat;
            self.eg_counter = self.eg_counter.wrapping_add(1);
            let counter = self.eg_counter;
            for c in self.ch.iter_mut().take(self.used) {
                for o in &mut c.ops {
                    o.eg_tick(counter);
                }
            }
        }
        let mut out = [0.0f32; CHANNELS];
        for (i, (c, o)) in self.ch.iter_mut().zip(out.iter_mut()).enumerate() {
            if i >= self.used {
                break;
            }
            let s = (Self::channel_sample(c, am) >> drop) << drop;
            if audible & (1 << i) != 0 {
                *o = s as f32 / (OUT_MAX + 1) as f32;
            }
        }
        out
    }
}

impl Synth for Fm4Synth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.ch = [Channel::NEW; CHANNELS];
        for i in 0..CHANNELS {
            let p = patch::BUILTIN[0];
            self.load_patch(i, &p);
        }
        self.eg_acc = 0;
        self.eg_counter = 0;
        self.bits = BITS_MAX;
        self.lfo_phase = 0;
        self.lfo_step = 0;
        self.set_lfo(0);
    }

    fn key_range(&self, _ch: usize) -> (u8, u8) {
        // F ナンバーが 1 以上、ブロック 7 で 2047 以下に収まる音の高さ
        // 丸める前の値で比べる：1 ≤ 2 × 増分 ≤ 2047 × 2^7。2 × 増分 = Q16.16 の周波数 × 4608 ÷ クロック
        // （`two_inc` と同じ式で、Q16.16 の 2^16 は 2^21 の一部として約分してある）
        let clock = u64::from(self.clock);
        let fits = |key: u8| {
            let x = hz_q16(key, 0).saturating_mul(144 * 32);
            clock <= x && x <= (2047u64 << 7) * clock
        };
        key_range_where(fits)
    }

    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        if let Some(p) = Patch::from_bytes(patch) {
            self.load_patch(ch, &p);
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some(p) = patch::BUILTIN.get(usize::from(tone)) {
            let p = *p;
            self.load_patch(ch, &p);
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::PAN => {
                if let Some(c) = self.ch.get_mut(ch) {
                    c.pan = value.min(u32::from(PAN_MAX)) as u8;
                }
            }
            param::LFO => self.set_lfo(value.min(8) as u8),
            param::AMS => {
                if let Some(c) = self.ch.get_mut(ch) {
                    c.ams = value.min(3) as u8;
                }
            }
            param::PMS => {
                if ch < self.used {
                    self.ch[ch].pms = value.min(7) as u8;
                    self.apply_incs(ch);
                }
            }
            param::BITS => {
                self.bits = value.clamp(u32::from(BITS_MIN), u32::from(BITS_MAX)) as u8;
            }
            p if (param::SSG1..param::SSG1 + 4).contains(&p) => {
                if let Some(c) = self.ch.get_mut(ch) {
                    c.ops[usize::from(p - param::SSG1)].set_ssg(value.min(15) as u8);
                }
            }
            p if (param::SD1..param::SD1 + 4).contains(&p) && ch < self.used => {
                let cents = value.min(2 * param::SD_CENTER) as i32 - param::SD_CENTER as i32;
                self.ch[ch].sd[usize::from(p - param::SD1)] = cents as i16;
                self.update_pitch(ch);
            }
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::PAN => self.ch.get(ch).map(|c| u32::from(c.pan)),
            param::LFO => Some(u32::from(self.lfo)),
            param::AMS => self.ch.get(ch).map(|c| u32::from(c.ams)),
            param::PMS => self.ch.get(ch).map(|c| u32::from(c.pms)),
            param::BITS => Some(u32::from(self.bits)),
            p if (param::SSG1..param::SSG1 + 4).contains(&p) => self
                .ch
                .get(ch)
                .map(|c| u32::from(c.ops[usize::from(p - param::SSG1)].ssg)),
            p if (param::SD1..param::SD1 + 4).contains(&p) => self.ch.get(ch).map(|c| {
                (i32::from(c.sd[usize::from(p - param::SD1)]) + param::SD_CENTER as i32) as u32
            }),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if ch >= self.used {
            return;
        }
        let c = &mut self.ch[ch];
        c.key = key;
        c.vel = vel.min(15);
        Self::apply_volume(c);
        self.update_pitch(ch);
        let c = &mut self.ch[ch];
        // 帰還の履歴も、オペレーター 1 が鳴り終わっているときだけ消す（位相と同じ理由）
        if c.ops[0].is_silent() {
            c.fb = [0; 2];
        }
        for o in &mut c.ops {
            o.key_on();
        }
    }

    fn note_off(&mut self, ch: usize) {
        if let Some(c) = self.ch.get_mut(ch) {
            for o in &mut c.ops {
                o.key_off();
            }
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if ch >= self.used {
            return;
        }
        self.ch[ch].pitch_q8 = cents_q8;
        self.update_pitch(ch);
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.vel = vel.min(15);
            Self::apply_volume(c);
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let out = self.channel_out(audible);
        mix(&out, self.ch.iter().map(|c| c.pan), CHANNEL_GAIN)
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible);
        spread(&out, self.ch.iter().map(|c| c.pan), CHANNEL_GAIN, dst);
        true
    }

    /// 曲の終わりの余韻：鳴っている音のリリースが終わるまでの目安として 0.5 秒（リリースの最も遅い音色でも
    /// 大半が聞こえなくなる長さ。切れ目が目立つ音色は、曲の最後に休符を置く）。
    fn tail_frames(&self) -> u32 {
        let ringing = self
            .ch
            .iter()
            .take(self.used)
            .any(|c| c.ops.iter().any(|o| !o.is_silent()));
        if ringing {
            self.sr / 2
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests;
