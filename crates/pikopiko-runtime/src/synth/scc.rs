//! コナミの SCC（K051649。MSX のカートリッジなどの波形メモリ音源）のシミュレータ。
//! `#![no_std]` で、ヒープを使わない。[`crate::Synth`] を実装する。
//!
//! 何のためにあるか：自分で書いた 32 個の波形を鳴らす音源の魅力（`@wave`）を、レジスタの制約ごと
//! 試聴できるようにするため。マイコンでも動く（整数で進め、`next` で確保しない）。
//!
//! 実機の約束（合わせてあるもの）：
//! - 5 チャンネル。それぞれ 32 個の符号つき 8 ビットの波形メモリ（-128〜127）を持つ。
//! - 音程は 12 ビットの周期 P（0〜4095）。周波数 = クロック ÷ (32 × (P + 1))。
//! - 音量は 4 ビット（0〜15）で線形。出力 = 波形 ÷ 128 × 音量 ÷ 15。
//! - 実機の SCC は 4・5 チャンネル目が波形メモリを共有する。`%share=1` でこの制約を再現する
//!   （既定の 0 は 5 チャンネルとも独立した波形を持つ。SCC+ と同じ）。
//!
//! 合わせていないもの：出力回路のアナログの癖、波形メモリを鳴っている間に書き換えたときの実機の
//! 細かい動き（書いた次のサンプルから新しい波形になる）。
//!
//! 直流成分はチャンネルごとに [`DcBlocker`] で除く（ほかの内蔵音源と同じ。実機も出力のコンデンサーで
//! 切れる）。パルス 25%・12.5% や上下に偏った自作の波形は平均が 0 から大きくずれ（1 チャンネルで
//! 最大の振れ幅の半分以上）、5 チャンネルを重ねると音割れの余裕がなくなり、音の出だしと止めたときに
//! プチノイズも出るため。
//!
//! 帯域制限：実機の出力には折り返しのざらつきがないので、波形の段差は既定で [`Blep`] で補う
//! （段差の時刻はカウンタの残りから求める。出す音は 1 サンプル遅れる）。1 段ずつ進めるので、
//! 高い音ほど重くなる（1 サンプルに 64 段を超えるときは補わない）。マイコンで重いときや、前の音
//! （サンプルの時点で拾うだけ）にしたいときは `%alias=1`。
//!
//! 時間はすべて整数で進める（1 サンプルごとにカウンタへクロック数を足し、「周期 × サンプルレート」を
//! 超えた分だけ波形の位置を進める）。

#![forbid(unsafe_code)]

use super::common::{
    builtin_wave, load_wave, mix, spread, BUILTIN_WAVES, PAN_CENTER, PAN_MAX, WAVE_LEN,
};
use crate::kit::Blep;
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, round_u32, DcBlocker, Synth};

/// 既定のクロック（Hz）。MSX の CPU（NTSC）と同じ。
pub const DEFAULT_CLOCK_HZ: u32 = 3_579_545;

/// チャンネル数。
pub const CHANNELS: usize = 5;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `scc` 音源の説明と同じ順。
pub mod param {
    /// `%share`：0 = 5 チャンネルとも独立した波形（既定）、1 = 実機どおり 5 チャンネル目が
    /// 4 チャンネル目の波形を使う。
    pub const SHARE: u8 = 0;
    /// `%pan`：0〜16（0 = 左、8 = 中央、16 = 右）。実機にはない拡張。
    pub const PAN: u8 = 1;
    /// `%alias`：0〜1。1 で帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする。
    /// 既定 0 は波形の段差を帯域制限する（[`Blep`](crate::kit::Blep)）。
    pub const ALIAS: u8 = 2;
}

/// 最大のデフォルトの音色（内蔵波形）。
const DEFAULT_TONE: u8 = 3;

/// 1 チャンネルあたりの音量（5 チャンネルが同時に鳴っても割れないように）。
const CHANNEL_GAIN: f32 = 0.2;

#[derive(Debug, Clone, Copy)]
struct Channel {
    counter: u64,
    /// 波形メモリの位置（0〜31）。
    pos: u8,
    on: bool,
    key: u8,
    pitch_q8: i32,
    /// 12 ビットの周期。
    period: u16,
    /// 4 ビットの音量。
    vol: u8,
    wave: [i8; WAVE_LEN],
    /// 直流成分を除くフィルター。
    dc: DcBlocker,
    /// 段差の帯域制限（`%alias` 0 のとき。値は波形の値 ÷ 128）。
    blep: Blep,
}

/// SCC の実体。
#[derive(Debug, Clone)]
pub struct SccSynth {
    clock: u64,
    sr: u64,
    used: usize,
    share: bool,
    /// 帯域制限をやめるか（`%alias`）。
    alias: bool,
    pans: [u8; CHANNELS],
    ch: [Channel; CHANNELS],
}

impl SccSynth {
    /// `channels` は使うチャンネル数（5 まで）。
    pub fn new(config: SccConfig, sample_rate: u32, channels: usize) -> Self {
        let ch = Channel {
            counter: 0,
            pos: 0,
            on: false,
            key: 69,
            pitch_q8: 0,
            period: 0,
            vol: 0,
            wave: *builtin_wave(DEFAULT_TONE),
            dc: DcBlocker::new(sample_rate),
            blep: Blep::NEW,
        };
        let mut synth = SccSynth {
            clock: config.clock_hz.max(1) as u64,
            sr: sample_rate.max(1) as u64,
            used: channels.min(CHANNELS),
            share: false,
            alias: false,
            pans: [PAN_CENTER; CHANNELS],
            ch: [ch; CHANNELS],
        };
        synth.reset();
        synth
    }

    pub fn clock_hz(&self) -> u32 {
        self.clock as u32
    }

    /// 周期（12 ビット、0〜4095）を書く。
    pub fn write_period(&mut self, ch: usize, period: u16) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.period = period.min(4095);
        }
    }

    /// 周期（`ch` が 0〜4）。
    pub fn period(&self, ch: usize) -> Option<u16> {
        self.ch.get(ch).map(|c| c.period)
    }

    /// 4 ビットの音量（0〜15）を書く。
    pub fn write_volume(&mut self, ch: usize, vol: u8) {
        if let Some(c) = self.ch.get_mut(ch) {
            c.vol = vol.min(15);
        }
    }

    /// 4 ビットの音量。
    pub fn volume(&self, ch: usize) -> Option<u8> {
        self.ch.get(ch).map(|c| c.vol)
    }

    /// 波形メモリ（32 個）。`%share=1` のときは、5 チャンネル目に 4 チャンネル目の波形を返す。
    pub fn wave(&self, ch: usize) -> Option<&[i8; WAVE_LEN]> {
        let ch = self.wave_owner(ch)?;
        Some(&self.ch[ch].wave)
    }

    /// 波形メモリを持っているチャンネル（共有していれば 4 チャンネル目が持つ）。
    fn wave_owner(&self, ch: usize) -> Option<usize> {
        if ch >= CHANNELS {
            return None;
        }
        Some(if self.share && ch == 4 { 3 } else { ch })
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

    /// 周波数（Hz）から周期（0〜4095）を求める。
    pub fn period_for(&self, hz: f64) -> u16 {
        if hz <= 0.0 {
            return 4095;
        }
        (round_u32(self.clock as f64 / (32.0 * hz)).clamp(1, 4096) - 1) as u16
    }
}

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct SccConfig {
    pub clock_hz: u32,
}

impl SccConfig {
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

impl Default for SccConfig {
    fn default() -> Self {
        Self::new()
    }
}

impl SccSynth {
    /// 1 フレーム進め、チャンネルごとの音（パンの前。鳴らさないチャンネルは `None`）を返す。
    /// [`Synth::next`]（混ぜた音）と [`Synth::next_tracks`]（チャンネルごとの音）が共有する。
    // 同じ番号でチャンネルの状態・波形の持ち主・出力を読み書きするので、番号で回す
    #[allow(clippy::needless_range_loop)]
    fn channel_out(&mut self, audible: u32) -> [Option<f32>; CHANNELS] {
        let clock = self.clock;
        let sr = self.sr;
        let mut out = [None; CHANNELS];
        for i in 0..self.used {
            // 波形の位置を進める（周期 (P + 1) クロックごとに 1 つ）
            let period = (self.ch[i].period as u64 + 1) * sr;
            // 帯域制限するときは段ごとに段差を補う（波形はほかのチャンネルと共有することがあるので
            // 写して使う）。しないときは割り算で一度に進める（結果は 1 段ずつ進めたときと同じ）
            let owner = self.wave_owner(i);
            let band_limit = !self.alias && owner.is_some() && self.ch[i].vol > 0;
            let wave = owner.map_or([0; WAVE_LEN], |o| self.ch[o].wave);
            let c = &mut self.ch[i];
            c.blep.advance(
                &mut c.counter,
                period,
                clock,
                &mut c.pos,
                WAVE_LEN as u8,
                band_limit,
                |p| wave[p as usize] as f32 / 128.0,
            );
            let sample = wave[c.pos as usize] as f32 / 128.0;
            let sample = if self.alias {
                sample
            } else {
                c.blep.process(sample)
            };
            let raw = sample * self.ch[i].vol as f32 / 15.0 * CHANNEL_GAIN;
            // 鳴らさないチャンネルもフィルターは進める（あとで鳴らしたとき段差が出ないように）
            let s = self.ch[i].dc.process(raw);
            if audible & (1 << i) != 0 {
                out[i] = Some(s);
            }
        }
        out
    }
}

impl Synth for SccSynth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.share = false;
        self.alias = false;
        for c in &mut self.ch {
            c.counter = 0;
            c.pos = 0;
            c.on = false;
            c.pitch_q8 = 0;
            c.period = 0;
            c.vol = 0;
            c.wave = *builtin_wave(DEFAULT_TONE);
            c.dc.reset();
            c.blep = Blep::NEW;
        }
        self.pans = [PAN_CENTER; CHANNELS];
    }

    fn key_range(&self, _ch: usize) -> (u8, u8) {
        // 周期（12 ビット）に収まる音の高さ
        let fits = |key: u8| {
            let p = self.clock as f64 / (32.0 * key_to_hz(key));
            (1.0..=4096.0).contains(&p)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
        (lo, hi.max(lo))
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        // 内蔵の波形を波形メモリに書く（`@wave` で自作の波形に差し替えられる）
        if let Some(owner) = self.wave_owner(ch) {
            self.ch[owner].wave = *builtin_wave(tone.min(BUILTIN_WAVES - 1));
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if let Some(owner) = self.wave_owner(ch) {
            load_wave(&mut self.ch[owner].wave, wave);
        }
    }

    fn wave_partner(&self, ch: usize) -> Option<usize> {
        // `%share=1` のときだけ、4・5 チャンネル目（添字 3・4）が 1 つの波形メモリを使う
        match (self.share, ch) {
            (true, 3) => Some(4),
            (true, 4) => Some(3),
            _ => None,
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::SHARE => self.share = value != 0,
            param::PAN => self.set_pan(ch, value.min(PAN_MAX as u32) as u8),
            param::ALIAS => self.alias = value != 0,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::SHARE => Some(self.share as u32),
            param::PAN => (ch < CHANNELS).then(|| self.pan(ch) as u32),
            param::ALIAS => Some(self.alias as u32),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if ch >= CHANNELS {
            return;
        }
        self.ch[ch].key = key;
        self.ch[ch].period = self.period_for(key_to_hz(key) * pitch_ratio(self.ch[ch].pitch_q8));
        self.ch[ch].pos = 0;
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
        if self.ch[ch].on {
            self.ch[ch].period =
                self.period_for(key_to_hz(self.ch[ch].key) * pitch_ratio(cents_q8));
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if ch >= CHANNELS || !self.ch[ch].on {
            return;
        }
        self.ch[ch].vol = vel.min(15);
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        // 倍率（`CHANNEL_GAIN`）はチャンネルの音の中で掛けてあるので、ここでは 1（掛けても値は変わらない）。
        // 鳴らないチャンネル（`None`）は 0 として混ぜる（0 を足しても和は変わらない）
        let out = self.channel_out(audible).map(|s| s.unwrap_or(0.0));
        mix(&out, self.pans, 1.0)
    }

    fn next_tracks(&mut self, audible: u32, dst: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにチャンネルごとに出す
        let out = self.channel_out(audible).map(|s| s.unwrap_or(0.0));
        spread(&out, self.pans, 1.0, dst);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth() -> SccSynth {
        SccSynth::new(SccConfig::default(), 48_000, 5)
    }

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす（矩形の波形の 9 倍音の折り返しで比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut c = SccSynth::new(SccConfig::default(), 48_000, 1);
            c.set_param(0, param::ALIAS, alias);
            c.ch[0].wave = core::array::from_fn(|k| if k < WAVE_LEN / 2 { 100 } else { -100 });
            c.note_on(0, 105, 15);
            let mut x = [0.0f32; 48_000];
            for s in x.iter_mut() {
                *s = c.next(u32::MAX)[0];
            }
            let f0 = c.clock as f32 / (32.0 * (c.ch[0].period as f32 + 1.0));
            let a = (9.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }

    #[test]
    fn registers_follow_note_events() {
        let mut c = synth();
        c.note_on(2, 69, 12);
        // round(3579545 / (32 × 440)) - 1 = 253
        assert_eq!(c.period(2), Some(253));
        assert_eq!(c.volume(2), Some(12));
        c.note_off(2);
        assert_eq!(c.volume(2), Some(0));
    }

    #[test]
    fn period_is_clamped_to_twelve_bits() {
        let c = synth();
        assert_eq!(c.period_for(1.0), 4095);
        assert_eq!(c.period_for(1.0e9), 0);
        let (lo, hi) = c.key_range(0);
        assert!(lo < 30 && hi == 127);
    }

    #[test]
    fn wave_memory_is_written_per_channel() {
        let mut c = synth();
        let mut w = [0i8; 32];
        w[0] = 100;
        w[31] = -100;
        c.set_wave(1, &w);
        assert_eq!(c.wave(1).unwrap()[0], 100);
        assert_eq!(c.wave(1).unwrap()[31], -100);
        // ほかのチャンネルは変わらない
        assert_ne!(c.wave(0).unwrap(), c.wave(1).unwrap());
        // 内蔵の波形に戻せる
        c.set_tone(1, 0);
        assert_eq!(c.wave(1).unwrap(), builtin_wave(0));
    }

    #[test]
    fn share_makes_channel_five_use_channel_four() {
        let mut c = synth();
        c.set_param(0, param::SHARE, 1);
        let mut w = [0i8; 32];
        w[3] = 77;
        c.set_wave(3, &w);
        assert_eq!(c.wave(4).unwrap()[3], 77);
        // 5 チャンネル目に書いても 4 チャンネル目の波形が変わる（共有）
        w[3] = 55;
        c.set_wave(4, &w);
        assert_eq!(c.wave(3).unwrap()[3], 55);
        // 共有しなければ独立
        c.set_param(0, param::SHARE, 0);
        w[3] = 11;
        c.set_wave(4, &w);
        assert_eq!(c.wave(3).unwrap()[3], 55);
        assert_eq!(c.wave(4).unwrap()[3], 11);
    }

    #[test]
    fn each_channel_makes_sound() {
        for ch in 0..5 {
            let mut c = synth();
            c.note_on(ch, 69, 15);
            let mut peak = 0.0f32;
            for _ in 0..4800 {
                peak = peak.max(c.next(0b11111)[0].abs());
            }
            assert!(peak > 0.05, "ch {ch}: {peak}");
        }
    }

    #[test]
    fn volume_scales_the_output() {
        let peak = |vel: u8| {
            let mut c = synth();
            c.note_on(0, 69, vel);
            let mut p = 0.0f32;
            for _ in 0..4800 {
                p = p.max(c.next(0b11111)[0].abs());
            }
            p
        };
        let (hi, lo) = (peak(15), peak(5));
        assert!(hi > lo * 2.5 && hi < lo * 3.5, "{hi} {lo}");
    }

    #[test]
    fn short_wave_is_padded_with_zero() {
        let mut c = synth();
        c.set_wave(0, &[10, 20]);
        let w = c.wave(0).unwrap();
        assert_eq!(&w[..3], &[10, 20, 0]);
    }

    #[test]
    fn dc_offset_is_removed() {
        // パルス 12.5% は平均が最大の振れ幅の 3/4 ほど負にずれる。直流を除けば平均は 0 に近い
        let mut c = synth();
        c.set_tone(0, 5);
        c.note_on(0, 60, 15);
        for _ in 0..9600 {
            c.next(1);
        }
        let n = 48_000;
        let mean: f32 = (0..n).map(|_| c.next(1)[0]).sum::<f32>() / n as f32;
        assert!(mean.abs() < 0.005, "{mean}");
    }
}
