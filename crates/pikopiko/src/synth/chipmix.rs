//! チップの音源（`basic`・`ay-3-8912`・`ym2149`・`2a03`・`dmg`・`scc`・`sn76489`・`fm4`・`pcm`）と歌う音源 `voice` を、トラックのミキサーに通す部品。
//!
//! 何のためにあるか：チップの音源は、実機と同じく音源の中で全チャンネルを混ぜて 1 つの音にする（マイコンの
//! `Sequencer` もこの音を鳴らす）。PC では、`va` と同じトラックのミキサー（`%mix.名前`・`#bus`・`#out`・
//! エフェクト・送り）もチャンネルごとに使えるよう、音源の一覧の後ろにミキサーのパラメータを並べ（[`params`]）、
//! 音源を [`ChipMix`] で包む。
//!
//! 約束：
//! - **ミキサーを使わない曲の音は今までと同じ**（サンプル単位）。包んだ音源は、ミキサーの値を書く曲だけ
//!   チャンネルを分けてミキサーに通す（[`ChipMix`] の「分ける」状態）。分けるかは、再生の前に曲が使う
//!   パラメータを知らされたとき（`Synth::prepare_param`）か、ミキサーの値が届いたとき・出口をつないだときに決まり、
//!   一度分けたら戻さない。
//! - 音源と同じ名前の値（`pan`）は音源のものを優先する（実機の振り分けのレジスタ）。ミキサーの値は
//!   `%mix.名前` で書き、一覧にも `mix.pan` の名前で並べる。
//! - 分けたときも、音源の中のパンと音量はそのまま掛け、全体の大きさは同じにする（ミキサーの `master` の既定は
//!   × 1.0）。リミッターは掛けない（チップの音源は今までもリミッターを持たず、途中で分けても遅れが出ないように）。
//! - 曲の中のバス・出口（隠れたトラック）は音源のチャンネルの数を超えてよい（[`takes_bus_tracks`]。トラックの
//!   ミキサーのトラックとしてだけ使い、音源へは渡さない）。
//! - マイコン向けのバイナリには、ミキサーの値もバスもない音（チップの音源の中で混ぜた音）が残る（チップの音源は
//!   知らないパラメータを読み飛ばす）。
//! - 鳴らす間はメモリを確保しない（トラックの並びは作るときに確保する）。
// チップの音源と歌う音源 `voice` をすべて機能で外したビルドでは、この部品を使う音源がない
#![cfg_attr(not(any(any_chip, feature = "voice")), allow(dead_code, unused_macros))]

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use crate::mixer::attach;
use crate::mixer::param::{defaults, Info, ID_SPACE};
use crate::mixer::{Strip, TrackMixer};
use crate::synth::{ParamInfo, Scope, Synth, SynthSpec};

/// 包む音源の名前（派生音源は含めない。チャンネル数を絞った型紙なので、バスのトラックを足さない）。
const CHIPS: &[&str] = &[
    "basic",
    "ay-3-8912",
    "ym2149",
    "2a03",
    "dmg",
    "scc",
    "sn76489",
    "fm4",
    "pcm",
    // 歌う音源（チップではないが、同じく中で混ぜた音を出し、ミキサーの値を使う曲だけ分ける）
    "voice",
];

/// 音源の一覧の後ろに足すミキサーのパラメータの数（同じ名前も含めて全部）。
pub(crate) const EXTRA: usize = attach::extra_count(&[]);

/// 足すミキサーのパラメータ（音源の番号 `自分の数 + k` が `[k]`。`master` の既定は × 1.0）。
const MIX: [Info; EXTRA] = attach::extras(&[]);

/// 音源のパラメータ `own` の後ろに、ミキサーのパラメータを並べた一覧（`N` は `own.len() + EXTRA`）。
pub(crate) const fn params<const N: usize>(own: &[ParamInfo]) -> [ParamInfo; N] {
    assert!(N == own.len() + EXTRA, "数が合わない");
    assert!(N <= 256, "パラメータの番号は u8");
    let mut out = [ParamInfo {
        name: "",
        min: 0,
        max: 0,
        default: 0,
        scope: Scope::Track,
    }; N];
    let mut i = 0;
    while i < own.len() {
        out[i] = own[i];
        i += 1;
    }
    let mut k = 0;
    while k < EXTRA {
        let m = MIX[k];
        out[own.len() + k] = ParamInfo {
            name: mixer_name(own, m.name),
            min: m.min,
            max: m.max,
            default: m.default,
            scope: if m.synth { Scope::Synth } else { Scope::Track },
        };
        k += 1;
    }
    out
}

/// 音源の一覧に同じ名前があるミキサーの値の名前（`mix.名前`。一覧・補完・説明でミキサーの値と分かるように）。
/// チップの音源と重なるのは `pan` だけ（ほかが重なったら `const` の評価で止まる）。
const fn mixer_name(own: &[ParamInfo], name: &'static str) -> &'static str {
    let mut i = 0;
    while i < own.len() {
        if same(own[i].name, name) {
            assert!(same(name, "pan"), "チップの音源とミキサーで名前が重なった");
            return "mix.pan";
        }
        i += 1;
    }
    name
}

/// `a` と `b` が同じ文字列か（`const` で使う）。
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// 曲の中のバス・出口の隠れたトラックを、音源のチャンネルの数を超えて足せる音源か（包むチップの音源）。
pub(crate) fn takes_bus_tracks(spec: &SynthSpec) -> bool {
    CHIPS.contains(&spec.name)
}

/// チップの音源 `inner`（自分のパラメータは `own` 個）を、`tracks` トラック（隠れたトラックを含む）の
/// ミキサーつきの音源にする。
pub(crate) fn wrap(
    inner: Box<dyn Synth>,
    own: usize,
    tracks: usize,
    sample_rate: u32,
) -> Box<dyn Synth> {
    Box::new(ChipMix::new(inner, own, tracks, sample_rate))
}

/// ミキサーつきのチップの音源。分けるまでは包んだ音源の音をそのまま返す。
pub(crate) struct ChipMix {
    inner: Box<dyn Synth>,
    /// 音源の自分のパラメータの数（これ以上の番号はミキサーの値）。
    own: usize,
    /// 音源のチャンネルの数（これ以上のトラックは隠れたトラック）。
    chans: usize,
    /// チャンネルを分けてミキサーに通しているか。
    split: bool,
    mixer: TrackMixer,
    /// トラックごとのミキサーの値と、音源全体の値。
    mix: Vec<[u32; ID_SPACE]>,
    synth_mix: [u32; ID_SPACE],
    /// チャンネルごとの音（`next` の中で使う。作るときに確保する）。
    buf: Vec<[f32; 2]>,
    sample_rate: u32,
    bpm: f32,
}

impl ChipMix {
    fn new(inner: Box<dyn Synth>, own: usize, tracks: usize, sample_rate: u32) -> Self {
        let chans = inner.channels();
        let tracks = tracks.max(chans);
        let mut mixer = TrackMixer::new(sample_rate.max(1), tracks);
        mixer.set_master_limiter(false);
        ChipMix {
            inner,
            own,
            chans,
            split: false,
            mixer,
            mix: vec![defaults(false); tracks],
            synth_mix: attach::synth_defaults(),
            buf: vec![[0.0; 2]; tracks],
            sample_rate: sample_rate.max(1),
            bpm: 120.0,
        }
    }

    /// 音源のチャンネルか（隠れたトラックでないか）。
    fn chip(&self, ch: usize) -> bool {
        ch < self.chans
    }
}

impl Synth for ChipMix {
    fn channels(&self) -> usize {
        self.mix.len()
    }

    fn reset(&mut self) {
        self.inner.reset();
        for m in &mut self.mix {
            *m = defaults(false);
        }
        self.synth_mix = attach::synth_defaults();
        self.mixer.clear();
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if self.chip(ch) {
            self.inner.set_tone(ch, tone);
        }
    }

    fn prepare_tone(&mut self, tone: u8) {
        self.inner.prepare_tone(tone);
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        let i = usize::from(param);
        match attach::mixer_id(&MIX, self.own, i) {
            // 曲がミキサーの値を使う：チャンネルを分ける
            Some(id) => {
                self.split = true;
                if ch < self.mix.len() {
                    self.mixer.prepare(ch, id, value);
                }
            }
            None if self.chip(ch) => self.inner.prepare_param(ch, param, value),
            None => {}
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if self.chip(ch) {
            self.inner.set_wave(ch, wave);
        }
    }

    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        if self.chip(ch) {
            self.inner.set_patch(ch, patch);
        }
    }

    fn wave_partner(&self, ch: usize) -> Option<usize> {
        if self.chip(ch) {
            self.inner.wave_partner(ch)
        } else {
            None
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        let i = param as usize;
        if i < self.own {
            if self.chip(ch) {
                self.inner.set_param(ch, param, value);
            }
            return;
        }
        let Some(track) = self.mix.get_mut(ch) else {
            return;
        };
        if attach::set_extra(&MIX, self.own, i, value, track, &mut self.synth_mix) {
            // ミキサーの値が届いた（前もって知らされなかった曲）：ここから分ける
            self.split = true;
            self.mixer.touch();
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let i = param as usize;
        if i < self.own {
            return if self.chip(ch) {
                self.inner.param(ch, param)
            } else {
                None
            };
        }
        attach::get_extra(&MIX, self.own, i, self.mix.get(ch)?, &self.synth_mix)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if self.chip(ch) {
            self.inner.note_on(ch, key, vel);
        }
    }

    fn note_off(&mut self, ch: usize) {
        if self.chip(ch) {
            self.inner.note_off(ch);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if self.chip(ch) {
            self.inner.set_volume(ch, vel);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if self.chip(ch) {
            self.inner.set_pitch(ch, cents_q8);
        }
    }

    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        if self.chip(ch) {
            self.inner.chord_on(ch, keys, vel, legato);
        }
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        self.chip(ch) && self.inner.is_unpitched(ch)
    }

    fn key_range(&self, ch: usize) -> (u8, u8) {
        if self.chip(ch) {
            self.inner.key_range(ch)
        } else {
            (0, 127)
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        if !self.split {
            return self.inner.next(audible);
        }
        let mut buf = core::mem::take(&mut self.buf);
        if !self.inner.next_tracks(audible, &mut buf[..self.chans]) {
            // チャンネルを分けられない音源：混ぜた音を最初のトラックとして通す
            let f = self.inner.next(audible);
            buf.fill([0.0, 0.0]);
            buf[0] = f;
        }
        let mix = &self.mix;
        let out = self.mixer.process(
            |i| Some(Strip::plain(buf[i], &mix[i])),
            &self.synth_mix,
            audible,
            self.bpm,
        );
        self.buf = buf;
        out
    }

    fn next_tracks(&mut self, audible: u32, out: &mut [[f32; 2]]) -> bool {
        // 分けていない間は、包んだ音源のチャンネルごとの音（分けた後はミキサーの中で使うので出さない）
        !self.split && self.inner.next_tracks(audible, out)
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.bpm = bpm_milli as f32 / 1000.0;
        self.inner.set_tempo(bpm_milli);
    }

    fn tail_frames(&self) -> u32 {
        let base = self.inner.tail_frames();
        if !self.split {
            return base;
        }
        let fx = self.mixer.tail_secs(
            0.0,
            self.mix.iter().map(|m| &m[..]),
            &self.synth_mix,
            self.bpm,
        );
        base + (fx * self.sample_rate as f32) as u32
    }

    fn latency_frames(&self) -> u32 {
        self.inner.latency_frames()
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        // 出口は隠れたトラックのミキサーで分けるので、つなぐならチャンネルを分ける
        if slot.is_some() {
            self.split = true;
        }
        self.mixer.route_out(track, slot)
    }

    fn outs(&self) -> &[[f32; 2]] {
        if self.split {
            self.mixer.outs()
        } else {
            &[]
        }
    }

    fn route_bus(&mut self, track: usize, slot: Option<u8>) -> bool {
        // バスへの送りはミキサーの中で分けるので、送るならチャンネルを分ける
        if slot.is_some() {
            self.split = true;
        }
        self.mixer.route_bus(track, slot)
    }

    fn bus_sends(&self) -> &[[f32; 2]] {
        if self.split {
            self.mixer.bus_sends()
        } else {
            &[]
        }
    }

    fn set_sfx_mask(&mut self, mask: u32) {
        self.inner.set_sfx_mask(mask);
    }

    fn shot_duck(&mut self) {
        self.mixer.trigger_duck();
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        if self.split {
            // ショットは全体の音量（master）を通さず、マスターのチェーンの前に足す
            self.mixer.set_input(frame);
            true
        } else {
            false
        }
    }
}
