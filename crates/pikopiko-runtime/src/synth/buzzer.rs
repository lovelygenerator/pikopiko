//! 圧電ブザー（パッシブブザー）向けの音源 `buzzer`。
//!
//! DAC を持たないマイコン（ESP32-S3 など）で、PWM の矩形波を圧電ブザーにつないで鳴らすための音源。
//! 波形は作らず、「今鳴らす周波数と音色（デューティ比）」だけを決める。マイコンはそれを PWM
//! （ESP32 の LEDC、RP2040 の PWM など）の周波数とデューティ比に反映する。
//!
//! - **1 音だけ**：ブザーは同時に 1 つの高さしか出せない。曲の複数のトラックは、鳴っているものを
//!   一定の間隔（`slot`、既定 16 ミリ秒）で順番に切り替えて 1 音に混ぜる（速いアルペジオ）。
//!   鳴っているトラックが 1 本だけなら、切り替えずにそのまま鳴らす。
//! - **効果音が優先**：効果音の割り込み（`crate::interrupt::Interrupt`）が借りている
//!   チャンネルが鳴っている間は、そのチャンネルだけを鳴らす（[`Synth::set_sfx_mask`]）。
//!   効果音が終わると BGM の切り替えに戻る。
//! - **音色はデューティ比**：`@0` = 50%（既定）、`@1` = 25%、`@2` = 12.5%。圧電ブザーでは
//!   デューティ比を変えると音量よりも音色（倍音）が変わるので、音量ではなく音色として扱う。
//! - **音量**：`v0` は消音、`v1`〜`v15` はどれも同じ大きさで鳴らす（ブザーは音量を変えられない）。
//!   値は [`Tone::velocity`] で読めるので、使う側が音量の設定などに使ってよい。
//!
//! # マイコンでの使い方
//!
//! イベント列バイナリを [`Sequencer`](crate::binary::Sequencer) で低いレート
//! （例：1kHz）で進め、1 フレームごとに音源を進めて、変わったときだけ PWM に反映する。
//!
//! ```
//! use pikopiko_runtime::synth::buzzer::{BuzzerSynth, BuzzerConfig};
//! use pikopiko_runtime::Synth;
//!
//! const RATE: u32 = 1_000; // 1 ミリ秒ごとのタイマーで進める
//! let mut synth = BuzzerSynth::new(BuzzerConfig::default(), RATE, 2);
//! # synth.note_on(0, 69, 15);
//! // タイマー割り込みの中で：
//! // seq.step(&mut synth);  // イベントを送る（Sequencer::step）
//! synth.tick(u32::MAX);    // 切り替えを 1 フレーム進める（next を呼ぶなら不要）
//! if synth.take_changed() {
//!     match synth.output() {
//!         Some(t) => { let _ = (t.freq_hz(), t.duty.permille()); } // PWM の周波数とデューティ比を設定
//!         None => {}                                               // PWM を止める
//!     }
//! }
//! # assert_eq!(synth.output().unwrap().freq_hz(), 440);
//! ```
//!
//! 効果音の割り込みを使うときは `Interrupt::render` に 1 フレーム分のバッファを渡して進める
//! （`next` が切り替えを進める。返る波形は使わなくてよい）。
//!
//! # PC での再現
//!
//! [`Synth::next`] は、切り替えた結果と同じ周波数・デューティ比の矩形波を返す。PC の
//! `Player`・CLI（`#synth buzzer`）で鳴らすと、実機のブザーと同じ鳴り方（混ぜ方・効果音の優先）で試聴できる。
//! 音量はブザーに合わせて一定。サンプルレートが違っても、切り替えの間隔はミリ秒で同じになる
//! （イベントの時刻は、実機では 1 フレーム＝1 ミリ秒単位に丸まる）。矩形波の段差は既定で
//! [`Blep`] で帯域制限する（実機のブザーの音に折り返しのざらつきはないため。出す音は 1 サンプル
//! 遅れる）。`%alias=1` で前の音（サンプルの時点で拾うだけ）に戻す。マイコンの PWM の出力
//! （[`BuzzerSynth::output`]）はどちらでも同じ。
//!
//! メモリ確保・ロック・I/O をせず、`no_std`・ヒープなしで動く。

use crate::kit::Blep;
use crate::pitch::hz_q16;
use crate::{DcBlocker, Synth};

/// チャンネル（トラック）の数の上限。多いほど 1 本が鳴る間隔が空くので、4 本までにする。
pub const MAX_CHANNELS: usize = 4;
/// 切り替えの間隔（ミリ秒）の既定値。
pub const DEFAULT_SLOT_MS: u32 = 16;
/// 切り替えの間隔（ミリ秒）の範囲。
pub const SLOT_MS_RANGE: (u32, u32) = (1, 100);

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `buzzer` 音源の説明と同じ順。
pub mod param {
    /// `%alias`：0〜1。1 で帯域制限をやめ、PC で鳴らす矩形波をサンプルの時点で拾うだけの前の音に
    /// する。既定 0 は段差を帯域制限する。マイコンの PWM の出力には関係しない。
    pub const ALIAS: u8 = 0;
}

/// PC で鳴らすときの矩形波の振幅。
const AMP: f32 = 0.3;

/// 音色（PWM のデューティ比）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Duty {
    /// 50%（`@0`、既定）。
    Half,
    /// 25%（`@1`）。
    Quarter,
    /// 12.5%（`@2`）。
    Eighth,
}

impl Duty {
    /// 音色の番号（`@n`）から。範囲外は 50%。
    pub const fn from_tone(tone: u8) -> Self {
        match tone {
            1 => Duty::Quarter,
            2 => Duty::Eighth,
            _ => Duty::Half,
        }
    }

    /// 1 周期のうち高い部分の長さ（1/8 単位。50% = 4、25% = 2、12.5% = 1）。
    pub const fn eighths(self) -> u32 {
        match self {
            Duty::Half => 4,
            Duty::Quarter => 2,
            Duty::Eighth => 1,
        }
    }

    /// デューティ比（千分率。50% = 500）。
    pub const fn permille(self) -> u16 {
        match self {
            Duty::Half => 500,
            Duty::Quarter => 250,
            Duty::Eighth => 125,
        }
    }
}

/// 今鳴らす音。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tone {
    /// 鳴らしているチャンネル（トラック）。
    pub channel: u8,
    /// 周波数（1/1000 Hz）。
    pub freq_mhz: u32,
    /// 音色（デューティ比）。
    pub duty: Duty,
    /// 音量（1〜15）。ブザーは音量を変えられないので、音源は使わない。
    pub velocity: u8,
}

impl Tone {
    /// 周波数（Hz、四捨五入）。
    pub const fn freq_hz(&self) -> u32 {
        (self.freq_mhz + 500) / 1000
    }
}

/// 音源の設定（`#synth buzzer slot=16`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct BuzzerConfig {
    /// 複数のチャンネルを切り替える間隔（ミリ秒、1〜100）。
    pub slot_ms: u32,
}

impl BuzzerConfig {
    /// 既定の設定（[`DEFAULT_SLOT_MS`]）。`Default` と同じで、`const` で使える。
    pub const fn new() -> Self {
        Self {
            slot_ms: DEFAULT_SLOT_MS,
        }
    }

    /// チャンネルを切り替える間隔（ミリ秒、1〜100）。
    pub const fn with_slot_ms(mut self, slot_ms: u32) -> Self {
        self.slot_ms = slot_ms;
        self
    }
}

impl Default for BuzzerConfig {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
struct Channel {
    on: bool,
    key: u8,
    vel: u8,
    pitch_q8: i32,
    duty: Duty,
    freq_mhz: u32,
}

impl Channel {
    const OFF: Channel = Channel {
        on: false,
        key: 69,
        vel: 15,
        pitch_q8: 0,
        duty: Duty::Half,
        freq_mhz: 0,
    };

    fn update_freq(&mut self) {
        // Q16.16 の周波数をミリヘルツにする（四捨五入）。整数だけで計算する
        let mhz = (hz_q16(self.key, self.pitch_q8).saturating_mul(1000) + (1 << 15)) >> 16;
        self.freq_mhz = mhz.min(u64::from(u32::MAX)) as u32;
    }
}

/// The `buzzer` synth for piezo buzzers: outputs a frequency and duty cycle instead of a waveform.
///
/// 圧電ブザーの音源。
#[derive(Debug, Clone)]
pub struct BuzzerSynth {
    ch: [Channel; MAX_CHANNELS],
    channels: usize,
    sample_rate: u32,
    /// 1 チャンネルを鳴らし続けるフレーム数。
    slot_frames: u32,
    sfx_mask: u32,
    /// 今鳴らしているチャンネル。
    current: Option<u8>,
    /// 今のチャンネルを鳴らしたフレーム数。
    count: u32,
    output: Option<Tone>,
    changed: bool,
    // PC で鳴らす矩形波
    phase: u32,
    step: u32,
    dc: DcBlocker,
    /// PC で鳴らす矩形波の段差の帯域制限と、それをやめるか（`%alias`）。
    blep: Blep,
    alias: bool,
}

impl BuzzerSynth {
    /// `channels` は曲のトラック数（[`MAX_CHANNELS`] までに収める）。
    pub fn new(config: BuzzerConfig, sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(1);
        let ms = config.slot_ms.clamp(SLOT_MS_RANGE.0, SLOT_MS_RANGE.1);
        let slot_frames = ((sample_rate as u64 * ms as u64 + 500) / 1000).max(1) as u32;
        let mut c = BuzzerSynth {
            ch: [Channel::OFF; MAX_CHANNELS],
            channels: channels.clamp(1, MAX_CHANNELS),
            sample_rate,
            slot_frames,
            sfx_mask: 0,
            current: None,
            count: 0,
            output: None,
            changed: false,
            phase: 0,
            step: 0,
            dc: DcBlocker::new(sample_rate),
            blep: Blep::NEW,
            alias: false,
        };
        c.reset();
        c
    }

    /// 今鳴らす音。`None` なら鳴らさない（PWM を止める）。
    pub fn output(&self) -> Option<Tone> {
        self.output
    }

    /// 前に呼んでから [`BuzzerSynth::output`] が変わったか（呼ぶと印を消す）。
    /// 変わったときだけ PWM を設定し直すのに使う。
    pub fn take_changed(&mut self) -> bool {
        core::mem::take(&mut self.changed)
    }

    /// 効果音が借りているチャンネルのマスク（[`Synth::set_sfx_mask`] で知らされたもの）。
    pub fn sfx_mask(&self) -> u32 {
        self.sfx_mask
    }

    /// 1 チャンネルを鳴らし続けるフレーム数（`slot` をサンプルレートで直したもの）。
    pub fn slot_frames(&self) -> u32 {
        self.slot_frames
    }

    /// 切り替えを 1 フレーム進め、今鳴らす音を決める。`audible` はビットごとのチャンネルのマスク
    /// （0 のチャンネルは鳴らさない。マイコンでは `u32::MAX`）。[`Synth::next`] はこれを呼んでから
    /// 波形を作るので、`next` を呼ぶなら別に呼ばない。
    pub fn tick(&mut self, audible: u32) {
        let mut sounding = 0u32;
        for (i, c) in self.ch[..self.channels].iter().enumerate() {
            if c.on && c.vel > 0 && audible & (1 << i) != 0 {
                sounding |= 1 << i;
            }
        }
        // 効果音が鳴っていれば、効果音のチャンネルだけを候補にする
        let cand = if sounding & self.sfx_mask != 0 {
            sounding & self.sfx_mask
        } else {
            sounding
        };
        if cand == 0 {
            self.current = None;
            self.count = 0;
            self.set_output(None);
            return;
        }
        match self.current {
            Some(c) if cand & (1 << c) != 0 => {
                self.count += 1;
                if self.count >= self.slot_frames && cand.count_ones() > 1 {
                    self.current = Some(self.next_after(c as usize, cand));
                    self.count = 0;
                }
            }
            prev => {
                // 前のチャンネルの次から探す（初めは先頭から）
                let from = prev.map_or(self.channels - 1, |c| c as usize);
                self.current = Some(self.next_after(from, cand));
                self.count = 0;
            }
        }
        let i = self.current.unwrap_or(0) as usize;
        let c = &self.ch[i];
        self.set_output(Some(Tone {
            channel: i as u8,
            freq_mhz: c.freq_mhz,
            duty: c.duty,
            velocity: c.vel,
        }));
    }

    /// `from` の次から順に、`cand` に入っているチャンネルを探す。
    fn next_after(&self, from: usize, cand: u32) -> u8 {
        let n = self.channels;
        for k in 1..=n {
            let i = (from + k) % n;
            if cand & (1 << i) != 0 {
                return i as u8;
            }
        }
        0
    }

    fn set_output(&mut self, t: Option<Tone>) {
        if self.output == t {
            return;
        }
        self.output = t;
        self.changed = true;
        self.step = match t {
            // 1 サンプルで進む位相（1 周期 = 2^32）
            Some(t) => (((t.freq_mhz as u64) << 32) / (self.sample_rate as u64 * 1000))
                .min(u32::MAX as u64) as u32,
            None => 0,
        };
    }
}

impl Synth for BuzzerSynth {
    fn channels(&self) -> usize {
        self.channels
    }

    fn reset(&mut self) {
        self.ch = [Channel::OFF; MAX_CHANNELS];
        for c in &mut self.ch {
            c.update_freq();
        }
        self.sfx_mask = 0;
        self.current = None;
        self.count = 0;
        self.set_output(None);
        self.phase = 0;
        self.dc.reset();
        self.blep = Blep::NEW;
        self.alias = false;
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some(c) = self.ch[..self.channels].get_mut(ch) {
            c.duty = Duty::from_tone(tone);
        }
    }

    fn set_param(&mut self, _ch: usize, param: u8, value: u32) {
        if param == param::ALIAS {
            self.alias = value != 0;
        }
    }

    fn param(&self, _ch: usize, param: u8) -> Option<u32> {
        (param == param::ALIAS).then_some(self.alias as u32)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if let Some(c) = self.ch[..self.channels].get_mut(ch) {
            c.on = true;
            c.key = key;
            c.vel = vel.min(15);
            c.update_freq();
        }
    }

    fn note_off(&mut self, ch: usize) {
        if let Some(c) = self.ch[..self.channels].get_mut(ch) {
            c.on = false;
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.ch[..self.channels].get_mut(ch) {
            if c.on {
                c.vel = vel.min(15);
            }
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(c) = self.ch[..self.channels].get_mut(ch) {
            if c.pitch_q8 != cents_q8 {
                c.pitch_q8 = cents_q8;
                c.update_freq();
            }
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        self.tick(audible);
        let x = match self.output {
            Some(t) => {
                let old = self.phase as u64;
                self.phase = self.phase.wrapping_add(self.step);
                let high = t.duty.eighths() << 29;
                // 段差の帯域制限：この 1 サンプルの間に、下がる（位相が high を越える）・上がる
                // （位相が 1 周する）ことがあれば、その時刻（何サンプル前か）で補う。1 サンプルに
                // 半周より多く進む（ナイキスト周波数より高い）音は補わない。
                if !self.alias && self.step > 0 && self.step <= 1 << 31 {
                    let step = self.step as u64;
                    let end = old + step;
                    for (edge, h) in [
                        (high as u64, -2.0 * AMP),
                        (1u64 << 32, 2.0 * AMP),
                        (high as u64 + (1u64 << 32), -2.0 * AMP),
                    ] {
                        if old < edge && edge <= end {
                            self.blep.step(h, (end - edge) as f32 / step as f32);
                        }
                    }
                }
                if self.phase < high {
                    AMP
                } else {
                    -AMP
                }
            }
            None => 0.0,
        };
        let x = if self.alias { x } else { self.blep.process(x) };
        let y = self.dc.process(x);
        [y, y]
    }

    fn set_sfx_mask(&mut self, mask: u32) {
        self.sfx_mask = mask;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synth(n: usize, slot_ms: u32) -> BuzzerSynth {
        // 1kHz なので 1 フレーム = 1 ミリ秒
        BuzzerSynth::new(BuzzerConfig { slot_ms }, 1_000, n)
    }

    fn channels_over(c: &mut BuzzerSynth, frames: usize) -> [usize; MAX_CHANNELS + 1] {
        let mut n = [0; MAX_CHANNELS + 1];
        for _ in 0..frames {
            c.tick(u32::MAX);
            match c.output() {
                Some(t) => n[t.channel as usize] += 1,
                None => n[MAX_CHANNELS] += 1,
            }
        }
        n
    }

    #[test]
    fn single_note_is_steady() {
        let mut c = synth(3, 16);
        assert!(c.output().is_none());
        c.note_on(1, 69, 12);
        c.tick(u32::MAX);
        let t = c.output().unwrap();
        assert_eq!(t.channel, 1);
        assert_eq!(t.freq_hz(), 440);
        assert_eq!(t.freq_mhz, 440_000);
        assert_eq!(t.duty, Duty::Half);
        assert_eq!(t.velocity, 12);
        assert!(c.take_changed());
        assert!(!c.take_changed());
        for _ in 0..100 {
            c.tick(u32::MAX);
        }
        assert!(!c.take_changed(), "1 本だけなら切り替えない");
        c.note_off(1);
        c.tick(u32::MAX);
        assert!(c.take_changed());
        assert!(c.output().is_none());
    }

    #[test]
    fn tracks_take_turns_every_slot() {
        let mut c = synth(3, 10);
        c.note_on(0, 60, 15);
        c.note_on(2, 67, 15);
        let mut seq = [0u8; 40];
        for s in &mut seq {
            c.tick(u32::MAX);
            *s = c.output().unwrap().channel;
        }
        // 10 フレームずつ 0 → 2 → 0 → 2
        assert_eq!(&seq[..10], &[0; 10]);
        assert_eq!(&seq[10..20], &[2; 10]);
        assert_eq!(&seq[20..30], &[0; 10]);
        assert_eq!(&seq[30..40], &[2; 10]);
    }

    #[test]
    fn sfx_mask_takes_priority_and_returns() {
        let mut c = synth(3, 8);
        c.note_on(0, 60, 15);
        c.note_on(1, 64, 15);
        c.note_on(2, 67, 15);
        let n = channels_over(&mut c, 240);
        assert_eq!(&n[..3], &[80, 80, 80]);
        c.set_sfx_mask(0b100);
        let n = channels_over(&mut c, 100);
        assert_eq!(&n[..4], &[0, 0, 100, 0], "効果音のチャンネルだけを鳴らす");
        // 効果音のチャンネルが休んでいれば BGM を鳴らす
        c.note_off(2);
        let n = channels_over(&mut c, 160);
        assert_eq!(&n[..3], &[80, 80, 0]);
        c.set_sfx_mask(0);
        c.note_on(2, 67, 15);
        let n = channels_over(&mut c, 240);
        assert_eq!(&n[..3], &[80, 80, 80]);
    }

    #[test]
    fn velocity_zero_and_mute_are_silent() {
        let mut c = synth(2, 16);
        c.note_on(0, 60, 0);
        c.tick(u32::MAX);
        assert!(c.output().is_none());
        c.set_volume(0, 3);
        c.note_on(1, 72, 15);
        let n = channels_over(&mut c, 64);
        assert_eq!(&n[..2], &[32, 32]);
        // ミュート（audible）で外したチャンネルは切り替えに入らない
        for _ in 0..20 {
            c.tick(0b10);
            assert_eq!(c.output().unwrap().channel, 1);
        }
        c.tick(0);
        assert!(c.output().is_none());
    }

    #[test]
    fn tone_and_pitch_change_the_output() {
        let mut c = synth(1, 16);
        c.set_tone(0, 2);
        c.note_on(0, 69, 15);
        c.tick(u32::MAX);
        assert_eq!(c.output().unwrap().duty, Duty::Eighth);
        assert_eq!(c.output().unwrap().duty.permille(), 125);
        c.set_pitch(0, 1200 * 256);
        c.tick(u32::MAX);
        assert_eq!(c.output().unwrap().freq_hz(), 880);
        c.set_tone(0, 1);
        c.tick(u32::MAX);
        assert_eq!(c.output().unwrap().duty, Duty::Quarter);
        c.reset();
        assert!(c.output().is_none());
        assert_eq!(c.sfx_mask(), 0);
    }

    #[test]
    fn waveform_matches_frequency_and_duty() {
        let sr = 48_000;
        let mut c = BuzzerSynth::new(BuzzerConfig::default(), sr, 1);
        // 段差の瞬間を数えるので、帯域制限しない音で確かめる
        c.set_param(0, param::ALIAS, 1);
        assert_eq!(c.slot_frames(), 768);
        c.set_tone(0, 1);
        c.note_on(0, 69, 15);
        let mut rises = 0;
        let mut high = 0;
        let mut prev = 0.0f32;
        for _ in 0..sr {
            let [l, r] = c.next(u32::MAX);
            assert_eq!(l, r);
            // 直流を取った後でも、上がる瞬間は大きく正に跳ぶ
            if l - prev > 0.3 {
                rises += 1;
            }
            if c.phase < Duty::Quarter.eighths() << 29 {
                high += 1;
            }
            prev = l;
        }
        assert!((439..=441).contains(&rises), "{rises}");
        let ratio = high as f32 / sr as f32;
        assert!((ratio - 0.25).abs() < 0.01, "{ratio}");
    }

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす（9 倍音の折り返しの成分で比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut c = BuzzerSynth::new(BuzzerConfig::default(), 48_000, 1);
            c.set_param(0, param::ALIAS, alias);
            c.note_on(0, 105, 15);
            let mut x = [0.0f32; 48_000];
            for s in x.iter_mut() {
                *s = c.next(u32::MAX)[0];
            }
            let f0 = c.output().unwrap().freq_hz() as f32;
            let a = (9.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }

    #[test]
    fn channel_count_is_capped() {
        let c = synth(9, 16);
        assert_eq!(c.channels(), MAX_CHANNELS);
        let c = synth(0, 16);
        assert_eq!(c.channels(), 1);
        let c = BuzzerSynth::new(BuzzerConfig { slot_ms: 0 }, 1_000, 2);
        assert_eq!(c.slot_frames(), 1);
    }
}
