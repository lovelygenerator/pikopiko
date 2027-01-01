//! MML の音源 `#synth sfx`。差し替え口（`SynthSpec` と `Synth`）だけを使う。
//!
//! 合成エンジン（`pikopiko_runtime::synth::sfx`。整数だけ・`no_std`・マイコンでも動く）の音を、トラックごとに
//! 音源によらないトラックのミキサー（`crate::mixer::TrackMixer`）へ渡す。パン（`pan`）はミキサーがかけ、
//! エンジンの一覧の後ろに足したミキサーのパラメータ（`trim`・`fader`・`comp`・`rev` など）も書ける。
//! 音量（`vol`）はマイコンでも効くようエンジンに残す。
//!
//! トラック 1 本分の音（音色・パラメータ・鳴らし直すときの前の音の絞り込み・音量 `v`・音の高さのずれ）は、
//! マイコンの音源（`pikopiko_runtime::synth::sfx::SfxSynth`）と同じ部品 [`SfxChannel`] で作る。ミキサーの
//! パンもマイコンの係数の表と同じ値なので、イベント列バイナリをマイコンで鳴らした音は、リミッターが効かない
//! 大きさならこの音源とサンプル単位で同じになる（`tests/integration/sfx_runtime.rs`）。

use std::boxed::Box;
use std::vec::Vec;

use crate::synth::{ParamInfo, Scope, Synth, SynthSpec, ToneInfo};

use crate::mixer::attach::{self, Host};
use crate::mixer::param::{defaults, ID_SPACE};
use crate::mixer::TrackMixer;
use crate::synth::sfx::mix::{self, MIX, MIX_COUNT};
use crate::synth::sfx::{fade_frames, id, Category, SfxChannel, PARAMS};

/// トラック数の上限（同時に鳴らせる効果音の数）。
const MAX_TRACKS: usize = 8;

/// パラメータの数：合成エンジンの分（番号は変えない）の後ろに、トラックのミキサーの分（`mix::MIX`）。
const ALL: usize = id::COUNT + MIX_COUNT;
const _: () = assert!(ALL <= 256, "パラメータの番号は u8");

const fn build_params() -> [ParamInfo; ALL] {
    let base = Category::Coin.preset();
    let mut out = [ParamInfo {
        name: "",
        min: 0,
        max: 0,
        default: 0,
        scope: Scope::Track,
    }; ALL];
    let mut i = 0;
    while i < id::COUNT {
        let d = PARAMS[i];
        out[i] = ParamInfo {
            name: d.name,
            min: d.min as u32,
            max: d.max as u32,
            default: base.values_const()[i] as u32,
            scope: Scope::Track,
        };
        i += 1;
    }
    let mut k = 0;
    while k < MIX_COUNT {
        let m = MIX[k];
        out[id::COUNT + k] = ParamInfo {
            name: m.name,
            min: m.min,
            max: m.max,
            default: m.default,
            scope: if m.synth { Scope::Synth } else { Scope::Track },
        };
        k += 1;
    }
    out
}

const SYNTH_PARAMS: [ParamInfo; ALL] = build_params();

/// 音色（カテゴリ）ごとのパラメータの値（合成エンジンのプリセット。音源の説明の JSON に載せる）。
const TONE_VALUES: [[u16; id::COUNT]; 8] = [
    Category::Coin.preset().values_const(),
    Category::Laser.preset().values_const(),
    Category::Explosion.preset().values_const(),
    Category::Powerup.preset().values_const(),
    Category::Hit.preset().values_const(),
    Category::Jump.preset().values_const(),
    Category::Select.preset().values_const(),
    Category::Tone.preset().values_const(),
];

const TONES: [ToneInfo; 8] = [
    ToneInfo::with_params(0, &TONE_VALUES[0]),
    ToneInfo::with_params(1, &TONE_VALUES[1]),
    ToneInfo::with_params(2, &TONE_VALUES[2]),
    ToneInfo::with_params(3, &TONE_VALUES[3]),
    ToneInfo::with_params(4, &TONE_VALUES[4]),
    ToneInfo::with_params(5, &TONE_VALUES[5]),
    ToneInfo::with_params(6, &TONE_VALUES[6]),
    ToneInfo::with_params(7, &TONE_VALUES[7]),
];

/// `#synth sfx` の説明。
pub const SFX: SynthSpec = SynthSpec {
    texts: crate::synth::sfx::text_table::CATALOGS,
    name: "sfx",
    aliases: &[],
    max_tracks: MAX_TRACKS,
    polyphony: 1,
    tones: &TONES,
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: false,
    wave_memory: false,
    fm_patches: false,
    params: &SYNTH_PARAMS,
    options: &[],
    presets: crate::synth::sfx::presets::PRESETS,
    knobs: &[],
    tone_files: crate::synth::tones::sfx::FILES,
    check_sample: None,
    check_wavetable: None,
    key_range: |_| (0, 127),
    create: |_, sr, n| Box::new(SfxSynth::new(sr, n)),
};

/// トラック 1 本分：音の作り方はマイコンと同じ部品、ミキサーの値は PC だけのもの。
struct Channel {
    sfx: SfxChannel,
    /// このトラックのミキサーの値（番号は `crate::mixer::param`）。
    mix: [u32; ID_SPACE],
}

impl Channel {
    fn new() -> Self {
        Channel {
            sfx: SfxChannel::new(),
            mix: defaults(false),
        }
    }
}

/// `#synth sfx` の実体。
pub struct SfxSynth {
    sample_rate: u32,
    channels: Vec<Channel>,
    fade_len: u32,
    /// トラックのミキサーを持つ側（`sfx-hd` と同じ）。
    host: Host,
}

impl SfxSynth {
    /// `channels` トラック分を作る（メモリはここで確保し、鳴らす間は確保しない）。
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(1);
        let n = channels.min(MAX_TRACKS);
        let mut synth = SfxSynth {
            sample_rate,
            channels: (0..n).map(|_| Channel::new()).collect(),
            fade_len: fade_frames(sample_rate),
            host: Host::new(
                sample_rate,
                n,
                TrackMixer::new(sample_rate, n),
                &MIX,
                id::COUNT,
            ),
        };
        synth.reset();
        synth
    }
}

impl Synth for SfxSynth {
    fn channels(&self) -> usize {
        self.channels.len()
    }

    fn reset(&mut self) {
        self.host.synth_mix = attach::synth_defaults();
        for c in &mut self.channels {
            c.sfx.reset();
            c.mix = defaults(false);
            mix::apply_patch(c.sfx.params(), &mut c.mix);
        }
        self.host.mixer.clear();
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        // 音色を選ぶと、すべてのパラメータがそのカテゴリのプリセットになる
        if let Some(c) = self.channels.get_mut(ch) {
            if c.sfx.set_tone(tone) {
                mix::apply_patch(c.sfx.params(), &mut c.mix);
                self.host.mixer.touch();
            }
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let i = param as usize;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if i < id::COUNT {
            c.sfx.set_param(i, value);
            // パンはミキサーへも写す（値はパラメータにも残す）
            mix::apply_patch(c.sfx.params(), &mut c.mix);
        } else if !self.host.set_extra(i, value, &mut c.mix) {
            return;
        }
        self.host.mixer.touch();
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let i = param as usize;
        let c = self.channels.get(ch)?;
        if i < id::COUNT {
            return Some(c.sfx.params().get(i) as u32);
        }
        self.host.get_extra(i, &c.mix)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let (sr, fade) = (self.sample_rate, self.fade_len);
        if let Some(c) = self.channels.get_mut(ch) {
            c.sfx.note_on(key, vel, sr, fade);
        }
    }

    fn note_off(&mut self, _ch: usize) {
        // ワンショット：音符が終わっても効果音は最後まで鳴らす
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.sfx.set_volume(vel);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.sfx.set_pitch(cents_q8);
        }
    }

    fn next_tracks(&mut self, _audible: u32, out: &mut [[f32; 2]]) -> bool {
        let fade_len = self.fade_len;
        for (c, o) in self.channels.iter_mut().zip(out.iter_mut()) {
            let s = c.sfx.next_sample(fade_len);
            *o = [s, s];
        }
        true
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let mut buf = self.host.take_buf();
        self.next_tracks(audible, &mut buf);
        let channels = &self.channels;
        self.host.mix(buf, audible, |i| &channels[i].mix)
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        self.host.prepare_param(ch, param, value);
    }

    fn shot_duck(&mut self) {
        self.host.shot_duck();
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        self.host.mix_input(frame)
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.host.set_tempo(bpm_milli);
    }

    fn set_master_limiter(&mut self, on: bool) {
        self.host.set_master_limiter(on);
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.host.route_out(track, slot)
    }

    fn outs(&self) -> &[[f32; 2]] {
        self.host.outs()
    }

    fn route_bus(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.host.route_bus(track, slot)
    }

    fn bus_sends(&self) -> &[[f32; 2]] {
        self.host.bus_sends()
    }

    fn latency_frames(&self) -> u32 {
        self.host.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        let longest = self
            .channels
            .iter()
            .map(|c| c.sfx.remaining())
            .max()
            .unwrap_or(0);
        self.host
            .tail_frames(longest, self.channels.iter().map(|c| &c.mix[..]))
    }
}
