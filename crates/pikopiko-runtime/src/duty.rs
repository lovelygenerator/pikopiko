//! 音色（波形・デューティ比）のエンベロープ（`@duty 名前`）。
//!
//! 音量エンベロープ（[`crate::envelope`]）と同じ「値（0〜15）とフレーム数」の段の並び・ループ・余韻の形を持ち、
//! 値で [`Synth::set_tone`]（音色の番号）を動かす。パルス波のデューティ比を音色の番号で選ぶ音源
//! （`basic`・2A03 など）では、ファミコンのように音ごとにパルス幅を切り替えて音色を動かせる。
//!
//! 形（[`Envelope`]）は音量エンベロープと同じ借用の形を使うので、PC 側の `pikopiko::Player` が持つ表を
//! そのまま渡せる。1 フレームの長さも同じで、曲の `#frame` に従う（[`EnvChannel`](crate::envelope::EnvChannel) と同じ）。
//!
//! 約束：メモリを確保しない。`#![no_std]`。音を鳴らす順は、音源の `note_on` より前に [`DutyChannel::note_on`]
//! を呼ぶ（最初の段の音色で音が始まる）。

use crate::envelope::{step_frames, step_value, Envelope, FRAME_HZ, FRAME_RATES};
use crate::Synth;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// 動かしていない（`@duty` なし、または終わった）。
    Off,
    /// 持続部を進めている。
    Sustain,
    /// 持続部の最後の段で止まっている（`*` なし）。
    Hold,
    /// 余韻を進めている。
    Release,
}

/// 1 チャンネル分の、音色エンベロープの進み具合。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DutyChannel {
    phase: Phase,
    pos: u16,
    left: u8,
    acc: u32,
    value: u8,
    frame_hz: u8,
}

impl Default for DutyChannel {
    fn default() -> Self {
        Self::with_frame_hz(FRAME_HZ as u8)
    }
}

impl DutyChannel {
    /// フレームの速さ（1 秒あたりのフレーム数）を指定した、動かしていない状態。
    /// [`FRAME_RATES`] の外の値は既定の [`FRAME_HZ`] にする。
    pub const fn with_frame_hz(frame_hz: u8) -> Self {
        let frame_hz = if frame_hz == FRAME_RATES[0] || frame_hz == FRAME_RATES[1] {
            frame_hz
        } else {
            FRAME_HZ as u8
        };
        DutyChannel {
            phase: Phase::Off,
            pos: 0,
            left: 0,
            acc: 0,
            value: 0,
            frame_hz,
        }
    }

    /// 動かしていない状態に戻す（フレームの速さは変えない）。
    pub fn reset(&mut self) {
        *self = Self::with_frame_hz(self.frame_hz);
    }

    /// 動かしている最中（`tick` で進める必要がある）か。
    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Sustain | Phase::Release)
    }

    /// 新しい音の始まり。`env` があれば最初の段の音色にして動かし始める（音源の `note_on` より前に呼ぶ）。
    /// 音色を持たない（`None`）ときは何もしない。
    pub fn note_on<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        env: Option<Envelope<'_>>,
    ) {
        match env.filter(|e| e.is_valid()) {
            Some(e) => {
                self.load(e, 0, Phase::Sustain);
                synth.set_tone(ch, self.value);
            }
            None => self.phase = Phase::Off,
        }
    }

    /// 音を離す。余韻があればその音色の動きを始め、なければそのまま止める。
    pub fn note_off<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        env: Option<Envelope<'_>>,
    ) {
        let release = match (self.phase, env) {
            (Phase::Sustain | Phase::Hold, Some(e)) if e.is_valid() => e.release_at.map(|r| (e, r)),
            _ => None,
        };
        match release {
            Some((e, r)) => {
                self.load(e, r, Phase::Release);
                synth.set_tone(ch, self.value);
            }
            None => self.phase = Phase::Off,
        }
    }

    /// 1 サンプル進める。段が変わって値が替わったら音色を設定する。
    pub fn tick<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        env: Option<Envelope<'_>>,
        sample_rate: u32,
    ) {
        if !self.is_running() {
            return;
        }
        let Some(e) = env.filter(|e| e.is_valid()) else {
            self.phase = Phase::Off;
            return;
        };
        let sr = sample_rate.max(1);
        self.acc += self.frame_hz as u32;
        while self.acc >= sr {
            self.acc -= sr;
            if !self.advance(synth, ch, e) {
                break;
            }
        }
    }

    fn load(&mut self, e: Envelope<'_>, pos: u16, phase: Phase) {
        let s = e.steps[pos as usize];
        self.phase = phase;
        self.pos = pos;
        self.left = step_frames(s);
        self.acc = 0;
        self.value = step_value(s);
    }

    /// 1 フレーム進める。続けて進めてよければ `true`。
    fn advance<C: Synth + ?Sized>(&mut self, synth: &mut C, ch: usize, e: Envelope<'_>) -> bool {
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return true;
        }
        let mut next = self.pos as usize + 1;
        match self.phase {
            Phase::Sustain => {
                if next >= e.sustain_len() {
                    match e.loop_at {
                        Some(l) => next = l as usize,
                        None => {
                            self.phase = Phase::Hold;
                            return false;
                        }
                    }
                }
            }
            Phase::Release => {
                if next >= e.steps.len() {
                    self.phase = Phase::Off;
                    return false;
                }
            }
            Phase::Off | Phase::Hold => return false,
        }
        let s = e.steps[next];
        self.pos = next as u16;
        self.left = step_frames(s);
        let v = step_value(s);
        if v != self.value {
            self.value = v;
            synth.set_tone(ch, v);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::pack_step;

    /// 呼ばれた音色を記録するだけの音源。
    struct Log {
        tones: [u8; 16],
        n: usize,
    }

    impl Synth for Log {
        fn channels(&self) -> usize {
            1
        }
        fn reset(&mut self) {}
        fn set_tone(&mut self, _: usize, t: u8) {
            if self.n < self.tones.len() {
                self.tones[self.n] = t;
                self.n += 1;
            }
        }
        fn set_volume(&mut self, _: usize, _: u8) {}
        fn note_on(&mut self, _: usize, _: u8, _: u8) {}
        fn note_off(&mut self, _: usize) {}
        fn set_param(&mut self, _: usize, _: u8, _: u32) {}
        fn set_pitch(&mut self, _: usize, _: i32) {}
        fn next(&mut self, _: u32) -> [f32; 2] {
            [0.0; 2]
        }
    }

    fn log() -> Log {
        Log {
            tones: [0; 16],
            n: 0,
        }
    }

    #[test]
    fn steps_through_the_values_and_loops() {
        // 0（1 フレーム）→ 1（2 フレーム）→ 2（1 フレーム）。1 から繰り返す
        let steps = [pack_step(0, 1), pack_step(1, 2), pack_step(2, 1)];
        let e = Envelope {
            steps: &steps,
            loop_at: Some(1),
            release_at: None,
        };
        let mut s = log();
        let mut c = DutyChannel::with_frame_hz(60);
        c.note_on(&mut s, 0, Some(e));
        assert_eq!(&s.tones[..s.n], &[0]);
        // 1 サンプル = 1 フレーム（レート 60）にして進める
        for _ in 0..6 {
            c.tick(&mut s, 0, Some(e), 60);
        }
        assert_eq!(&s.tones[..s.n], &[0, 1, 2, 1, 2]);
    }

    #[test]
    fn release_part_plays_after_note_off() {
        let steps = [pack_step(3, 1), pack_step(1, 1)];
        let e = Envelope {
            steps: &steps,
            loop_at: None,
            release_at: Some(1),
        };
        let mut s = log();
        let mut c = DutyChannel::with_frame_hz(60);
        c.note_on(&mut s, 0, Some(e));
        for _ in 0..3 {
            c.tick(&mut s, 0, Some(e), 60);
        }
        // 持続部の最後で止まっている（3 のまま）
        assert_eq!(&s.tones[..s.n], &[3]);
        c.note_off(&mut s, 0, Some(e));
        assert_eq!(&s.tones[..s.n], &[3, 1]);
        c.tick(&mut s, 0, Some(e), 60);
        assert!(!c.is_running());
    }

    #[test]
    fn nothing_without_an_envelope() {
        let mut s = log();
        let mut c = DutyChannel::default();
        c.note_on(&mut s, 0, None);
        c.tick(&mut s, 0, None, 48_000);
        assert_eq!(s.n, 0);
        assert!(!c.is_running());
    }
}
