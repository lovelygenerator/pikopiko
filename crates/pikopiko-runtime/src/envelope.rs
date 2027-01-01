//! ソフトウェアの音量エンベロープ（`@env 名前`）。
//!
//! エンベロープは「値（0〜15）とフレーム数」の段（ステップ）の並びで、1フレームは既定で 1/60 秒（曲が `#frame 50` なら 1/50 秒）。
//! 鳴らす音量は `v × 値 ÷ 15`（四捨五入）になる。
//!
//! PC 側の `pikopiko::Player` とランタイム側の [`crate::binary::Sequencer`] は、どちらも
//! この [`EnvChannel`] で音源を駆動するので、サンプル単位で同じ音になる。
//!
//! 段は1バイトに詰めて持つ（上位4ビット = 値、下位4ビット = フレーム数 − 1）。
//! 17フレーム以上の段は、同じ値の段に分けて持つ。

use crate::Synth;

/// 1秒あたりのフレーム数の既定値。エンベロープはフレームの速さで1段ずつ進む（テンポによらない）。
/// 曲が `#frame 50` を書いたときは 50 になる（[`EnvChannel::with_frame_hz`]）。
pub const FRAME_HZ: u32 = 60;
/// 曲に書けるフレームの速さ（1 秒あたりのフレーム数）。
pub const FRAME_RATES: [u8; 2] = [50, 60];
/// 値の最大（= `v` の最大）。
pub const MAX_VALUE: u8 = 15;
/// 1バイトの段で表せるフレーム数の最大。
pub const MAX_STEP_FRAMES: u8 = 16;

/// 段を1バイトに詰める。`value` は 0〜15、`frames` は 1〜16 に収める。
pub const fn pack_step(value: u8, frames: u8) -> u8 {
    let v = if value > MAX_VALUE { MAX_VALUE } else { value };
    let f = if frames == 0 {
        1
    } else if frames > MAX_STEP_FRAMES {
        MAX_STEP_FRAMES
    } else {
        frames
    };
    (v << 4) | (f - 1)
}

/// 詰めた段の値（0〜15）。
pub const fn step_value(step: u8) -> u8 {
    step >> 4
}

/// 詰めた段のフレーム数（1〜16）。
pub const fn step_frames(step: u8) -> u8 {
    (step & 0x0f) + 1
}

/// `v`（0〜15）にエンベロープの値（0〜15）を掛けた音量。`round(vel × value ÷ 15)`。
/// 値が 15 なら `vel` そのものになる。
pub const fn scale(vel: u8, value: u8) -> u8 {
    let v = if vel > 15 { 15 } else { vel } as u16;
    let e = if value > 15 { 15 } else { value } as u16;
    ((v * e + 7) / 15) as u8
}

/// エンベロープ1つ分の形（借用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Envelope<'a> {
    /// 詰めた段の並び（[`pack_step`]）。
    pub steps: &'a [u8],
    /// 繰り返しの始まり（`*`）の段の番号。音を離すまで、ここから持続部の終わりまでを繰り返す。
    pub loop_at: Option<u16>,
    /// 余韻（`/`）の始まりの段の番号。これより前が持続部、ここから後ろが余韻。
    pub release_at: Option<u16>,
}

impl<'a> Envelope<'a> {
    /// 持続部（音を鳴らしている間）の段数。
    pub fn sustain_len(&self) -> usize {
        match self.release_at {
            Some(r) => (r as usize).min(self.steps.len()),
            None => self.steps.len(),
        }
    }

    /// 形として正しいか：持続部が1段以上、`*` は持続部の中、余韻は1段以上。
    pub fn is_valid(&self) -> bool {
        let n = self.steps.len();
        if n == 0 || n > u16::MAX as usize {
            return false;
        }
        let sus = match self.release_at {
            Some(r) => {
                let r = r as usize;
                if r == 0 || r >= n {
                    return false;
                }
                r
            }
            None => n,
        };
        match self.loop_at {
            Some(l) => (l as usize) < sus,
            None => true,
        }
    }
}

/// 段の並びを進めている段階。音量エンベロープ（[`EnvChannel`]）・音色エンベロープ
/// （[`DutyChannel`](crate::duty::DutyChannel)）・デチューンとアルペジオ（[`PitchChannel`](crate::pitch::PitchChannel)）が共有する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// 動かしていない（並びなしの音、無音、または終わった）。
    Off,
    /// 持続部を進めている。
    Sustain,
    /// 持続部の最後の段で止まっている（`*` なし）。デチューン・アルペジオは余韻の最後の段でもここで止まる。
    Hold,
    /// 余韻を進めている（音はもう離した）。
    Release,
}

/// 段の並び（`*` から持続部の終わりまでを音を離すまで繰り返し、`/` から後ろが余韻）の読み位置：段階・段の番号・
/// 今の段の残りのフレーム数。
///
/// 何のためにあるか：音量エンベロープ・音色エンベロープ・デチューンとアルペジオは、段の値の意味（音量・音色・
/// セント）が違うだけで、段の進め方（繰り返し・持続部の終わりで止まる・余韻）は同じ。進め方をここ 1 か所に書き、
/// 値の読み方と、値が替わったときに音源へ渡す処理だけをそれぞれに残す。整数だけで、確保しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StepCursor {
    pub(crate) phase: Phase,
    pos: u16,
    left: u8,
}

/// [`StepCursor::advance`] で 1 フレーム進めた結果。
pub(crate) enum Advance {
    /// 今の段のフレームがまだ残っている。
    Wait,
    /// 段 `n` へ進んだ（呼ぶ側が段の値を読む）。
    To(usize),
    /// 進められない：止まっている（`Off`・`Hold`）か、持続部の終わり（`*` なし）で `Hold` になった。
    Stop,
    /// 余韻の最後の段が終わった（段階は [`StepCursor::advance`] に渡した `end` になる）。
    End,
}

impl StepCursor {
    /// 動かしていない読み位置。
    pub(crate) const OFF: StepCursor = StepCursor {
        phase: Phase::Off,
        pos: 0,
        left: 0,
    };

    /// 段 `pos`（長さ `frames` フレーム）から、段階 `phase` で読み始める。
    pub(crate) fn load(&mut self, phase: Phase, pos: u16, frames: u8) {
        self.phase = phase;
        self.pos = pos;
        self.left = frames;
    }

    /// 進めている最中（持続部か余韻）か。
    pub(crate) fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Sustain | Phase::Release)
    }

    /// 1 フレーム進める。`sustain_len`・`len` は持続部と全体の段数、`loop_at` は繰り返しの始まり（`*`）、
    /// `end` は余韻を終えた後の段階（音を止める並びは `Off`、最後の値を保つ並びは `Hold`）、`frames(n)` は段 `n` の
    /// フレーム数。
    pub(crate) fn advance(
        &mut self,
        sustain_len: usize,
        len: usize,
        loop_at: Option<u16>,
        end: Phase,
        frames: impl Fn(usize) -> u8,
    ) -> Advance {
        if matches!(self.phase, Phase::Off | Phase::Hold) {
            return Advance::Stop;
        }
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return Advance::Wait;
        }
        let mut next = self.pos as usize + 1;
        match self.phase {
            Phase::Sustain => {
                if next >= sustain_len {
                    match loop_at {
                        Some(l) => next = l as usize,
                        None => {
                            self.phase = Phase::Hold;
                            return Advance::Stop;
                        }
                    }
                }
            }
            Phase::Release => {
                if next >= len {
                    self.phase = end;
                    return Advance::End;
                }
            }
            Phase::Off | Phase::Hold => return Advance::Stop,
        }
        self.pos = next as u16;
        self.left = frames(next);
        Advance::To(next)
    }
}

/// フレームの速さ（1 秒あたりのフレーム数）と、サンプルを数えてフレームの境目を見つける端数。
///
/// 段の並びはテンポによらずフレームの速さで進む。3 つのチャンネル（音量・音色・音程）が同じ数え方をするので、
/// 速さの選び方（[`FRAME_RATES`] の外は [`FRAME_HZ`]）と端数の数え方をここに置く。整数だけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FrameClock {
    acc: u32,
    hz: u8,
}

impl FrameClock {
    /// フレームの速さ `frame_hz`（[`FRAME_RATES`] の外の値は [`FRAME_HZ`]）で、端数 0 から数える。
    pub(crate) const fn new(frame_hz: u8) -> Self {
        let hz = if frame_hz == FRAME_RATES[0] || frame_hz == FRAME_RATES[1] {
            frame_hz
        } else {
            FRAME_HZ as u8
        };
        FrameClock { acc: 0, hz }
    }

    /// フレームの速さ（1 秒あたりのフレーム数）。
    pub(crate) const fn hz(&self) -> u8 {
        self.hz
    }

    /// 端数を 0 に戻す（並びを頭から始めるとき）。
    pub(crate) fn restart(&mut self) {
        self.acc = 0;
    }

    /// 1 サンプル分の時間を足す。続けて [`FrameClock::frame`] が真を返すたびに 1 フレーム進める。
    pub(crate) fn add_sample(&mut self) {
        self.acc += self.hz as u32;
    }

    /// フレームの境目が来ていれば、その分を差し引いて真（`sr` はサンプルレート、1 以上）。
    pub(crate) fn frame(&mut self, sr: u32) -> bool {
        if self.acc >= sr {
            self.acc -= sr;
            true
        } else {
            false
        }
    }
}

/// The volume envelope (`@env`) state of one channel. Route `note_on` / `note_off` through it and call `tick` every sample; it calls [`Synth::set_volume`]. No allocation.
///
/// 1チャンネル分の、音の状態とエンベロープの進み具合。
///
/// `note_on` と `note_off` をこれ経由で呼び、毎フレーム（サンプル）`tick` を呼ぶと、
/// エンベロープに合わせて [`Synth::set_volume`] を呼ぶ。エンベロープを使わない音では、
/// 音源をそのまま呼ぶのと同じ動きになる。メモリ確保はしない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnvChannel {
    /// 音を鳴らしている（まだ離していない）。
    gate: bool,
    cur: StepCursor,
    value: u8,
    vel: u8,
    /// フレームの速さ（50 か 60）と端数。`reset` では速さを変えない。
    clock: FrameClock,
}

impl Default for EnvChannel {
    fn default() -> Self {
        Self::NEW
    }
}

impl EnvChannel {
    /// 無音の状態。
    pub const NEW: EnvChannel = EnvChannel {
        gate: false,
        cur: StepCursor::OFF,
        value: MAX_VALUE,
        vel: 0,
        clock: FrameClock::new(FRAME_HZ as u8),
    };

    /// フレームの速さ（1 秒あたりのフレーム数）を指定した無音の状態。
    /// [`FRAME_RATES`] の外の値は既定の [`FRAME_HZ`] にする。
    pub const fn with_frame_hz(frame_hz: u8) -> Self {
        EnvChannel {
            clock: FrameClock::new(frame_hz),
            ..Self::NEW
        }
    }

    /// フレームの速さ（1 秒あたりのフレーム数）。
    pub fn frame_hz(&self) -> u8 {
        self.clock.hz()
    }

    /// 無音の状態に戻す（音源の `reset` と一緒に呼ぶ）。フレームの速さは変えない。
    pub fn reset(&mut self) {
        *self = Self::with_frame_hz(self.clock.hz());
    }

    /// 音を鳴らしている（離していない）か。次の `note_on` がレガートになるかどうかに使う。
    pub fn is_held(&self) -> bool {
        self.gate
    }

    /// エンベロープが進んでいる（`tick` で何かが起こりうる）か。
    pub fn is_running(&self) -> bool {
        self.cur.is_running()
    }

    /// 余韻を鳴らしているか。
    pub fn is_releasing(&self) -> bool {
        self.cur.phase == Phase::Release
    }

    /// いま音源に渡している音量（0〜15）。音を離していて余韻もないときは 0。
    /// 音量（`v`）とエンベロープを掛けた値で、メーターや発音の表示に使う（音源の中のフィルターや
    /// エフェクトは含まない）。
    pub fn volume(&self) -> u8 {
        match self.cur.phase {
            Phase::Off if self.gate => self.vel.min(MAX_VALUE),
            Phase::Off => 0,
            Phase::Sustain | Phase::Hold | Phase::Release => scale(self.vel, self.value),
        }
    }

    /// 音を鳴らす。音を離していなければレガート（エンベロープは始め直さない）。
    /// `env` はこの音に使うエンベロープ（レガートのときは使わない）。
    pub fn note_on<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        key: u8,
        vel: u8,
        env: Option<Envelope<'_>>,
    ) {
        self.vel = vel;
        if self.gate {
            let v = if self.cur.phase == Phase::Off {
                vel
            } else {
                scale(vel, self.value)
            };
            synth.note_on(ch, key, v);
            return;
        }
        if self.cur.phase == Phase::Release {
            // 余韻の途中で次の音が来たら、余韻を打ち切って新しい音として鳴らす
            synth.note_off(ch);
        }
        self.gate = true;
        match env {
            Some(e) if e.is_valid() => {
                self.load(e, 0, Phase::Sustain);
                synth.note_on(ch, key, scale(vel, self.value));
            }
            _ => {
                self.cur.phase = Phase::Off;
                synth.note_on(ch, key, vel);
            }
        }
    }

    /// 和音を鳴らす（[`Synth::chord_on`]）。和音はいつも新しい音として、エンベロープを始め直す。
    /// `legato` は前の音を離さずに続くとき `true`（音源に渡す。余韻の打ち切りも音源に任せる）。
    pub fn chord_on<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        keys: &[u8],
        vel: u8,
        legato: bool,
        env: Option<Envelope<'_>>,
    ) {
        self.vel = vel;
        if self.cur.phase == Phase::Release && !legato {
            // 余韻の途中で次の音が来たら、余韻を打ち切って新しい音として鳴らす（note_on と同じ）
            synth.note_off(ch);
        }
        self.gate = true;
        match env {
            Some(e) if e.is_valid() => {
                self.load(e, 0, Phase::Sustain);
                synth.chord_on(ch, keys, scale(vel, self.value), legato);
            }
            _ => {
                self.cur.phase = Phase::Off;
                synth.chord_on(ch, keys, vel, legato);
            }
        }
    }

    /// 音を離す。`env`（この音のエンベロープ）に余韻があれば余韻を始め、なければ音を止める。
    pub fn note_off<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        env: Option<Envelope<'_>>,
    ) {
        let held = self.gate;
        self.gate = false;
        let release = match (self.cur.phase, env) {
            (Phase::Sustain | Phase::Hold, Some(e)) if held && e.is_valid() => e.release_at,
            _ => None,
        };
        match (release, env) {
            (Some(r), Some(e)) => {
                self.load(e, r, Phase::Release);
                synth.set_volume(ch, scale(self.vel, self.value));
            }
            _ => {
                self.cur.phase = Phase::Off;
                synth.note_off(ch);
            }
        }
    }

    /// 1サンプル進める。`env` はこの音のエンベロープ。段が変わったら音量を設定し、
    /// 余韻が終わったら音を止める。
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
            self.cur.phase = Phase::Off;
            return;
        };
        let sr = sample_rate.max(1);
        self.clock.add_sample();
        while self.clock.frame(sr) {
            if !self.advance(synth, ch, e) {
                break;
            }
        }
    }

    /// 段 `pos` から始める。
    fn load(&mut self, e: Envelope<'_>, pos: u16, phase: Phase) {
        let s = e.steps[pos as usize];
        self.cur.load(phase, pos, step_frames(s));
        self.clock.restart();
        self.value = step_value(s);
    }

    /// 1フレーム進める。続けて進めてよければ `true`。余韻が終わったら音を止める。
    fn advance<C: Synth + ?Sized>(&mut self, synth: &mut C, ch: usize, e: Envelope<'_>) -> bool {
        let frames = |n: usize| step_frames(e.steps[n]);
        match self.cur.advance(
            e.sustain_len(),
            e.steps.len(),
            e.loop_at,
            Phase::Off,
            frames,
        ) {
            Advance::Wait => true,
            Advance::Stop => false,
            Advance::End => {
                synth.note_off(ch);
                false
            }
            Advance::To(next) => {
                let v = step_value(e.steps[next]);
                if v != self.value {
                    self.value = v;
                    synth.set_volume(ch, scale(self.vel, v));
                }
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 呼ばれた操作を記録するだけの音源。
    struct Log {
        on: bool,
        vol: u8,
        offs: u32,
    }

    impl Synth for Log {
        fn channels(&self) -> usize {
            1
        }
        fn reset(&mut self) {}
        fn set_tone(&mut self, _: usize, _: u8) {}
        fn set_param(&mut self, _: usize, _: u8, _: u32) {}
        fn note_on(&mut self, _: usize, _: u8, vel: u8) {
            self.on = true;
            self.vol = vel;
        }
        fn note_off(&mut self, _: usize) {
            self.on = false;
            self.offs += 1;
        }
        fn set_volume(&mut self, _: usize, vel: u8) {
            self.vol = vel;
        }
        fn set_pitch(&mut self, _: usize, _: i32) {}
        fn next(&mut self, _: u32) -> [f32; 2] {
            [0.0; 2]
        }
    }

    #[test]
    fn scale_keeps_v_at_15() {
        for v in 0..=15 {
            assert_eq!(scale(v, 15), v);
            assert_eq!(scale(v, 0), 0);
        }
        assert_eq!(scale(12, 8), 6); // 6.4
        assert_eq!(scale(15, 7), 7);
        assert_eq!(pack_step(15, 1), 0xf0);
        assert_eq!(step_frames(pack_step(3, 16)), 16);
        assert_eq!(step_value(pack_step(3, 16)), 3);
    }

    #[test]
    fn steps_loop_and_release() {
        // 15, 10, * 8 6 / 4 2
        let steps = [
            pack_step(15, 1),
            pack_step(10, 2),
            pack_step(8, 1),
            pack_step(6, 1),
            pack_step(4, 1),
            pack_step(2, 1),
        ];
        let e = Envelope {
            steps: &steps,
            loop_at: Some(2),
            release_at: Some(4),
        };
        assert!(e.is_valid());
        let mut synth = Log {
            on: false,
            vol: 0,
            offs: 0,
        };
        let mut c = EnvChannel::NEW;
        let sr = 60; // 1サンプル = 1フレーム
        c.note_on(&mut synth, 0, 60, 15, Some(e));
        let mut seen = [synth.vol; 8];
        for s in seen.iter_mut().skip(1) {
            c.tick(&mut synth, 0, Some(e), sr);
            *s = synth.vol;
        }
        assert_eq!(seen, [15, 10, 10, 8, 6, 8, 6, 8]);
        c.note_off(&mut synth, 0, Some(e));
        assert!(synth.on);
        assert_eq!(synth.vol, 4);
        c.tick(&mut synth, 0, Some(e), sr);
        assert_eq!(synth.vol, 2);
        c.tick(&mut synth, 0, Some(e), sr);
        assert!(!synth.on);
        assert!(!c.is_running());
    }

    #[test]
    fn hold_without_loop_and_no_release() {
        let steps = [pack_step(12, 1), pack_step(3, 1)];
        let e = Envelope {
            steps: &steps,
            loop_at: None,
            release_at: None,
        };
        let mut synth = Log {
            on: false,
            vol: 0,
            offs: 0,
        };
        let mut c = EnvChannel::NEW;
        c.note_on(&mut synth, 0, 60, 10, Some(e));
        assert_eq!(synth.vol, 8);
        for _ in 0..10 {
            c.tick(&mut synth, 0, Some(e), 60);
        }
        assert_eq!(synth.vol, 2);
        assert!(!c.is_running());
        c.note_off(&mut synth, 0, Some(e));
        assert!(!synth.on);
    }

    #[test]
    fn invalid_shapes() {
        let s = [pack_step(1, 1), pack_step(2, 1)];
        let bad = |loop_at, release_at| Envelope {
            steps: &s,
            loop_at,
            release_at,
        };
        assert!(!bad(None, Some(0)).is_valid());
        assert!(!bad(None, Some(2)).is_valid());
        assert!(!bad(Some(1), Some(1)).is_valid());
        assert!(bad(Some(0), Some(1)).is_valid());
        assert!(!Envelope {
            steps: &[],
            loop_at: None,
            release_at: None
        }
        .is_valid());
    }
}
