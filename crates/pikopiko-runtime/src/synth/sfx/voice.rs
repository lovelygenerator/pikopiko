//! 効果音を 1 サンプルずつ作る部品（整数だけ、ヒープを使わない）。
//!
//! 処理の順は sfxr と同じ：発振器 → ローパス → ハイパス → フランジャー → 音量のエンベロープ → 音量。
//! 発振器は既定で 1 サンプルを 4 つに分けて計算し、平均する（[`SUPERSAMPLE`]。高い音の折り返しの
//! ざらつきを減らす。sfxr の 8 倍より軽く、整数だけ）。`%alias=1` で前の音（サンプルの時点で
//! 拾うだけ）に戻す。
//! 音の高さ・デューティ・アルペジオ・ビブラートはサンプルごとに動かし、フィルターの係数は
//! 16 サンプルごとに計算し直す（掃引が速くても聞き分けられない細かさ）。

use super::fixed::{exp2_q16, pitch_to_inc, sine, SEMI};
use super::params::{id, wave, SfxParams, CENTER};

/// 発振器を 1 サンプルあたり何回計算して平均するか（`%alias` 0 のとき）。
pub const SUPERSAMPLE: u32 = 4;
/// フランジャーの遅延バッファの長さ（サンプル）。遅れはこれより短く丸める。
const FLANGE_LEN: usize = 1024;
/// フィルターの係数を計算し直す間隔（サンプル）。
const FILTER_STEP: u32 = 16;
/// ノイズの乱数の最初の値（毎回同じにして、同じパラメータなら同じ音にする）。
const NOISE_SEED: u32 = 0x1234_5678;
/// 2π × 30Hz × 2^14（フィルターの係数の計算に使う）。
const TWO_PI_30_Q14: u64 = 3_088_311;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Attack,
    Sustain,
    Decay,
    Done,
}

/// 1 つの効果音を鳴らす状態。[`Voice::start`] で鳴らし、[`Voice::next_sample`] で 1 サンプルずつ取り出す。
///
/// ```
/// use pikopiko_runtime::synth::sfx::{Category, Voice};
/// let mut v = Voice::new();
/// v.start(&Category::Jump.preset(), 22_050, 0);
/// let mut n = 0;
/// while v.is_active() {
///     let _s: i16 = v.next_sample();
///     n += 1;
/// }
/// assert!(n > 1000);
/// ```
#[derive(Clone)]
pub struct Voice {
    sample_rate: u32,
    active: bool,
    // 音の高さ（ノート番号の Q32）
    pitch: i64,
    pitch_start: i64,
    slide: i64,
    slide_start: i64,
    dslide: i64,
    min_pitch: i64,
    offset: i64,
    // ビブラート
    vib_phase: u32,
    vib_inc: u32,
    vib_depth: i64,
    // アルペジオ
    arp: i64,
    arp_time: u32,
    arp_left: u32,
    // リピート
    repeat_time: u32,
    repeat_left: u32,
    // 発振器
    wave: u16,
    phase: u32,
    duty: i64,
    duty_start: i64,
    duty_sweep: i64,
    noise: u32,
    noise_idx: u32,
    noise_val: i32,
    /// 発振器を [`SUPERSAMPLE`] 倍の細かさで計算するか（`%alias` 0）。
    supersample: bool,
    // エンベロープ
    stage: Stage,
    stage_len: [u32; 3],
    stage_pos: u32,
    punch: i32,
    // フィルター（値は lpf / hpf の単位の Q16）
    lpf_on: bool,
    lpf: i64,
    lpf_sweep: i64,
    lpf_f: i32,
    lpf_q: i32,
    lpf_low: i32,
    lpf_band: i32,
    hpf_on: bool,
    hpf: i64,
    hpf_sweep: i64,
    hpf_a: i32,
    hpf_x: i32,
    hpf_y: i32,
    filter_count: u32,
    // フランジャー（遅れは 0.1ms 単位の Q16）
    flange_on: bool,
    flange: i64,
    flange_sweep: i64,
    flange_buf: [i16; FLANGE_LEN],
    flange_pos: usize,
    vol: i32,
    remaining: u32,
}

impl Default for Voice {
    fn default() -> Self {
        Self::new()
    }
}

impl core::fmt::Debug for Voice {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Voice")
            .field("active", &self.active)
            .field("remaining", &self.remaining)
            .finish()
    }
}

/// 10ms 単位の時間をサンプル数に。
fn ticks(v: u16, sr: u32) -> u32 {
    (v as u64 * sr as u64 / 100) as u32
}

/// 100 を 0 とした値の差の 3 乗（`slide` などの曲線）。
fn cube(v: u16) -> i64 {
    let d = v as i64 - CENTER as i64;
    d * d * d
}

impl Voice {
    /// 鳴っていない状態。
    pub const fn new() -> Self {
        Voice {
            sample_rate: 1,
            active: false,
            pitch: 0,
            pitch_start: 0,
            slide: 0,
            slide_start: 0,
            dslide: 0,
            min_pitch: i64::MIN,
            offset: 0,
            vib_phase: 0,
            vib_inc: 0,
            vib_depth: 0,
            arp: 0,
            arp_time: 0,
            arp_left: 0,
            repeat_time: 0,
            repeat_left: 0,
            wave: 0,
            phase: 0,
            duty: 0,
            duty_start: 0,
            duty_sweep: 0,
            noise: NOISE_SEED,
            noise_idx: 0,
            noise_val: 0,
            supersample: true,
            stage: Stage::Done,
            stage_len: [0; 3],
            stage_pos: 0,
            punch: 0,
            lpf_on: false,
            lpf: 0,
            lpf_sweep: 0,
            lpf_f: 0,
            lpf_q: 0,
            lpf_low: 0,
            lpf_band: 0,
            hpf_on: false,
            hpf: 0,
            hpf_sweep: 0,
            hpf_a: 0,
            hpf_x: 0,
            hpf_y: 0,
            filter_count: 0,
            flange_on: false,
            flange: 0,
            flange_sweep: 0,
            flange_buf: [0; FLANGE_LEN],
            flange_pos: 0,
            vol: 0,
            remaining: 0,
        }
    }

    /// 効果音を頭から鳴らす。`pitch_offset_q8` は音の高さのずれ（1/256 半音単位。0 で `%freq` のまま）。
    pub fn start(&mut self, p: &SfxParams, sample_rate: u32, pitch_offset_q8: i32) {
        let sr = sample_rate.max(1);
        let sr64 = sr as i64;
        self.sample_rate = sr;
        self.active = true;
        self.offset = (pitch_offset_q8 as i64) << 24;

        // 音の高さと掃引：slide は d³/1000 半音/秒、dslide は d³/100 半音/秒²
        self.pitch_start = p.get(id::FREQ) as i64 * SEMI;
        self.slide_start = cube(p.get(id::SLIDE)) * SEMI / 1000 / sr64;
        self.dslide = cube(p.get(id::DSLIDE)) * (SEMI / 100) / sr64 / sr64;
        let min = p.get(id::MIN_FREQ);
        self.min_pitch = if min == 0 {
            i64::MIN
        } else {
            min as i64 * SEMI
        };
        // ビブラート：深さは 10 セント単位、速さは 0.5Hz 単位
        self.vib_depth = p.get(id::VIB_DEPTH) as i64 * SEMI / 10;
        self.vib_inc = (((p.get(id::VIB_SPEED) as u64) << 31) / sr as u64) as u32;
        // アルペジオ
        self.arp = (p.get(id::ARP) as i64 - 48) * SEMI;
        self.arp_time = ticks(p.get(id::ARP_TIME), sr);
        self.repeat_time = ticks(p.get(id::REPEAT), sr);
        // 発振器
        self.wave = p.get(id::WAVE);
        self.duty_start = ((p.get(id::DUTY) as i64) << 32) / 100;
        self.duty_sweep = (((p.get(id::DUTY_SWEEP) as i64 - CENTER as i64) * 4) << 32) / 100 / sr64;
        self.phase = 0;
        self.noise = NOISE_SEED;
        self.noise_idx = u32::MAX;
        self.noise_val = 0;
        self.supersample = p.get(id::ALIAS) == 0;
        self.restart();
        self.vib_phase = 0;

        // エンベロープ
        self.stage_len = [
            ticks(p.get(id::ATTACK), sr),
            ticks(p.get(id::SUSTAIN), sr),
            ticks(p.get(id::DECAY), sr).max(1),
        ];
        self.stage = Stage::Attack;
        self.stage_pos = 0;
        self.punch = p.get(id::PUNCH) as i32;
        self.remaining = self.stage_len.iter().sum();
        self.skip_empty_stages();

        // フィルター
        self.lpf = (p.get(id::LPF) as i64) << 16;
        self.lpf_sweep = ((p.get(id::LPF_SWEEP) as i64 - CENTER as i64) << 16) / sr64;
        self.lpf_on = p.get(id::LPF) < 100 || self.lpf_sweep != 0;
        // レゾナンス：減衰を 2.0（0）から 0.1（100）へ。Q14
        self.lpf_q = 32768 - p.get(id::LPF_RES) as i32 * 311;
        self.lpf_low = 0;
        self.lpf_band = 0;
        self.hpf = (p.get(id::HPF) as i64) << 16;
        self.hpf_sweep = ((p.get(id::HPF_SWEEP) as i64 - CENTER as i64) << 16) / sr64;
        self.hpf_on = p.get(id::HPF) > 0 || self.hpf_sweep != 0;
        self.hpf_x = 0;
        self.hpf_y = 0;
        self.filter_count = 0;
        self.update_filters();

        // フランジャー：遅れは 0.1ms 単位、掃引は 0.05 ms/秒 = 0.5（0.1ms 単位）/秒
        self.flange = (p.get(id::FLANGE) as i64) << 16;
        self.flange_sweep = ((p.get(id::FLANGE_SWEEP) as i64 - CENTER as i64) << 15) / sr64;
        self.flange_on = p.get(id::FLANGE) > 0 || self.flange_sweep != 0;
        if self.flange_on {
            self.flange_buf = [0; FLANGE_LEN];
        }
        self.flange_pos = 0;
        // 音量（Q15）
        self.vol = p.get(id::VOL) as i32 * 32768 / 100;
    }

    /// 音の高さのずれを変える（鳴っている途中でも効く。ビブラートやデチューンに使う）。
    pub fn set_pitch_offset(&mut self, pitch_offset_q8: i32) {
        self.offset = (pitch_offset_q8 as i64) << 24;
    }

    /// まだ鳴っているか。
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// 鳴り終わるまでの残りのサンプル数（上限。`min_freq` で先に止まることがある）。
    pub fn remaining(&self) -> u32 {
        if self.active {
            self.remaining
        } else {
            0
        }
    }

    /// 鳴らすのをやめる。
    pub fn stop(&mut self) {
        self.active = false;
        self.remaining = 0;
    }

    /// 音の高さ・アルペジオ・デューティを頭に戻す（`repeat`）。
    fn restart(&mut self) {
        self.pitch = self.pitch_start;
        self.slide = self.slide_start;
        self.duty = self.duty_start;
        self.arp_left = self.arp_time;
        self.repeat_left = self.repeat_time;
    }

    fn skip_empty_stages(&mut self) {
        while self.stage != Stage::Done {
            let i = self.stage as usize;
            if self.stage_pos < self.stage_len[i] {
                break;
            }
            self.stage_pos = 0;
            self.stage = match self.stage {
                Stage::Attack => Stage::Sustain,
                Stage::Sustain => Stage::Decay,
                _ => Stage::Done,
            };
        }
    }

    /// `v`（lpf / hpf の単位の Q16）を周波数の係数（2π fc / sr を Q14）に。
    fn coef(&self, v: i64) -> i64 {
        // 30Hz × 2^(v/10)：1/3072 オクターブ単位では v × 3072 / 10
        let x = (v * 3072 / 10) >> 16;
        let hz_ratio = exp2_q16(x); // Q16
        (((TWO_PI_30_Q14 as u128 * hz_ratio as u128) >> 16) / self.sample_rate as u128) as i64
    }

    fn update_filters(&mut self) {
        if self.lpf_on {
            let f = self.coef(self.lpf.max(0));
            // Chamberlin の状態変数フィルターが、減衰 0.1〜2.0 のどれでも安定する範囲（0.8）に収める。
            // 高い周波数（サンプルレートの約 1/8 より上）はここで頭打ちになる
            self.lpf_f = f.clamp(1, 13107) as i32;
        }
        if self.hpf_on {
            let w = if self.hpf <= 0 {
                0
            } else {
                self.coef(self.hpf)
            };
            // 1 次のハイパス：a = 1 - w（Q15）
            self.hpf_a = (32768 - w * 2).clamp(0, 32767) as i32;
        }
    }

    /// 位相 `ph` の発振器の値（±16384）。ノイズは位相が 1/32 周進むたびに新しい乱数にする。
    fn osc(&mut self, ph: u32) -> i32 {
        match self.wave {
            wave::SAW => ((ph >> 16) as i32 - 32768) / 2,
            wave::SINE => sine(ph) / 2,
            wave::NOISE => {
                let idx = ph >> 27;
                if idx != self.noise_idx {
                    self.noise_idx = idx;
                    // xorshift32
                    let mut x = self.noise;
                    x ^= x << 13;
                    x ^= x >> 17;
                    x ^= x << 5;
                    self.noise = x;
                    self.noise_val = (x >> 16) as i32 - 32768;
                }
                self.noise_val / 2
            }
            wave::TRIANGLE => {
                let t = (ph >> 15) as i32; // 0〜131071
                if t < 65536 {
                    (t - 32768) / 2
                } else {
                    (98303 - t) / 2
                }
            }
            _ => {
                if (ph as i64) < self.duty {
                    16384
                } else {
                    -16384
                }
            }
        }
    }

    /// 次の 1 サンプル（±32767）。鳴り終わっていれば 0。
    pub fn next_sample(&mut self) -> i16 {
        if !self.active {
            return 0;
        }
        // 音の高さ
        if self.repeat_time > 0 {
            self.repeat_left -= 1;
            if self.repeat_left == 0 {
                self.restart();
            }
        }
        if self.arp_time > 0 && self.arp_left > 0 {
            self.arp_left -= 1;
            if self.arp_left == 0 {
                self.pitch += self.arp;
            }
        }
        self.slide += self.dslide;
        self.pitch += self.slide;
        if self.pitch < self.min_pitch {
            self.stop();
            return 0;
        }
        let vib = if self.vib_depth != 0 {
            self.vib_phase = self.vib_phase.wrapping_add(self.vib_inc);
            (sine(self.vib_phase) as i64 * self.vib_depth) >> 15
        } else {
            0
        };
        let inc = pitch_to_inc(self.pitch + self.offset + vib, self.sample_rate);
        self.duty = (self.duty + self.duty_sweep).clamp((1i64 << 32) / 100, (99i64 << 32) / 100);

        // 発振器（どの波形も振幅は ±16384。punch とフランジャーで大きくなる分の余裕）。帯域を抑えるときは
        // 1 サンプルの間を [`SUPERSAMPLE`] 回に分けて位相を進め、平均する（進む量の合計は同じ）
        let mut s: i32 = if self.supersample {
            let start = self.phase;
            let mut sum = 0i32;
            for k in 1..=SUPERSAMPLE as u64 {
                let d = (inc as u64 * k / SUPERSAMPLE as u64) as u32;
                sum += self.osc(start.wrapping_add(d));
            }
            self.phase = start.wrapping_add(inc);
            sum / SUPERSAMPLE as i32
        } else {
            self.phase = self.phase.wrapping_add(inc);
            self.osc(self.phase)
        };

        // フィルター
        if self.lpf_on || self.hpf_on {
            if self.filter_count == 0 {
                self.lpf += self.lpf_sweep * FILTER_STEP as i64;
                self.lpf = self.lpf.clamp(0, 100 << 16);
                self.hpf += self.hpf_sweep * FILTER_STEP as i64;
                self.hpf = self.hpf.clamp(0, 100 << 16);
                self.update_filters();
            }
            self.filter_count = (self.filter_count + 1) % FILTER_STEP;
        }
        if self.lpf_on {
            // 状態は ±2^20 に収め、掛け算は 64 ビットで行う（共振が強くてもあふれない）
            let f = self.lpf_f as i64;
            let (mut low, mut band) = (self.lpf_low as i64, self.lpf_band as i64);
            low = (low + ((f * band) >> 14)).clamp(-(1 << 20), 1 << 20);
            let high = s as i64 - low - ((self.lpf_q as i64 * band) >> 14);
            band = (band + ((f * high) >> 14)).clamp(-(1 << 20), 1 << 20);
            self.lpf_low = low as i32;
            self.lpf_band = band as i32;
            s = low as i32;
        }
        if self.hpf_on {
            let y = ((self.hpf_a as i64 * (self.hpf_y + s - self.hpf_x) as i64) >> 15) as i32;
            self.hpf_x = s;
            self.hpf_y = y;
            s = y;
        }
        s = s.clamp(-32767, 32767);

        // フランジャー
        if self.flange_on {
            self.flange += self.flange_sweep;
            self.flange = self.flange.clamp(0, 100 << 16);
            // 0.1ms 単位 → サンプル
            let delay = (((self.flange >> 16) * self.sample_rate as i64) / 10_000)
                .clamp(0, FLANGE_LEN as i64 - 1) as usize;
            self.flange_buf[self.flange_pos] = s as i16;
            let back = (self.flange_pos + FLANGE_LEN - delay) % FLANGE_LEN;
            // sfxr と同じく、遅らせた音を足す（音量は後で丸める）
            s += self.flange_buf[back] as i32;
            self.flange_pos = (self.flange_pos + 1) % FLANGE_LEN;
        }

        // エンベロープ（Q15。punch で最大 3 倍）
        let len = self.stage_len[(self.stage as usize).min(2)].max(1) as i64;
        let pos = self.stage_pos as i64;
        let env: i64 = match self.stage {
            Stage::Attack => pos * 32768 / len,
            Stage::Sustain => 32768 + (len - pos) * 32768 * 2 * self.punch as i64 / 100 / len,
            Stage::Decay => (len - pos) * 32768 / len,
            Stage::Done => 0,
        };
        self.stage_pos += 1;
        self.remaining = self.remaining.saturating_sub(1);
        self.skip_empty_stages();
        if self.stage == Stage::Done {
            self.active = false;
        }

        let out = (((s as i64 * env) >> 15) * self.vol as i64) >> 15;
        out.clamp(-32767, 32767) as i16
    }
}

/// 効果音全体をモノラルの i16 で `out` に書く。書いたサンプル数を返す（鳴り終わるか `out` が
/// いっぱいになるまで）。ヒープを使わない。長さの上限は [`SfxParams::length_samples`]。
///
/// ```
/// use pikopiko_runtime::synth::sfx::{render_mono, Category};
/// let p = Category::Coin.preset();
/// let mut buf = [0i16; 22_050];
/// let n = render_mono(&p, 22_050, &mut buf);
/// assert!(n > 0 && n <= p.length_samples(22_050) as usize);
/// ```
pub fn render_mono(p: &SfxParams, sample_rate: u32, out: &mut [i16]) -> usize {
    let mut v = Voice::new();
    v.start(p, sample_rate, 0);
    let mut n = 0;
    for o in out.iter_mut() {
        if !v.is_active() {
            break;
        }
        *o = v.next_sample();
        n += 1;
    }
    n
}

/// 効果音全体をモノラルの i16 の `Vec` で返す（[`render_mono`] と同じ音）。
#[cfg(feature = "alloc")]
pub fn render_vec(p: &SfxParams, sample_rate: u32) -> alloc::vec::Vec<i16> {
    let mut v = alloc::vec![0i16; p.length_samples(sample_rate) as usize];
    let n = render_mono(p, sample_rate, &mut v);
    v.truncate(n);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 発振器を 4 倍で計算して平均する（`%alias` 0、既定）と、高い音の折り返しが減る
    /// （13 倍音がサンプルレートの近くで折り返した成分で比べる）。
    #[test]
    fn supersampling_reduces_aliasing() {
        let alias_energy = |alias: u32| {
            let mut p = super::super::Category::Tone.preset();
            p.set(id::FREQ, 105);
            p.set(id::SUSTAIN, 100);
            p.set(id::ALIAS, alias);
            let mut v = Voice::new();
            v.start(&p, 48_000, 0);
            let mut x = [0.0f32; 24_000];
            for s in x.iter_mut() {
                *s = v.next_sample() as f32;
            }
            let inc = super::super::fixed::pitch_to_inc(105 * super::super::fixed::SEMI, 48_000);
            let f0 = inc as f32 * 48_000.0 / 4_294_967_296.0;
            let a = (13.0 * f0) % 48_000.0;
            let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
            crate::kit::blep::tone_at(&x[2_400..], alias_hz, 48_000.0)
        };
        let (raw, clean) = (alias_energy(1), alias_energy(0));
        assert!(clean * 3.0 < raw, "{raw} → {clean}");
    }
}
