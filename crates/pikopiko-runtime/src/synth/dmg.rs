//! ゲームボーイ（DMG）の APU のシミュレータ。`#![no_std]` で、ヒープを使わない。
//! [`crate::Synth`] を実装する。
//!
//! 何のためにあるか：ゲームボーイの音（パルス 2・波形メモリ・ノイズ）を、レジスタの制約ごと
//! 試聴できるようにするため。マイコンでも動く（整数で進め、`next` で確保しない）。
//!
//! 実機の約束（合わせてあるもの）：
//! - チャンネル 0・1 = パルス、2 = 波形メモリ、3 = ノイズ。トラック A〜D がそのままチャンネル 0〜3。
//! - パルスは 11 ビットの値 X（0〜2047）。周波数 = 131072 ÷ (2048 − X) Hz。8 段のデューティ列
//!   （12.5%・25%・50%・75%）。
//! - 波形チャンネルは 11 ビットの値 X、32 個の 4 ビットの波形メモリ（`@wave`）。周波数 =
//!   65536 ÷ (2048 − X) Hz。出力の大きさは 4 段（消音・100%・50%・25%）。MML の `v` は
//!   0 = 消音、1〜5 = 25%、6〜10 = 50%、11〜15 = 100% に対応する。
//! - ノイズは 15 ビットのシフトレジスタ（初期値 0x7FFF）。bit0 と bit1 の排他的論理和を戻し、
//!   7 ビット幅（`%noise_width=1`）では bit6 にも戻す（金属的な音）。周期は
//!   クロック ÷ (除数 r × 2^シフト s)（r = 0 は 0.5 として扱う）に合わせる。
//! - 音量は 4 ビット（0〜15）で線形（パルス・ノイズ）。ハードウェアのエンベロープ・長さカウンターは
//!   持たない（`@env` で作る）。
//! - パルス 1 のスイープ（`%sweep_shift`・`%sweep_period`・`%sweep_neg`）。128Hz の
//!   `%sweep_period` 回ごとに動き（実機の間隔のレジスタと同じ値。0 はスイープしない）、
//!   目標が 2047 を超えると鳴り止む。
//!
//! 合わせていないもの：出力回路のアナログの癖（DC のずれ・フィルター）。直流成分は
//! [`DcBlocker`] で除く。
//!
//! 帯域制限：実機の出力には折り返しのざらつきがないので、パルスと波形メモリの段差は既定で
//! [`Blep`] で補う（段差の時刻はカウンタの残りから求める。出す音は 1 サンプル遅れる）。ノイズは
//! 補わないが、遅れをそろえるため同じ部品に通す。`%alias=1` で前の音（サンプルの時点で拾うだけ）
//! に戻す。
//!
//! 時間はすべて整数で進める。

#![forbid(unsafe_code)]

use super::common::{
    builtin_wave, load_wave, mix, spread, BUILTIN_WAVES, PAN_CENTER, PAN_MAX, WAVE_LEN,
};
use crate::kit::Blep;
use crate::pitch::{clock_div, clock_div_fits, hz_q16, hz_to_q16, key_range_where};
use crate::{DcBlocker, Synth};

/// 既定のクロック（Hz）。
pub const DEFAULT_CLOCK_HZ: u32 = 4_194_304;

/// チャンネル数（パルス 2・波形メモリ・ノイズ）。
pub const CHANNELS: usize = 4;
/// 波形・ノイズのチャンネルの番号。
pub const WAVE_CH: usize = 2;
pub const NOISE_CH: usize = 3;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `dmg` 音源の説明と同じ順。
pub mod param {
    /// `%noise_shift`：0〜15。ノイズのクロックのシフト（大きいほど低い）。14・15 ではシフトレジスタが
    /// 進まず、ノイズは止まる（実機と同じ）。
    pub const NOISE_SHIFT: u8 = 0;
    /// `%noise_div`：0〜7。ノイズのクロックの除数（0 は 0.5 として扱う）。
    pub const NOISE_DIV: u8 = 1;
    /// `%noise_width`：0 = 15 ビット（既定）、1 = 7 ビット（金属的な音）。
    pub const NOISE_WIDTH: u8 = 2;
    /// `%sweep_shift`：パルス 1 のスイープの量（0 = 使わない、1〜7）。
    pub const SWEEP_SHIFT: u8 = 3;
    /// `%sweep_period`：スイープの間隔（0〜7）。1〜7 は 128Hz の 値 回ごとに動く。0 はスイープしない
    /// （実機の間隔のレジスタと同じ。2A03 の (値 + 1) 回ごととは違う）。
    pub const SWEEP_PERIOD: u8 = 4;
    /// `%sweep_neg`：0 = 音程が上がる、1 = 下がる（実機の加算・減算の向きどおり）。
    pub const SWEEP_NEG: u8 = 5;
    /// `%pan`：0〜16（0 = 左、8 = 中央、16 = 右）。実機のステレオの振り分けとは別の拡張。
    pub const PAN: u8 = 6;
    /// `%alias`：0〜1。1 で帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする。
    /// 既定 0 はパルスと波形メモリの段差を帯域制限する（[`Blep`](crate::kit::Blep)）。
    pub const ALIAS: u8 = 7;
}

/// パルスの音色番号（`@n`）はデューティ（0 = 12.5%、1 = 25%、2 = 50%、3 = 75%）。
/// 波形チャンネルの音色番号は内蔵波形の番号（0〜7）。
pub const DUTY_MAX: u8 = 3;
const DEFAULT_DUTY: u8 = 2;
const DEFAULT_WAVE_TONE: u8 = 0;

const DUTY_SEQ: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];

/// ノイズのシフトがこの値以上なら、シフトレジスタを進めない（実機の 14・15）。
const NOISE_SHIFT_STOP: u8 = 14;

/// チャンネルあたりの大きさ。
const CHANNEL_GAIN: f32 = 0.22;

#[derive(Debug, Clone, Copy)]
struct Channel {
    counter: u64,
    step: u8,
    on: bool,
    key: u8,
    pitch_q8: i32,
    vol: u8,
    dc: DcBlocker,
    /// 段差の帯域制限（`%alias` 0 のとき。値は 0〜1 の大きさ）。
    blep: Blep,
}

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct DmgConfig {
    pub clock_hz: u32,
}

impl DmgConfig {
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

impl Default for DmgConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// ゲームボーイの APU の実体。
#[derive(Debug, Clone)]
pub struct DmgSynth {
    clock: u64,
    sr: u64,
    used: usize,
    /// 11 ビットの値（チャンネル 0〜2）。スイープで動いた後の値。
    x: [u16; 3],
    /// 音の高さ（鍵と `set_pitch` のずれ）から求めた、スイープで動かす前の値 X。ビブラートなどで
    /// 音の高さが変わったとき、スイープで動いた分（比）を保ったまま新しい高さへ移すために覚えておく
    /// （[`DmgSynth::retune`]）。
    nominal: [u16; 3],
    duty: [u8; 2],
    /// 波形メモリ（32 個の 4 ビット）。
    wave: [u8; WAVE_LEN],
    noise_shift: u8,
    noise_div: u8,
    noise_width: u8,
    sweep_shift: u8,
    sweep_period: u8,
    sweep_neg: u8,
    sweep_div: u8,
    sweep_muted: bool,
    half_frame: u64,
    pans: [u8; 4],
    ch: [Channel; 4],
    lfsr: u16,
    noise_counter: u64,
    /// 帯域制限をやめるか（`%alias`）。
    alias: bool,
}

/// 内蔵波形（符号つき 8 ビット）を 4 ビット（0〜15）にする。
fn to_nibble(v: i8) -> u8 {
    ((v as i16 + 128) >> 4) as u8
}

impl DmgSynth {
    /// `channels` は使うチャンネル数（4 まで）。
    pub fn new(config: DmgConfig, sample_rate: u32, channels: usize) -> Self {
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
        let mut synth = DmgSynth {
            clock: config.clock_hz.max(1) as u64,
            sr: sample_rate.max(1) as u64,
            used: channels.min(CHANNELS),
            x: [0; 3],
            nominal: [0; 3],
            duty: [DEFAULT_DUTY; 2],
            wave: [0; WAVE_LEN],
            noise_shift: 4,
            noise_div: 1,
            noise_width: 0,
            sweep_shift: 0,
            sweep_period: 0,
            sweep_neg: 0,
            sweep_div: 0,
            sweep_muted: false,
            half_frame: 0,
            pans: [PAN_CENTER; 4],
            ch: [ch; 4],
            lfsr: 0x7FFF,
            noise_counter: 0,
            alias: false,
        };
        synth.reset();
        synth
    }

    pub fn clock_hz(&self) -> u32 {
        self.clock as u32
    }

    /// パルス・波形（チャンネル 0〜2）の 11 ビットの値 X を書く（0〜2047 に丸める）。
    pub fn write_x(&mut self, ch: usize, x: u16) {
        if let Some(v) = self.x.get_mut(ch) {
            *v = x.min(2047);
            self.nominal[ch] = *v;
        }
    }

    /// 11 ビットの値 X（`ch` が 0〜2）。
    pub fn x(&self, ch: usize) -> Option<u16> {
        self.x.get(ch).copied()
    }

    /// 音量（0〜15。波形チャンネルは 4 段に丸めて使う）を書く。
    pub fn write_volume(&mut self, ch: usize, vol: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.vol = vol.min(15);
        }
    }

    /// 音量。
    pub fn volume(&self, ch: usize) -> Option<u8> {
        self.ch.get(ch).map(|c| c.vol)
    }

    /// 波形メモリ（32 個の 4 ビット、0〜15）。
    pub fn wave_nibbles(&self) -> &[u8; WAVE_LEN] {
        &self.wave
    }

    /// チャンネルのパン位置（0〜16）を変える。
    pub fn set_pan(&mut self, ch: usize, pos: u8) {
        if let Some(p) = self.pans.get_mut(ch) {
            *p = pos.min(PAN_MAX);
        }
    }

    /// チャンネルのパン位置。
    pub fn pan(&self, ch: usize) -> u8 {
        self.pans.get(ch).copied().unwrap_or(PAN_CENTER)
    }

    /// 周波数（Hz）から 11 ビットの値 X を求める。パルスは クロック ÷ 32 ÷ (2048 − X)、波形は クロック ÷ 64 ÷ …
    /// （既定のクロックではパルス 131072 ÷ (2048 − X)、波形 65536 ÷ …）。
    pub fn x_for(&self, ch: usize, hz: f64) -> u16 {
        self.x_q16(ch, hz_to_q16(hz))
    }

    /// 段を 1 周させるクロック数の 1/(2048 − X)：パルスは 4 × 8 段 = 32、波形は 2 × 32 段 = 64。
    fn period_div(ch: usize) -> u64 {
        if ch == WAVE_CH {
            64
        } else {
            32
        }
    }

    /// Q16.16 の周波数（[`crate::pitch::hz_q16`]）から X を求める。`n = クロック ÷ (分周 × 周波数)`（分周はパルス 32・
    /// 波形 64）を四捨五入して 1〜2048 に収め、`2048 − n`（周波数 0 は 0）。整数だけで計算する。
    /// 段を進める速さ（[`Self::step_clocks`] とクロック）と同じクロックで求めるので、`clock` を変えても音の高さが合う。
    fn x_q16(&self, ch: usize, hz_q16: u64) -> u16 {
        let n = clock_div(self.clock, Self::period_div(ch), hz_q16).clamp(1, 2048);
        (2048 - n) as u16
    }

    /// 段を進める周期（クロック数）。パルスは 4 × (2048 − X)（8 段）、波形は 2 × (2048 − X)（32 段）。
    fn step_clocks(&self, ch: usize) -> u64 {
        let n = 2048 - self.x[ch] as u64;
        if ch == WAVE_CH {
            2 * n
        } else {
            4 * n
        }
    }

    /// ノイズの LFSR を進める周期（クロック数）：除数 r × 2^s × 16（r = 0 は 8 × 2^s）。
    fn noise_clocks(&self) -> u64 {
        let base = if self.noise_div == 0 {
            8
        } else {
            16 * self.noise_div as u64
        };
        base << self.noise_shift
    }

    fn step_lfsr(&mut self) {
        let fb = (self.lfsr ^ (self.lfsr >> 1)) & 1;
        self.lfsr >>= 1;
        self.lfsr = (self.lfsr & !(1 << 14)) | (fb << 14);
        if self.noise_width != 0 {
            self.lfsr = (self.lfsr & !(1 << 6)) | (fb << 6);
        }
    }

    fn clock_sweep(&mut self) {
        if self.sweep_shift == 0 || self.sweep_period == 0 {
            return;
        }
        if self.sweep_div > 0 {
            self.sweep_div -= 1;
            return;
        }
        // 間隔 n なら n 回目ごとに動く（数え上げは n - 1 から 0 まで）
        self.sweep_div = self.sweep_period - 1;
        let x = self.x[0] as i32;
        let delta = x >> self.sweep_shift;
        let target = if self.sweep_neg != 0 {
            x - delta
        } else {
            x + delta
        };
        if target > 2047 {
            self.sweep_muted = true;
        } else if target >= 0 {
            self.x[0] = target as u16;
        }
    }

    /// 音の高さが変わったとき（`set_pitch`）に X を移す。周期 n = 2048 − X について、スイープで
    /// 動いた比（今の n ÷ 動かす前の n）を保ったまま新しい高さの n へ掛ける。スイープしていなければ
    /// 新しい高さの X そのものになる。整数で丸める。
    fn retune(&mut self, ch: usize, new_nominal: u16) {
        let old = 2048 - self.nominal[ch] as u32;
        let cur = 2048 - self.x[ch] as u32;
        let new = 2048 - new_nominal as u32;
        let n = ((cur * new + old / 2) / old).clamp(1, 2048);
        self.x[ch] = (2048 - n) as u16;
        self.nominal[ch] = new_nominal;
    }

    /// 波形チャンネルの音量の段（`v` を 4 段の大きさ 0・25%・50%・100% に）。
    fn wave_level(vol: u8) -> f32 {
        match vol {
            0 => 0.0,
            1..=5 => 0.25,
            6..=10 => 0.5,
            _ => 1.0,
        }
    }
}

impl DmgSynth {
    /// 1 フレーム進め、チャンネルごとの音（パンと全体の倍率の前。鳴らさないチャンネルは 0）を返す。
    /// [`Synth::next`]（混ぜた音）と [`Synth::next_tracks`]（チャンネルごとの音）が共有する。
    fn channel_out(&mut self, audible: u32) -> [f32; 4] {
        let clock = self.clock;
        let sr = self.sr;

        // 128Hz：パルス 1 のスイープ
        self.half_frame += clock;
        let hf = (clock / 128).max(1) * sr;
        while self.half_frame >= hf {
            self.half_frame -= hf;
            self.clock_sweep();
        }

        for i in 0..3 {
            let period = self.step_clocks(i) * sr;
            let size = if i == WAVE_CH { WAVE_LEN as u8 } else { 8 };
            // 段の値（0〜1 の大きさ）。段が変わるたびに段差を補う
            let (seq, scale): (&[u8], f32) = if i == WAVE_CH {
                (&self.wave, Self::wave_level(self.ch[i].vol) / 15.0)
            } else if i == 0 && self.sweep_muted {
                (&DUTY_SEQ[0], 0.0)
            } else {
                (
                    &DUTY_SEQ[self.duty[i] as usize],
                    self.ch[i].vol as f32 / 15.0,
                )
            };
            let band_limit = !self.alias && scale > 0.0;
            let c = &mut self.ch[i];
            c.blep.advance(
                &mut c.counter,
                period,
                clock,
                &mut c.step,
                size,
                band_limit,
                |st| seq[st as usize] as f32 * scale,
            );
        }
        // シフト 14・15 はシフトレジスタにクロックが届かない（実機と同じく、ノイズは止まる）
        if self.noise_shift < NOISE_SHIFT_STOP {
            self.noise_counter += clock;
            let nth = self.noise_clocks() * sr;
            while self.noise_counter >= nth {
                self.noise_counter -= nth;
                self.step_lfsr();
            }
        }

        let mut out = [0.0f32; 4];
        for (i, o) in out.iter_mut().enumerate().take(self.used) {
            let c = &self.ch[i];
            let raw = match i {
                0 | 1 => {
                    let muted = i == 0 && self.sweep_muted;
                    if !muted && DUTY_SEQ[self.duty[i] as usize][c.step as usize] != 0 {
                        c.vol as f32 / 15.0
                    } else {
                        0.0
                    }
                }
                WAVE_CH => self.wave[c.step as usize] as f32 / 15.0 * Self::wave_level(c.vol),
                _ => {
                    if self.lfsr & 1 == 0 {
                        c.vol as f32 / 15.0
                    } else {
                        0.0
                    }
                }
            };
            // 段差を補った値（1 サンプル遅れる。ノイズは遅れだけ）
            let raw = if self.alias {
                raw
            } else {
                self.ch[i].blep.process(raw)
            };
            let s = self.ch[i].dc.process(raw);
            if audible & (1 << i) != 0 {
                *o = s;
            }
        }
        out
    }
}

impl Synth for DmgSynth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.x = [0; 3];
        self.nominal = [0; 3];
        self.duty = [DEFAULT_DUTY; 2];
        for (d, s) in self.wave.iter_mut().zip(builtin_wave(DEFAULT_WAVE_TONE)) {
            *d = to_nibble(*s);
        }
        self.noise_shift = 4;
        self.noise_div = 1;
        self.noise_width = 0;
        self.sweep_shift = 0;
        self.sweep_period = 0;
        self.sweep_neg = 0;
        self.sweep_div = 0;
        self.sweep_muted = false;
        self.half_frame = 0;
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
        self.lfsr = 0x7FFF;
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
        // X（11 ビット）に収まる音の高さ：周波数 = クロック ÷ (分周 × n)、n は 1〜2048
        let div = Self::period_div(ch);
        let fits = |key: u8| clock_div_fits(self.clock, div, hz_q16(key, 0), 1, 2048);
        key_range_where(fits)
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        match ch {
            0 | 1 => self.duty[ch] = tone.min(DUTY_MAX),
            WAVE_CH => {
                for (d, s) in self
                    .wave
                    .iter_mut()
                    .zip(builtin_wave(tone.min(BUILTIN_WAVES - 1)))
                {
                    *d = to_nibble(*s);
                }
            }
            _ => {}
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if ch == WAVE_CH {
            let mut tmp = [0i8; WAVE_LEN];
            load_wave(&mut tmp, wave);
            for (d, s) in self.wave.iter_mut().zip(tmp) {
                *d = to_nibble(s);
            }
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::NOISE_SHIFT => self.noise_shift = value.min(15) as u8,
            param::NOISE_DIV => self.noise_div = value.min(7) as u8,
            param::NOISE_WIDTH => self.noise_width = (value != 0) as u8,
            param::SWEEP_SHIFT => self.sweep_shift = value.min(7) as u8,
            param::SWEEP_PERIOD => self.sweep_period = value.min(7) as u8,
            param::SWEEP_NEG => self.sweep_neg = (value != 0) as u8,
            param::PAN => self.set_pan(ch, value.min(PAN_MAX as u32) as u8),
            param::ALIAS => self.alias = value != 0,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::NOISE_SHIFT => Some(self.noise_shift as u32),
            param::NOISE_DIV => Some(self.noise_div as u32),
            param::NOISE_WIDTH => Some(self.noise_width as u32),
            param::SWEEP_SHIFT => Some(self.sweep_shift as u32),
            param::SWEEP_PERIOD => Some(self.sweep_period as u32),
            param::SWEEP_NEG => Some(self.sweep_neg as u32),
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
            self.x[ch] = self.x_q16(ch, hz_q16(key, self.ch[ch].pitch_q8));
            self.nominal[ch] = self.x[ch];
            self.ch[ch].step = 0;
            if ch == 0 {
                self.sweep_div = self.sweep_period.saturating_sub(1);
                self.sweep_muted = false;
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
        // スイープで動いた分は保つ（ビブラートが毎フレーム音の高さを書いても戻されない）
        if ch != NOISE_CH && self.ch[ch].on {
            let x = self.x_q16(ch, hz_q16(self.ch[ch].key, cents_q8));
            self.retune(ch, x);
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
        mix(&out, self.pans, CHANNEL_GAIN)
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible);
        spread(&out, self.pans, CHANNEL_GAIN, dst);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth() -> DmgSynth {
        DmgSynth::new(DmgConfig::default(), 48_000, 4)
    }

    /// `clock` を変えても音の高さが合う（X は段を進めるのと同じクロックで求める）。
    #[test]
    fn pitch_follows_the_clock() {
        for clock in [DEFAULT_CLOCK_HZ, DEFAULT_CLOCK_HZ * 2, 3_000_000] {
            let mut c = DmgSynth::new(DmgConfig::default().with_clock_hz(clock), 48_000, 4);
            for ch in [0, WAVE_CH] {
                c.note_on(ch, 69, 15);
                let n = 2048.0 - f64::from(c.x[ch]);
                let div = if ch == WAVE_CH { 64.0 } else { 32.0 };
                let hz = f64::from(clock) / (div * n);
                // n は整数に丸めるので、ずれは 0.5 / n まで
                assert!(
                    (hz / 440.0 - 1.0).abs() <= 0.5 / (n - 0.5),
                    "クロック {clock} ch {ch}: {hz}Hz"
                );
            }
        }
    }

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす（9 倍音の折り返しの成分で比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        for ch in [0, WAVE_CH] {
            let alias_energy = |alias: u32| {
                let mut c = synth();
                c.set_param(ch, param::ALIAS, alias);
                // 波形メモリは矩形波（前半 15・後半 0）にする
                c.wave = core::array::from_fn(|k| if k < WAVE_LEN / 2 { 15 } else { 0 });
                c.note_on(ch, 105, 15);
                let mut x = [0.0f32; 48_000];
                for s in x.iter_mut() {
                    *s = c.next(u32::MAX)[0];
                }
                let n = 2048.0 - c.x[ch] as f32;
                let f0 = if ch == WAVE_CH { 65_536.0 } else { 131_072.0 } / n;
                let a = (9.0 * f0) % 48_000.0;
                let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
                crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
            };
            let (raw, clean) = (alias_energy(1), alias_energy(0));
            assert!(clean * 3.0 < raw, "ch {ch}: {raw} → {clean}");
        }
    }

    #[test]
    fn registers_follow_note_events() {
        let mut c = synth();
        c.note_on(1, 69, 12);
        // round(131072 / 440) = 298 → X = 2048 - 298 = 1750
        assert_eq!(c.x(1), Some(1750));
        assert_eq!(c.volume(1), Some(12));
        c.note_on(2, 69, 15);
        // 波形チャンネルは 65536 ÷ …（同じ高さなら n が半分）: round(65536 / 440) = 149 → 1899
        assert_eq!(c.x(2), Some(1899));
        c.note_off(1);
        assert_eq!(c.volume(1), Some(0));
        assert!(c.is_unpitched(3));
    }

    #[test]
    fn x_is_clamped_to_eleven_bits() {
        let c = synth();
        assert_eq!(c.x_for(0, 1.0), 0);
        assert_eq!(c.x_for(0, 1.0e9), 2047);
    }

    #[test]
    fn wave_levels_have_four_steps() {
        assert_eq!(DmgSynth::wave_level(0), 0.0);
        assert_eq!(DmgSynth::wave_level(3), 0.25);
        assert_eq!(DmgSynth::wave_level(8), 0.5);
        assert_eq!(DmgSynth::wave_level(15), 1.0);
    }

    #[test]
    fn wave_memory_has_four_bit_samples() {
        let mut c = synth();
        let mut w = [0i8; 32];
        w[0] = 127;
        w[1] = -128;
        c.set_wave(2, &w);
        assert_eq!(c.wave_nibbles()[0], 15);
        assert_eq!(c.wave_nibbles()[1], 0);
        // 波形チャンネル以外には書けない
        c.set_wave(0, &[127; 32]);
        assert_eq!(c.wave_nibbles()[0], 15);
        c.set_tone(2, 1);
        assert!(c.wave_nibbles().iter().all(|&n| n <= 15));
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
            assert!(peak > 0.02, "ch {ch}: {peak}");
        }
    }

    #[test]
    fn noise_width_seven_repeats_sooner() {
        let run = |width: u32| {
            let mut c = synth();
            c.set_param(3, param::NOISE_WIDTH, width);
            // 上位ビットが周期の中に入るまで進めてから周期を測る
            for _ in 0..32 {
                c.step_lfsr();
            }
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
        assert_eq!(run(0), 32_767);
        assert!(run(1) < 200);
    }

    #[test]
    fn noise_period_follows_the_register_formula() {
        let mut c = synth();
        // r = 1, s = 0 → 16 クロック（262144 Hz）
        c.set_param(3, param::NOISE_SHIFT, 0);
        c.set_param(3, param::NOISE_DIV, 1);
        assert_eq!(c.noise_clocks(), 16);
        c.set_param(3, param::NOISE_DIV, 0);
        assert_eq!(c.noise_clocks(), 8);
        c.set_param(3, param::NOISE_SHIFT, 3);
        assert_eq!(c.noise_clocks(), 64);
    }

    #[test]
    fn sweep_moves_pulse_one_only() {
        let mut c = synth();
        c.set_param(0, param::SWEEP_SHIFT, 1);
        c.set_param(0, param::SWEEP_PERIOD, 1);
        c.set_param(0, param::SWEEP_NEG, 1);
        c.note_on(0, 69, 15);
        c.note_on(1, 69, 15);
        let x0 = c.x(0).unwrap();
        let x1 = c.x(1).unwrap();
        for _ in 0..(48_000 / 128 + 2) {
            c.next(0b1111);
        }
        assert!(c.x(0).unwrap() < x0);
        assert_eq!(c.x(1), Some(x1));
    }

    #[test]
    fn set_pitch_keeps_the_sweep() {
        let mut c = synth();
        // X が増える向き（音程が上がる）のスイープ
        c.set_param(0, param::SWEEP_SHIFT, 3);
        c.set_param(0, param::SWEEP_PERIOD, 1);
        c.set_param(0, param::SWEEP_NEG, 0);
        c.note_on(0, 48, 15);
        let start = c.x(0).unwrap();
        for _ in 0..1200 {
            c.next(0b1111);
        }
        let swept = c.x(0).unwrap();
        assert!(swept > start, "{start} {swept}");
        // ビブラートのように音の高さを少し動かしても、スイープで動いた分は残る
        c.set_pitch(0, -50 * 256);
        let down = c.x(0).unwrap();
        assert!(down < swept && down > start, "{start} {swept} {down}");
        c.set_pitch(0, 0);
        assert!(c.x(0).unwrap().abs_diff(swept) <= 1);
        // スイープしていなければ、新しい高さの X そのもの
        let mut d = synth();
        d.note_on(1, 60, 15);
        d.set_pitch(1, 50 * 256);
        assert_eq!(
            d.x(1),
            Some(d.x_for(1, crate::pitch::hz_q16(60, 50 * 256) as f64 / 65536.0))
        );
    }

    /// 1 秒の間にスイープで X が変わった回数。
    fn sweep_steps(period: u32) -> usize {
        let mut c = synth();
        c.set_param(0, param::SWEEP_SHIFT, 7);
        c.set_param(0, param::SWEEP_PERIOD, period);
        c.set_param(0, param::SWEEP_NEG, 1);
        c.note_on(0, 40, 15);
        let mut last = c.x(0);
        let mut n = 0;
        for _ in 0..48_000 {
            c.next(0b1111);
            if c.x(0) != last {
                n += 1;
                last = c.x(0);
            }
        }
        n
    }

    #[test]
    fn sweep_period_matches_the_hardware_register() {
        // 0 はスイープしない。n は 128Hz の n 回ごと（1 秒に 128 ÷ n 回。X が小さくなって
        // 動かなくなる前に数える）
        assert_eq!(sweep_steps(0), 0);
        let one = sweep_steps(1);
        let two = sweep_steps(2);
        assert!((120..=129).contains(&one), "{one}");
        assert!((60..=65).contains(&two), "{two}");
    }

    #[test]
    fn noise_shift_fourteen_and_fifteen_stop_the_noise() {
        for (shift, moves) in [(13u32, true), (14, false), (15, false)] {
            let mut c = synth();
            c.set_param(NOISE_CH, param::NOISE_SHIFT, shift);
            c.set_param(NOISE_CH, param::NOISE_DIV, 0);
            c.note_on(NOISE_CH, 60, 15);
            let start = c.lfsr;
            for _ in 0..48_000 {
                c.next(1 << NOISE_CH);
            }
            assert_eq!(c.lfsr != start, moves, "shift {shift}");
        }
    }
}
