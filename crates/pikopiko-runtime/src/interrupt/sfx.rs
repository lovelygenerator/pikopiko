//! 効果音を鳴らすための音源（[`SfxSynth`]）。効果音のトラック番号を、借りたチャンネルの番号に読み替える。

use super::*;

/// 効果音を鳴らすための音源（[`Interrupt::sfx`]）。チャンネル番号は効果音のトラック番号で、
/// 借りたチャンネルに読み替える。枠が鳴っていなければ何もしない。
pub struct SfxSynth<'c, C: Synth + ?Sized, const CH: usize, const K: usize> {
    pub(super) synth: &'c mut C,
    pub(super) ints: &'c mut Interrupt<CH, K>,
    pub(super) slot: usize,
}

impl<C: Synth + ?Sized, const CH: usize, const K: usize> SfxSynth<'_, C, CH, K> {
    /// 効果音のトラック `t` の音源のチャンネル。
    fn ch(&self, t: usize) -> Option<usize> {
        let s = &self.ints.slots[self.slot];
        if !s.active || t >= s.tracks as usize {
            return None;
        }
        let c = s.map[t] as usize;
        (self.ints.owner[c] == self.slot as u8 + 1).then_some(c)
    }
}

impl<C: Synth + ?Sized, const CH: usize, const K: usize> Synth for SfxSynth<'_, C, CH, K> {
    fn channels(&self) -> usize {
        self.ints.slots[self.slot].tracks as usize
    }

    /// 効果音は音源全体をリセットしない（借りたチャンネルは鳴らし始めに整えてある）。
    fn reset(&mut self) {}

    fn set_tone(&mut self, t: usize, tone: u8) {
        if let Some(c) = self.ch(t) {
            self.synth.set_tone(c, tone);
        }
    }

    fn set_wave(&mut self, t: usize, wave: &[i8]) {
        if let Some(c) = self.ch(t) {
            self.synth.set_wave(c, wave);
        }
    }

    fn set_patch(&mut self, t: usize, patch: &[u8]) {
        if let Some(c) = self.ch(t) {
            self.synth.set_patch(c, patch);
        }
    }

    fn set_param(&mut self, t: usize, param: u8, value: u32) {
        let Some(c) = self.ch(t) else { return };
        // 効果音が初めて書く前の音源の値を覚える（返すときに戻す）
        let before = self.synth.param(c, param);
        let s = &mut self.ints.slots[self.slot];
        if self.ints.synth_wide.has(param) {
            if !s.touched.has(param) {
                if let Some(v) = before {
                    s.saved_global.put(param, v);
                }
            }
            s.touched.set(param);
            self.ints.held.set(param);
        } else {
            if !s.touched_track.has(param) || s.saved[t].get(param).is_none() {
                if let Some(v) = before {
                    if s.saved[t].get(param).is_none() {
                        s.saved[t].put(param, v);
                    }
                }
            }
            s.touched_track.set(param);
        }
        self.synth.set_param(c, param, value);
    }

    fn param(&self, t: usize, param: u8) -> Option<u32> {
        self.ch(t).and_then(|c| self.synth.param(c, param))
    }

    fn set_param_hi(&mut self, t: usize, param: u8, value: u32) {
        if let Some(c) = self.ch(t) {
            self.synth.set_param_hi(c, param, value);
        }
    }

    fn param_hi(&self, t: usize, param: u8) -> Option<u32> {
        self.ch(t).and_then(|c| self.synth.param_hi(c, param))
    }

    fn note_on(&mut self, t: usize, key: u8, vel: u8) {
        if let Some(c) = self.ch(t) {
            self.synth.note_on(c, key, vel);
        }
    }

    fn note_off(&mut self, t: usize) {
        if let Some(c) = self.ch(t) {
            self.synth.note_off(c);
        }
    }

    fn set_volume(&mut self, t: usize, vel: u8) {
        if let Some(c) = self.ch(t) {
            self.synth.set_volume(c, vel);
        }
    }

    fn set_pitch(&mut self, t: usize, cents_q8: i32) {
        if let Some(c) = self.ch(t) {
            self.synth.set_pitch(c, cents_q8);
        }
    }

    /// 効果音からは呼ばない（音は BGM と一緒に [`Interrupt::render`] などで作る）。
    fn next(&mut self, _audible: u32) -> [f32; 2] {
        [0.0, 0.0]
    }

    /// 効果音のテンポは音源に知らせない（拍に合わせる処理は BGM のテンポで動かす）。
    fn set_tempo(&mut self, _bpm_milli: u32) {}

    fn chord_on(&mut self, t: usize, keys: &[u8], vel: u8, legato: bool) {
        if let Some(c) = self.ch(t) {
            self.synth.chord_on(c, keys, vel, legato);
        }
    }
}
