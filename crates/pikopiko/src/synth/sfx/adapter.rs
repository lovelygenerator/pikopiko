//! MML の音源 `#synth sfx`。差し替え口（`SynthSpec` と `Synth`）だけを使う。
//!
//! 合成エンジン（`pikopiko_runtime::synth::sfx`。整数だけ・`no_std`・マイコンでも動く）の音を、トラックごとに
//! 音源によらないトラックのミキサー（`crate::mixer::TrackMixer`）へ渡す。パン（`pan`）はミキサーがかけ、
//! エンジンの一覧の後ろに足したミキサーのパラメータ（`trim`・`fader`・`comp`・`rev` など）も書ける。
//! 音量（`vol`）はマイコンでも効くようエンジンに残す。

use std::boxed::Box;
use std::vec::Vec;

use crate::synth::{ParamInfo, Scope, Synth, SynthSpec, ToneInfo};

use crate::mixer::param::{defaults, ID_SPACE};
use crate::mixer::{attach, Strip, TrackMixer};
use crate::synth::sfx::mix::{self, MIX, MIX_COUNT};
use crate::synth::sfx::Voice;
use crate::synth::sfx::{id, Category, SfxParams, PARAMS};

/// トラック数の上限（同時に鳴らせる効果音の数）。
const MAX_TRACKS: usize = 8;
/// 鳴らし直すときに、前の音を絞る時間（秒の 1/1000）。プチノイズを出さない。
const FADE_MS: u32 = 2;
/// 曲の終わりの後に鳴らし続ける長さの上限（秒）。
const MAX_TAIL_SECS: u32 = 10;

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

const TONES: [ToneInfo; 8] = [
    ToneInfo { id: 0 },
    ToneInfo { id: 1 },
    ToneInfo { id: 2 },
    ToneInfo { id: 3 },
    ToneInfo { id: 4 },
    ToneInfo { id: 5 },
    ToneInfo { id: 6 },
    ToneInfo { id: 7 },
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

struct Channel {
    params: SfxParams,
    voice: Voice,
    /// 鳴らし直したときの前の音（[`FADE_MS`] で絞る）。
    old: Voice,
    old_fade: u32,
    key: u8,
    cents_q8: i32,
    vel: u8,
    /// このトラックのミキサーの値（番号は `crate::mixer::param`）。
    mix: [u32; ID_SPACE],
}

impl Channel {
    fn new() -> Self {
        Channel {
            params: SfxParams::default(),
            voice: Voice::new(),
            old: Voice::new(),
            old_fade: 0,
            key: 60,
            cents_q8: 0,
            vel: 15,
            mix: defaults(false),
        }
    }

    /// エンジンの音（鳴らし直したときの前の音の絞り込みと、音量 `v` を含む。-32768〜32767 の整数）を 1 サンプル進める。
    fn next(&mut self, fade_len: u32) -> i64 {
        let mut s = self.voice.next_sample() as i64;
        if self.old_fade > 0 {
            let o = self.old.next_sample() as i64;
            s += o * self.old_fade as i64 / fade_len as i64;
            self.old_fade -= 1;
            if self.old_fade == 0 {
                self.old.stop();
            }
        }
        s * self.vel.min(15) as i64 / 15
    }

    /// 音符の高さとセントのずれを、1/256 半音のずれに（`o4 c` = 60 が 0）。
    fn offset_q8(&self) -> i32 {
        (self.key as i32 - 60) * 256 + self.cents_q8 / 100
    }
}

/// `#synth sfx` の実体。
pub struct SfxSynth {
    sample_rate: u32,
    channels: Vec<Channel>,
    fade_len: u32,
    mixer: TrackMixer,
    /// ミキサーの音源全体の値。
    synth_mix: [u32; ID_SPACE],
    /// トラックごとの音（`next` の中で使う。作るときに確保する）。
    buf: Vec<[f32; 2]>,
    bpm: f32,
}

impl SfxSynth {
    /// `channels` トラック分を作る（メモリはここで確保し、鳴らす間は確保しない）。
    pub fn new(sample_rate: u32, channels: usize) -> Self {
        let sample_rate = sample_rate.max(1);
        let n = channels.min(MAX_TRACKS);
        let mut synth = SfxSynth {
            sample_rate,
            channels: (0..n).map(|_| Channel::new()).collect(),
            fade_len: (sample_rate * FADE_MS / 1000).max(1),
            mixer: TrackMixer::new(sample_rate, n),
            synth_mix: attach::synth_defaults(),
            buf: vec![[0.0; 2]; n],
            bpm: 120.0,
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
        self.synth_mix = attach::synth_defaults();
        for c in &mut self.channels {
            c.params = SfxParams::default();
            c.voice.stop();
            c.old.stop();
            c.old_fade = 0;
            c.key = 60;
            c.cents_q8 = 0;
            c.vel = 15;
            c.mix = defaults(false);
            mix::apply_patch(&c.params, &mut c.mix);
        }
        self.mixer.clear();
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let (Some(c), Some(cat)) = (self.channels.get_mut(ch), Category::from_index(tone)) {
            // 音色を選ぶと、すべてのパラメータがそのカテゴリのプリセットになる
            c.params = cat.preset();
            mix::apply_patch(&c.params, &mut c.mix);
            self.mixer.touch();
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let i = param as usize;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if i < id::COUNT {
            c.params.set(i, value);
            // パンはミキサーへも写す（値はパラメータにも残す）
            mix::apply_patch(&c.params, &mut c.mix);
        } else if !attach::set_extra(&MIX, id::COUNT, i, value, &mut c.mix, &mut self.synth_mix) {
            return;
        }
        self.mixer.touch();
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let i = param as usize;
        let c = self.channels.get(ch)?;
        if i < id::COUNT {
            return Some(c.params.get(i) as u32);
        }
        attach::get_extra(&MIX, id::COUNT, i, &c.mix, &self.synth_mix)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let (sr, fade) = (self.sample_rate, self.fade_len);
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if c.voice.is_active() {
            // 鳴っている音は短く絞って消す（波形が途切れないように）
            core::mem::swap(&mut c.voice, &mut c.old);
            c.old_fade = fade;
        }
        c.key = key;
        c.vel = vel;
        let off = c.offset_q8();
        c.voice.start(&c.params, sr, off);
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
            let off = c.offset_q8();
            c.voice.set_pitch_offset(off);
        }
    }

    fn next_tracks(&mut self, _audible: u32, out: &mut [[f32; 2]]) -> bool {
        let fade_len = self.fade_len;
        for (c, o) in self.channels.iter_mut().zip(out.iter_mut()) {
            let s = c.next(fade_len) as f32 / 32768.0;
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
        if let Some(id) = attach::mixer_id(&MIX, id::COUNT, usize::from(param)) {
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
            .map(|c| c.voice.remaining().max(c.old_fade))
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
