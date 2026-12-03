//! General Instrument AY-3-8910 / 8912 と、ヤマハ YM2149（互換音源）のシミュレータ。
//! `#![no_std]` で、ヒープを使わない。[`crate::Synth`] を実装する。
//!
//! - 矩形波3チャンネル、共有のノイズ（17ビットLFSR）、ミキサー（R7）
//! - 4ビットの対数音量（DAC）、共有のハードウェアエンベロープ（16形状、AY は16段階、YM は32段階）
//! - レジスタ R0〜R15 の読み書き（[`AySynth::write_register`]）。R14・R15（I/O ポート）は値を保持するだけ
//! - クロックは生成時に指定する（既定 [`DEFAULT_CLOCK_HZ`] = 1,773,400 Hz、ZX Spectrum 128 と同じ）
//!
//! 音の高さはクロックを整数で割って作るので、実機と同じ量子化の誤差も再現する。
//! 時間はすべて整数で進める（1サンプルごとにカウンタへクロック数を足し、
//! 「周期 × サンプルレート」を超えた分だけ状態を進める）。

#![forbid(unsafe_code)]

use crate::kit::Blep;
use crate::pitch::pitch_ratio;
use crate::{key_to_hz, round_u32, DcBlocker, Synth};

/// 既定のクロック（Hz）。ZX Spectrum 128 と同じ。
pub const DEFAULT_CLOCK_HZ: u32 = 1_773_400;
/// YM2149 の既定のクロック（Hz）。Atari ST と同じ。
pub const DEFAULT_YM_CLOCK_HZ: u32 = 2_000_000;

/// パラメータ番号（`%名前=値` の添字）。pikopiko の `ay-3-8912` 音源の説明と同じ順。
pub mod param {
    /// `%env`：0〜1。1 でこのチャンネルの音量をハードウェアエンベロープに任せる。
    pub const ENV: u8 = 0;
    /// `%env_shape`：0〜15（R13）。
    pub const ENV_SHAPE: u8 = 1;
    /// `%env_period`：1〜65535（R11・R12）。
    pub const ENV_PERIOD: u8 = 2;
    /// `%noise`：0〜31（R6）。
    pub const NOISE: u8 = 3;
    /// `%pan`：0〜16（0 = 左、8 = 中央、16 = 右）。実機にはない拡張（音源の外での振り分け）。
    pub const PAN: u8 = 4;
    /// `%alias`：0〜1。1 で帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする
    /// （高い音で折り返しのざらつきが出る）。既定 0 は矩形波の段差を帯域制限する（[`Blep`](crate::kit::Blep)）。
    pub const ALIAS: u8 = 5;
}

/// パン位置の範囲（0〜`PAN_MAX`、中央は `PAN_CENTER`）。
pub const PAN_MAX: u8 = 16;
pub const PAN_CENTER: u8 = 8;

/// パン位置から左右の音量（バランス方式：中央は左右とも 1.0、端へ寄せると反対側だけが下がる）。
pub fn pan_gains(pos: u8) -> (f32, f32) {
    let p = pos.min(PAN_MAX) as f32;
    let c = PAN_CENTER as f32;
    (((PAN_MAX as f32 - p) / c).min(1.0), (p / c).min(1.0))
}

/// AY-3-8910 の音量テーブル（16段階、実測値に基づく近似）。
const AY_LEVELS: [f32; 16] = [
    0.0,
    0.009_994_66,
    0.014_450_29,
    0.021_057_45,
    0.030_701_15,
    0.045_548_18,
    0.064_499_89,
    0.107_362_48,
    0.126_588_85,
    0.204_989_7,
    0.292_210_27,
    0.372_838_94,
    0.492_530_7,
    0.635_324_64,
    0.805_584_8,
    1.0,
];

/// YM2149 の音量テーブル（32段階、1段 1.5dB の近似）。
#[allow(clippy::excessive_precision)]
const YM_LEVELS: [f32; 32] = [
    0.0,
    0.005623413251903491,
    0.006683439175686149,
    0.007943282347242814,
    0.009440608762859235,
    0.011220184543019636,
    0.01333521432163324,
    0.015848931924611134,
    0.018836490894898,
    0.0223872113856834,
    0.0266072505979881,
    0.03162277660168379,
    0.037583740428844416,
    0.0446683592150963,
    0.053088444423098846,
    0.06309573444801933,
    0.07498942093324558,
    0.08912509381337455,
    0.10592537251772889,
    0.12589254117941673,
    0.14962356560944334,
    0.1778279410038923,
    0.21134890398366465,
    0.251188643150958,
    0.29853826189179594,
    0.35481338923357547,
    0.4216965034285822,
    0.5011872336272722,
    0.5956621435290105,
    0.7079457843841379,
    0.8413951416451951,
    1.0,
];

/// どちらの石か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AyVariant {
    /// AY-3-8910 / 8912。エンベロープ16段階。
    Ay,
    /// YM2149。エンベロープ32段階（固定音量は16段階）。
    Ym,
}

/// ステレオの配置（各チャンネルの最初のパン位置）。`%pan` で個別に変えられる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pan {
    /// 全チャンネル中央（8）。
    Mono,
    /// A 左（0）、B 中央（8）、C 右（16）。
    Abc,
    /// A 左（0）、C 中央（8）、B 右（16）。
    Acb,
}

impl Pan {
    /// チャンネル A・B・C の最初のパン位置。
    pub const fn positions(self) -> [u8; 3] {
        match self {
            Pan::Mono => [PAN_CENTER; 3],
            Pan::Abc => [0, PAN_CENTER, PAN_MAX],
            Pan::Acb => [0, PAN_MAX, PAN_CENTER],
        }
    }
}

/// 生成時の設定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AyConfig {
    pub variant: AyVariant,
    pub clock_hz: u32,
    pub pan: Pan,
}

impl AyConfig {
    /// AY-3-8912、1,773,400 Hz、モノラル。
    pub const fn ay() -> Self {
        AyConfig {
            variant: AyVariant::Ay,
            clock_hz: DEFAULT_CLOCK_HZ,
            pan: Pan::Mono,
        }
    }

    /// YM2149、2,000,000 Hz、モノラル。
    pub const fn ym() -> Self {
        AyConfig {
            variant: AyVariant::Ym,
            clock_hz: DEFAULT_YM_CLOCK_HZ,
            pan: Pan::Mono,
        }
    }
}

impl Default for AyConfig {
    fn default() -> Self {
        AyConfig::ay()
    }
}

/// エンベロープ周期の既定値（`%env_period` の既定）。
const DEFAULT_ENV_PERIOD: u16 = 1024;
/// R7 の既定値：全チャンネルでトーン有効、ノイズ無効（I/O ビットは 0）。
const DEFAULT_MIXER: u8 = 0b0011_1000;

#[derive(Debug, Clone, Copy)]
struct Channel {
    counter: u64,
    bit: bool,
    /// MML の音符が鳴っている（レガートの判定用）。
    on: bool,
    /// `%env=1` の設定。音を鳴らすたびに R8〜R10 のビット4に反映する。
    env_mode: bool,
    /// 最後に鳴らした音の高さ（MIDIノート番号）。ずらし（`set_pitch`）の再計算に使う。
    key: u8,
    /// 音程のずれ（セント × 256）。ビブラートなど。
    pitch_q8: i32,
    dc: DcBlocker,
    /// 矩形波の段差の帯域制限（`%alias` 0 のとき）。
    blep: Blep,
}

/// AY-3-8910 系の実体。
#[derive(Debug, Clone)]
pub struct AySynth {
    variant: AyVariant,
    clock: u64,
    sr: u64,
    pan: Pan,
    /// チャンネルごとのパン位置（0〜16）。
    pans: [u8; 3],
    used: usize,
    regs: [u8; 16],
    /// エンベロープが頭から始まった回数（R13 への書き込みと同じ意味。同じ値の書き込みも数える）。
    env_restarts: u32,
    ch: [Channel; 3],
    noise_counter: u64,
    lfsr: u32,
    env_counter: u64,
    env_pos: u8,
    env_attack: bool,
    env_hold: bool,
    env_held: u8,
    /// 帯域制限をやめるか（`%alias`）。
    alias: bool,
}

impl AySynth {
    /// `channels` は使うチャンネル数（3 まで）。
    pub fn new(config: AyConfig, sample_rate: u32, channels: usize) -> Self {
        let ch = Channel {
            counter: 0,
            bit: false,
            on: false,
            env_mode: false,
            key: 69,
            pitch_q8: 0,
            dc: DcBlocker::new(sample_rate),
            blep: Blep::NEW,
        };
        let mut synth = AySynth {
            variant: config.variant,
            clock: config.clock_hz.max(1) as u64,
            sr: sample_rate.max(1) as u64,
            pan: config.pan,
            pans: config.pan.positions(),
            used: channels.min(3),
            regs: [0; 16],
            env_restarts: 0,
            ch: [ch; 3],
            noise_counter: 0,
            lfsr: 1,
            env_counter: 0,
            env_pos: 0,
            env_attack: false,
            env_hold: false,
            env_held: 0,
            alias: false,
        };
        synth.reset();
        synth
    }

    pub fn clock_hz(&self) -> u32 {
        self.clock as u32
    }

    /// レジスタに書き込む（`r` は 0〜15、範囲外は無視）。R13 に書くとエンベロープが頭から始まる。
    pub fn write_register(&mut self, r: u8, value: u8) {
        let Some(slot) = self.regs.get_mut(r as usize) else {
            return;
        };
        // 実機で意味を持つビットだけを残す
        *slot = match r {
            1 | 3 | 5 | 13 => value & 0x0f,
            6 => value & 0x1f,
            8..=10 => value & 0x1f,
            _ => value,
        };
        if r == 13 {
            self.restart_envelope();
        }
    }

    /// エンベロープが頭から始まった回数。実機では R13 への書き込みにあたるので、値が変わらない書き込み
    /// （同じ形のエンベロープをもう一度始める）も、レジスタの差だけでは見えない。VGM への書き出しが使う。
    pub fn envelope_restarts(&self) -> u32 {
        self.env_restarts
    }

    /// レジスタを読む（`r` が範囲外なら 0）。
    pub fn read_register(&self, r: u8) -> u8 {
        self.regs.get(r as usize).copied().unwrap_or(0)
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

    /// 周波数（Hz）からトーン周期レジスタの値（1〜4095）を求める。
    pub fn tone_period_for(&self, hz: f64) -> u16 {
        if hz <= 0.0 {
            return 4095;
        }
        round_u32(self.clock as f64 / (16.0 * hz)).clamp(1, 4095) as u16
    }

    fn tone_period(&self, ch: usize) -> u64 {
        let lo = self.regs[ch * 2] as u64;
        let hi = (self.regs[ch * 2 + 1] & 0x0f) as u64;
        ((hi << 8) | lo).max(1)
    }

    fn set_tone_period(&mut self, ch: usize, p: u16) {
        self.regs[ch * 2] = (p & 0xff) as u8;
        self.regs[ch * 2 + 1] = ((p >> 8) & 0x0f) as u8;
    }

    fn env_period(&self) -> u64 {
        ((self.regs[12] as u64) << 8 | self.regs[11] as u64).max(1)
    }

    fn env_steps(&self) -> u8 {
        match self.variant {
            AyVariant::Ay => 16,
            AyVariant::Ym => 32,
        }
    }

    fn restart_envelope(&mut self) {
        self.env_restarts = self.env_restarts.wrapping_add(1);
        self.env_counter = 0;
        self.env_pos = 0;
        self.env_attack = self.regs[13] & 4 != 0;
        self.env_hold = false;
    }

    fn env_level(&self) -> u8 {
        let max = self.env_steps() - 1;
        if self.env_hold {
            self.env_held
        } else if self.env_attack {
            self.env_pos
        } else {
            max - self.env_pos
        }
    }

    fn step_envelope(&mut self) {
        if self.env_hold {
            return;
        }
        self.env_pos += 1;
        if self.env_pos < self.env_steps() {
            return;
        }
        let max = self.env_steps() - 1;
        let shape = self.regs[13];
        let cont = shape & 8 != 0;
        let attack = shape & 4 != 0;
        let alt = shape & 2 != 0;
        let hold = shape & 1 != 0;
        if !cont {
            self.env_hold = true;
            self.env_held = 0;
        } else if hold {
            self.env_hold = true;
            self.env_held = if attack ^ alt { max } else { 0 };
        } else {
            if alt {
                self.env_attack = !self.env_attack;
            }
            self.env_pos = 0;
        }
    }

    /// エンベロープの位置を音量にする。
    fn env_amplitude(&self, pos: u8) -> f32 {
        match self.variant {
            AyVariant::Ay => AY_LEVELS[(pos as usize).min(15)],
            AyVariant::Ym => YM_LEVELS[(pos as usize).min(31)],
        }
    }

    /// 固定音量 0〜15 の音量。
    fn fixed_amplitude(&self, v: u8) -> f32 {
        let v = (v & 0x0f) as usize;
        match self.variant {
            AyVariant::Ay => AY_LEVELS[v],
            AyVariant::Ym => {
                if v == 0 {
                    0.0
                } else {
                    YM_LEVELS[v * 2 + 1]
                }
            }
        }
    }

    fn amp_register(ch: &Channel, vel: u8) -> u8 {
        (vel & 0x0f) | if ch.env_mode { 0x10 } else { 0 }
    }
}

impl AySynth {
    /// 1 フレーム進め、チャンネルごとの音（パンと全体の倍率の前。鳴らさないチャンネルは 0）を返す。
    /// [`Synth::next`]（混ぜた音）と [`Synth::next_tracks`]（チャンネルごとの音）が共有する。
    fn channel_out(&mut self, audible: u32) -> [f32; 3] {
        let clock = self.clock;
        let sr = self.sr;

        // ノイズ：17ビットLFSR、クロック ÷ (16 × 周期) で進む
        self.noise_counter += clock;
        let nth = 16 * ((self.regs[6] & 0x1f) as u64).max(1) * sr;
        while self.noise_counter >= nth {
            self.noise_counter -= nth;
            let fb = (self.lfsr ^ (self.lfsr >> 3)) & 1;
            self.lfsr = (self.lfsr >> 1) | (fb << 16);
        }
        let noise_bit = self.lfsr & 1 == 1;

        // エンベロープ：1周期 = 256 × 周期 クロック
        self.env_counter += clock;
        let eth = (256 / self.env_steps() as u64) * self.env_period() * sr;
        while self.env_counter >= eth {
            self.env_counter -= eth;
            self.step_envelope();
        }
        let env_amp = self.env_amplitude(self.env_level());

        let mut out = [0.0f32; 3];
        for (i, o) in out.iter_mut().enumerate().take(self.used) {
            let period = self.tone_period(i);
            let amp_reg = self.regs[8 + i];
            let level = if amp_reg & 0x10 != 0 {
                env_amp
            } else {
                self.fixed_amplitude(amp_reg)
            };
            let tone_en = self.regs[7] & (1 << i) == 0;
            let noise_en = self.regs[7] & (8 << i) == 0;
            let c = &mut self.ch[i];
            let blep = !self.alias && tone_en && (noise_bit || !noise_en);
            // トーン：半周期 = 8 × 周期 クロックごとに反転
            c.counter += clock;
            let tth = 8 * period * sr;
            while c.counter >= tth {
                c.counter -= tth;
                c.bit = !c.bit;
                if blep {
                    // 反転したのは、残ったカウンタの分（クロック数 ÷ 1 サンプルのクロック数）だけ前
                    let h = if c.bit { level } else { -level };
                    c.blep.step(h, c.counter as f32 / clock as f32);
                }
            }
            let gate = (c.bit || !tone_en) && (noise_bit || !noise_en);
            let naive = if gate { level } else { 0.0 };
            let naive = if self.alias {
                naive
            } else {
                c.blep.process(naive)
            };
            let s = c.dc.process(naive);
            if audible & (1 << i) != 0 {
                *o = s;
            }
        }
        out
    }
}

impl Synth for AySynth {
    fn channels(&self) -> usize {
        self.used
    }

    fn reset(&mut self) {
        self.regs = [0; 16];
        self.regs[7] = DEFAULT_MIXER;
        self.regs[11] = (DEFAULT_ENV_PERIOD & 0xff) as u8;
        self.regs[12] = (DEFAULT_ENV_PERIOD >> 8) as u8;
        for c in &mut self.ch {
            c.counter = 0;
            c.bit = false;
            c.on = false;
            c.env_mode = false;
            c.pitch_q8 = 0;
            c.dc.reset();
            c.blep = Blep::NEW;
        }
        self.alias = false;
        self.noise_counter = 0;
        self.lfsr = 1;
        self.pans = self.pan.positions();
        self.restart_envelope();
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        // R7 は 0 で有効：トーンが無効でノイズだけが有効なチャンネル
        ch < 3 && self.regs[7] & (1 << ch) != 0 && self.regs[7] & (1 << (ch + 3)) == 0
    }

    fn key_range(&self, _ch: usize) -> (u8, u8) {
        // 周期レジスタ（12 ビット、1〜4095）に収まる音の高さ
        let fits = |key: u8| {
            let p = self.clock as f64 / (16.0 * key_to_hz(key));
            (1.0..=4095.0).contains(&p)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
        (lo, hi.max(lo))
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if ch >= 3 {
            return;
        }
        // R7 は 0 で有効（ビット ch がトーン、ビット ch+3 がノイズ）
        let (tone_on, noise_on) = match tone {
            1 => (false, true),
            2 => (true, true),
            _ => (true, false),
        };
        let mut m = self.regs[7];
        m = if tone_on {
            m & !(1 << ch)
        } else {
            m | (1 << ch)
        };
        m = if noise_on {
            m & !(8 << ch)
        } else {
            m | (8 << ch)
        };
        self.regs[7] = m;
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            param::ENV => {
                if let Some(c) = self.ch.get_mut(ch) {
                    c.env_mode = value != 0;
                    if c.on {
                        let r = 8 + ch;
                        let vel = self.regs[r] & 0x0f;
                        self.regs[r] = Self::amp_register(c, vel);
                    }
                }
            }
            // 実機と同じく、形を書き込むとエンベロープが頭から始まる
            param::ENV_SHAPE => self.write_register(13, (value & 15) as u8),
            param::ENV_PERIOD => {
                let p = value.clamp(1, 65535);
                self.regs[11] = (p & 0xff) as u8;
                self.regs[12] = (p >> 8) as u8;
            }
            param::NOISE => self.regs[6] = value.clamp(1, 31) as u8,
            param::PAN => self.set_pan(ch, value.min(PAN_MAX as u32) as u8),
            param::ALIAS => self.alias = value != 0,
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            param::ENV => self.ch.get(ch).map(|c| c.env_mode as u32),
            param::ENV_SHAPE => Some((self.regs[13] & 15) as u32),
            param::ENV_PERIOD => Some(self.regs[11] as u32 | (self.regs[12] as u32) << 8),
            param::NOISE => Some(self.regs[6] as u32),
            param::PAN => (ch < 3).then(|| self.pan(ch) as u32),
            param::ALIAS => Some(self.alias as u32),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if ch >= 3 {
            return;
        }
        self.ch[ch].key = key;
        let p = self.tone_period_for(key_to_hz(key) * pitch_ratio(self.ch[ch].pitch_q8));
        self.set_tone_period(ch, p);
        let c = &mut self.ch[ch];
        let legato = c.on;
        c.on = true;
        self.regs[8 + ch] = Self::amp_register(c, vel.min(15));
        if c.env_mode && !legato {
            self.restart_envelope();
        }
    }

    fn note_off(&mut self, ch: usize) {
        if ch >= 3 {
            return;
        }
        self.ch[ch].on = false;
        self.regs[8 + ch] = 0;
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if ch >= 3 {
            return;
        }
        self.ch[ch].pitch_q8 = cents_q8;
        // 鳴っている音には今すぐ効かせる。周期レジスタは整数なので、高い音ほど刻みが粗い
        if self.ch[ch].on {
            let p = self.tone_period_for(key_to_hz(self.ch[ch].key) * pitch_ratio(cents_q8));
            self.set_tone_period(ch, p);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if ch >= 3 || !self.ch[ch].on {
            return;
        }
        // ハードウェアエンベロープ（%env=1）のときも値は書くが、音量はエンベロープが決める
        self.regs[8 + ch] = Self::amp_register(&self.ch[ch], vel.min(15));
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let out = self.channel_out(audible);
        // 各チャンネルを 0.5 倍してから、パン位置に応じて左右に振り分ける。
        // 全チャンネルが中央（8）なら左右とも (A + B + C) × 0.5 で、モノラルと同じ値になる。
        let g = 0.5;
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
            *d = [s * 0.5 * gl, s * 0.5 * gr];
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 帯域制限（`%alias` 0、既定）は、高い音の折り返しを減らす。48kHz で c8（約 4186Hz）の矩形波の
    /// 9 倍音（約 37.7kHz）は 10.3kHz に折り返す。
    #[test]
    fn band_limiting_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut c = AySynth::new(AyConfig::ay(), 48_000, 1);
            c.set_param(0, param::ALIAS, alias);
            c.note_on(0, 108, 15);
            let mut x = [0.0f32; 48_000];
            for s in x.iter_mut() {
                *s = c.next(u32::MAX)[0];
            }
            let f0 = c.clock as f32 / (16.0 * c.tone_period(0) as f32);
            let a = (9.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[4_800..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }

    #[test]
    fn registers_follow_note_events() {
        let mut c = AySynth::new(AyConfig::ay(), 48_000, 3);
        assert_eq!(c.read_register(7), DEFAULT_MIXER);
        c.note_on(1, 69, 12);
        // round(1773400 / (16 × 440)) = 252
        assert_eq!(c.read_register(2), 252);
        assert_eq!(c.read_register(3), 0);
        assert_eq!(c.read_register(9), 12);
        c.set_param(1, param::ENV, 1);
        assert_eq!(c.read_register(9), 0x1c);
        c.note_off(1);
        assert_eq!(c.read_register(9), 0);
        c.set_tone(2, 2);
        assert_eq!(c.read_register(7) & 0b0010_0100, 0);
        c.set_param(0, param::NOISE, 0);
        assert_eq!(c.read_register(6), 1);
    }

    #[test]
    fn pan_positions_and_gains() {
        assert_eq!(pan_gains(0), (1.0, 0.0));
        assert_eq!(pan_gains(8), (1.0, 1.0));
        assert_eq!(pan_gains(16), (0.0, 1.0));
        assert_eq!(pan_gains(12), (0.5, 1.0));
        assert_eq!(pan_gains(99), (0.0, 1.0));
        let mut c = AySynth::new(
            AyConfig {
                pan: Pan::Abc,
                ..AyConfig::ay()
            },
            48_000,
            3,
        );
        assert_eq!([c.pan(0), c.pan(1), c.pan(2)], [0, 8, 16]);
        c.set_pan(1, 3);
        assert_eq!(c.pan(1), 3);
        c.set_param(2, param::PAN, 40);
        assert_eq!(c.pan(2), 16);
        c.reset();
        assert_eq!(c.pan(1), 8); // reset で pan オプションの位置に戻る
    }

    #[test]
    fn direct_register_writes_make_sound() {
        let mut c = AySynth::new(AyConfig::ay(), 48_000, 3);
        c.write_register(0, 252);
        c.write_register(8, 15);
        let mut peak = 0.0f32;
        for _ in 0..4800 {
            peak = peak.max(c.next(0b111)[0].abs());
        }
        assert!(peak > 0.1);
        c.write_register(1, 0xff);
        assert_eq!(c.read_register(1), 0x0f);
        c.write_register(99, 1); // 範囲外は無視
        assert_eq!(c.read_register(99), 0);
    }
}
