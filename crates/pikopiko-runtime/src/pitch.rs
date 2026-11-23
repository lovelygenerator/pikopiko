//! 音程エフェクト（ビブラート、デチューン、アルペジオ、ポルタメント）の状態機械。
//!
//! 音量エンベロープの [`crate::envelope::EnvChannel`] と同じ作りで、`Player`（PC）と
//! `Sequencer`（ランタイム）の両方がこれで音源を駆動するので、サンプル単位で同じ音になる。
//!
//! - 1フレームは既定で 1/60 秒（曲が `#frame 50` なら 1/50 秒）。テンポによらない。
//! - 音程のずれは **セント × 256**（`cents_q8`）の整数で持つ。ビブラートの三角波も整数だけで
//!   計算するので、どの環境でも同じ値になる（浮動小数点の三角関数は使わない）。
//! - ずれが変わったときだけ [`Synth::set_pitch`] を呼ぶ。メモリ確保はしない。

use crate::envelope::{FRAME_HZ, FRAME_RATES};
use crate::Synth;

/// セントを `cents_q8` にするときの倍率。
pub const Q8: i32 = 256;
/// ビブラートの速さの単位：0.1Hz。
pub const VIB_SPEED_UNIT_HZ: u32 = 10;

/// ビブラートの形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vibrato {
    /// 音を鳴らしてからかかり始めるまでのフレーム数。
    pub delay: u8,
    /// 速さ（0.1Hz 単位）。
    pub speed: u8,
    /// 深さ（セント）。±深さ の範囲で揺れる。
    pub depth: u8,
}

/// デチューンの1段 `(セント, フレーム数)`：セントを、フレーム数（1 以上）だけ保つ。
/// 曲のデータ（`pikopiko::Song`）とバイナリが同じ形で持てるよう、組にしている。
pub type DetuneStep = (i16, u8);

/// デチューンの段の並び（借用）。メモリ上のペア列か、イベント列バイナリの詰めた形のどちらか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetuneSteps<'a> {
    /// `(セント, フレーム数)` の列（`pikopiko::Song` が持つ形）。
    Pairs(&'a [DetuneStep]),
    /// バイナリの形：1段 3 バイト（セントが `i16` のリトルエンディアン、フレーム数）。
    Packed(&'a [u8]),
}

/// バイナリでのデチューン1段のバイト数。
pub const PACKED_STEP_LEN: usize = 3;

impl<'a> From<&'a [DetuneStep]> for DetuneSteps<'a> {
    fn from(s: &'a [DetuneStep]) -> Self {
        DetuneSteps::Pairs(s)
    }
}

impl DetuneSteps<'_> {
    /// 段数。
    pub fn len(&self) -> usize {
        match self {
            DetuneSteps::Pairs(s) => s.len(),
            DetuneSteps::Packed(b) => b.len() / PACKED_STEP_LEN,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `i` 番目の段。範囲外なら `(0, 1)`（パニックしない）。
    pub fn get(&self, i: usize) -> DetuneStep {
        match self {
            DetuneSteps::Pairs(s) => s.get(i).copied().unwrap_or((0, 1)),
            DetuneSteps::Packed(b) => match b.get(i * PACKED_STEP_LEN..(i + 1) * PACKED_STEP_LEN) {
                Some(&[lo, hi, frames]) => (i16::from_le_bytes([lo, hi]), frames),
                _ => (0, 1),
            },
        }
    }
}

/// 鳴っている音に使う音程エフェクトの形：ビブラート・デチューン・アルペジオ（どれも `None` なら使わない）。
///
/// [`PitchChannel`] の [`note_on`](PitchChannel::note_on)・[`note_off`](PitchChannel::note_off)・
/// [`tick`](PitchChannel::tick) に同じ組をまとめて渡すためのもの。呼ぶ側（`pikopiko::Player` と
/// `Sequencer`）は、選んでいる表の番号からこの組を作る。中身は小さな値と曲データの借用だけの
/// `Copy` で、毎サンプル作って渡しても、メモリ確保も大きな複製もない。
/// アルペジオは、段の値を半音 × 100 セントで持つ [`Detune`] として渡す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PitchFx<'a> {
    pub vib: Option<Vibrato>,
    pub detune: Option<Detune<'a>>,
    pub arp: Option<Detune<'a>>,
}

/// デチューン（ピッチエンベロープ）1つ分の形（借用）。`@env` と同じく、
/// `loop_at` から持続部の終わりまでを音を離すまで繰り返し、`release_at` から後ろが余韻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detune<'a> {
    pub steps: DetuneSteps<'a>,
    pub loop_at: Option<u16>,
    pub release_at: Option<u16>,
}

impl Detune<'_> {
    fn sustain_len(&self) -> usize {
        match self.release_at {
            Some(r) => (r as usize).min(self.steps.len()),
            None => self.steps.len(),
        }
    }

    /// 形として正しいか：持続部が1段以上、`*` は持続部の中、余韻は1段以上、各段は1フレーム以上。
    pub fn is_valid(&self) -> bool {
        let n = self.steps.len();
        if n == 0 || n > u16::MAX as usize || (0..n).any(|i| self.steps.get(i).1 == 0) {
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

/// 音程のずれ（`cents_q8`）から周波数の比 `2^(cents / 1200)` を求める。
///
/// `core` には `exp2` がないので、オクターブを整数で分け、残りをテイラー展開で計算する。
/// 四則演算だけなので、どの環境でも同じ値になる。
pub fn pitch_ratio(cents_q8: i32) -> f64 {
    if cents_q8 == 0 {
        return 1.0;
    }
    // 1オクターブ = 1200 セント = 1200 × 256 の単位
    const OCTAVE_Q8: i32 = 1200 * Q8;
    let oct = cents_q8.div_euclid(OCTAVE_Q8);
    let rem = cents_q8.rem_euclid(OCTAVE_Q8);
    // 2^(rem / OCTAVE) = e^(x ln2)、x は 0 以上 1 未満
    let y = rem as f64 / OCTAVE_Q8 as f64 * core::f64::consts::LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut k = 1;
    while k <= 16 {
        term = term * y / k as f64;
        sum += term;
        k += 1;
    }
    let mut r = sum;
    let mut o = oct;
    while o > 0 {
        r *= 2.0;
        o -= 1;
    }
    while o < 0 {
        r *= 0.5;
        o += 1;
    }
    r
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// 動かしていない（デチューンなし、または止まった）。
    Off,
    Sustain,
    /// 持続部の最後の段で止まっている（`*` なし）。
    Hold,
    Release,
}

/// 段の並び（デチューン・アルペジオ）の進み具合。`@env` と同じく、`*` から持続部の終わりまでを
/// 音を離すまで繰り返し、`/` から後ろが余韻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Steps {
    phase: Phase,
    pos: u16,
    left: u8,
    /// 今の値（セント × 256）。
    value_q8: i32,
}

impl Steps {
    const OFF: Steps = Steps {
        phase: Phase::Off,
        pos: 0,
        left: 0,
        value_q8: 0,
    };

    /// 新しい音として頭から始める（なし・不正なら止める）。
    fn start(&mut self, d: Option<Detune<'_>>) {
        match d.filter(|d| d.is_valid()) {
            Some(d) => {
                let s = d.steps.get(0);
                *self = Steps {
                    phase: Phase::Sustain,
                    pos: 0,
                    left: s.1,
                    value_q8: s.0 as i32 * Q8,
                };
            }
            None => *self = Steps::OFF,
        }
    }

    /// 音を離す。余韻があれば余韻を始めて `true`。
    fn release(&mut self, d: Option<Detune<'_>>) -> bool {
        if let (Phase::Sustain | Phase::Hold, Some(d)) = (self.phase, d) {
            if let (true, Some(r)) = (d.is_valid(), d.release_at) {
                let s = d.steps.get(r as usize);
                *self = Steps {
                    phase: Phase::Release,
                    pos: r,
                    left: s.1,
                    value_q8: s.0 as i32 * Q8,
                };
                return true;
            }
        }
        false
    }

    /// 1フレーム進める。値が変わったら `true`。選択が外れた（`None`・不正）なら止める。
    fn advance(&mut self, d: Option<Detune<'_>>) -> bool {
        let Some(d) = d.filter(|d| d.is_valid()) else {
            if self.phase != Phase::Off {
                self.phase = Phase::Off;
            }
            return false;
        };
        if matches!(self.phase, Phase::Off | Phase::Hold) {
            return false;
        }
        self.left = self.left.saturating_sub(1);
        if self.left > 0 {
            return false;
        }
        let mut next = self.pos as usize + 1;
        match self.phase {
            Phase::Sustain => {
                if next >= d.sustain_len() {
                    match d.loop_at {
                        Some(l) => next = l as usize,
                        None => {
                            self.phase = Phase::Hold;
                            return false;
                        }
                    }
                }
            }
            Phase::Release => {
                if next >= d.steps.len() {
                    // 余韻の最後の値で止める（音そのものは音量エンベロープが止める）
                    self.phase = Phase::Hold;
                    return false;
                }
            }
            Phase::Off | Phase::Hold => return false,
        }
        let s = d.steps.get(next);
        self.pos = next as u16;
        self.left = s.1;
        let q = s.0 as i32 * Q8;
        let changed = q != self.value_q8;
        self.value_q8 = q;
        changed
    }
}

/// 1チャンネル分の音程エフェクトの進み具合。
///
/// 音の頭で [`PitchChannel::note_on`]（音源の `note_on` より**前**に呼ぶ）、音を離すときに
/// [`PitchChannel::note_off`]、毎サンプル [`PitchChannel::tick`] を呼ぶ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchChannel {
    /// 最後に音源へ渡したずれ。
    sent: i32,
    // ビブラート
    vib_frames: u32,
    vib_phase: u16,
    /// デチューン
    detune: Steps,
    /// アルペジオ（半音 × 100 セントの段として、デチューンと同じ規則で進める）
    arp: Steps,
    // ポルタメント（音の頭から `glide_total` フレームかけて、0 から `glide_target_q8` まで直線で動く）
    glide_target_q8: i32,
    glide_total: u16,
    glide_pos: u16,
    glide_cur_q8: i32,
    /// `note_off` でずれが変わったので、次の `tick` で音源へ渡す。
    dirty: bool,
    /// フレームの端数。
    acc: u32,
    /// 1秒あたりのフレーム数（50 か 60）。`reset` では変えない。
    frame_hz: u8,
}

impl Default for PitchChannel {
    fn default() -> Self {
        Self::NEW
    }
}

fn take_flag(d: &mut bool) -> bool {
    let v = *d;
    *d = false;
    v
}

/// ビブラートの位相の初期値。三角波が 0 から上がり始める位置。
const VIB_PHASE_START: u16 = 16384;

impl PitchChannel {
    /// ずれなしの状態。
    pub const NEW: PitchChannel = PitchChannel {
        sent: 0,
        vib_frames: 0,
        vib_phase: VIB_PHASE_START,
        detune: Steps::OFF,
        arp: Steps::OFF,
        glide_target_q8: 0,
        glide_total: 0,
        glide_pos: 0,
        glide_cur_q8: 0,
        dirty: false,
        acc: 0,
        frame_hz: FRAME_HZ as u8,
    };

    /// フレームの速さ（1 秒あたりのフレーム数）を指定した、ずれなしの状態。
    /// [`FRAME_RATES`] の外の値は既定の [`FRAME_HZ`] にする。
    pub const fn with_frame_hz(frame_hz: u8) -> Self {
        let frame_hz = if frame_hz == FRAME_RATES[0] || frame_hz == FRAME_RATES[1] {
            frame_hz
        } else {
            FRAME_HZ as u8
        };
        PitchChannel {
            frame_hz,
            ..Self::NEW
        }
    }

    /// フレームの速さ（1 秒あたりのフレーム数）。
    pub fn frame_hz(&self) -> u8 {
        self.frame_hz
    }

    /// ずれなしの状態に戻す（音源の `reset` と一緒に呼ぶ）。フレームの速さは変えない。
    pub fn reset(&mut self) {
        *self = Self::with_frame_hz(self.frame_hz);
    }

    /// 動いている（`tick` で何かが起こりうる）か。
    pub fn is_running(&self) -> bool {
        self.detune.phase != Phase::Off
            || self.arp.phase != Phase::Off
            || self.glide_pos < self.glide_total
    }

    /// ポルタメントを始める。音の頭（[`PitchChannel::note_on`] の直後）に呼ぶ。
    /// 音程を `cents` セントだけ、`frames` フレーム（既定で 1/60 秒）かけて直線で動かし、そのあとは保つ。
    /// `frames` が 0 なら、すぐに `cents` にする。
    pub fn glide<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        cents: i16,
        frames: u16,
        vib: Option<Vibrato>,
    ) {
        self.glide_target_q8 = cents as i32 * Q8;
        self.glide_total = frames;
        self.glide_pos = 0;
        self.glide_cur_q8 = if frames == 0 { self.glide_target_q8 } else { 0 };
        self.apply(synth, ch, vib);
    }

    /// 音を鳴らす前に呼ぶ。`retrigger` が真なら新しい音として、ビブラートの遅れとデチューン・
    /// アルペジオを頭から始める。偽（レガート）なら進み具合をそのままにする。
    /// 音程のずれが変わるなら、先に音源へ [`Synth::set_pitch`] で渡す。
    pub fn note_on<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        retrigger: bool,
        fx: PitchFx<'_>,
    ) {
        if retrigger {
            self.glide_target_q8 = 0;
            self.glide_total = 0;
            self.glide_pos = 0;
            self.glide_cur_q8 = 0;
            self.vib_frames = 0;
            self.vib_phase = VIB_PHASE_START;
            self.acc = 0;
            self.detune.start(fx.detune);
            self.arp.start(fx.arp);
        }
        self.apply(synth, ch, fx.vib);
    }

    /// 音を離す。デチューン・アルペジオに余韻があれば余韻を始める（ビブラートは使わない）。
    pub fn note_off(&mut self, fx: PitchFx<'_>) {
        let a = self.detune.release(fx.detune);
        let b = self.arp.release(fx.arp);
        if a || b {
            self.dirty = true;
            self.acc = 0;
        }
    }

    /// 1サンプル進める。`sounding` は音が鳴っている（または余韻中）か。鳴っていなければ
    /// ビブラートは進めない。ずれが変わったら音源へ渡す。
    pub fn tick<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        sounding: bool,
        fx: PitchFx<'_>,
        sample_rate: u32,
    ) {
        let PitchFx { vib, detune, arp } = fx;
        let vib_active = sounding && vib.is_some_and(|v| v.depth > 0 && v.speed > 0);
        if !self.is_running() && !vib_active {
            return;
        }
        let sr = sample_rate.max(1);
        self.acc += self.frame_hz as u32;
        let mut moved = take_flag(&mut self.dirty);
        while self.acc >= sr {
            self.acc -= sr;
            moved |= self.advance_glide();
            moved |= self.detune.advance(detune);
            moved |= self.arp.advance(arp);
            if sounding {
                if let Some(v) = vib {
                    self.advance_vibrato(v);
                    moved = true;
                }
            }
        }
        if moved {
            self.apply(synth, ch, vib);
        }
    }

    /// ポルタメントを1フレーム進める。ずれが変わったら `true`。
    fn advance_glide(&mut self) -> bool {
        if self.glide_pos >= self.glide_total {
            return false;
        }
        self.glide_pos += 1;
        let q =
            (self.glide_target_q8 as i64 * self.glide_pos as i64 / self.glide_total as i64) as i32;
        let changed = q != self.glide_cur_q8;
        self.glide_cur_q8 = q;
        changed
    }

    fn advance_vibrato(&mut self, v: Vibrato) {
        if self.vib_frames < v.delay as u32 {
            self.vib_frames += 1;
            return;
        }
        // 1フレームで進める位相 = 速さ(0.1Hz) / 10 / フレームの速さ 周 × 65536
        let per = VIB_SPEED_UNIT_HZ * self.frame_hz as u32;
        let step = (v.speed as u32 * 65536 + per / 2) / per;
        self.vib_phase = self.vib_phase.wrapping_add(step as u16);
    }

    /// 現在のずれ（セント × 256）。
    fn offset(&self, vib: Option<Vibrato>) -> i32 {
        let mut q = self.detune.value_q8 + self.arp.value_q8 + self.glide_cur_q8;
        if let Some(v) = vib {
            if self.vib_frames >= v.delay as u32 && v.depth > 0 && v.speed > 0 {
                // 三角波：位相 16384 で 0、32768 で +ピーク、49152 で 0、65536（= 0）で -ピーク
                let x = self.vib_phase as i32;
                let tri = if x < 32768 { x - 16384 } else { 49152 - x }; // -16384〜16384
                                                                         // 深さ(セント) × tri/16384 × 256 = 深さ × tri / 64
                q += v.depth as i32 * tri / 64;
            }
        }
        q
    }

    fn apply<C: Synth + ?Sized>(&mut self, synth: &mut C, ch: usize, vib: Option<Vibrato>) {
        let q = self.offset(vib);
        if q != self.sent {
            self.sent = q;
            synth.set_pitch(ch, q);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 音程エフェクトの組（ビブラート, デチューン, アルペジオ）。
    fn fx<'a>(
        vib: Option<Vibrato>,
        detune: Option<Detune<'a>>,
        arp: Option<Detune<'a>>,
    ) -> PitchFx<'a> {
        PitchFx { vib, detune, arp }
    }

    struct Log {
        pitches: [i32; 64],
        n: usize,
    }

    impl Log {
        fn new() -> Self {
            Log {
                pitches: [0; 64],
                n: 0,
            }
        }
    }

    impl Synth for Log {
        fn channels(&self) -> usize {
            1
        }
        fn reset(&mut self) {}
        fn set_tone(&mut self, _: usize, _: u8) {}
        fn set_param(&mut self, _: usize, _: u8, _: u32) {}
        fn note_on(&mut self, _: usize, _: u8, _: u8) {}
        fn note_off(&mut self, _: usize) {}
        fn set_volume(&mut self, _: usize, _: u8) {}
        fn set_pitch(&mut self, _: usize, cents_q8: i32) {
            if self.n < self.pitches.len() {
                self.pitches[self.n] = cents_q8;
            }
            self.n += 1;
        }
        fn next(&mut self, _: u32) -> [f32; 2] {
            [0.0; 2]
        }
    }

    #[test]
    fn ratio_matches_equal_temperament() {
        assert_eq!(pitch_ratio(0), 1.0);
        assert_eq!(pitch_ratio(1200 * Q8), 2.0);
        assert_eq!(pitch_ratio(-1200 * Q8), 0.5);
        assert_eq!(pitch_ratio(2400 * Q8), 4.0);
        // 半音 = 100 セント
        let semitone = pitch_ratio(100 * Q8);
        assert!((semitone - 1.059_463_094_359_295_3).abs() < 1e-12);
        assert!((pitch_ratio(-100 * Q8) - 1.0 / semitone).abs() < 1e-12);
        // 1セント未満の端数
        assert!((pitch_ratio(1) - 2f64.powf(1.0 / (1200.0 * 256.0))).abs() < 1e-14);
    }

    #[test]
    fn vibrato_waits_for_delay_then_swings_by_depth() {
        let v = Vibrato {
            delay: 3,
            speed: 100, // 10Hz → 1周 6フレーム
            depth: 40,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(Some(v), None, None));
        assert_eq!(synth.n, 0);
        // サンプルレート 60 なら 1サンプル = 1フレーム
        let mut seen = [0i32; 32];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(Some(v), None, None), 60);
            *s = pc.sent;
        }
        // 遅れの間（3フレーム）は 0
        assert_eq!(&seen[..2], [0, 0]);
        let max = seen.iter().copied().max().unwrap();
        let min = seen.iter().copied().min().unwrap();
        // ±深さ（セント × 256）の範囲に収まり、ほぼ届く
        // 1周期が6フレームなので、標本化された山は深さまでは届かない（約 2/3 以上）
        assert!((20 * Q8..=40 * Q8).contains(&max), "{max}");
        assert!((-40 * Q8..=-20 * Q8).contains(&min), "{min}");
        // 周期はほぼ 6 フレーム：正の最大が 6 フレームおきに現れる
        let mut peaks = [0usize; 16];
        let mut n = 0;
        for i in 1..seen.len() - 1 {
            if seen[i] > seen[i - 1] && seen[i] >= seen[i + 1] {
                peaks[n] = i;
                n += 1;
            }
        }
        assert!(n >= 3);
        for w in peaks[..n].windows(2) {
            assert_eq!(w[1] - w[0], 6);
        }
    }

    #[test]
    fn vibrato_keeps_its_speed_in_hz_at_50_frames() {
        let v = Vibrato {
            delay: 0,
            speed: 100, // 10Hz → 50 フレームなら 1周 5フレーム
            depth: 40,
        };
        let mut pc = PitchChannel::with_frame_hz(50);
        assert_eq!(pc.frame_hz(), 50);
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(Some(v), None, None));
        let mut seen = [0i32; 31];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(Some(v), None, None), 50);
            *s = pc.sent;
        }
        let mut peaks = [0usize; 16];
        let mut n = 0;
        for i in 1..seen.len() - 1 {
            if seen[i] > seen[i - 1] && seen[i] >= seen[i + 1] {
                peaks[n] = i;
                n += 1;
            }
        }
        assert!(n >= 3);
        for w in peaks[..n].windows(2) {
            assert_eq!(w[1] - w[0], 5);
        }
        // reset でフレームの速さは変わらない。範囲外の値は既定の 60
        pc.reset();
        assert_eq!(pc.frame_hz(), 50);
        assert_eq!(PitchChannel::with_frame_hz(55).frame_hz(), 60);
    }

    #[test]
    fn vibrato_does_not_run_while_silent() {
        let v = Vibrato {
            delay: 0,
            speed: 50,
            depth: 50,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        for _ in 0..100 {
            pc.tick(&mut synth, 0, false, fx(Some(v), None, None), 60);
        }
        assert_eq!(synth.n, 0);
    }

    #[test]
    fn detune_steps_loop_and_release() {
        let steps = [(0, 2), (-20, 1), (20, 1), (-50, 2)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: Some(1),
            release_at: Some(3),
        };
        assert!(d.is_valid());
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        let mut seen = [0i32; 8];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
            *s = pc.sent / Q8;
        }
        // 0 を2フレーム、その後 -20 と 20 を繰り返す
        assert_eq!(seen, [0, -20, 20, -20, 20, -20, 20, -20]);
        pc.note_off(fx(None, Some(d), None));
        let mut after = [0i32; 4];
        for s in after.iter_mut() {
            pc.tick(&mut synth, 0, false, fx(None, Some(d), None), 60);
            *s = pc.sent / Q8;
        }
        // 余韻の値 -50 に変わり、そのまま止まる
        assert_eq!(after, [-50, -50, -50, -50]);
    }

    #[test]
    fn retrigger_restarts_but_legato_does_not() {
        let steps = [(10, 1), (30, 1)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: None,
            release_at: None,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 10 * Q8);
        pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
        assert_eq!(pc.sent, 30 * Q8);
        pc.note_on(&mut synth, 0, false, fx(None, Some(d), None));
        assert_eq!(pc.sent, 30 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 10 * Q8);
    }

    #[test]
    fn invalid_detune_is_ignored() {
        let d = Detune {
            steps: (&[][..]).into(),
            loop_at: None,
            release_at: None,
        };
        assert!(!d.is_valid());
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert!(!pc.is_running());
        assert_eq!(synth.n, 0);
    }

    #[test]
    fn glide_moves_in_a_straight_line_and_holds() {
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        pc.glide(&mut synth, 0, 400, 4, None);
        assert!(pc.is_running());
        let mut seen = [0i32; 6];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(None, None, None), 60);
            *s = pc.sent / Q8;
        }
        // 4 フレームで 400 セント：100 ずつ、そのあとは保つ
        assert_eq!(seen, [100, 200, 300, 400, 400, 400]);
        assert!(!pc.is_running());
    }

    #[test]
    fn glide_goes_down_and_zero_frames_jumps() {
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        pc.glide(&mut synth, 0, -200, 2, None);
        pc.tick(&mut synth, 0, true, fx(None, None, None), 60);
        assert_eq!(pc.sent, -100 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        assert_eq!(pc.sent, 0);
        pc.glide(&mut synth, 0, 300, 0, None);
        assert_eq!(pc.sent, 300 * Q8);
    }

    #[test]
    fn glide_adds_to_detune_and_resets_on_retrigger() {
        let steps = [(50, 1)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: None,
            release_at: None,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        pc.glide(&mut synth, 0, 100, 1, None);
        pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
        assert_eq!(pc.sent, 150 * Q8);
        // レガートでは保つ。新しい音ではポルタメントの分が消える
        pc.note_on(&mut synth, 0, false, fx(None, Some(d), None));
        assert_eq!(pc.sent, 150 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 50 * Q8);
    }
}
