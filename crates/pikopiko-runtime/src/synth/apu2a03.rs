//! ファミコンの 2A03（NES の APU）のシミュレータ。`#![no_std]` で、ヒープを使わない。
//! [`crate::Synth`] を実装する。
//!
//! 何のためにあるか：ファミコンの音（パルス 2・三角波・ノイズ）を、レジスタの制約ごと試聴できる
//! ようにするため。マイコンでも動く（整数で進め、`next` で確保しない）。DPCM は入れない
//! （サンプルの持ち方は `#sample` と一緒に別に決める）。
//!
//! 実機の約束（合わせてあるもの）：
//! - チャンネル 0・1 = パルス、2 = 三角波、3 = ノイズ。トラック A〜D がそのままチャンネル 0〜3。
//! - パルスは 11 ビットのタイマー T（0〜2047）。周波数 = クロック ÷ (16 × (T + 1))、8 段の
//!   デューティ列（12.5%・25%・50%・25% を反転した 75%）。T < 8 の音は鳴らない（実機と同じ）。
//! - 三角波は 11 ビットのタイマー。周波数 = クロック ÷ (32 × (T + 1))、32 段、音量の調整はなく
//!   鳴る・鳴らないだけ。止めるときは段を進めるのをやめ、止まった段の高さを出し続ける（実機と同じ。
//!   0 へ落とすと波の途中で段差ができてプチノイズになる。残った直流は [`DcBlocker`] がゆっくり除く）。
//!   次の音も止まった段から続けて進める（段を 0 に戻さない）。T < 2 の超高音は段を進めない。
//! - ノイズは 15 ビットのシフトレジスタ（初期値 1）。長周期は bit0 と bit1、短周期（金属的な音）は
//!   bit0 と bit6 の排他的論理和を戻す。周期は 16 段の表（NTSC の CPU クロック数）から選ぶ。
//! - 音量は 4 ビットの一定の音量（0〜15）で線形。MML の `v` がそのまま対応する（ハードウェアの
//!   エンベロープ・長さカウンターは持たない。`@env` で作る）。
//! - パルス 1・2 のスイープ（`%sweep_shift`・`%sweep_period`・`%sweep_neg`）。120Hz で動き、
//!   パルス 1 は引くときに 1 余分に引く（実機の違い）。目標が 0x7FF を超えるか T < 8 になると鳴り止む。
//!
//! - ミキサーは実機の非線形の式（パルスの組と、三角波・ノイズの組。nesdev の式）。音が重なるほど
//!   1 音あたりの音量が少し下がる。DPCM がない（実機で DPCM の値が 0 の）ときの釣り合いなので、
//!   三角波とノイズはパルスに比べて直線の近似より大きい（実機と同じ）。左右へは、組の出力を
//!   チャンネルの寄与の割合で分けて振る（`%pan` のため）。
//!
//! 合わせていないもの：出力回路のアナログの癖（フィルター・直流のずれ）。直流成分は
//! [`DcBlocker`] で除く。
//!
//! 帯域制限：実機の出力には折り返しのざらつきがないので、パルスの段差は既定で [`Blep`] で補う
//! （段差の時刻はカウンタの残りから求める。出す音は 1 サンプル遅れる）。三角波（細かい段）と
//! ノイズは補わないが、遅れをそろえるため同じ部品に通す。`%alias=1` で前の音（サンプルの時点で
//! 拾うだけ）に戻す。
//! スイープを使わない（`%sweep_shift=0`）ときの消音：実機は、スイープを使わなくても目標
//! （T + T >> 0 = 2T）が 0x7FF を超える低い音（T ≥ 0x400、約 109Hz 未満）を鳴らさない。ここでは
//! `%sweep_shift` が 0 なら目標を求めず、低い音も鳴らす（MML で低いパルスを書いたとき黙って消えない
//! ように）。スイープを使うときの消音は実機どおり。
//!
//! 時間はすべて整数で進める（1 サンプルごとにカウンタへクロック数を足し、「周期 × サンプルレート」を
//! 超えた分だけ状態を進める）。

#![forbid(unsafe_code)]

use super::common::{pan_gains, PAN_CENTER, PAN_MAX};
use crate::kit::Blep;
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, round_u32, DcBlocker, Synth};

/// 既定のクロック（Hz）。NTSC の CPU。
pub const DEFAULT_CLOCK_HZ: u32 = 1_789_773;

/// チャンネル数（パルス 2・三角波・ノイズ）。
pub const CHANNELS: usize = 4;
/// 三角波・ノイズのチャンネルの番号。
pub const TRIANGLE_CH: usize = 2;
pub const NOISE_CH: usize = 3;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `2a03` 音源の説明と同じ順。
pub mod param {
    /// `%noise_mode`：0 = 長周期（既定）、1 = 短周期（金属的な音）。
    pub const NOISE_MODE: u8 = 0;
    /// `%noise_period`：0〜15。ノイズの周期の表の番号（小さいほど高い）。
    pub const NOISE_PERIOD: u8 = 1;
    /// `%sweep_shift`：パルスのスイープの量（0 = 使わない、1〜7）。
    pub const SWEEP_SHIFT: u8 = 2;
    /// `%sweep_period`：スイープの間隔（0〜7、120Hz を (値 + 1) で割る）。
    pub const SWEEP_PERIOD: u8 = 3;
    /// `%sweep_neg`：0 = 音程が下がる（周期が伸びる）、1 = 上がる（実機の加算・減算の向きどおり）。
    pub const SWEEP_NEG: u8 = 4;
    /// `%pan`：0〜16（0 = 左、8 = 中央、16 = 右）。実機にはない拡張。
    pub const PAN: u8 = 5;
    /// `%alias`：0〜1。1 で帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする。
    /// 既定 0 はパルスの段差を帯域制限する（[`Blep`](crate::kit::Blep)）。
    pub const ALIAS: u8 = 6;
}

/// 音色番号（`@n`）はパルスのデューティ（0 = 12.5%、1 = 25%、2 = 50%、3 = 75%）。
pub const DUTY_MAX: u8 = 3;
const DEFAULT_DUTY: u8 = 2;
const DEFAULT_NOISE_PERIOD: u8 = 6;

/// パルスの 8 段のデューティ列。
const DUTY_SEQ: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

/// ノイズの周期の表（NTSC。LFSR を 1 段進めるまでの CPU クロック数）。
const NOISE_PERIODS: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];

/// 三角波の 32 段（15 から 0、0 から 15）。
const TRI_SEQ: [u8; 32] = [
    15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];

/// 三角波を初めに置く段（高さ 0）。曲の頭で直流の段差（プチノイズ）を出さないため。
const TRI_REST_STEP: u8 = 16;

/// 実機のミキサーの式（nesdev）の定数。パルスの組 = `95.88 / (8128 / (p1 + p2) + 100)`、
/// 三角波・ノイズの組 = `159.79 / (1 / (t / 8227 + n / 12241) + 100)`（値は 0〜15 の DAC の段）。
const PULSE_NUM: f32 = 95.88;
const PULSE_DEN: f32 = 8128.0;
const TND_NUM: f32 = 159.79;
const TND_TRI: f32 = 8227.0;
const TND_NOISE: f32 = 12241.0;
/// 全体の大きさ。パルス 1 つを音量 15 で鳴らしたときが、直線で足していたころ（係数 0.00752 × 1.6）
/// と同じ大きさになる値（ほかの音源と同じくらいの音量）。
const MASTER_GAIN: f32 = 0.007_52 * 1.6 * (PULSE_DEN + 100.0 * 15.0) / PULSE_NUM;

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Apu2a03Config {
    pub clock_hz: u32,
}

impl Default for Apu2a03Config {
    fn default() -> Self {
        Apu2a03Config {
            clock_hz: DEFAULT_CLOCK_HZ,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Channel {
    counter: u64,
    /// 今のパルスの段（0〜7）・三角波の段（0〜31）。
    step: u8,
    on: bool,
    key: u8,
    pitch_q8: i32,
    /// 4 ビットの音量（0〜15）。
    vol: u8,
    dc: DcBlocker,
    /// 段差の帯域制限（`%alias` 0 のとき。値は DAC の段）。
    blep: Blep,
}

#[derive(Debug, Clone, Copy)]
struct Sweep {
    /// スイープの数え上げ（(period + 1) から 0 まで）。
    divider: u8,
    /// 目標が範囲を超えて鳴り止んだ。
    muted: bool,
}

/// 2A03 の実体。
#[derive(Debug, Clone)]
pub struct Apu2a03Synth {
    clock: u64,
    sr: u64,
    used: usize,
    /// タイマー（チャンネル 0〜2、0〜2047）。スイープで動いた後の値。
    timer: [u16; 3],
    /// 音の高さ（鍵と `set_pitch` のずれ）から求めた、スイープで動かす前のタイマー。
    /// ビブラートなどで音の高さが変わったとき、スイープで動いた分（比）を保ったまま
    /// 新しい高さへ移すために覚えておく（[`Apu2a03Synth::retune`]）。
    nominal: [u16; 3],
    duty: [u8; 2],
    noise_mode: u8,
    noise_period: u8,
    sweep_shift: [u8; 2],
    sweep_period: [u8; 2],
    sweep_neg: [u8; 2],
    sweep: [Sweep; 2],
    /// 120Hz のハーフフレームの数え上げ。
    half_frame: u64,
    pans: [u8; 4],
    ch: [Channel; 4],
    lfsr: u16,
    noise_counter: u64,
    /// 帯域制限をやめるか（`%alias`）。
    alias: bool,
}

impl Apu2a03Synth {
    /// `channels` は使うチャンネル数（4 まで）。
    pub fn new(config: Apu2a03Config, sample_rate: u32, channels: usize) -> Self {
        let ch = Channel {
            counter: 0,
            step: 0,
            on: false,
            key: 69,
            pitch_q8: 0,
            vol: 0,
            dc: DcBlocker::new(sample_rate),
            blep: Blep::NEW,
        };
        let mut synth = Apu2a03Synth {
            clock: config.clock_hz.max(1) as u64,
            sr: sample_rate.max(1) as u64,
            used: channels.min(CHANNELS),
            timer: [0; 3],
            nominal: [0; 3],
            duty: [DEFAULT_DUTY; 2],
            noise_mode: 0,
            noise_period: DEFAULT_NOISE_PERIOD,
            sweep_shift: [0; 2],
            sweep_period: [0; 2],
            sweep_neg: [0; 2],
            sweep: [Sweep {
                divider: 0,
                muted: false,
            }; 2],
            half_frame: 0,
            pans: [PAN_CENTER; 4],
            ch: [ch; 4],
            lfsr: 1,
            noise_counter: 0,
            alias: false,
        };
        synth.reset();
        synth
    }

    pub fn clock_hz(&self) -> u32 {
        self.clock as u32
    }

    /// パルス・三角波（チャンネル 0〜2）のタイマーを書く（0〜2047 に丸める）。
    pub fn write_timer(&mut self, ch: usize, timer: u16) {
        if let Some(t) = self.timer.get_mut(ch) {
            *t = timer.min(2047);
            self.nominal[ch] = *t;
        }
    }

    /// タイマー（`ch` が 0〜2）。
    pub fn timer(&self, ch: usize) -> Option<u16> {
        self.timer.get(ch).copied()
    }

    /// 4 ビットの音量（0〜15）を書く。三角波は 0 でない値で鳴る。
    pub fn write_volume(&mut self, ch: usize, vol: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.vol = vol.min(15);
        }
    }

    /// 4 ビットの音量。
    pub fn volume(&self, ch: usize) -> Option<u8> {
        self.ch.get(ch).map(|c| c.vol)
    }

    /// パルスのデューティ（0〜3）を書く。
    pub fn write_duty(&mut self, ch: usize, duty: u8) {
        if let Some(d) = self.duty.get_mut(ch) {
            *d = duty.min(DUTY_MAX);
        }
    }

    /// ノイズの制御（長周期・短周期、周期の表の番号）を書く。書くたびにシフトレジスタは戻らない
    /// （実機と同じ）。
    pub fn write_noise(&mut self, short: bool, period: u8) {
        self.noise_mode = short as u8;
        self.noise_period = period.min(15);
    }

    /// チャンネルのパン位置（0〜16）を変える。レジスタとは別の、音源の外の振り分け。
    pub fn set_pan(&mut self, ch: usize, pos: u8) {
        if let Some(p) = self.pans.get_mut(ch) {
            *p = pos.min(PAN_MAX);
        }
    }

    /// チャンネルのパン位置。
    pub fn pan(&self, ch: usize) -> u8 {
        self.pans.get(ch).copied().unwrap_or(PAN_CENTER)
    }

    /// 周波数（Hz）からパルスのタイマー（0〜2047）を求める。
    pub fn pulse_timer_for(&self, hz: f64) -> u16 {
        if hz <= 0.0 {
            return 2047;
        }
        (round_u32(self.clock as f64 / (16.0 * hz)).clamp(1, 2048) - 1) as u16
    }

    /// 周波数（Hz）から三角波のタイマー（0〜2047）を求める。
    pub fn triangle_timer_for(&self, hz: f64) -> u16 {
        if hz <= 0.0 {
            return 2047;
        }
        (round_u32(self.clock as f64 / (32.0 * hz)).clamp(1, 2048) - 1) as u16
    }

    fn timer_for(&self, ch: usize, hz: f64) -> u16 {
        if ch == TRIANGLE_CH {
            self.triangle_timer_for(hz)
        } else {
            self.pulse_timer_for(hz)
        }
    }

    /// タイマーを進める周期（クロック数）。パルスは 2 × (T + 1)、三角波は (T + 1)。
    fn step_clocks(&self, ch: usize) -> u64 {
        let t = self.timer[ch] as u64 + 1;
        if ch == TRIANGLE_CH {
            t
        } else {
            2 * t
        }
    }

    /// 三角波の段を進めるか（鳴らしている・音量が 0 でない・超高音でない）。
    fn triangle_running(&self) -> bool {
        let c = &self.ch[TRIANGLE_CH];
        c.on && c.vol > 0 && self.timer[TRIANGLE_CH] >= 2
    }

    /// 音の高さが変わったとき（`set_pitch`）にタイマーを移す。スイープで動いた比
    /// （今のタイマー ÷ 動かす前のタイマー。どちらも T + 1 で比べる）を保ったまま、新しい高さの
    /// タイマーへ掛ける。スイープしていなければ新しい高さのタイマーそのものになる。整数で丸める。
    fn retune(&mut self, ch: usize, new_nominal: u16) {
        let old = self.nominal[ch] as u32 + 1;
        let cur = self.timer[ch] as u32 + 1;
        let new = new_nominal as u32 + 1;
        let t = (cur * new + old / 2) / old;
        self.timer[ch] = (t.clamp(1, 2048) - 1) as u16;
        self.nominal[ch] = new_nominal;
    }

    fn pulse_audible(&self, ch: usize) -> bool {
        self.timer[ch] >= 8 && !self.sweep[ch].muted
    }

    /// スイープを 1 回進める（ハーフフレームごと、パルスのみ）。
    fn clock_sweep(&mut self, ch: usize) {
        let shift = self.sweep_shift[ch];
        if shift == 0 {
            return;
        }
        let sw = &mut self.sweep[ch];
        if sw.divider > 0 {
            sw.divider -= 1;
            return;
        }
        sw.divider = self.sweep_period[ch];
        let t = self.timer[ch] as i32;
        let delta = t >> shift;
        let target = if self.sweep_neg[ch] != 0 {
            // パルス 1 は 1 余分に引く
            t - delta - (ch == 0) as i32
        } else {
            t + delta
        };
        if t < 8 || target > 0x7FF {
            sw.muted = true;
        } else if target >= 0 {
            self.timer[ch] = target as u16;
        }
    }

    fn step_lfsr(&mut self) {
        let tap = if self.noise_mode != 0 { 6 } else { 1 };
        let fb = (self.lfsr ^ (self.lfsr >> tap)) & 1;
        self.lfsr = (self.lfsr >> 1) | (fb << 14);
    }
}

impl Apu2a03Synth {
    /// 1 フレーム進め、チャンネルごとの音（パンと全体の倍率の前。鳴らさないチャンネルは 0）を返す。
    /// [`Synth::next`]（混ぜた音）と [`Synth::next_tracks`]（チャンネルごとの音）が共有する。
    fn channel_out(&mut self, audible: u32) -> [f32; 4] {
        let clock = self.clock;
        let sr = self.sr;

        // ハーフフレーム（120Hz）：スイープ
        self.half_frame += clock;
        let hf = (clock / 120).max(1) * sr;
        while self.half_frame >= hf {
            self.half_frame -= hf;
            self.clock_sweep(0);
            self.clock_sweep(1);
        }

        // パルス・三角波：タイマーが 1 周するたびに段を進める
        for i in 0..3 {
            if i == TRIANGLE_CH && !self.triangle_running() {
                // 止まった三角波は段を進めない（止まった高さを保つ）
                continue;
            }
            let period = self.step_clocks(i) * sr;
            let size = if i == TRIANGLE_CH { 32 } else { 8 };
            // パルスの段差を補う（三角波の細かい段は補わない）
            let level = if i != TRIANGLE_CH && self.pulse_audible(i) {
                self.ch[i].vol as f32
            } else {
                0.0
            };
            let duty = DUTY_SEQ[self.duty.get(i).copied().unwrap_or(0) as usize];
            let band_limit = !self.alias && level > 0.0;
            let c = &mut self.ch[i];
            c.blep.advance(
                &mut c.counter,
                period,
                clock,
                &mut c.step,
                size,
                band_limit,
                |st| duty[st as usize] as f32 * level,
            );
        }

        // ノイズ：周期の表のクロック数ごとにシフトレジスタを進める
        self.noise_counter += clock;
        let nth = NOISE_PERIODS[self.noise_period as usize] as u64 * sr;
        while self.noise_counter >= nth {
            self.noise_counter -= nth;
            self.step_lfsr();
        }

        // 各チャンネルの DAC の段（0〜15）。帯域制限するときは部品に通す（1 サンプル遅れる）
        let mut dac = [0.0f32; 4];
        for (i, d) in dac.iter_mut().enumerate().take(self.used) {
            let c = &self.ch[i];
            let raw = match i {
                0 | 1 => {
                    if self.pulse_audible(i)
                        && DUTY_SEQ[self.duty[i] as usize][c.step as usize] != 0
                    {
                        c.vol as f32
                    } else {
                        0.0
                    }
                }
                // 止まっていても、止まった段の高さを出す
                TRIANGLE_CH => TRI_SEQ[c.step as usize] as f32,
                _ => {
                    if self.lfsr & 1 == 0 {
                        c.vol as f32
                    } else {
                        0.0
                    }
                }
            };
            *d = if self.alias {
                raw
            } else {
                self.ch[i].blep.process(raw)
            };
        }

        // 実機の非線形のミキサー（鳴らすチャンネルだけを組に足す）。組の出力をチャンネルの寄与の
        // 割合で分ける：パルスは p_i × 95.88 / (8128 + 100 (p1 + p2))、三角波・ノイズは
        // 寄与 x_i（t / 8227・n / 12241）× 159.79 / (1 + 100 Σx)。どちらも元の式と同じ和になる。
        let on = |i: usize| audible & (1 << i) != 0;
        let heard = |i: usize| if on(i) { dac[i].max(0.0) } else { 0.0 };
        let pulse_k = PULSE_NUM / (PULSE_DEN + 100.0 * (heard(0) + heard(1)));
        let x_tri = heard(TRIANGLE_CH) / TND_TRI;
        let x_noise = heard(3) / TND_NOISE;
        let tnd_k = TND_NUM / (1.0 + 100.0 * (x_tri + x_noise));
        let gains = [pulse_k, pulse_k, tnd_k / TND_TRI, tnd_k / TND_NOISE];

        let mut out = [0.0f32; 4];
        for (i, o) in out.iter_mut().enumerate().take(self.used) {
            let s = self.ch[i].dc.process(dac[i] * gains[i]);
            if on(i) {
                *o = s;
            }
        }
        out
    }
}

impl Synth for Apu2a03Synth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.timer = [0; 3];
        self.nominal = [0; 3];
        self.duty = [DEFAULT_DUTY; 2];
        self.noise_mode = 0;
        self.noise_period = DEFAULT_NOISE_PERIOD;
        self.sweep_shift = [0; 2];
        self.sweep_period = [0; 2];
        self.sweep_neg = [0; 2];
        for s in &mut self.sweep {
            s.divider = 0;
            s.muted = false;
        }
        for c in &mut self.ch {
            c.counter = 0;
            c.step = 0;
            c.on = false;
            c.vol = 0;
            c.pitch_q8 = 0;
            c.dc.reset();
            c.blep = Blep::NEW;
        }
        self.alias = false;
        self.ch[TRIANGLE_CH].step = TRI_REST_STEP;
        self.half_frame = 0;
        self.lfsr = 1;
        self.noise_counter = 0;
        self.pans = [PAN_CENTER; 4];
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        ch == NOISE_CH
    }

    fn key_range(&self, ch: usize) -> (u8, u8) {
        if ch == NOISE_CH {
            return (0, 127);
        }
        // タイマー（11 ビット）に収まる音の高さ
        let div = if ch == TRIANGLE_CH { 32.0 } else { 16.0 };
        let fits = |key: u8| {
            let p = self.clock as f64 / (div * key_to_hz(key));
            (1.0..=2048.0).contains(&p)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
        (lo, hi.max(lo))
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        // 音色はパルスのデューティだけ。三角波・ノイズには音色がない
        if ch < 2 {
            self.write_duty(ch, tone);
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::NOISE_MODE => self.noise_mode = (value != 0) as u8,
            param::NOISE_PERIOD => self.noise_period = value.min(15) as u8,
            param::SWEEP_SHIFT => {
                if ch < 2 {
                    self.sweep_shift[ch] = value.min(7) as u8;
                }
            }
            param::SWEEP_PERIOD => {
                if ch < 2 {
                    self.sweep_period[ch] = value.min(7) as u8;
                }
            }
            param::SWEEP_NEG => {
                if ch < 2 {
                    self.sweep_neg[ch] = (value != 0) as u8;
                }
            }
            param::PAN => self.set_pan(ch, value.min(PAN_MAX as u32) as u8),
            param::ALIAS => self.alias = value != 0,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::NOISE_MODE => Some(self.noise_mode as u32),
            param::NOISE_PERIOD => Some(self.noise_period as u32),
            param::SWEEP_SHIFT => self.sweep_shift.get(ch).map(|&v| v as u32).or(Some(0)),
            param::SWEEP_PERIOD => self.sweep_period.get(ch).map(|&v| v as u32).or(Some(0)),
            param::SWEEP_NEG => self.sweep_neg.get(ch).map(|&v| v as u32).or(Some(0)),
            param::PAN => (ch < CHANNELS).then(|| self.pan(ch) as u32),
            param::ALIAS => Some(self.alias as u32),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if ch >= CHANNELS {
            return;
        }
        if ch != NOISE_CH {
            self.ch[ch].key = key;
            self.timer[ch] = self.timer_for(ch, key_to_hz(key) * pitch_ratio(self.ch[ch].pitch_q8));
            self.nominal[ch] = self.timer[ch];
            if ch != TRIANGLE_CH {
                // パルスは音を出すたびに段を戻す（実機も 4 番目のレジスタを書くと戻る）。三角波は
                // 止まった段から続ける（戻すと高さが飛んでプチノイズになる）
                self.ch[ch].step = 0;
            }
            if ch < 2 {
                // 新しい音でスイープをやり直す
                self.sweep[ch].divider = self.sweep_period[ch];
                self.sweep[ch].muted = false;
            }
        }
        self.ch[ch].on = true;
        self.ch[ch].vol = vel.min(15);
    }

    fn note_off(&mut self, ch: usize) {
        if ch >= CHANNELS {
            return;
        }
        self.ch[ch].on = false;
        self.ch[ch].vol = 0;
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if ch >= CHANNELS || self.ch[ch].pitch_q8 == cents_q8 {
            return;
        }
        self.ch[ch].pitch_q8 = cents_q8;
        // ノイズは音の高さを持たない。鳴っている音には今すぐ効かせる。スイープで動いた分は保つ
        // （ビブラートが毎フレーム音の高さを書いても、スイープが元の高さに戻されない）
        if ch != NOISE_CH && self.ch[ch].on {
            let t = self.timer_for(ch, key_to_hz(self.ch[ch].key) * pitch_ratio(cents_q8));
            self.retune(ch, t);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if ch >= CHANNELS || !self.ch[ch].on {
            return;
        }
        self.ch[ch].vol = vel.min(15);
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let out = self.channel_out(audible);
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        for (i, s) in out.iter().enumerate() {
            let (gl, gr) = pan_gains(self.pans[i]);
            l += s * MASTER_GAIN * gl;
            r += s * MASTER_GAIN * gr;
        }
        [l, r]
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible);
        for ((d, s), pan) in dst.iter_mut().zip(out.iter()).zip(self.pans.iter()) {
            let (gl, gr) = pan_gains(*pan);
            *d = [s * MASTER_GAIN * gl, s * MASTER_GAIN * gr];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth() -> Apu2a03Synth {
        Apu2a03Synth::new(Apu2a03Config::default(), 48_000, 4)
    }

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす（9 倍音の折り返しの成分で比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut c = Apu2a03Synth::new(Apu2a03Config::default(), 48_000, 1);
            c.set_param(0, param::ALIAS, alias);
            c.note_on(0, 105, 15);
            let mut x = [0.0f32; 48_000];
            for s in x.iter_mut() {
                *s = c.next(u32::MAX)[0];
            }
            let f0 = c.clock as f32 / (16.0 * (c.timer[0] as f32 + 1.0));
            let a = (9.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }

    /// ミキサーは非線形：2 つのパルスを重ねた大きさは、1 つの 2 倍より小さい。
    #[test]
    fn mixer_compresses_overlapping_pulses() {
        let peak = |chans: &[usize]| {
            let mut c = synth();
            c.set_param(0, param::ALIAS, 1);
            for &ch in chans {
                c.note_on(ch, 60, 15);
            }
            (0..4_800)
                .map(|_| c.next(u32::MAX)[0].abs())
                .fold(0.0f32, f32::max)
        };
        let one = peak(&[0]);
        let two = peak(&[0, 1]);
        assert!(two < one * 1.95 && two > one * 1.6, "{one} {two}");
    }

    #[test]
    fn registers_follow_note_events() {
        let mut c = synth();
        c.note_on(0, 69, 12);
        // round(1789773 / (16 × 440)) - 1 = 253
        assert_eq!(c.timer(0), Some(253));
        assert_eq!(c.volume(0), Some(12));
        c.note_on(2, 57, 1);
        // 三角波は 1 オクターブ下でも同じ式の半分の周波数: round(1789773 / (32 × 220)) - 1 = 253
        assert_eq!(c.timer(2), Some(253));
        c.note_off(0);
        assert_eq!(c.volume(0), Some(0));
        c.note_on(3, 60, 9);
        assert!(c.is_unpitched(3));
        assert!(!c.is_unpitched(2));
    }

    #[test]
    fn timer_is_clamped_to_eleven_bits() {
        let c = synth();
        assert_eq!(c.pulse_timer_for(1.0), 2047);
        assert_eq!(c.pulse_timer_for(1.0e9), 0);
        let (lo, hi) = c.key_range(0);
        assert!(lo > 20 && hi == 127);
        // 三角波は同じタイマーで 1 オクターブ低い
        assert!(c.key_range(2).0 < lo);
    }

    #[test]
    fn duty_comes_from_the_tone_number() {
        let mut c = synth();
        c.set_tone(1, 0);
        assert_eq!(c.duty[1], 0);
        c.set_tone(1, 99);
        assert_eq!(c.duty[1], DUTY_MAX);
        c.set_tone(2, 1); // 三角波は音色を持たない
        assert_eq!(c.duty, [DEFAULT_DUTY, DUTY_MAX]);
    }

    #[test]
    fn pulse_below_timer_eight_is_silent() {
        let mut c = synth();
        c.write_timer(0, 7);
        c.write_volume(0, 15);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            peak = peak.max(c.next(0b1111)[0].abs());
        }
        assert_eq!(peak, 0.0);
    }

    #[test]
    fn each_channel_makes_sound() {
        for ch in 0..4 {
            let mut c = synth();
            c.note_on(ch, 69, 15);
            let mut peak = 0.0f32;
            for _ in 0..9600 {
                peak = peak.max(c.next(0b1111)[0].abs());
            }
            assert!(peak > 0.01, "ch {ch}: {peak}");
        }
    }

    #[test]
    fn noise_short_mode_repeats_sooner() {
        // 長周期は 32767 段、短周期は 93 段で一巡する
        let run = |short: bool| {
            let mut c = synth();
            c.write_noise(short, 0);
            let start = c.lfsr;
            let mut n = 0u32;
            loop {
                c.step_lfsr();
                n += 1;
                if c.lfsr == start || n > 40_000 {
                    return n;
                }
            }
        };
        assert_eq!(run(false), 32_767);
        assert_eq!(run(true), 93);
    }

    #[test]
    fn sweep_up_raises_the_timer_and_mutes_on_overflow() {
        let mut c = synth();
        c.set_param(0, param::SWEEP_SHIFT, 1);
        c.set_param(0, param::SWEEP_PERIOD, 0);
        c.set_param(0, param::SWEEP_NEG, 1);
        c.note_on(0, 69, 15);
        let t0 = c.timer(0).unwrap();
        // ハーフフレーム 1 回分（実機の 1/120 秒）
        for _ in 0..(48_000 / 120 + 2) {
            c.next(0b1111);
        }
        // 引くスイープでタイマーが小さくなる（音が高くなる）
        assert!(c.timer(0).unwrap() < t0);
        let mut d = synth();
        d.set_param(0, param::SWEEP_SHIFT, 1);
        d.write_timer(0, 1500);
        d.note_on(0, 20, 15); // タイマーが大きい低音
        for _ in 0..(48_000 / 30) {
            d.next(0b1111);
        }
        assert!(d.sweep[0].muted);
    }

    #[test]
    fn set_pitch_is_idempotent() {
        let mut c = synth();
        c.note_on(0, 69, 15);
        c.write_timer(0, 100);
        c.set_pitch(0, 0); // 同じ値なら何もしない（スイープを壊さない）
        assert_eq!(c.timer(0), Some(100));
    }

    #[test]
    fn pan_positions() {
        let mut c = synth();
        assert_eq!(c.pan(1), 8);
        c.set_param(1, param::PAN, 40);
        assert_eq!(c.pan(1), 16);
        c.reset();
        assert_eq!(c.pan(1), 8);
    }

    /// 三角波だけを鳴らしたときの、隣り合うサンプルの差の最大（プチノイズの目安）。
    fn max_jump(c: &mut Apu2a03Synth, prev: &mut f32, n: usize) -> f32 {
        let mut m = 0.0f32;
        for _ in 0..n {
            let x = c.next(1 << TRIANGLE_CH)[0];
            m = m.max((x - *prev).abs());
            *prev = x;
        }
        m
    }

    #[test]
    fn triangle_starts_silent_and_keeps_its_level_on_note_off() {
        let mut c = synth();
        // 曲の頭は高さ 0 の段から始まり、直流の段差を出さない
        let mut prev = 0.0f32;
        assert!(max_jump(&mut c, &mut prev, 480) < 1e-6);
        c.note_on(TRIANGLE_CH, 45, 15);
        let steady = max_jump(&mut c, &mut prev, 4800);
        // 波の途中で止めても、続けて鳴らしても、波形の 1 段より大きな段差を出さない
        for _ in 0..3 {
            for _ in 0..37 {
                c.next(1 << TRIANGLE_CH);
            }
            prev = c.next(1 << TRIANGLE_CH)[0];
            c.note_off(TRIANGLE_CH);
            let step = c.ch[TRIANGLE_CH].step;
            let off = max_jump(&mut c, &mut prev, 2400);
            // 止まった段のまま進まない
            assert_eq!(c.ch[TRIANGLE_CH].step, step);
            c.note_on(TRIANGLE_CH, 52, 15);
            let on = max_jump(&mut c, &mut prev, 2400);
            assert!(off <= steady * 1.5, "off {off} steady {steady}");
            assert!(on <= steady * 1.5, "on {on} steady {steady}");
        }
    }

    #[test]
    fn set_pitch_keeps_the_sweep() {
        let mut c = synth();
        // 周期が伸びる向き（音程が下がる）のスイープ
        c.set_param(0, param::SWEEP_SHIFT, 3);
        c.set_param(0, param::SWEEP_PERIOD, 0);
        c.set_param(0, param::SWEEP_NEG, 0);
        c.note_on(0, 72, 15);
        let start = c.timer(0).unwrap();
        for _ in 0..1200 {
            c.next(0b1111);
        }
        let swept = c.timer(0).unwrap();
        assert!(swept > start, "{start} {swept}");
        // ビブラートのように音の高さを少し動かしても、スイープで動いた分は残る
        c.set_pitch(0, 50 * 256);
        let up = c.timer(0).unwrap();
        assert!(up < swept && up > start, "{start} {swept} {up}");
        c.set_pitch(0, 0);
        assert!(c.timer(0).unwrap().abs_diff(swept) <= 1);
        // スイープしていなければ、新しい高さのタイマーそのもの
        let mut d = synth();
        d.note_on(1, 72, 15);
        d.set_pitch(1, 50 * 256);
        assert_eq!(
            d.timer(1),
            Some(d.pulse_timer_for(key_to_hz(72) * pitch_ratio(50 * 256)))
        );
    }
}
