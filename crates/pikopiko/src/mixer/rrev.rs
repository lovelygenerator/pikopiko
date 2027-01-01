//! 逆再生リバーブ（音の手前に尾が膨らむ効果）のための、先読みの仕組み。
//!
//! ## 何のためにあるか
//!
//! 逆再生リバーブは、音を逆向きにしてリバーブをかけ、もう一度逆向きにして、リバーブの尾を音の
//! 「前」に置く効果（ボーカルや叩く音の直前に膨らむ「スゥッ」という音）。音が鳴る前の音を作るので、
//! 1 サンプルずつ進むエフェクトのチェーンでは作れない。そこで音源の出力を一定の時間
//! （[`RrevBank::delay_frames`]）だけ遅らせ、遅らせた分だけ先に進んだ音を材料にして、音の手前に
//! 膨らみを足す。遅れは [`Synth::latency_frames`](pikopiko_runtime::Synth::latency_frames) で再生側に
//! 知らせるので、再生側は全体を一定の遅れで先に進めて捨てるだけで、音の位置はずれない。
//!
//! ## 守っている約束
//!
//! - **使わなければ何も変わらない**。`#synth va` に `rrev_lead` を書かない（0）曲では、この仕組みは
//!   作られず、音は 1 サンプルも変わらない。`rrev_lead` を書いても `%rrev` を 0 のままなら、音は
//!   遅れを打ち消したあと、書かなかったときと同じ（全部のトラックを同じだけ遅らせるため）。
//! - **鳴らす途中でメモリを確保しない**。遅延線・膨らみの置き場・リバーブの状態は、音源を作るときに
//!   `rrev_lead` の長さで確保する。
//! - 決定的（乱数を使わない。浮動小数点の演算だけ）。
//!
//! ## しくみ
//!
//! 音の頭（ノートオン）を見つけたら、その音のあとの `rrev_len` の長さをトラックの音から録る。
//! 録り終えたら、録った音を逆向きにリバーブへ入れ、入力が終わったあとの尾（残響）を取り出す。
//! 尾を逆向きに読むと、音の頭に向かって大きくなる膨らみになる。リバーブは、尾が録った長さの間に
//! 消える（60dB 下がる）ようにした小さな櫛形フィルターとオールパスで、膨らみごとに状態を持つ。
//!
//! 膨らみを音の手前に置くには、録り終わるまで（音の頭から `rrev_len` 後）待つ必要がある。膨らみは
//! 音の頭の `rrev_len` 前から始まるので、遅れが `rrev_len` の最大値の 2 倍あれば置ける
//! （`rrev_lead` ＝その最大値）。ただし 2 倍では、録り終わりから膨らみを鳴らし始めるまでが 1 フレーム
//! しか空かず、リバーブの計算（録った長さの 2 倍の手数）をその 1 フレームで行うことになり、
//! そのフレームだけ重い（500ms の膨らみで 1 音あたり約 0.25ms。同時に鳴り始めるトラックの数だけ重なる）。
//! そこで遅れを 3 倍（[`LEAD_FACTOR`]）にし、空いた `rrev_lead` 以上のフレームに計算を割り振る
//! （1 フレームに数手。[`Reverb::step`]）。計算の中身と順番は 1 度に行うときと同じなので、音は変わらない。
//!
//! ## 前提と単位
//!
//! - `rrev_lead`・`%rrev_len` の単位はミリ秒。`%rrev_len` は `rrev_lead` を超えると切り詰める。
//! - 1 つのトラックで、音の頭から `rrev_lead` の 2 倍の間に作れる膨らみは [`LIMIT`] 個。音が速くて
//!   満杯のときは、新しい音の膨らみは作らない（音そのものは鳴る）。この数え方は遅れを 3 倍にする前と
//!   同じ（作るかどうかの判断を変えないので、音も変わらない）。膨らみは遅れの間（3 倍）置き場を使うので、
//!   置き場は [`SLOTS`] 個持つ。
//! - 録るのはトラックの音（左右を平均した 1 チャンネル）。膨らみは左右同じ大きさで足す。和音は
//!   音の頭が 1 つなので、まとめて 1 つの膨らみになる。
//! - リバーブの計算は、録り終わってから膨らみを鳴らし始めるまでのフレームに均して行う（鳴らし始めの
//!   フレームまでに必ず終える。間に合わない分は最後のフレームでまとめて行う）。確保はしない。

use crate::mixer::dsp::{Allpass, Comb};
use crate::mixer::m;

/// 1 つのトラックで、音の頭から `rrev_lead` の [`LIMIT_FACTOR`] 倍の間に作れる膨らみの数。
const LIMIT: usize = 3;

/// [`LIMIT`] を数える間（`rrev_lead` の何倍か）。遅れを 3 倍にする前の、膨らみが置き場を使う間と同じ。
const LIMIT_FACTOR: usize = 2;

/// 1 つのトラックの膨らみの置き場の数。膨らみは音の頭から遅れ（`rrev_lead` の 3 倍）の間置き場を使い、
/// 2 倍の間に [`LIMIT`] 個までなので、同時に使うのは多くても `LIMIT` の 2 倍。
const SLOTS: usize = LIMIT * 2;

/// 遅れを `rrev_lead` の何倍にするか（録る長さ ＋ リバーブを計算する間 ＋ 膨らみの長さ）。
/// 2 倍でも膨らみは置けるが、計算を割り振る間がなくなる（モジュールの説明）。
const LEAD_FACTOR: usize = 3;

/// `rrev_lead` の上限（ミリ秒）。遅れと確保するメモリがこれに比例する。
pub(crate) const MAX_LEAD_MS: u32 = 500;

/// 櫛形フィルターの遅れ（44.1kHz のときのサンプル数。互いに素に近い値にして共鳴をばらす）。
const COMB_BASE: [usize; 4] = [1116, 1188, 1277, 1356];
/// オールパスの遅れ（同上）。
const ALLPASS_BASE: [usize; 2] = [556, 441];
/// 櫛形フィルターの合計を、1 本あたりの大きさに戻す係数。
const COMB_MIX: f32 = 0.25;

/// トラックが送る 1 フレーム分の値（左・右・リバーブ・ディレイ・コーラスへの送り）。
pub(crate) type Frame = [f32; 5];

/// 録っている途中、または再生を待っている膨らみ 1 つ。
#[derive(Clone, Copy, PartialEq)]
enum State {
    /// 空き。
    Idle,
    /// 音の頭から `got` フレーム録った（`len` フレームで録り終わる）。`start` は音の頭の時刻。
    Capturing { start: u64, got: usize, len: usize },
    /// 録り終わって、膨らみを計算している（[`Slot::reverb`] が途中の状態を持つ）。
    Computing { start: u64, len: usize },
    /// 膨らみを計算し終えた。`start` は音の頭の時刻。
    Playing { start: u64, len: usize },
}

impl State {
    /// 使っている置き場の、音の頭の時刻。空きなら `None`。
    fn start(self) -> Option<u64> {
        match self {
            State::Idle => None,
            State::Capturing { start, .. }
            | State::Computing { start, .. }
            | State::Playing { start, .. } => Some(start),
        }
    }
}

struct Slot {
    state: State,
    /// 録った音、計算し終わったら膨らみ（添字 0 が音の頭の直前）。長さは `lead` フレーム。
    buf: Vec<f32>,
    gain: f32,
    /// 膨らみを計算するリバーブ（膨らみごとに持つので、同時に録り終えた膨らみも並べて計算できる）。
    reverb: Reverb,
}

/// トラック 1 つ分の遅延線と膨らみの置き場。
struct Track {
    line: Vec<Frame>,
    pos: usize,
    slots: [Slot; SLOTS],
}

impl Track {
    /// 時刻 `t` の音の頭で、長さ `len` フレームの膨らみを録り始める。音の頭から `rrev_lead`（`lead`）の
    /// [`LIMIT_FACTOR`] 倍の間に [`LIMIT`] 個作っていれば作らない（音そのものは鳴る）。
    fn begin(&mut self, t: u64, len: usize, gain: f32, lead: usize) {
        let window = (lead * LIMIT_FACTOR) as u64;
        let recent = self
            .slots
            .iter()
            .filter(|s| s.state.start().is_some_and(|start| t - start <= window))
            .count();
        let free = self.slots.iter_mut().find(|s| s.state == State::Idle);
        debug_assert!(recent >= LIMIT || free.is_some(), "置き場が足りない");
        if let Some(s) = free.filter(|_| recent < LIMIT) {
            s.state = State::Capturing {
                start: t,
                got: 0,
                len,
            };
            s.gain = gain;
        }
    }
}

impl Slot {
    /// 時刻 `t` の 1 フレーム分進め、このフレームに足す膨らみの値を返す。録る（`mono` はトラックの音）→
    /// 計算する（膨らみを鳴らし始めるフレームまでの残りに均す）→ 鳴らす（膨らみは音の頭の `len` 前
    /// ＋ 遅れ `delay` の位置から、音の頭 ＋ 遅れまで）の順に移る。
    fn advance(&mut self, t: u64, mono: f32, delay: usize, sr: f32) -> f32 {
        if let State::Capturing { start, got, len } = self.state {
            self.buf[got] = mono;
            self.state = if got + 1 == len {
                self.reverb.start(len, sr);
                State::Computing { start, len }
            } else {
                State::Capturing {
                    start,
                    got: got + 1,
                    len,
                }
            };
        }
        if let State::Computing { start, len } = self.state {
            let steps = steps_now(self.reverb.remaining(), start + (delay - len) as u64, t);
            if self.reverb.step(&mut self.buf, steps) {
                self.state = State::Playing { start, len };
            }
        }
        if let State::Playing { start, len } = self.state {
            // 鳴らす位置（添字 0 が音の頭の直前）。音の頭 ＋ 遅れを過ぎたら空ける
            let u = (start + delay as u64) as i64 - 1 - t as i64;
            if u < 0 {
                self.state = State::Idle;
            } else if (u as usize) < len {
                return self.buf[u as usize] * self.gain;
            }
        }
        0.0
    }
}

/// 膨らみを作るための小さなリバーブ。録った音を逆向きに入れ、尾を取り出す計算を、[`step`](Self::step)
/// で少しずつ進める（何回に分けても、1 度に行うときと同じ値になる）。櫛形フィルターとオールパスは、センドの
/// リバーブと同じ部品（[`Comb`]・[`Allpass`]。櫛形フィルターは高音を落とさない形）。
struct Reverb {
    /// 櫛形フィルター（高音は落とさない。帰還量は [`start`](Self::start) で長さから決める）。
    combs: [Comb; 4],
    allpass: [Allpass; 2],
    fb: [f32; 4],
    /// 進めた手数（`0..len * 2`）。
    j: usize,
    /// 録った長さ（フレーム）。
    len: usize,
}

impl Reverb {
    fn new(sample_rate: u32) -> Self {
        let scale = |n: usize| ((n as u64 * sample_rate as u64).div_ceil(44_100) as usize).max(1);
        Reverb {
            combs: COMB_BASE.map(|n| Comb::new(scale(n))),
            allpass: ALLPASS_BASE.map(|n| Allpass::new(scale(n))),
            fb: [0.0; 4],
            j: 0,
            len: 0,
        }
    }

    /// 長さ `len` フレームの録音の計算を始める（状態を空にする）。尾が `len` フレームの間に 60dB
    /// 下がるよう、櫛形フィルターの帰還量を決める。
    fn start(&mut self, len: usize, sample_rate: f32) {
        for c in &mut self.combs {
            c.clear();
        }
        for a in &mut self.allpass {
            a.line.clear();
        }
        let rt60 = (len as f32 / sample_rate).max(1e-3);
        for (g, c) in self.fb.iter_mut().zip(&self.combs) {
            let secs = c.line.len() as f32 / sample_rate;
            *g = m::powf(10.0, -3.0 * secs / rt60);
        }
        self.j = 0;
        self.len = len;
    }

    /// 残りの手数。
    fn remaining(&self) -> usize {
        self.len * 2 - self.j
    }

    /// 計算を最大 `steps` 手進める。`buf[..len]` の音を逆向きに入れ、入力が終わったあとの尾の
    /// `len` フレームを `buf[..len]` に書き戻す（先頭が音の頭の直前、進むほど遠ざかる）。
    /// 書き込みは読み終わったあとに始まるので、同じ置き場を使える。終わったら `true`。
    fn step(&mut self, buf: &mut [f32], steps: usize) -> bool {
        let len = self.len;
        let end = (self.j + steps).min(len * 2);
        for j in self.j..end {
            let x = if j < len { buf[len - 1 - j] } else { 0.0 };
            let mut acc = 0.0f32;
            for (c, &fb) in self.combs.iter_mut().zip(&self.fb) {
                acc += c.process_plain(x, fb);
            }
            let mut y = acc * COMB_MIX;
            for a in &mut self.allpass {
                y = a.process(y);
            }
            if j >= len {
                buf[j - len] = y;
            }
        }
        self.j = end;
        self.j == len * 2
    }
}

/// 時刻 `t` のフレームで進めるリバーブの手数。残りの `remaining` 手を、膨らみを鳴らし始める
/// フレーム `play` まで（`play` を含む）の残りのフレームに均す。`play` 以降は残りを全部。
fn steps_now(remaining: usize, play: u64, t: u64) -> usize {
    remaining.div_ceil(play.saturating_sub(t) as usize + 1)
}

/// 逆再生リバーブの先読み一式（全トラック分）。音源が持つ。
pub(crate) struct RrevBank {
    sample_rate: f32,
    /// 録る長さ・膨らみの長さの最大（フレーム）。
    lead: usize,
    /// 全体を遅らせるフレーム数（`lead` の [`LEAD_FACTOR`] 倍）。
    delay: usize,
    tracks: Vec<Track>,
    /// ショットなど、トラックの外から足す音の遅延線。
    input: Vec<[f32; 2]>,
    input_pos: usize,
    /// 今のフレームの時刻（音源を作ってから、または [`reset`](Self::reset) してからのフレーム数）。
    t: u64,
}

impl RrevBank {
    /// `lead_ms` ミリ秒（[`MAX_LEAD_MS`] まで）の先読みで、`tracks` 個のトラック分を作る。
    /// `lead_ms` が 0 なら `None`（何も変えない）。メモリはここで確保する。
    pub(crate) fn new(lead_ms: u32, sample_rate: u32, tracks: usize) -> Option<Self> {
        if lead_ms == 0 {
            return None;
        }
        let lead = ((lead_ms.min(MAX_LEAD_MS) as u64 * sample_rate as u64) / 1000).max(1) as usize;
        let delay = lead * LEAD_FACTOR;
        let new_track = || Track {
            line: vec![[0.0; 5]; delay],
            pos: 0,
            slots: std::array::from_fn(|_| Slot {
                state: State::Idle,
                buf: vec![0.0; lead],
                gain: 0.0,
                reverb: Reverb::new(sample_rate),
            }),
        };
        Some(RrevBank {
            sample_rate: sample_rate as f32,
            lead,
            delay,
            tracks: (0..tracks).map(|_| new_track()).collect(),
            input: vec![[0.0; 2]; delay],
            input_pos: 0,
            t: 0,
        })
    }

    /// 全体を遅らせるフレーム数（`Synth::latency_frames` に足す）。
    pub(crate) fn delay_frames(&self) -> u32 {
        self.delay as u32
    }

    /// 鳴らす前の状態に戻す（遅延線と膨らみを空にする）。
    pub(crate) fn reset(&mut self) {
        for t in &mut self.tracks {
            t.line.fill([0.0; 5]);
            t.pos = 0;
            for s in &mut t.slots {
                s.state = State::Idle;
            }
        }
        self.input.fill([0.0; 2]);
        self.input_pos = 0;
        self.t = 0;
    }

    /// 鳴らし始めから、計算を割り振るために増やした遅れ（`rrev_lead` の 1 倍）の間か。この間は
    /// 後段（センド・マスターのエフェクト・リミッター）を進めない（[`TrackMixer`](super::track::TrackMixer) が見る）。
    ///
    /// 後段には遅れたトラックの音が入るので、遅れを増やすと、後段の揺れ（リバーブの変調など）と音の
    /// 位置の関係がずれ、音がサンプル単位で変わる。増やした分だけ後段を止めておけば、後段は遅れを 2 倍に
    /// していたときと同じ音を同じ時刻に受け取る（この間の後段の入力は遅延線の頭の無音だけなので、
    /// 捨てても何も失わない。再生側は遅れの分を先に進めて捨てる）。
    pub(crate) fn holds_back(&self) -> bool {
        self.t < (self.delay - self.lead * LIMIT_FACTOR) as u64
    }

    /// 1 フレーム進める。すべてのトラックを処理し終えたあとに 1 度呼ぶ。
    pub(crate) fn tick(&mut self) {
        self.t += 1;
    }

    /// トラック `i` の 1 フレームを通す。遅らせた値を返し、`amount`（0〜1）が正なら音の手前の
    /// 膨らみを左右に足す。`onset` は、このフレームがトラックの音の頭なら `true`。`len_ms` は膨らみの長さ。
    pub(crate) fn track(
        &mut self,
        i: usize,
        frame: Frame,
        onset: bool,
        amount: f32,
        len_ms: f32,
    ) -> Frame {
        let t = self.t;
        let (lead, delay, sr) = (self.lead, self.delay, self.sample_rate);
        let Some(tr) = self.tracks.get_mut(i) else {
            return frame;
        };
        let mono = (frame[0] + frame[1]) * 0.5;
        if amount > 0.0 && onset {
            tr.begin(
                t,
                ((len_ms * 0.001 * sr) as usize).clamp(1, lead),
                amount,
                lead,
            );
        }
        let swell: f32 = tr
            .slots
            .iter_mut()
            .map(|s| s.advance(t, mono, delay, sr))
            .sum();
        let out = tr.line[tr.pos];
        tr.line[tr.pos] = frame;
        tr.pos += 1;
        if tr.pos == delay {
            tr.pos = 0;
        }
        [out[0] + swell, out[1] + swell, out[2], out[3], out[4]]
    }

    /// トラックの外から足す音（ショット）を、トラックと同じだけ遅らせる。
    pub(crate) fn input(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let out = self.input[self.input_pos];
        self.input[self.input_pos] = frame;
        self.input_pos += 1;
        if self.input_pos == self.delay {
            self.input_pos = 0;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 録った音（決まった並びの値）を `len` フレーム分作る。
    fn recording(len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| ((i * 7919 % 101) as f32 / 50.0 - 1.0) * 0.5)
            .collect()
    }

    /// リバーブの計算を何手ずつに分けても、1 度に行うときとサンプル単位で同じ膨らみになる。
    #[test]
    fn spreading_the_reverb_keeps_every_sample() {
        let (sr, len) = (48_000, 4_800);
        let mut whole = recording(len);
        let mut r = Reverb::new(sr);
        r.start(len, sr as f32);
        assert!(r.step(&mut whole, usize::MAX));
        for steps in [1, 2, 7, 1000] {
            let mut parts = recording(len);
            r.start(len, sr as f32);
            while !r.step(&mut parts, steps) {}
            assert_eq!(parts, whole, "{steps} 手ずつ");
        }
    }

    /// 遅れが `rrev_lead` の 3 倍なので、`rrev_len` が `rrev_lead` と同じでも、1 フレームの手数は
    /// 2 手以下で、鳴らし始めのフレームまでに計算を終える。
    #[test]
    fn steps_per_frame_stay_small() {
        let lead = 4_800u64;
        let delay = lead * LEAD_FACTOR as u64;
        let len = lead;
        let play = delay - len;
        let mut remaining = (len * 2) as usize;
        let mut most = 0;
        // 録り終えたフレーム（`len - 1`）から、鳴らし始めのフレームまで
        for t in len - 1..=play {
            let steps = steps_now(remaining, play, t);
            most = most.max(steps);
            remaining -= steps.min(remaining);
        }
        assert_eq!(remaining, 0);
        assert!(most <= 2, "{most}");
        // 締め切りを過ぎたら残りを全部
        assert_eq!(steps_now(10, 5, 9), 10);
    }
}
