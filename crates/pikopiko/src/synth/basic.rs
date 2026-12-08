//! `basic` 音源：トラックごとに独立した [`Voice`] を並べたもの。既定の音源。

use super::{ParamInfo, Scope, Synth, SynthSpec, ToneInfo};
use crate::player::voice::{SynthVoice, Voice};
use pikopiko_runtime::synth::ay::{pan_gains, PAN_CENTER, PAN_MAX};

/// `basic` の自分のパラメータ。
const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "pan",
        min: 0,
        max: 16,
        default: 8,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "alias",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Synth,
    },
];

pub const BASIC: SynthSpec = SynthSpec {
    texts: crate::text_table::CATALOGS,
    name: "basic",
    aliases: &[],
    max_tracks: 26,
    polyphony: 1,
    tones: &[
        ToneInfo { id: 0 },
        ToneInfo { id: 1 },
        ToneInfo { id: 2 },
        ToneInfo { id: 3 },
        ToneInfo { id: 4 },
        ToneInfo { id: 5 },
    ],
    default_tone: 2,
    // ノイズ（@4）も音の高さでノイズの細かさが変わるので、音程エフェクトが効く
    unpitched_tones: &[],
    duty_tones: true,
    wave_memory: true,
    fm_patches: false,
    params: chip_params!(PARAMS),
    options: &[],
    presets: &[],
    knobs: &[],
    tone_files: super::tones::chip::BASIC_FILES,
    check_sample: None,
    check_wavetable: None,
    key_range: |_| (0, 127),
    create: |_, sr, n| {
        chip_create!(
            Box::new(VoiceBank::new(
                (0..n)
                    .map(|_| Box::new(SynthVoice::new(sr)) as Box<dyn Voice>)
                    .collect(),
                2,
            )),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// トラックごとの [`Voice`] を束ねて [`Synth`] にする。
pub struct VoiceBank {
    voices: Vec<Box<dyn Voice>>,
    /// トラックごとのパン位置（0〜16）。
    pans: Vec<u8>,
    default_tone: u8,
    /// 帯域制限をやめるか（`%alias`）。各ボイスへ [`Voice::set_band_limit`] で伝える。
    alias: bool,
}

/// `basic` 音源のパラメータ番号。
pub mod basic_param {
    /// `%pan`
    pub const PAN: u8 = 0;
    /// `%alias`：1 で帯域制限をやめ、前の音（サンプルの時点で拾うだけ）にする。
    pub const ALIAS: u8 = 1;
}

impl VoiceBank {
    pub fn new(voices: Vec<Box<dyn Voice>>, default_tone: u8) -> Self {
        let n = voices.len();
        let mut b = VoiceBank {
            voices,
            pans: vec![PAN_CENTER; n],
            default_tone,
            alias: false,
        };
        b.reset();
        b
    }
}

impl Synth for VoiceBank {
    fn channels(&self) -> usize {
        self.voices.len()
    }

    fn reset(&mut self) {
        for v in &mut self.voices {
            v.note_off();
            v.set_pitch(0);
            v.set_tone(self.default_tone);
            v.set_band_limit(true);
        }
        self.alias = false;
        self.pans.fill(PAN_CENTER);
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.set_tone(tone);
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.set_wave(wave);
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match param {
            basic_param::PAN => {
                if let Some(p) = self.pans.get_mut(ch) {
                    *p = value.min(PAN_MAX as u32) as u8;
                }
            }
            basic_param::ALIAS => {
                self.alias = value != 0;
                for v in &mut self.voices {
                    v.set_band_limit(!self.alias);
                }
            }
            _ => {}
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match param {
            basic_param::PAN => self.pans.get(ch).map(|p| *p as u32),
            basic_param::ALIAS => Some(self.alias as u32),
            _ => None,
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.note_on(key, vel);
        }
    }

    fn note_off(&mut self, ch: usize) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.note_off();
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.set_volume(vel);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(v) = self.voices.get_mut(ch) {
            v.set_pitch(cents_q8);
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        // 中央（8）なら左右とも 1.0 倍なので、全トラック中央ならモノラルと同じ値になる
        let mut l = 0.0;
        let mut r = 0.0;
        for (i, v) in self.voices.iter_mut().enumerate() {
            let s = v.next();
            if i < 32 && audible & (1 << i) != 0 {
                let pan = self.pans.get(i).copied().unwrap_or(PAN_CENTER);
                if pan == PAN_CENTER {
                    // 中央は左右とも 1.0 倍（`s * 1.0` は `s` と同じ値）なので、掛け算を省く
                    l += s;
                    r += s;
                } else {
                    let (gl, gr) = pan_gains(pan);
                    l += s * gl;
                    r += s * gr;
                }
            }
        }
        [l, r]
    }

    fn next_tracks(&mut self, audible: u32, out: &mut [[f32; 2]]) -> bool {
        // `next` と同じ音を、パンを掛けたまま混ぜずにトラックごとに出す（鳴らさないトラックは 0）
        for (i, v) in self.voices.iter_mut().enumerate() {
            let s = v.next();
            let Some(o) = out.get_mut(i) else {
                continue;
            };
            *o = if i < 32 && audible & (1 << i) != 0 {
                let (gl, gr) = pan_gains(self.pans.get(i).copied().unwrap_or(PAN_CENTER));
                [s * gl, s * gr]
            } else {
                [0.0, 0.0]
            };
        }
        true
    }
}
