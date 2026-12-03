//! Texas Instruments SN76489（SMS・メガドライブ・ゲームギア・BBC Micro などの PSG）のシミュレータ。
//! `#![no_std]` で、ヒープを使わない。[`crate::Synth`] を実装する。
//!
//! 何のためにあるか：AY とは作りの違う、もう 1 つの代表的な PSG を、レジスタの制約ごと
//! 試聴できるようにするため。マイコンでも動く（`pikopiko-runtime` の音源の約束どおり、整数で進め、
//! `next` で確保しない）。
//!
//! 実機の約束（合わせてあるもの）：
//! - 矩形波 3 チャンネル（0〜2）＋ノイズ 1 チャンネル（3）。トラック A〜D がそのままチャンネル 0〜3 で、
//!   4 つ目のトラックがノイズになる（実機と同じ。ノイズは音の高さを持たない）。
//! - 音程は 10 ビットの分周値 N（1〜1023）。周波数 = クロック ÷ (32 × N)。N が整数なので、
//!   高い音ほど音程の刻みが粗くなる（実機の量子化の誤差も再現する）。
//! - 音量は 4 ビットの減衰量（2dB 刻み、0 = 最大、15 = 消音）。MML の音量 `v`（0〜15）は
//!   減衰量 `15 - v` に対応する（`v15` が最大、`v0` が消音）。
//! - ノイズは 16 ビットのシフトレジスタ（初期値 0x8000）。白色ノイズは bit0 と bit3 の排他的論理和を
//!   戻し、周期的ノイズ（パルス状の低い音）は bit0 だけを戻す。周期はクロック ÷ 512・1024・2048 と、
//!   チャンネル 2 の周期に連動する 4 通り。制御を書くとシフトレジスタが初期値に戻る。
//!
//! 合わせていないもの：出力回路のアナログの癖（フィルター・直流のずれ）。直流成分は
//! [`DcBlocker`] で除く（AY と同じ）。ステレオ（ゲームギアの左右の振り分け）は、実機のレジスタではなく
//! AY と同じ `%pan`（0〜16）で持つ。
//!
//! 時間はすべて整数で進める（1 サンプルごとにカウンタへクロック数を足し、「周期 × サンプルレート」を
//! 超えた分だけ状態を進める）。

#![forbid(unsafe_code)]

use crate::kit::Blep;
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, round_u32, DcBlocker, Synth};

/// 既定のクロック（Hz）。NTSC のマスターシステム・メガドライブと同じ。
pub const DEFAULT_CLOCK_HZ: u32 = 3_579_545;

/// チャンネル数（矩形波 3 ＋ノイズ 1）。ノイズは最後のチャンネル。
pub const CHANNELS: usize = 4;
/// ノイズのチャンネルの番号。
pub const NOISE_CH: usize = 3;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `sn76489` 音源の説明と同じ順。
pub mod param {
    /// `%noise_mode`：0 = 周期的ノイズ、1 = 白色ノイズ（既定）。
    pub const NOISE_MODE: u8 = 0;
    /// `%noise_rate`：0〜2 = クロック ÷ 512・1024・2048、3 = チャンネル 2 の周期に連動。
    pub const NOISE_RATE: u8 = 1;
    /// `%pan`：0〜16（0 = 左、8 = 中央、16 = 右）。実機にはない拡張（音源の外での振り分け）。
    pub const PAN: u8 = 2;
    /// `%alias`：0〜1。1 で帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする。
    /// 既定 0 は矩形波の段差を帯域制限する（[`Blep`](crate::kit::Blep)）。
    pub const ALIAS: u8 = 3;
}

/// パン位置の範囲（0〜`PAN_MAX`、中央は `PAN_CENTER`）。
pub const PAN_MAX: u8 = 16;
pub const PAN_CENTER: u8 = 8;

/// ノイズの既定の周期の選び方（`%noise_rate` の既定）。
const DEFAULT_NOISE_RATE: u8 = 1;
/// シフトレジスタの初期値。
const LFSR_INIT: u16 = 0x8000;

/// 減衰量（0〜15）から音量。2dB 刻み（振幅で 10^(-n/10)）、15 は消音。
const LEVELS: [f32; 16] = [
    1.0,
    0.794_328_2,
    0.630_957_4,
    0.501_187_2,
    0.398_107_2,
    0.316_227_8,
    0.251_188_6,
    0.199_526_2,
    0.158_489_3,
    0.125_892_5,
    0.1,
    0.079_432_8,
    0.063_095_7,
    0.050_118_7,
    0.039_810_7,
    0.0,
];

/// パン位置から左右の音量（バランス方式：中央は左右とも 1.0、端へ寄せると反対側だけが下がる）。
fn pan_gains(pos: u8) -> (f32, f32) {
    let p = pos.min(PAN_MAX) as f32;
    let c = PAN_CENTER as f32;
    (((PAN_MAX as f32 - p) / c).min(1.0), (p / c).min(1.0))
}

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sn76489Config {
    pub clock_hz: u32,
}

impl Default for Sn76489Config {
    fn default() -> Self {
        Sn76489Config {
            clock_hz: DEFAULT_CLOCK_HZ,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Channel {
    counter: u64,
    bit: bool,
    /// MML の音符が鳴っている（`set_volume` が鳴っていないチャンネルを無視するための印）。
    on: bool,
    /// 最後に鳴らした音の高さ（MIDIノート番号）。ずらし（`set_pitch`）の再計算に使う。
    key: u8,
    /// 音程のずれ（セント × 256）。ビブラートなど。
    pitch_q8: i32,
    dc: DcBlocker,
    /// 矩形波の段差の帯域制限（`%alias` 0 のとき）。
    blep: Blep,
}

/// SN76489 の実体。
#[derive(Debug, Clone)]
pub struct Sn76489Synth {
    clock: u64,
    sr: u64,
    used: usize,
    /// 分周値（チャンネル 0〜2、1〜1023）。
    divider: [u16; 3],
    /// 減衰量（チャンネル 0〜3、0〜15）。
    atten: [u8; 4],
    /// ノイズの制御（bit2 = 白色、bit0〜1 = 周期の選び方）。
    noise_ctrl: u8,
    pans: [u8; 4],
    ch: [Channel; 4],
    noise_counter: u64,
    lfsr: u16,
    /// 帯域制限をやめるか（`%alias`）。
    alias: bool,
}

impl Sn76489Synth {
    /// `channels` は使うチャンネル数（4 まで）。
    pub fn new(config: Sn76489Config, sample_rate: u32, channels: usize) -> Self {
        let ch = Channel {
            counter: 0,
            bit: false,
            on: false,
            key: 69,
            pitch_q8: 0,
            dc: DcBlocker::new(sample_rate),
            blep: Blep::NEW,
        };
        let mut synth = Sn76489Synth {
            clock: config.clock_hz.max(1) as u64,
            sr: sample_rate.max(1) as u64,
            used: channels.min(CHANNELS),
            divider: [1; 3],
            atten: [15; 4],
            noise_ctrl: 0,
            pans: [PAN_CENTER; 4],
            ch: [ch; 4],
            noise_counter: 0,
            lfsr: LFSR_INIT,
            alias: false,
        };
        synth.reset();
        synth
    }

    pub fn clock_hz(&self) -> u32 {
        self.clock as u32
    }

    /// 矩形波チャンネル（0〜2）の分周値を書く（1〜1023に丸める。範囲外のチャンネルは無視）。
    pub fn write_tone(&mut self, ch: usize, divider: u16) {
        if let Some(d) = self.divider.get_mut(ch) {
            *d = divider.clamp(1, 1023);
        }
    }

    /// 減衰量（0〜15）を書く。`ch` は 0〜3（3 がノイズ）。
    pub fn write_attenuation(&mut self, ch: usize, atten: u8) {
        if let Some(a) = self.atten.get_mut(ch) {
            *a = atten.min(15);
        }
    }

    /// ノイズの制御を書く（bit2 = 白色、bit0〜1 = 周期の選び方）。実機と同じく、書くたびに
    /// シフトレジスタが初期値に戻る。
    pub fn write_noise(&mut self, ctrl: u8) {
        self.noise_ctrl = ctrl & 7;
        self.lfsr = LFSR_INIT;
    }

    /// 分周値（`ch` が 0〜2）。
    pub fn tone_divider(&self, ch: usize) -> Option<u16> {
        self.divider.get(ch).copied()
    }

    /// 減衰量（`ch` が 0〜3）。
    pub fn attenuation(&self, ch: usize) -> Option<u8> {
        self.atten.get(ch).copied()
    }

    /// ノイズの制御。
    pub fn noise_control(&self) -> u8 {
        self.noise_ctrl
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

    /// 周波数（Hz）から分周値（1〜1023）を求める。
    pub fn divider_for(&self, hz: f64) -> u16 {
        if hz <= 0.0 {
            return 1023;
        }
        round_u32(self.clock as f64 / (32.0 * hz)).clamp(1, 1023) as u16
    }

    /// 矩形波の半周期（クロック数）。
    fn half_period(&self, ch: usize) -> u64 {
        16 * self.divider[ch] as u64
    }

    fn noise_mode_white(&self) -> bool {
        self.noise_ctrl & 4 != 0
    }

    fn noise_rate(&self) -> u8 {
        self.noise_ctrl & 3
    }

    fn step_lfsr(&mut self) {
        let fb = if self.noise_mode_white() {
            (self.lfsr ^ (self.lfsr >> 3)) & 1
        } else {
            self.lfsr & 1
        };
        self.lfsr = (self.lfsr >> 1) | (fb << 15);
    }
}

impl Sn76489Synth {
    /// 1 フレーム進め、チャンネルごとの音（パンと全体の倍率の前。鳴らさないチャンネルは 0）を返す。
    /// [`Synth::next`]（混ぜた音）と [`Synth::next_tracks`]（チャンネルごとの音）が共有する。
    fn channel_out(&mut self, audible: u32) -> [f32; 4] {
        let clock = self.clock;
        let sr = self.sr;

        // 矩形波：半周期 = 16 × 分周値 クロックごとに反転
        let mut tone2_rose = false;
        for i in 0..3 {
            let half = self.half_period(i) * sr;
            let level = LEVELS[self.atten[i] as usize];
            let blep = !self.alias;
            let c = &mut self.ch[i];
            c.counter += clock;
            while c.counter >= half {
                c.counter -= half;
                c.bit = !c.bit;
                if i == 2 && c.bit {
                    tone2_rose = true;
                }
                if blep {
                    // 反転したのは、残ったカウンタの分（クロック数 ÷ 1 サンプルのクロック数）だけ前
                    let h = if c.bit { level } else { -level };
                    c.blep.step(h, c.counter as f32 / clock as f32);
                }
            }
        }

        // ノイズ：シフトレジスタを 512・1024・2048 クロックごとに、または矩形波 2 が立ち上がるたびに進める
        if self.noise_rate() == 3 {
            if tone2_rose {
                self.step_lfsr();
            }
        } else {
            self.noise_counter += clock;
            let nth = (512u64 << self.noise_rate()) * sr;
            while self.noise_counter >= nth {
                self.noise_counter -= nth;
                self.step_lfsr();
            }
        }
        let noise_bit = self.lfsr & 1 == 1;

        let mut out = [0.0f32; 4];
        for (i, o) in out.iter_mut().enumerate().take(self.used) {
            let bit = if i == NOISE_CH {
                noise_bit
            } else {
                self.ch[i].bit
            };
            let level = LEVELS[self.atten[i] as usize];
            let naive = if bit { level } else { 0.0 };
            // 矩形波のチャンネルは段差を補う（ノイズはそのまま。遅れはそろえる）
            let naive = if self.alias {
                naive
            } else {
                self.ch[i].blep.process(naive)
            };
            let s = self.ch[i].dc.process(naive);
            if audible & (1 << i) != 0 {
                *o = s;
            }
        }
        out
    }
}

impl Synth for Sn76489Synth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.divider = [1; 3];
        self.atten = [15; 4];
        self.noise_ctrl = 4 | DEFAULT_NOISE_RATE;
        for c in &mut self.ch {
            c.counter = 0;
            c.bit = false;
            c.on = false;
            c.pitch_q8 = 0;
            c.dc.reset();
            c.blep = Blep::NEW;
        }
        self.alias = false;
        self.noise_counter = 0;
        self.lfsr = LFSR_INIT;
        self.pans = [PAN_CENTER; 4];
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        ch == NOISE_CH
    }

    fn key_range(&self, ch: usize) -> (u8, u8) {
        if ch == NOISE_CH {
            return (0, 127);
        }
        // 分周値（10 ビット、1〜1023）に収まる音の高さ
        let fits = |key: u8| {
            let p = self.clock as f64 / (32.0 * key_to_hz(key));
            (1.0..=1023.0).contains(&p)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
        (lo, hi.max(lo))
    }

    fn set_tone(&mut self, _ch: usize, _tone: u8) {
        // 音色は 1 つだけ（矩形波、4 つ目のトラックはノイズ）
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::NOISE_MODE => {
                let rate = self.noise_rate();
                self.write_noise(if value != 0 { 4 | rate } else { rate });
            }
            param::NOISE_RATE => {
                let white = self.noise_ctrl & 4;
                self.write_noise(white | value.min(3) as u8);
            }
            param::PAN => self.set_pan(ch, value.min(PAN_MAX as u32) as u8),
            param::ALIAS => self.alias = value != 0,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::NOISE_MODE => Some(self.noise_mode_white() as u32),
            param::NOISE_RATE => Some(self.noise_rate() as u32),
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
            let d = self.divider_for(key_to_hz(key) * pitch_ratio(self.ch[ch].pitch_q8));
            self.divider[ch] = d;
        }
        self.ch[ch].on = true;
        self.atten[ch] = 15 - vel.min(15);
    }

    fn note_off(&mut self, ch: usize) {
        if ch >= CHANNELS {
            return;
        }
        self.ch[ch].on = false;
        self.atten[ch] = 15;
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if ch >= CHANNELS {
            return;
        }
        self.ch[ch].pitch_q8 = cents_q8;
        // ノイズは音の高さを持たない。鳴っている音には今すぐ効かせる
        if ch != NOISE_CH && self.ch[ch].on {
            self.divider[ch] = self.divider_for(key_to_hz(self.ch[ch].key) * pitch_ratio(cents_q8));
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if ch >= CHANNELS || !self.ch[ch].on {
            return;
        }
        self.atten[ch] = 15 - vel.min(15);
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let out = self.channel_out(audible);
        // 各チャンネルを 0.3 倍してから、パン位置に応じて左右に振り分ける。
        let g = 0.3;
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        for (i, s) in out.iter().enumerate() {
            let (gl, gr) = pan_gains(self.pans[i]);
            l += s * g * gl;
            r += s * g * gr;
        }
        [l, r]
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible);
        for ((d, s), pan) in dst.iter_mut().zip(out.iter()).zip(self.pans.iter()) {
            let (gl, gr) = pan_gains(*pan);
            *d = [s * 0.3 * gl, s * 0.3 * gr];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす（9 倍音の折り返しの成分で比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 1);
            c.set_param(0, param::ALIAS, alias);
            c.note_on(0, 105, 15);
            let mut x = [0.0f32; 48_000];
            for s in x.iter_mut() {
                *s = c.next(u32::MAX)[0];
            }
            let f0 = c.clock as f32 / (2.0 * c.half_period(0) as f32);
            let a = (9.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }

    #[test]
    fn registers_follow_note_events() {
        let mut c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 4);
        assert_eq!(c.attenuation(0), Some(15));
        c.note_on(1, 69, 12);
        // round(3579545 / (32 × 440)) = 254
        assert_eq!(c.tone_divider(1), Some(254));
        assert_eq!(c.attenuation(1), Some(3));
        c.note_off(1);
        assert_eq!(c.attenuation(1), Some(15));
        // ノイズは音の高さを持たず、減衰量だけが変わる
        c.note_on(3, 60, 15);
        assert_eq!(c.attenuation(3), Some(0));
        assert!(c.is_unpitched(3));
        assert!(!c.is_unpitched(0));
    }

    #[test]
    fn divider_is_clamped_to_ten_bits() {
        let c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 4);
        assert_eq!(c.divider_for(1.0), 1023);
        assert_eq!(c.divider_for(1.0e9), 1);
        let (lo, hi) = c.key_range(0);
        assert!(lo > 40 && hi == 127);
    }

    #[test]
    fn noise_control_resets_the_shift_register() {
        let mut c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 4);
        c.write_attenuation(3, 0);
        for _ in 0..2000 {
            c.next(0b1111);
        }
        c.set_param(3, param::NOISE_MODE, 0);
        assert_eq!(c.noise_control(), DEFAULT_NOISE_RATE);
        assert_eq!(c.lfsr, LFSR_INIT);
        c.set_param(3, param::NOISE_RATE, 9);
        assert_eq!(c.param(3, param::NOISE_RATE), Some(3));
    }

    #[test]
    fn square_wave_makes_sound() {
        let mut c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 4);
        c.write_tone(0, 254);
        c.write_attenuation(0, 0);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            peak = peak.max(c.next(0b1111)[0].abs());
        }
        assert!(peak > 0.1);
    }

    #[test]
    fn pan_positions() {
        let mut c = Sn76489Synth::new(Sn76489Config::default(), 48_000, 4);
        assert_eq!(c.pan(2), 8);
        c.set_param(2, param::PAN, 40);
        assert_eq!(c.pan(2), 16);
        c.reset();
        assert_eq!(c.pan(2), 8);
    }
}
