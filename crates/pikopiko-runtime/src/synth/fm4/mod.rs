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
//! - `next` で確保しない。
//!
//! まだ持たないもの：SSG-EG、3 チャンネル目の特殊モード。

#![forbid(unsafe_code)]

mod op;
pub mod patch;
mod tables;

pub use op::OpParams;
pub use patch::Patch;

use super::common::{mix, spread, PAN_CENTER, PAN_MAX};
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, Synth};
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
    /// 今の音の F ナンバーとブロック（音程の揺れの前）。
    fnum: u16,
    block: u8,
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
        fnum: 0,
        block: 0,
    };
}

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
    /// 返すのは `(fnum, block)`。
    pub fn fnum_block(&self, hz: f64) -> (u16, u8) {
        // チップの 1 サンプル（144 クロック）あたりの位相の増分（20 ビットで 1 周期）の 2 倍 = fnum << block
        let two_inc = hz * (1u64 << 21) as f64 * 144.0 / self.clock as f64;
        let mut x = if two_inc.is_nan() || two_inc <= 0.0 {
            0
        } else {
            two_inc as u64
        };
        let mut block = 0u8;
        while x >= 2048 << block && block < 7 {
            block += 1;
        }
        x >>= block;
        ((x as u16).min(2047), block)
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

    /// チャンネルの音の高さから F ナンバーとブロックを決め、位相の増分を作り直す。
    fn update_pitch(&mut self, ch: usize) {
        let c = &self.ch[ch];
        let hz = key_to_hz(c.key) * pitch_ratio(c.pitch_q8);
        let (fnum, block) = self.fnum_block(hz);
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
        let kc = Self::keycode(c.fnum, c.block);
        // F ナンバーの揺れ：2^(セント/1200) − 1 ≒ セント × ln2 / 1200（0.1 セントの単位で 17312 ≒ 12000 / ln2）
        let delta = i32::from(c.fnum) * PMS_DEPTH[usize::from(c.pms & 7)] * pm / (32 * 17_312);
        let fnum = (i32::from(c.fnum) + delta).max(0) as u32;
        let base = (fnum << c.block) >> 1;
        for o in &mut c.ops {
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
        let fits = |key: u8| {
            let two_inc = key_to_hz(key) * (1u64 << 21) as f64 * 144.0 / self.clock as f64;
            (1.0..=(2047u64 << 7) as f64).contains(&two_inc)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
        (lo, hi.max(lo))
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
mod tests {
    use super::*;

    fn render(s: &mut Fm4Synth, n: usize) -> ([f32; 2], f32) {
        let mut peak = 0.0f32;
        let mut last = [0.0; 2];
        for _ in 0..n {
            last = s.next(u32::MAX);
            peak = peak.max(last[0].abs());
        }
        (last, peak)
    }

    #[test]
    fn fnum_block_follows_the_octave() {
        let s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        let (f1, b1) = s.fnum_block(440.0);
        let (f2, b2) = s.fnum_block(880.0);
        // 1 オクターブ上はブロックが 1 つ上がり、F ナンバーはほぼ同じ
        assert_eq!(b2, b1 + 1);
        assert!(f1.abs_diff(f2) <= 1, "{f1} {f2}");
        assert!((1024..2048).contains(&f1));
    }

    #[test]
    fn every_builtin_tone_sounds_and_releases() {
        for tone in 0..TONES as u8 {
            let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
            s.set_tone(0, tone);
            s.note_on(0, 60, 15);
            let (_, peak) = render(&mut s, 24_000);
            assert!(peak > 0.05, "@{tone} の大きさ {peak}");
            assert!(peak <= CHANNEL_GAIN + 1e-6);
            s.note_off(0);
            let (_, _) = render(&mut s, 48_000 * 4);
            let (_, tail) = render(&mut s, 4_800);
            assert!(tail < 1e-3, "@{tone} が離した後も鳴る {tail}");
            assert_eq!(s.tail_frames(), 0);
        }
    }

    #[test]
    fn volume_scales_only_carriers() {
        let mut loud = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        let mut soft = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        loud.note_on(0, 69, 15);
        soft.note_on(0, 69, 11);
        let (_, a) = render(&mut loud, 4_800);
        let (_, b) = render(&mut soft, 4_800);
        // 4 段 = 12dB（約 1/4）
        let ratio = b / a;
        assert!((0.2..0.3).contains(&ratio), "{ratio}");
        let mut mute = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        mute.note_on(0, 69, 0);
        assert_eq!(render(&mut mute, 480).1, 0.0);
    }

    #[test]
    fn sine_tone_has_the_right_pitch() {
        // @0（サイン波）を 1 秒鳴らし、ゼロを上へ横切る回数で周波数を測る
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.note_on(0, 69, 15);
        let mut prev = 0.0f32;
        let mut crossings = 0;
        for _ in 0..48_000 {
            let x = s.next(1)[0];
            if prev <= 0.0 && x > 0.0 {
                crossings += 1;
            }
            prev = x;
        }
        assert!((438..=442).contains(&crossings), "{crossings}");
    }

    #[test]
    fn patch_bytes_round_trip() {
        for p in patch::BUILTIN {
            assert_eq!(Patch::from_bytes(&p.to_bytes()), Some(p));
        }
        assert_eq!(Patch::from_bytes(&[0; 41]), None);
        // 範囲の外は収める
        let p = Patch::from_bytes(&[255; crate::PATCH_LEN]).unwrap();
        assert_eq!((p.alg, p.fb, p.ops[0].ar, p.ops[0].tl), (7, 7, 31, 127));
        // バイト列で入れた音色は、構造体で入れたものと同じ音
        let mut a = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        let mut b = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        a.load_patch(0, &patch::BUILTIN[4]);
        b.set_patch(0, &patch::BUILTIN[4].to_bytes());
        a.note_on(0, 60, 15);
        b.note_on(0, 60, 15);
        for _ in 0..4800 {
            assert_eq!(a.next(1), b.next(1));
        }
    }

    #[test]
    fn pan_moves_the_channel() {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::PAN, 0);
        s.note_on(0, 69, 15);
        let mut r = 0.0f32;
        for _ in 0..2_000 {
            r = r.max(s.next(1)[1].abs());
        }
        assert_eq!(r, 0.0);
    }

    /// 10ms ごとの最大の大きさを並べる。
    fn peaks(s: &mut Fm4Synth, windows: usize) -> ([f32; 64], usize) {
        let mut out = [0.0f32; 64];
        let n = windows.min(64);
        for p in out.iter_mut().take(n) {
            for _ in 0..480 {
                *p = p.max(s.next(1)[0].abs());
            }
        }
        (out, n)
    }

    #[test]
    fn lfo_off_or_depth_zero_changes_nothing() {
        let run = |lfo: u32, ams: u32, pms: u32| {
            let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
            let mut p = patch::BUILTIN[1];
            for o in &mut p.ops {
                o.am = 1;
            }
            s.load_patch(0, &p);
            s.set_param(0, param::LFO, lfo);
            s.set_param(0, param::AMS, ams);
            s.set_param(0, param::PMS, pms);
            s.note_on(0, 64, 15);
            (0..9_600).map(|_| s.next(1)).collect::<std::vec::Vec<_>>()
        };
        let plain = run(0, 0, 0);
        // LFO が止まっていれば深さを選んでも揺れない、深さが 0 なら LFO が動いても揺れない
        assert_eq!(run(0, 3, 7), plain);
        assert_eq!(run(8, 0, 0), plain);
        assert_ne!(run(8, 3, 0), plain);
        assert_ne!(run(8, 0, 7), plain);
    }

    #[test]
    fn ams_wobbles_only_am_operators() {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        let mut p = patch::BUILTIN[0];
        for o in &mut p.ops {
            o.am = 1;
        }
        s.load_patch(0, &p);
        s.set_param(0, param::LFO, 6); // 約 9.6Hz：10ms の窓で山と谷を拾える
        s.set_param(0, param::AMS, 3);
        s.note_on(0, 69, 15);
        let _ = render(&mut s, 4_800);
        let (w, n) = peaks(&mut s, 40);
        let (lo, hi) = w[..n]
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        // 11.8dB（約 3.9 倍）の揺れ：大きい窓と小さい窓が 3 倍より離れる
        assert!(hi / lo > 3.0, "{hi} {lo}");
        // AM が 0 の音色は揺れない
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::LFO, 6);
        s.set_param(0, param::AMS, 3);
        s.note_on(0, 69, 15);
        let _ = render(&mut s, 4_800);
        let (w, n) = peaks(&mut s, 40);
        let (lo, hi) = w[..n]
            .iter()
            .fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
        assert!(hi / lo < 1.05, "{hi} {lo}");
    }

    #[test]
    fn pms_wobbles_the_pitch() {
        // ゆっくりの LFO（約 4Hz）と深い揺れ（80 セント）：1/8 秒ごとのゼロ交差の数が上下する
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::LFO, 1);
        s.set_param(0, param::PMS, 7);
        s.note_on(0, 81, 15); // 880Hz
        let mut counts = [0u32; 16];
        let mut prev = 0.0f32;
        for c in &mut counts {
            for _ in 0..6_000 {
                let x = s.next(1)[0];
                if prev <= 0.0 && x > 0.0 {
                    *c += 1;
                }
                prev = x;
            }
        }
        let lo = *counts.iter().min().unwrap();
        let hi = *counts.iter().max().unwrap();
        // 80 セント ≒ ±4.7%：110 回の前後で 6 回以上の差
        assert!(hi - lo >= 6, "{counts:?}");
        assert!(
            (100..=120).contains(&lo) && (100..=120).contains(&hi),
            "{counts:?}"
        );
    }

    #[test]
    fn bits_coarsen_the_output() {
        // チャンネルの値（±8191）に戻し、落とした下の桁が 0 か（9 ビットなら 32 の倍数）を数える
        let off_grid = |bits: u32| {
            let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
            s.set_param(0, param::BITS, bits);
            s.note_on(0, 69, 15);
            (0..4_800)
                .map(|_| {
                    let x = s.next(1)[0] / CHANNEL_GAIN * (OUT_MAX + 1) as f32;
                    (x + 0.5 * x.signum()) as i32
                })
                .filter(|v| v % 32 != 0)
                .count()
        };
        assert_eq!(off_grid(9), 0);
        assert!(off_grid(14) > 1_000);
        // 範囲の外は収める
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::BITS, 3);
        assert_eq!(s.param(0, param::BITS), Some(9));
        s.reset();
        assert_eq!(s.param(0, param::BITS), Some(14));
    }

    /// 続けて弾いた音（前の音のリリースの途中）で、波形が飛ばない（プチノイズにならない）。
    #[test]
    fn retrigger_does_not_click() {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.note_on(0, 45, 15);
        let mut prev = [0.0f32; 2];
        let mut max_body = 0.0f32;
        for _ in 0..4_800 {
            let x = s.next(1);
            max_body = max_body.max((x[0] - prev[0]).abs());
            prev = x;
        }
        // 同じ高さ・別の高さで弾き直す（離してすぐ）
        let mut max_edge = 0.0f32;
        for key in [45, 52] {
            s.note_off(0);
            s.note_on(0, key, 15);
            for _ in 0..480 {
                let x = s.next(1);
                max_edge = max_edge.max((x[0] - prev[0]).abs());
                prev = x;
            }
        }
        assert!(max_edge < max_body * 2.0, "{max_edge} {max_body}");
        // 止まった状態から弾いた音は、毎回同じ（位相を 0 から）
        let first = |s: &mut Fm4Synth| (0..480).map(|_| s.next(1)).collect::<std::vec::Vec<_>>();
        let mut a = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        a.note_on(0, 60, 15);
        let one = first(&mut a);
        a.note_off(0);
        for _ in 0..48_000 * 2 {
            a.next(1);
        }
        a.note_on(0, 60, 15);
        assert_eq!(first(&mut a), one);
    }
}
