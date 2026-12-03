//! 現代系の効果音の合成（浮動小数点、`libm`）。
//!
//! 1 つの音（[`Voice`]）は 4 つの層の和で、層ごとに音源・音量のエンベロープ・音の高さの掃引・
//! フィルター（周波数の掃引つき）・遅れを持つ。トラック（[`Track`]）は鳴らし直しで前の音を絞って消し、
//! トラックの音（モノラル）を出す。歪み（`drive`）・音量（`vol`）・パン・リバーブ（`rev`・`rev_size`）・
//! リミッターは、音源によらないトラックのミキサー（`crate::mixer::TrackMixer`）がかける。
//! 処理の順は音源でも、合成エンジンだけで鳴らすとき（[`crate::synth::sfx_hd::render`]）でも同じ。

use crate::synth::sfx_hd::m;
use crate::synth::sfx_hd::params::{layer, master, source, HdParams, LAYERS};

/// 2π。
const TAU: f32 = core::f32::consts::TAU;
/// フィルターの係数を計算し直す間隔（サンプル）。
const FILTER_STEP: u32 = 8;
/// -60dB まで下がるときの指数（ln 1000）。
const LN_1000: f32 = 6.907_755;
/// 金属音の 6 つの矩形波の周波数の比（アナログのリズムマシンのシンバルと同じ系統の、半端な比）。
const METAL_RATIOS: [f32; 6] = [1.0, 1.4471, 1.6170, 1.9265, 2.5028, 2.6637];
/// ノート番号 → 周波数（A4 = 69 = 440Hz）。
fn key_hz(key: f32) -> f32 {
    440.0 * m::exp2((key - 69.0) / 12.0)
}

/// 帯域制限した鋸歯状波・矩形波のための PolyBLEP（`t` は位相、`dt` は 1 サンプルの位相の進み）。
fn poly_blep(t: f32, dt: f32) -> f32 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// 状態変数フィルター（TPT。係数が急に変わっても安定）。音源共通の部品。
use pikopiko_runtime::kit::dsp::Svf;

#[derive(Clone, Copy, Default)]
struct Layer {
    on: bool,
    src: u16,
    level: f32,
    t: u32,
    delay: u32,
    attack: u32,
    decay: u32,
    amp: f32,
    decay_coef: f32,
    pitch: f32,
    pend: f32,
    ptime: f32,
    phase: f32,
    metal: [f32; 6],
    noise: u32,
    ftype: u16,
    filter_on: bool,
    cut: f32,
    cend: f32,
    res: f32,
    svf: Svf,
}

impl Layer {
    fn start(&mut self, p: &HdParams, l: usize, sr: f32, scale: f32) {
        let ms = |v: u16| (v as f32 * scale * sr / 1000.0) as u32;
        let get = |q: usize| p.layer(l, q);
        self.src = get(layer::SRC);
        self.level = get(layer::LEVEL) as f32 / 100.0;
        self.on = self.src != source::OFF && self.level > 0.0;
        self.t = 0;
        self.delay = ms(get(layer::DELAY));
        // 立ち上がりは最短 1ms（波形の途中から急に鳴り始めてプチノイズにならないように）
        self.attack = ms(get(layer::ATTACK)).max((sr / 1000.0) as u32).max(1);
        self.decay = ms(get(layer::DECAY)).max(1);
        self.decay_coef = m::exp(-LN_1000 / self.decay as f32);
        self.amp = 1.0;
        self.pitch = get(layer::PITCH) as f32;
        self.pend = get(layer::PEND) as f32;
        self.ptime = ms(get(layer::PTIME)).max(1) as f32;
        self.phase = 0.0;
        self.metal = [0.0; 6];
        // 層ごとに決まった種から（同じパラメータなら同じ音）
        self.noise = 0x9e37_79b9 ^ (l as u32 + 1).wrapping_mul(0x85eb_ca6b);
        self.ftype = get(layer::FTYPE);
        self.cut = get(layer::CUT) as f32;
        self.cend = get(layer::CEND) as f32;
        self.res = get(layer::RES) as f32 / 100.0;
        // 全開のローパスはかけない
        self.filter_on = !(self.ftype == 0 && self.cut >= 135.0 && self.cend >= 135.0);
        self.svf = Svf::default();
    }

    /// 鳴り終わるまでの残り（サンプル）。
    fn remaining(&self) -> u32 {
        if !self.on {
            return 0;
        }
        (self.delay + self.attack + self.decay).saturating_sub(self.t)
    }

    fn next(&mut self, sr: f32, offset: f32) -> f32 {
        if !self.on {
            return 0.0;
        }
        let t = self.t;
        self.t += 1;
        if t < self.delay {
            return 0.0;
        }
        let lt = t - self.delay;
        // 音量のエンベロープ
        let env = if lt < self.attack {
            lt as f32 / self.attack as f32
        } else if lt < self.attack + self.decay {
            let a = self.amp;
            self.amp *= self.decay_coef;
            a
        } else {
            self.on = false;
            return 0.0;
        };
        // 音の高さ：初めに速く、後でゆっくり pend に近づく
        let x = (lt as f32 / self.ptime).min(1.0);
        let key = self.pend + (self.pitch - self.pend) * (1.0 - x) * (1.0 - x) + offset;
        let dt = (key_hz(key) / sr).min(0.49);
        let ph = self.phase;
        let s = match self.src {
            source::SINE => m::sin(TAU * ph),
            source::TRIANGLE => {
                if ph < 0.5 {
                    4.0 * ph - 1.0
                } else {
                    3.0 - 4.0 * ph
                }
            }
            source::SAW => 2.0 * ph - 1.0 - poly_blep(ph, dt),
            source::SQUARE => {
                let sq = if ph < 0.5 { 1.0 } else { -1.0 };
                let half = (ph + 0.5) % 1.0;
                sq + poly_blep(ph, dt) - poly_blep(half, dt)
            }
            source::NOISE => {
                let mut v = self.noise;
                v ^= v << 13;
                v ^= v >> 17;
                v ^= v << 5;
                self.noise = v;
                (v >> 8) as f32 / 8_388_608.0 - 1.0
            }
            _ => {
                // 金属音：6 つの矩形波（帯域制限なし。ハイパスと合わせて使う）
                let mut sum = 0.0;
                for (ph, r) in self.metal.iter_mut().zip(METAL_RATIOS) {
                    sum += if *ph < 0.5 { 1.0 } else { -1.0 };
                    *ph = (*ph + (dt * r).min(0.49)) % 1.0;
                }
                sum / 6.0
            }
        };
        self.phase = (ph + dt) % 1.0;
        // フィルター：attack と decay の間に cut から cend へ
        let mut y = s;
        if self.filter_on {
            if lt % FILTER_STEP == 0 {
                let span = (self.attack + self.decay).max(1) as f32;
                let fx = (lt as f32 / span).min(1.0);
                let k = self.cut + (self.cend - self.cut) * fx + offset;
                // 20Hz〜（サンプルレートの 0.45 倍）に収め、共振の量 0〜1 を k = 2〜0.1 にする
                self.svf
                    .set(key_hz(k).clamp(20.0, sr * 0.45), 2.0 - 1.9 * self.res, sr);
            }
            let o = self.svf.process(s);
            let (lp, bp, hp) = (o.lp, o.bp, o.hp);
            y = match self.ftype {
                1 => hp,
                2 => bp,
                _ => lp,
            };
        }
        y * env * self.level
    }
}

/// 1 つの効果音を鳴らす状態（4 つの層）。出力はモノラル。歪み（`drive`）と音量（`vol`）は
/// トラックのミキサーがかける（`tdrive`・`fader`）。
#[derive(Clone, Default)]
pub struct Voice {
    layers: [Layer; LAYERS],
    sr: f32,
    offset: f32,
    active: bool,
}

impl Voice {
    /// 鳴っていない状態。
    pub fn new() -> Self {
        Self::default()
    }

    /// 効果音を頭から鳴らす。`offset` は音の高さのずれ（半音。0 で `%lN_pitch` のまま）。
    pub fn start(&mut self, p: &HdParams, sample_rate: u32, offset: f32) {
        let sr = sample_rate.max(1) as f32;
        self.sr = sr;
        self.offset = offset;
        let scale = p.get(master::LENGTH) as f32 / 100.0;
        for (l, layer) in self.layers.iter_mut().enumerate() {
            layer.start(p, l, sr, scale);
        }
        self.active = self.layers.iter().any(|l| l.on);
    }

    /// 音の高さのずれ（半音）を変える。鳴っている途中でも効く。
    pub fn set_offset(&mut self, offset: f32) {
        self.offset = offset;
    }

    /// まだ鳴っているか。
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// 鳴り終わるまでの残りのサンプル数。
    pub fn remaining(&self) -> u32 {
        self.layers.iter().map(Layer::remaining).max().unwrap_or(0)
    }

    /// 鳴らすのをやめる。
    pub fn stop(&mut self) {
        self.active = false;
        for l in &mut self.layers {
            l.on = false;
        }
    }

    /// 次の 1 サンプル（モノラル）。
    pub fn next_sample(&mut self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let (sr, off) = (self.sr, self.offset);
        let mut sum = 0.0;
        let mut any = false;
        for l in &mut self.layers {
            sum += l.next(sr, off);
            any |= l.on;
        }
        self.active = any;
        // 層の和を半分にして余裕を残す
        sum * 0.5
    }
}

/// 1 トラック分：効果音と、鳴らし直しで前の音を 2ms で絞って消す分。出力はモノラル（パン・リバーブ・歪み・音量は
/// トラックのミキサーがかける）。
pub(crate) struct Track {
    pub(crate) voice: Voice,
    old: Voice,
    old_fade: u32,
    fade_len: u32,
    sr: u32,
}

impl Track {
    pub(crate) fn new(sr: u32) -> Self {
        let sr = sr.max(1);
        Track {
            voice: Voice::new(),
            old: Voice::new(),
            old_fade: 0,
            fade_len: (sr / 500).max(1),
            sr,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.voice.stop();
        self.old.stop();
        self.old_fade = 0;
    }

    /// 鳴らす。鳴っている音は 2ms で絞って消す。
    pub(crate) fn start(&mut self, p: &HdParams, offset: f32) {
        if self.voice.is_active() {
            core::mem::swap(&mut self.voice, &mut self.old);
            self.old_fade = self.fade_len;
        }
        self.voice.start(p, self.sr, offset);
    }

    /// 次の 1 サンプル（モノラル）。`gain` は音量（`v`）。
    pub(crate) fn next(&mut self, gain: f32) -> f32 {
        let mut s = self.voice.next_sample();
        if self.old_fade > 0 {
            s += self.old.next_sample() * self.old_fade as f32 / self.fade_len as f32;
            self.old_fade -= 1;
            if self.old_fade == 0 {
                self.old.stop();
            }
        }
        s * gain
    }

    /// 鳴り終わるまでの残り（サンプル。ミキサーの余韻は含まない）。
    pub(crate) fn remaining(&self) -> u32 {
        self.voice.remaining().max(self.old_fade)
    }
}
