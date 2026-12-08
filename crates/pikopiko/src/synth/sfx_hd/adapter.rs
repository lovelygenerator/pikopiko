//! MML の音源 `#synth sfx-hd`。差し替え口（`SynthSpec` と `Synth`）だけを使う。

use crate::synth::{ParamInfo, Scope, Synth, SynthSpec, ToneInfo};

use crate::mixer::param::{defaults, ID_SPACE};
use crate::mixer::{attach, Strip, TrackMixer};
use crate::synth::sfx_hd::engine::Track;
use crate::synth::sfx_hd::mix::{self, MIX, MIX_COUNT};
use crate::synth::sfx_hd::params::{Category, HdParams, COUNT, PARAMS};

/// トラック数の上限（同時に鳴らせる効果音の数）。
const MAX_TRACKS: usize = 8;
/// 曲の終わりの後に鳴らし続ける長さの上限（秒）。
const MAX_TAIL_SECS: u32 = 10;

/// `sfx-hd` のパラメータの数（`sfx-hd` 自身の分の後ろに、トラックのミキサーの分を足す）。
const ALL: usize = COUNT + MIX_COUNT;
const _: () = assert!(ALL <= 256, "パラメータの番号は u8");

/// パラメータの一覧：`sfx-hd` 自身の分（番号は変えない）の後ろに、トラックのミキサーの分（`mix::MIX`）。
const fn build_params() -> [ParamInfo; ALL] {
    let mut out = [ParamInfo {
        name: "",
        min: 0,
        max: 0,
        default: 0,
        scope: Scope::Track,
    }; ALL];
    let mut i = 0;
    while i < COUNT {
        let d = PARAMS[i];
        out[i] = ParamInfo {
            name: d.name,
            min: d.min as u32,
            max: d.max as u32,
            default: d.default as u32,
            scope: Scope::Track,
        };
        i += 1;
    }
    let mut k = 0;
    while k < MIX_COUNT {
        let m = MIX[k];
        out[COUNT + k] = ParamInfo {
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

const fn t(id: u8) -> ToneInfo {
    ToneInfo { id }
}

const TONES: [ToneInfo; 10] = [t(0), t(1), t(2), t(3), t(4), t(5), t(6), t(7), t(8), t(9)];

/// `#synth sfx-hd` の説明。
pub const SFX_HD: SynthSpec = SynthSpec {
    texts: crate::synth::sfx_hd::text_table::CATALOGS,
    name: "sfx-hd",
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
    presets: crate::synth::sfx_hd::presets::PRESETS,
    knobs: &[],
    tone_files: crate::synth::tones::sfx_hd::FILES,
    check_sample: None,
    check_wavetable: None,
    key_range: |_| (0, 127),
    create: |_, sr, n| Box::new(SfxHdSynth::new(sr, n)),
};

struct Channel {
    params: HdParams,
    track: Track,
    key: u8,
    cents_q8: i32,
    vel: u8,
    /// トラックのミキサーの、このトラックの値の並び（`crate::mixer::param` の番号）。
    mix: [u32; ID_SPACE],
}

impl Channel {
    /// 音符の高さとセントのずれ（半音。`o4 c` = 60 が 0）。
    fn offset(&self) -> f32 {
        (self.key as f32 - 60.0) + self.cents_q8 as f32 / 25_600.0
    }
}

/// `#synth sfx-hd` の実体。トラックの音（モノラル、中央）をトラックのミキサーに通して混ぜる。
pub struct SfxHdSynth {
    sample_rate: u32,
    presets: [HdParams; 10],
    channels: Vec<Channel>,
    /// トラックのミキサー（歪み・音量・パン・リバーブ・リミッター）。
    mixer: TrackMixer,
    /// トラックのミキサーの音源全体の値の並び。
    synth_mix: [u32; ID_SPACE],
    /// トラックごとの音（ミキサーに入る前。`next` の作業用。作るときに確保する）。
    buf: Vec<[f32; 2]>,
    /// 今のテンポ（BPM。ディレイの間隔）。
    bpm: f32,
}

impl SfxHdSynth {
    /// `channels` トラック分を作る（ミキサーの遅延バッファもここで確保し、鳴らす間は確保しない）。
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(1);
        let presets = Category::ALL.map(Category::preset);
        let n = channels.min(MAX_TRACKS);
        let mut synth = SfxHdSynth {
            sample_rate,
            presets,
            channels: (0..n)
                .map(|_| Channel {
                    params: presets[0],
                    track: Track::new(sample_rate),
                    key: 60,
                    cents_q8: 0,
                    vel: 15,
                    mix: defaults(false),
                })
                .collect(),
            mixer: TrackMixer::new(sample_rate, n).with_rev_gain(mix::REV_GAIN),
            synth_mix: mix::synth_defaults(),
            buf: vec![[0.0; 2]; n],
            bpm: 120.0,
        };
        synth.reset();
        synth
    }
}

impl Synth for SfxHdSynth {
    fn channels(&self) -> usize {
        self.channels.len()
    }

    fn reset(&mut self) {
        self.synth_mix = mix::synth_defaults();
        for c in &mut self.channels {
            c.params = self.presets[0];
            c.track.reset();
            c.key = 60;
            c.cents_q8 = 0;
            c.vel = 15;
            c.mix = defaults(false);
            mix::apply_patch(&c.params, &mut c.mix, &mut self.synth_mix);
        }
        self.mixer.clear();
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let (Some(c), Some(p)) = (self.channels.get_mut(ch), self.presets.get(tone as usize)) {
            // 音色を選ぶと、すべてのパラメータがそのカテゴリのプリセットになる（ミキサーへ写す 5 つも）
            c.params = *p;
            mix::apply_patch(&c.params, &mut c.mix, &mut self.synth_mix);
            self.mixer.touch();
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let i = param as usize;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if i < COUNT {
            c.params.set(i, value);
            // 歪み・音量・パン・リバーブはミキサーへも写す（値はパッチにも残す）
            mix::apply_one(i, &c.params, &mut c.mix, &mut self.synth_mix);
        } else if !attach::set_extra(&MIX, COUNT, i, value, &mut c.mix, &mut self.synth_mix) {
            return;
        }
        self.mixer.touch();
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let i = param as usize;
        let c = self.channels.get(ch)?;
        if i < COUNT {
            return Some(c.params.get(i) as u32);
        }
        attach::get_extra(&MIX, COUNT, i, &c.mix, &self.synth_mix)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.key = key;
            c.vel = vel;
            let off = c.offset();
            c.track.start(&c.params, off);
        }
    }

    fn note_off(&mut self, _ch: usize) {
        // ワンショット：音符が終わっても効果音は最後まで鳴らす
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.vel = vel;
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.cents_q8 = cents_q8;
            let off = c.offset();
            c.track.voice.set_offset(off);
        }
    }

    fn next_tracks(&mut self, _audible: u32, out: &mut [[f32; 2]]) -> bool {
        for (c, o) in self.channels.iter_mut().zip(out.iter_mut()) {
            let gain = c.vel.min(15) as f32 / 15.0;
            let s = c.track.next(gain);
            *o = [s, s];
        }
        true
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let mut buf = core::mem::take(&mut self.buf);
        self.next_tracks(audible, &mut buf);
        let channels = &self.channels;
        let out = self.mixer.process(
            |i| Some(Strip::plain(buf[i], &channels[i].mix)),
            &self.synth_mix,
            audible,
            self.bpm,
        );
        self.buf = buf;
        out
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        // 大きなバッファの要るミキサーのエフェクト（グラニュラー・スタッター・テープストップ）は、使うと
        // 知らされたトラックにだけ作る（`render()` では作らない）
        if let Some(id) = attach::mixer_id(&MIX, COUNT, usize::from(param)) {
            self.mixer.prepare(ch, id, value);
        }
    }

    fn shot_duck(&mut self) {
        // ショットを鳴らしたとき、`duck` を書いたトラックを沈める（トラックのミキサーのサイドチェイン）
        self.mixer.trigger_duck();
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        // ショットは全体の音量（master）を通さず、マスターのチェーンの前に足す
        self.mixer.set_input(frame);
        true
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.bpm = bpm_milli as f32 / 1000.0;
    }

    fn set_master_limiter(&mut self, on: bool) {
        self.mixer.set_master_limiter(on);
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.mixer.route_out(track, slot)
    }

    fn outs(&self) -> &[[f32; 2]] {
        self.mixer.outs()
    }

    fn latency_frames(&self) -> u32 {
        self.mixer.latency_frames()
    }

    fn tail_frames(&self) -> u32 {
        let longest = self
            .channels
            .iter()
            .map(|c| c.track.remaining())
            .max()
            .unwrap_or(0);
        let fx = self.mixer.tail_secs(
            0.0,
            self.channels.iter().map(|c| &c.mix[..]),
            &self.synth_mix,
            self.bpm,
        );
        let fx = (fx * self.sample_rate as f32) as u32 + self.latency_frames();
        (longest + fx).min(self.sample_rate * MAX_TAIL_SECS)
    }
}
