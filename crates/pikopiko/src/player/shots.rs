//! ショット（`@shot`・`!名前`）：曲を作るときに音にしておいた短い音を、音符のように重ねて鳴らす
//! （`ShotVoice`・`Player::start_shot`・`mix_shots`）。
//!
//! 音にするのは `Player` を作るとき（`render_shots`）だけで、鳴らす・混ぜるときはメモリを確保しない。
//! 同時に鳴らせる数は `MAX_SHOT_VOICES`。

use super::*;

/// ショットの枠（鳴らす分と、止めるときになめらかに消している分）。
pub(super) const SHOT_SLOTS: usize = MAX_SHOT_VOICES + 2;

/// 1 つのショットの音の長さの上限（秒。中身の長さの上限に、音源の余韻の分を足した長さ）。
pub(super) const MAX_SHOT_RENDER_SECS: u32 = 20;

/// 鳴っているショット。
#[derive(Debug, Clone, Copy)]
pub(super) struct ShotVoice {
    /// [`Song::shots`] の添字。`None` は空き。
    pub(super) id: Option<u8>,
    /// 次に読むフレーム。
    pub(super) pos: u32,
    pub(super) gain: f32,
    pub(super) track: u8,
    /// 鳴らし始めた順。
    pub(super) order: u32,
    /// なめらかに消している残りのフレーム数（0 は消していない）。
    pub(super) fade: u32,
}

impl ShotVoice {
    pub(super) const EMPTY: Self = ShotVoice {
        id: None,
        pos: 0,
        gain: 0.0,
        track: 0,
        order: 0,
        fade: 0,
    };
}

/// 曲のショットを、出力のサンプルレートで前もって音にする（[`Song::shots`] と同じ添字）。
/// 中身の音源は [`synth::ALL`] から探す（なければ無音）。
pub(super) fn render_shots(song: &Song, sample_rate: u32) -> Vec<Arc<[[f32; 2]]>> {
    let max = (sample_rate as usize).saturating_mul(MAX_SHOT_RENDER_SECS as usize);
    song.shots
        .iter()
        .map(|shot| {
            let s = &shot.song;
            let Some(spec) = synth::find(synth::all(), &s.primary_synth().name) else {
                return Arc::from(Vec::new());
            };
            let synth = (spec.create)(s.primary_synth(), sample_rate, s.tracks.len());
            let mut pcm = render_inner(s, sample_rate, synth, 0);
            pcm.truncate(max);
            Arc::from(pcm)
        })
        .collect()
}

impl Player {
    /// 鳴っているショットがあるか。
    pub(super) fn shots_active(&self) -> bool {
        self.shot_voices.iter().any(|v| v.id.is_some())
    }

    /// 鳴っているショットをすべて止める。
    pub(super) fn stop_shots(&mut self) {
        self.shot_voices = [ShotVoice::EMPTY; SHOT_SLOTS];
    }

    /// ショット `id` を鳴らす。確保しない。
    pub(super) fn start_shot(&mut self, id: u8, vel: u8, track: u8) {
        if self.shot_pcm.get(id as usize).is_none_or(|p| p.is_empty()) {
            return;
        }
        let active = self
            .shot_voices
            .iter()
            .filter(|v| v.id.is_some() && v.fade == 0)
            .count();
        if active >= MAX_SHOT_VOICES {
            // 一番古いものをなめらかに消す
            if let Some(old) = self
                .shot_voices
                .iter_mut()
                .filter(|v| v.id.is_some() && v.fade == 0)
                .min_by_key(|v| v.order)
            {
                old.fade = self.shot_fade;
            }
        }
        let slot = match self.shot_voices.iter().position(|v| v.id.is_none()) {
            Some(i) => i,
            // 空きが無ければ、消している途中のもののうち一番古いものを使う
            None => self
                .shot_voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| (v.fade == 0, v.order))
                .map_or(0, |(i, _)| i),
        };
        self.shot_order = self.shot_order.wrapping_add(1);
        self.shot_voices[slot] = ShotVoice {
            id: Some(id),
            pos: 0,
            gain: vel.min(15) as f32 / 15.0,
            track,
            order: self.shot_order,
            fade: 0,
        };
        if self.song.shots.get(id as usize).is_some_and(|s| s.duck) {
            self.synth.shot_duck();
        }
    }

    /// 鳴っているショットを 1 フレーム進めて混ぜる（トラックのミュート・ソロに従う）。
    pub(super) fn mix_shots(&mut self, audible: u32) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        let fade_len = self.shot_fade as f32;
        for v in self.shot_voices.iter_mut() {
            let Some(id) = v.id else {
                continue;
            };
            let Some(pcm) = self.shot_pcm.get(id as usize) else {
                *v = ShotVoice::EMPTY;
                continue;
            };
            let Some(&[l, r]) = pcm.get(v.pos as usize) else {
                *v = ShotVoice::EMPTY;
                continue;
            };
            let mut g = v.gain;
            if v.fade > 0 {
                g *= v.fade as f32 / fade_len;
                v.fade -= 1;
                if v.fade == 0 {
                    *v = ShotVoice::EMPTY;
                    continue;
                }
            }
            if v.track < 32 && audible & (1 << v.track) != 0 {
                out[0] += l * g;
                out[1] += r * g;
            }
            v.pos += 1;
        }
        out
    }
}
