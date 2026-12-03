//! 音源（ボイス）。トラックごとに1つ持つ。差し替えたいときは [`Voice`] を実装する。

use pikopiko_runtime::kit::Blep;
use pikopiko_runtime::WAVE_LEN;

/// 内蔵音色の数（`@0`〜`@5`）。
pub const TONE_COUNT: u8 = 6;

/// 1トラック分の音源。`next()` はオーディオスレッドから呼ばれるので、
/// メモリ確保、ロック、I/O、パニックをしてはいけない。
pub trait Voice: Send {
    /// 音色を切り替える（`@n`）。
    fn set_tone(&mut self, tone: u8);
    /// 音を鳴らす。すでに鳴っている場合は音の高さだけを変える（`&` によるレガート）。
    fn note_on(&mut self, key: u8, vel: u8);
    fn note_off(&mut self);
    /// 鳴っている音の音量（0〜15）だけを変える（音量エンベロープ用）。高さと位相はそのまま。
    fn set_volume(&mut self, vel: u8);
    /// 音の高さを `cents_q8`（セント × 256）だけずらす（ビブラート、デチューン）。
    /// 既定は何もしない（独自の音源は、実装しなければ音程エフェクトが効かないだけ）。
    fn set_pitch(&mut self, _cents_q8: i32) {}
    /// [`set_pitch`](Voice::set_pitch) で音の高さをずらせるか。`set_pitch` を実装したら `true` を返す。
    /// `false`（既定）のまま、音程エフェクトを使う曲を [`Player::with_voices`](crate::Player::with_voices)
    /// に渡すと警告 W0109 になる。
    fn supports_pitch(&self) -> bool {
        false
    }
    /// 波形メモリを書き換える（`@wave`。[`WAVE_LEN`] 個の符号つき 8 ビット）。波形メモリを持つ音色だけが使う。
    /// 既定は何もしない（持たない独自の音源は、実装しなければ `@wave` が効かないだけ）。確保しない。
    fn set_wave(&mut self, _wave: &[i8]) {}
    /// 波形の段差を帯域制限するか（`basic` の `%alias`。`true` が既定、`%alias=1` で `false`）。
    /// 既定は何もしない（独自の音源は、実装しなければ `%alias` が効かないだけ）。確保しない。
    fn set_band_limit(&mut self, _on: bool) {}
    /// 次の1サンプル（およそ -1.0〜1.0）。
    fn next(&mut self) -> f32;
}

/// MIDIノート番号から周波数（Hz）。A4 (69) = 440Hz。表を引くので、どの環境でも同じ値になる。
pub use pikopiko_runtime::key_to_hz;

/// 内蔵のチップチューン音源。
///
/// | 音色 | 波形 |
/// | --- | --- |
/// | `@0` | 矩形波（デューティ比 12.5%） |
/// | `@1` | 矩形波（25%） |
/// | `@2` | 矩形波（50%、既定） |
/// | `@3` | 三角波（32段階） |
/// | `@4` | ノイズ（15ビットLFSR） |
/// | `@5` | 波形メモリ（32 個。`@wave` で書き換える。最初は `@3` と同じ三角波） |
///
/// 矩形波と波形メモリの段差は既定で帯域制限する（[`Blep`]。高い音の折り返しのざらつきを消す。出す音は
/// 1 サンプル遅れる）。三角波の細かい段とノイズは補わないが、遅れをそろえるため同じ部品に通す。
/// [`Voice::set_band_limit`] に `false`（`%alias=1`）で前の音（サンプルの時点で拾うだけ）に戻す。
#[derive(Debug, Clone)]
pub struct SynthVoice {
    sample_rate: u32,
    tone: u8,
    on: bool,
    amp: f32,
    phase: u32,
    inc: u32,
    lfsr: u16,
    /// `@5` の波形メモリ（`@wave`、[`WAVE_LEN`] 個）。
    wave: [i8; WAVE_LEN],
    /// 鳴らした音の高さ（MIDIノート番号）と、音程のずれ（セント × 256）。
    key: u8,
    pitch_q8: i32,
    /// 段差の帯域制限（`band_limit` のとき）。
    blep: Blep,
    band_limit: bool,
}

/// 1音あたりの最大振幅。複数トラックを足しても割れにくい値。
pub const VOICE_GAIN: f32 = 0.25;

impl SynthVoice {
    pub fn new(sample_rate: u32) -> Self {
        SynthVoice {
            sample_rate: sample_rate.max(1),
            tone: crate::compiler::song::DEFAULT_TONE,
            on: false,
            amp: 0.0,
            phase: 0,
            inc: 0,
            lfsr: 1,
            wave: initial_wave(),
            key: 69,
            pitch_q8: 0,
            blep: Blep::NEW,
            band_limit: true,
        }
    }

    /// この 1 サンプルで位相が `before` から `inc` 進む間の段差を、次のサンプルの補いとして足す
    /// （[`Blep::process`] の後に呼ぶ。段差の時刻は、次のサンプルの何サンプル前か）。
    fn band_limit_steps(&mut self, before: u32) {
        let inc = self.inc as u64;
        if inc == 0 || inc > 1 << 31 {
            return;
        }
        let start = before as u64;
        let end = start + inc;
        let ago = |edge: u64| (end - edge) as f32 / inc as f32;
        match self.tone {
            0..=2 => {
                let duty = match self.tone {
                    0 => 0x2000_0000u64,
                    1 => 0x4000_0000,
                    _ => 0x8000_0000,
                };
                let h = 2.0 * self.amp;
                for (edge, h) in [(duty, -h), (1 << 32, h), (duty + (1 << 32), -h)] {
                    if start < edge && edge <= end {
                        self.blep.step(h, ago(edge));
                    }
                }
            }
            5 => {
                // 32 段の境（2^27 ごと）を越えるたび、段の値の差で補う
                const SEG: u64 = 1 << 27;
                let mut edge = (start / SEG + 1) * SEG;
                while edge <= end {
                    let old = self.wave[((edge - SEG) >> 27) as usize % WAVE_LEN];
                    let new = self.wave[(edge >> 27) as usize % WAVE_LEN];
                    if old != new {
                        let h = (new as f32 - old as f32) / 128.0 * self.amp;
                        self.blep.step(h, ago(edge));
                    }
                    edge += SEG;
                }
            }
            _ => {}
        }
    }

    fn compute_inc(&self, key: u8) -> u32 {
        // ノイズは音程に応じて LFSR を進める速さを変える
        let mul = if self.tone == 4 { 16.0 } else { 1.0 };
        let ratio = pikopiko_runtime::pitch::pitch_ratio(self.pitch_q8);
        let r = key_to_hz(key) * ratio * mul / self.sample_rate as f64 * 4_294_967_296.0;
        r.clamp(0.0, (u32::MAX / 2) as f64) as u32
    }
}

impl Voice for SynthVoice {
    fn supports_pitch(&self) -> bool {
        true
    }
    fn set_tone(&mut self, tone: u8) {
        self.tone = tone.min(TONE_COUNT - 1);
    }

    fn set_wave(&mut self, wave: &[i8]) {
        // 短ければ残りは 0、長ければ先頭だけ（`Synth::set_wave` と同じ約束）
        self.wave = [0; WAVE_LEN];
        let n = wave.len().min(WAVE_LEN);
        self.wave[..n].copy_from_slice(&wave[..n]);
    }

    fn set_band_limit(&mut self, on: bool) {
        if self.band_limit != on {
            self.band_limit = on;
            self.blep = Blep::NEW;
        }
    }

    fn note_on(&mut self, key: u8, vel: u8) {
        self.key = key;
        self.inc = self.compute_inc(key);
        self.amp = vel.min(15) as f32 / 15.0 * VOICE_GAIN;
        self.on = true;
    }

    fn note_off(&mut self) {
        self.on = false;
    }

    fn set_volume(&mut self, vel: u8) {
        self.amp = vel.min(15) as f32 / 15.0 * VOICE_GAIN;
    }

    fn set_pitch(&mut self, cents_q8: i32) {
        self.pitch_q8 = cents_q8;
        if self.on {
            self.inc = self.compute_inc(self.key);
        }
    }

    fn next(&mut self) -> f32 {
        if !self.on {
            // 帯域制限のときは、遅らせていた最後のサンプルを出し切る
            return if self.band_limit {
                self.blep.process(0.0)
            } else {
                0.0
            };
        }
        let (p, overflow) = self.phase.overflowing_add(self.inc);
        let before = self.phase;
        self.phase = p;
        let v = match self.tone {
            0 => square(before, 0x2000_0000),
            1 => square(before, 0x4000_0000),
            3 => {
                let step = (before >> 27) as i32; // 0..31
                let tri = if step < 16 { 15 - step } else { step - 16 };
                tri as f32 / 7.5 - 1.0
            }
            5 => self.wave[(before >> 27) as usize] as f32 / 128.0,
            4 => {
                if overflow {
                    let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                    self.lfsr = (self.lfsr >> 1) | (bit << 14);
                }
                if self.lfsr & 1 == 1 {
                    1.0
                } else {
                    -1.0
                }
            }
            _ => square(before, 0x8000_0000),
        };
        if !self.band_limit {
            return v * self.amp;
        }
        let out = self.blep.process(v * self.amp);
        self.band_limit_steps(before);
        out
    }
}

fn square(phase: u32, duty: u32) -> f32 {
    if phase < duty {
        1.0
    } else {
        -1.0
    }
}

/// 波形メモリの最初の中身：`@3` の三角波と同じ 32 段階（符号つき 8 ビットにそろえた値）。
fn initial_wave() -> [i8; WAVE_LEN] {
    core::array::from_fn(|step| {
        let tri = if step < 16 {
            15 - step as i32
        } else {
            step as i32 - 16
        };
        // 0..=15 を -128..=127 に写す（`@3` の `tri / 7.5 - 1.0` と同じ並び）
        ((tri * 255 + 7) / 15 - 128) as i8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `x` の `hz` の成分の大きさ（Goertzel）。
    fn tone_at(x: &[f32], hz: f64, sr: f64) -> f64 {
        let w = 2.0 * core::f64::consts::PI * hz / sr;
        let k = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &v in x {
            let s0 = v as f64 + k * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        (s1 * s1 + s2 * s2 - k * s1 * s2).sqrt() / x.len() as f64
    }

    /// 帯域制限（既定）は、矩形波と波形メモリの高い音の折り返しを減らす（9 倍音の折り返しで比べる）。
    #[test]
    fn band_limiting_reduces_aliasing() {
        for tone in [2, 5] {
            let alias_energy = |band_limit: bool| {
                let mut v = SynthVoice::new(48_000);
                v.set_tone(tone);
                v.set_wave(&core::array::from_fn::<i8, WAVE_LEN, _>(|k| {
                    if k < WAVE_LEN / 2 {
                        100
                    } else {
                        -100
                    }
                }));
                v.set_band_limit(band_limit);
                v.note_on(105, 15);
                let x: Vec<f32> = (0..48_000).map(|_| v.next()).collect();
                let f0 = key_to_hz(105);
                let a = (9.0 * f0) % 48_000.0;
                let alias_hz = if a > 24_000.0 { 48_000.0 - a } else { a };
                tone_at(&x[4_800..], alias_hz, 48_000.0)
            };
            let (raw, clean) = (alias_energy(false), alias_energy(true));
            assert!(clean * 3.0 < raw, "@{tone}: {raw} → {clean}");
        }
    }
}
