//! 範囲つきの `#synth` の曲（音源の組み合わせ）を PC で鳴らす部品：音源の束と、曲全体のミキサー（[`SongMix`]）。
//!
//! 何のためにあるか：音源ごとのトラックのミキサーは音源の中に閉じているので、音源をまたぐバス（`#bus`）・
//! 出口（`#out`）は、どれか 1 つの音源のミキサーでは鳴らせない。`SongMix` は音源の束（ランタイムの `Rack`）を包み、
//! バス・出口の隠れたトラック（`Song::track_synths` が `MIX_TRACK`）を自分のトラックのミキサーのトラックとして持つ。
//!
//! ```text
//! 音源ごと：トラック → 音源のトラックのミキサー（fader・パン・サイドチェイン）─┬→ 音源の全体（master・マスターのエフェクト）
//!                                                                              └→ バスへの送り（全体の音量の前。Synth::route_bus）
//! 曲全体：音源の音（遅れをそろえる）の和 ＋ 曲全体のミキサー（送られた音 → バスのエフェクト → master）→ リミッター（1 回だけ）
//! ```
//!
//! 約束：
//! - **音源ごとの音は変えない**。送るトラックの音を、音源のミキサーが全体へ混ぜずに送りの枠へ分けるだけ。
//! - バス・出口の値は**先頭の音源のパラメータの番号**で届く（コンパイラが先頭の音源で確かめる）。曲全体のミキサーの
//!   「音源全体」の値（リバーブの大きさ・`master` など）は、先頭の音源の値を写す。送りの大きさは、音源ごとの
//!   `master` の比を掛けて先頭の音源にそろえる（バスのエフェクトに入る大きさを、音源が 1 つの曲と同じにするため）。
//! - **リミッターは足した後に 1 回だけ**。音源ごとのリミッターは外し、リミッターを持つ音源がある曲だけ和に掛ける
//!   （チップの音源だけの曲は今までもリミッターがなく、音は今までとサンプル単位で同じ）。
//! - 音源の遅れ（`va` の逆再生リバーブの先読み）の差は、音源の音とバスへの送りの両方を遅らせてそろえる。
//! - 番号のバス（`%bus=6`）は同じ音源の中だけ（コンパイラが E0507 で止める）。値は音源の中のチャンネルの番号に直して渡す。
//! - 鳴らす間はメモリを確保しない（遅延線・作業用の並びは作るときに確保する）。

use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use pikopiko_runtime::rack::{Rack, NO_SYNTH as RACK_NONE};

use crate::mixer::limiter::{lookahead_frames, Limiter};
use crate::mixer::param::{self, defaults, Info, ID_SPACE, INFO};
use crate::mixer::{Strip, TrackMixer};
use crate::synth::{Synth, SynthSpec};

/// 曲全体のミキサーのトラックでない印（[`SongMix`] の `mix_of`）。
const NOT_MIX: u8 = u8::MAX;

/// 音源 1 つぶんの、曲全体のミキサーから見た情報。
struct Lane {
    /// トラックから送る `bus` のパラメータの番号（ミキサーを使わない音源は `None`）。
    bus_id: Option<u16>,
    /// 全体の音量 `master` のパラメータの番号と、今の値（送りの大きさをそろえるのに使う）・既定。
    master_id: Option<u16>,
    master: u32,
    master_default: u32,
    /// 遅れの最大に合わせて遅らせるフレーム数（0 なら遅らせない）と、遅延線（1 フレームに「音源の音＋送りの枠」を並べる）。
    delay: usize,
    buf: Vec<[f32; 2]>,
    pos: usize,
}

/// 範囲つきの曲を鳴らす音源（音源の束＋曲全体のミキサー）。
pub(crate) struct SongMix {
    rack: Rack<Box<dyn Synth>, Vec<[f32; 2]>>,
    lanes: Vec<Lane>,
    /// 曲のトラックの数。
    tracks: usize,
    /// 曲のトラック → 曲全体のミキサーのトラックの番号（[`NOT_MIX`] なら音源のトラック）。
    mix_of: Vec<u8>,
    /// 曲全体のミキサーと、そのトラックごとの値・音源全体の値（ミキサーの番号）と、音源全体の値の初め。
    mixer: TrackMixer,
    mix: Vec<[u32; ID_SPACE]>,
    synth_mix: [u32; ID_SPACE],
    synth_init: [u32; ID_SPACE],
    /// 先頭の音源のパラメータの番号 → ミキサーの値の説明（ミキサーの値でなければ `None`）。
    map0: Vec<Option<Info>>,
    /// 作業用：1 フレームの「音源の音＋送りの枠」と、送りの和。
    frame: Vec<[f32; 2]>,
    sends: Vec<[f32; 2]>,
    /// 和に掛けるリミッター（リミッターを持つ音源がある曲だけ）と、掛けるか（ゲーム全体のミキサーで外す）。
    limiter: Option<Limiter>,
    limiter_on: bool,
    /// 音源の遅れの最大（音源のリミッターを外した後）。
    latency: u32,
    sample_rate: u32,
    bpm: f32,
}

impl SongMix {
    /// 先頭の音源 `spec0` の、ミキサーの値の番号の表（音源の番号 → ミキサーの値）。
    fn mixer_map(spec0: &SynthSpec) -> Vec<Option<Info>> {
        let mut map = vec![None; spec0.params.len()];
        for m in INFO {
            if let Some(i) = spec0.mixer_param_index(m.name) {
                let p = &spec0.params[i];
                // 範囲と既定は音源の一覧のもの（効果音・チップの音源は `master` の既定が × 1.0）
                map[i] = Some(Info {
                    min: p.min,
                    max: p.max,
                    default: p.default,
                    ..*m
                });
            }
        }
        map
    }

    /// 音源の束 `rack`（全部のトラックを割り当て済み、遅延線はまだ）と、曲の説明から作る（ここでだけ確保する）。
    /// `specs` は音源ごとの説明（`rack` に足した順）、`mix_tracks` は曲全体のミキサーのトラックの、曲のトラックの番号。
    pub(crate) fn new(
        mut rack: Rack<Box<dyn Synth>, Vec<[f32; 2]>>,
        specs: &[&SynthSpec],
        tracks: usize,
        mix_tracks: &[usize],
        sample_rate: u32,
    ) -> Self {
        let sr = sample_rate.max(1);
        // 音源ごとのリミッターを外す（足した後に 1 回だけ掛ける）。外して遅れが減った音源はリミッターを持っていた
        let mut had_limiter = false;
        for i in 0..specs.len() as u8 {
            if let Some(s) = rack.synth_mut(i) {
                let before = s.latency_frames();
                s.set_master_limiter(false);
                had_limiter |= s.latency_frames() < before;
            }
        }
        let latency = (0..specs.len() as u8)
            .filter_map(|i| rack.synth_mut(i).map(|s| s.latency_frames()))
            .max()
            .unwrap_or(0);
        let n_mix = mix_tracks.len();
        let width = 1 + n_mix;
        let lanes = specs
            .iter()
            .enumerate()
            .map(|(i, spec)| {
                let own = rack.synth_mut(i as u8).map_or(0, |s| s.latency_frames());
                let delay = (latency - own) as usize;
                let master_id = spec.mixer_param_index("master");
                let master_default = master_id.map_or(100, |m| spec.params[m].default);
                Lane {
                    bus_id: spec.mixer_param_index("bus").map(|b| b as u16),
                    master_id: master_id.map(|m| m as u16),
                    master: master_default,
                    master_default,
                    delay,
                    buf: vec![[0.0; 2]; delay * width],
                    pos: 0,
                }
            })
            .collect();
        let mut mix_of = vec![NOT_MIX; tracks];
        for (k, &t) in mix_tracks.iter().enumerate() {
            if let Some(m) = mix_of.get_mut(t) {
                *m = k as u8;
            }
        }
        let map0 = specs.first().map_or_else(Vec::new, |s| Self::mixer_map(s));
        let mut synth_init = defaults(true);
        let mut track_init = defaults(false);
        for m in map0.iter().flatten() {
            if m.synth {
                synth_init[m.id] = m.default;
            } else {
                track_init[m.id] = m.default;
            }
        }
        let mut mixer = TrackMixer::new(sr, n_mix.max(1));
        mixer.set_master_limiter(false);
        SongMix {
            rack,
            lanes,
            tracks,
            mix_of,
            mixer,
            mix: vec![track_init; n_mix],
            synth_mix: synth_init,
            synth_init,
            map0,
            frame: vec![[0.0; 2]; width],
            sends: vec![[0.0; 2]; n_mix],
            limiter: had_limiter.then(|| Limiter::new(sr)),
            limiter_on: true,
            latency,
            sample_rate: sr,
            bpm: 120.0,
        }
    }

    /// 曲のトラック `t` が曲全体のミキサーのトラックなら、その番号。
    fn mix_track(&self, t: usize) -> Option<usize> {
        match self.mix_of.get(t) {
            Some(&k) if k != NOT_MIX => Some(usize::from(k)),
            _ => None,
        }
    }

    /// 曲全体のミキサーのトラック `k` に、先頭の音源の番号 `id` の値 `value` を書く。
    fn set_mix_param(&mut self, k: usize, id: usize, value: u32) {
        let Some(Some(m)) = self.map0.get(id).copied() else {
            return;
        };
        let mut v = value.clamp(m.min, m.max);
        if m.id == param::BUS as usize && v > 0 {
            // 送り先の隠れたトラック（曲のトラックの番号）を、曲全体のミキサーのトラックの番号に直す
            v = self.mix_track(v as usize - 1).map_or(0, |b| b as u32 + 1);
        }
        if m.synth {
            self.synth_mix[m.id] = v;
        } else if let Some(t) = self.mix.get_mut(k) {
            t[m.id] = v;
        }
        self.mixer.touch();
    }

    /// 曲全体のミキサーのトラック `k` の、先頭の音源の番号 `id` の値。
    fn mix_param(&self, k: usize, id: usize) -> Option<u32> {
        let m = (*self.map0.get(id)?)?;
        Some(if m.synth {
            self.synth_mix[m.id]
        } else {
            self.mix.get(k)?[m.id]
        })
    }

    /// 音源のトラック `ch` の値を書く。`bus`（送り）と `master`（送りの大きさ）は見てから渡す。
    fn set_lane_param(&mut self, ch: usize, id: usize, value: u32) {
        let Some(r) = self.rack.route_of(ch) else {
            return;
        };
        let lane = usize::from(r.synth);
        let Some(info) = self.lanes.get(lane) else {
            return;
        };
        let mut value = value;
        if info.bus_id == Some(id as u16) {
            // 送り先：曲全体のミキサーのトラックならバスへの送り、同じ音源のトラックならチャンネルの番号に直す
            let target = (value as usize).checked_sub(1);
            let mix = target.and_then(|t| self.mix_track(t));
            let local = target
                .and_then(|t| self.rack.route_of(t))
                .filter(|to| to.synth == r.synth && to.synth != RACK_NONE)
                .map(|to| u32::from(to.channel) + 1);
            if let Some(s) = self.rack.synth_mut(r.synth) {
                s.route_bus(usize::from(r.channel), mix.map(|k| k as u8));
            }
            value = local.unwrap_or(0);
        }
        if info.master_id == Some(id as u16) {
            self.lanes[lane].master = value;
        }
        if lane == 0 {
            // 先頭の音源の「音源全体」のミキサーの値は、曲全体のミキサーにも写す
            if let Some(Some(m)) = self.map0.get(id).copied() {
                if m.synth {
                    self.synth_mix[m.id] = value.clamp(m.min, m.max);
                    self.mixer.touch();
                }
            }
        }
        pikopiko_runtime::set_param_id(&mut self.rack, ch, id as u16, value);
    }

    /// 音源ごとの `audible` のマスク（曲のトラックのビット → 音源の中のチャンネルのビット）。
    fn lane_mask(&self, lane: u8, audible: u32) -> u32 {
        let mut m = 0u32;
        for t in 0..self.tracks.min(32) {
            if audible & (1 << t) == 0 {
                continue;
            }
            if let Some(r) = self.rack.route_of(t) {
                if r.synth == lane && r.channel < 32 {
                    m |= 1 << r.channel;
                }
            }
        }
        m
    }

    /// 曲全体のミキサーのトラックの `audible` のマスク。
    fn mix_mask(&self, audible: u32) -> u32 {
        let mut m = 0u32;
        for t in 0..self.tracks.min(32) {
            if let Some(k) = self.mix_track(t) {
                if audible & (1 << t) != 0 && k < 32 {
                    m |= 1 << k;
                }
            }
        }
        m
    }
}

impl Synth for SongMix {
    fn channels(&self) -> usize {
        self.tracks
    }

    fn reset(&mut self) {
        self.rack.reset();
        for t in 0..self.tracks {
            if let Some(r) = self.rack.route_of(t) {
                if let Some(s) = self.rack.synth_mut(r.synth) {
                    s.route_bus(usize::from(r.channel), None);
                }
            }
        }
        for l in &mut self.lanes {
            l.buf.fill([0.0; 2]);
            l.pos = 0;
            l.master = l.master_default;
        }
        let track_init = {
            let mut v = defaults(false);
            for m in self.map0.iter().flatten().filter(|m| !m.synth) {
                v[m.id] = m.default;
            }
            v
        };
        self.mix.fill(track_init);
        self.synth_mix = self.synth_init;
        self.mixer.clear();
        if let Some(l) = &mut self.limiter {
            l.clear();
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        self.rack.set_tone(ch, tone);
    }

    fn prepare_tone(&mut self, tone: u8) {
        self.rack.prepare_tone(tone);
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        match self.mix_track(ch) {
            Some(k) => {
                if let Some(Some(m)) = self.map0.get(usize::from(param)).copied() {
                    self.mixer.prepare(k, m.id, value);
                }
            }
            None => self.rack.prepare_param(ch, param, value),
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        self.rack.set_wave(ch, wave);
    }

    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        self.rack.set_patch(ch, patch);
    }

    fn wave_partner(&self, ch: usize) -> Option<usize> {
        self.rack.wave_partner(ch)
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        match self.mix_track(ch) {
            Some(k) => self.set_mix_param(k, usize::from(param), value),
            None => self.set_lane_param(ch, usize::from(param), value),
        }
    }

    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        let id = 256 + usize::from(param);
        match self.mix_track(ch) {
            Some(k) => self.set_mix_param(k, id, value),
            None => self.set_lane_param(ch, id, value),
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        match self.mix_track(ch) {
            Some(k) => self.mix_param(k, usize::from(param)),
            None => self.rack.param(ch, param),
        }
    }

    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        match self.mix_track(ch) {
            Some(k) => self.mix_param(k, 256 + usize::from(param)),
            None => self.rack.param_hi(ch, param),
        }
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        self.rack.note_on(ch, key, vel);
    }

    fn note_off(&mut self, ch: usize) {
        self.rack.note_off(ch);
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        self.rack.set_volume(ch, vel);
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        self.rack.set_pitch(ch, cents_q8);
    }

    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        self.rack.chord_on(ch, keys, vel, legato);
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        self.rack.is_unpitched(ch)
    }

    fn key_range(&self, ch: usize) -> (u8, u8) {
        self.rack.key_range(ch)
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let n_mix = self.sends.len();
        self.sends.fill([0.0; 2]);
        let master0 = self.lanes.first().map_or(0, |l| l.master);
        let mut out = [0.0f32; 2];
        for i in 0..self.lanes.len() {
            let mask = self.lane_mask(i as u8, audible);
            let Some(s) = self.rack.synth_mut(i as u8) else {
                continue;
            };
            self.frame[0] = s.next(mask);
            // 送りの大きさを先頭の音源にそろえる（全体の音量の比）
            let scale = if master0 == 0 {
                0.0
            } else {
                self.lanes[i].master as f32 / master0 as f32
            };
            let taps = s.bus_sends();
            for k in 0..n_mix {
                let [l, r] = taps.get(k).copied().unwrap_or([0.0; 2]);
                self.frame[1 + k] = [l * scale, r * scale];
            }
            let lane = &mut self.lanes[i];
            if lane.delay > 0 {
                // 遅れの小さい音源は、音と送りを遅らせて、遅れの最大にそろえる
                let width = self.frame.len();
                let at = lane.pos * width;
                for (x, b) in self.frame.iter_mut().zip(&mut lane.buf[at..at + width]) {
                    core::mem::swap(x, b);
                }
                lane.pos = (lane.pos + 1) % lane.delay;
            }
            out[0] += self.frame[0][0];
            out[1] += self.frame[0][1];
            for k in 0..n_mix {
                self.sends[k][0] += self.frame[1 + k][0];
                self.sends[k][1] += self.frame[1 + k][1];
            }
        }
        if n_mix > 0 {
            let mask = self.mix_mask(audible);
            let (sends, mix) = (&self.sends, &self.mix);
            let bus = self.mixer.process(
                |k| Some(Strip::plain(sends[k], &mix[k])),
                &self.synth_mix,
                mask,
                self.bpm,
            );
            out[0] += bus[0];
            out[1] += bus[1];
        }
        match &mut self.limiter {
            Some(l) if self.limiter_on => l.process(out),
            _ => out,
        }
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.bpm = bpm_milli as f32 / 1000.0;
        self.rack.set_tempo(bpm_milli);
    }

    fn tail_frames(&self) -> u32 {
        let lanes = self.rack.tail_frames();
        let mix = if self.sends.is_empty() {
            0
        } else {
            let secs = self.mixer.tail_secs(
                0.0,
                self.mix.iter().map(|m| &m[..]),
                &self.synth_mix,
                self.bpm,
            );
            (secs * self.sample_rate as f32) as u32 + self.latency
        };
        // 和に掛けるリミッターの先読みの分も、余韻として鳴らし切る
        lanes.max(mix) + self.latency_frames() - self.latency
    }

    fn latency_frames(&self) -> u32 {
        let lim = match &self.limiter {
            Some(_) if self.limiter_on => lookahead_frames(self.sample_rate) as u32,
            _ => 0,
        };
        self.latency + lim
    }

    fn set_master_limiter(&mut self, on: bool) {
        if self.limiter_on != on {
            self.limiter_on = on;
            if let Some(l) = &mut self.limiter {
                l.clear();
            }
        }
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        match self.mix_track(track) {
            Some(k) => self.mixer.route_out(k, slot),
            None => self.rack.route_out(track, slot),
        }
    }

    fn outs(&self) -> &[[f32; 2]] {
        if self.sends.is_empty() {
            self.rack.outs()
        } else {
            self.mixer.outs()
        }
    }

    fn set_sfx_mask(&mut self, mask: u32) {
        self.rack.set_sfx_mask(mask);
    }

    fn shot_duck(&mut self) {
        self.rack.shot_duck();
        self.mixer.trigger_duck();
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        self.rack.mix_input(frame)
    }
}
