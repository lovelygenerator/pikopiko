//! リバーブ（センド。`%rev` で送り、`%rev_size`・`%rev_damp`・`%rev_pre`）とシマー（`%shimmer`）。
//!
//! 合成の部品 [`Reverb`]（Freeverb 型。ルームとプレート）、ホールの [`Hall`]（`hall.rs`）と [`Shimmer`]（1 オクターブ上へずらすピッチシフター）、
//! センドのバスに入れる [`ReverbFx`] を置く。シマーは残響をずらしてリバーブに戻す帰還なので、
//! リバーブと同じエフェクトの中に持つ（外に分けると 1 サンプルの帰還を外でつなぐことになる）。

use crate::mixer::dsp::{DelayLine, Svf};
use crate::mixer::fx::send::hall::Hall;
use crate::mixer::fx::send::tail::{Tail, TailWatch};
use crate::mixer::fx::send::{SendCtx, SendFx};
use crate::mixer::fx::Params;
use crate::mixer::m;
use crate::mixer::param;

/// シマーで戻す量の倍率（`shimmer` 100 のとき）。リバーブの櫛形フィルターは、帰還量 fb のとき
/// 音の力を 1/(1-fb²) 倍にするので、`√(1-fb²)` を掛けて、残響の長さ（`rev_size`）によらず
/// 1 回りで増えすぎないようにする（増えると自己発振して鳴りやまない。`tests/integration/effects.rs` が見張る）。
const SHIMMER_GAIN: f32 = 8.0;

/// Freeverb のくし形フィルター。
struct Comb {
    line: DelayLine,
    store: f32,
}

impl Comb {
    fn process(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let n = self.line.len();
        let out = self.line.tap(n - 1);
        self.store = out * (1.0 - damp) + self.store * damp;
        self.line.push(x + self.store * feedback);
        out
    }
}

/// Freeverb のオールパスフィルター。
struct Allpass {
    line: DelayLine,
}

impl Allpass {
    fn process(&mut self, x: f32) -> f32 {
        let n = self.line.len();
        let buf = self.line.tap(n - 1);
        self.line.push(x + buf * 0.5);
        buf - x
    }
}

/// リバーブの響きの作り（櫛形フィルターとオールパスの遅れ。44.1kHz のときのサンプル数）。
struct Tuning {
    combs: [usize; 8],
    allpasses: &'static [usize],
}

/// ルーム（Freeverb の元の値）。
const ROOM: Tuning = Tuning {
    combs: [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617],
    allpasses: &[556, 441, 341, 225],
};

/// プレート：遅れが短く密で、オールパスが多い（広がりのない、きらめく響き）。
const PLATE: Tuning = Tuning {
    combs: [601, 677, 739, 811, 877, 941, 1009, 1087],
    allpasses: &[556, 441, 341, 225, 151, 89],
};
/// 櫛形フィルターの最も長い遅れ(44.1kHz のときのサンプル数、左右の広がりを含む)。余韻の見積もりに使う。
pub const REVERB_LONGEST_COMB: usize = 1617 + STEREO_SPREAD;

/// `size`(0〜1)のときの櫛形フィルターの帰還量。
pub fn reverb_feedback(size: f32) -> f32 {
    0.7 + 0.28 * size
}
const STEREO_SPREAD: usize = 23;

/// Freeverb 型のステレオリバーブ。
pub struct Reverb {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
}

impl Reverb {
    pub fn new(sample_rate: u32) -> Self {
        Self::with_tuning(sample_rate, &ROOM)
    }

    fn with_tuning(sample_rate: u32, tuning: &Tuning) -> Self {
        let scale = sample_rate as f32 / 44100.0;
        let make = |spread: usize| {
            let combs = tuning
                .combs
                .iter()
                .map(|&t| Comb {
                    line: DelayLine::new(((t + spread) as f32 * scale) as usize),
                    store: 0.0,
                })
                .collect();
            let aps = tuning
                .allpasses
                .iter()
                .map(|&t| Allpass {
                    line: DelayLine::new(((t + spread) as f32 * scale) as usize),
                })
                .collect();
            (combs, aps)
        };
        let (cl, al) = make(0);
        let (cr, ar) = make(STEREO_SPREAD);
        Reverb {
            combs: [cl, cr],
            allpasses: [al, ar],
        }
    }

    /// `size` は 0〜1(残響の長さ)。
    /// `damp` は 0〜1(残響の高音の減り方。大きいほど早く暗くなる)。
    pub fn process(&mut self, input: f32, size: f32, damp: f32) -> [f32; 2] {
        let feedback = reverb_feedback(size);
        let x = input * 0.015;
        let mut out = [0.0; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let mut acc = 0.0;
            for c in &mut self.combs[side] {
                acc += c.process(x, feedback, damp);
            }
            for a in &mut self.allpasses[side] {
                acc = a.process(acc);
            }
            *o = acc;
        }
        out
    }

    /// 状態の数値（くし形・オールパスの遅延線と、くし形の高音を落とす状態）を、尾の見張りに渡す。
    fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        for side in 0..2 {
            for c in &self.combs[side] {
                f(c.line.raw());
                f(&[c.store]);
            }
            for a in &self.allpasses[side] {
                f(a.line.raw());
            }
        }
    }

    pub fn clear(&mut self) {
        for side in 0..2 {
            for c in &mut self.combs[side] {
                c.line.clear();
                c.store = 0.0;
            }
            for a in &mut self.allpasses[side] {
                a.line.clear();
            }
        }
    }
}

/// シマー用のピッチシフター。入った音を 1 オクターブ上にずらして返す。
///
/// 2 つの読み出し位置を、書き込みの 2 倍の速さで窓の中を動かし（遅れが 1 サンプルずつ縮む）、
/// 三角形の窓で重ねてつなぎ目を消す（位置が飛ぶところで音量が 0 になる）。四則演算だけで、
/// どの環境でも同じ値になる。ずらした音は低音と高音を削ってから返す（何度も戻すうちに
/// 低音が濁らず、高音は少しずつ消えていく）。
pub struct Shimmer {
    line: DelayLine,
    /// 窓の長さ（サンプル）。
    window: f32,
    phase: f32,
    hp: Svf,
    lp: Svf,
}

impl Shimmer {
    /// 窓の長さ（秒）。長いほど滑らかだが、ずれた音が遅れて出る。
    const WINDOW_SECS: f32 = 0.06;

    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1) as f32;
        let window = Self::WINDOW_SECS * sr;
        let mut hp = Svf::default();
        hp.set(300.0, 1.4, sr);
        let mut lp = Svf::default();
        lp.set(7000.0, 1.4, sr);
        Shimmer {
            line: DelayLine::new(window as usize + 4),
            window,
            phase: 0.0,
            hp,
            lp,
        }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        self.line.push(x);
        let w = self.window;
        let tri = |p: f32| 1.0 - (2.0 * p - 1.0).abs();
        let p1 = self.phase;
        let p2 = if p1 >= 0.5 { p1 - 0.5 } else { p1 + 0.5 };
        let y = self.line.tap_frac((1.0 - p1) * w) * tri(p1)
            + self.line.tap_frac((1.0 - p2) * w) * tri(p2);
        self.phase += 1.0 / w;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        let y = self.hp.process(y).hp;
        self.lp.process(y).lp
    }

    fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        f(self.line.raw());
        f(&[self.hp.max_abs(), self.lp.max_abs()]);
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.phase = 0.0;
        self.hp.clear();
        self.lp.clear();
    }

    /// 尾を 0 にする。窓の位相は止めない（尾を 0 にしたあとに音が来ても、尾を続けていた場合と
    /// 同じ位相でずれた音が出る）。
    fn flush(&mut self) {
        self.line.clear();
        self.hp.clear();
        self.lp.clear();
    }
}

/// ゲートリバーブのゲート。送られた音が途切れてから `hold` サンプルのあいだ開き、あとは短く閉じる。
struct Gate {
    hold_left: u32,
    gain: f32,
}

impl Gate {
    /// 送られた音の大きさがこれを超えたら、開き直す。
    const THRESHOLD: f32 = 0.001;
    /// 閉じる・開くのなめらかさ（秒）。
    const SLEW_SECS: f32 = 0.005;

    fn process(&mut self, input: f32, hold: u32, sample_rate: f32) -> f32 {
        if input.abs() > Self::THRESHOLD {
            self.hold_left = hold;
        }
        let target = if self.hold_left > 0 {
            self.hold_left -= 1;
            1.0
        } else {
            0.0
        };
        self.gain += (target - self.gain) / (Self::SLEW_SECS * sample_rate).max(1.0);
        self.gain
    }

    fn clear(&mut self) {
        self.hold_left = 0;
        self.gain = 0.0;
    }
}

/// リバースリバーブの前段。送られた音を区間（`len` サンプル）ごとにためて、次の区間のあいだ逆向きに
/// 流す。逆向きの音は、鳴り終わりに向かって大きくなる（リバースの響き）。つなぎ目は短くならす。
/// 音は 1 区間ぶん遅れて出る。区間の長さは区間の頭で決め直す。
struct Reverse {
    write: Vec<f32>,
    read: Vec<f32>,
    pos: usize,
    len: usize,
}

impl Reverse {
    fn new(sample_rate: u32) -> Self {
        // 最長 1 秒
        let cap = sample_rate as usize + 1;
        Reverse {
            write: vec![0.0; cap],
            read: vec![0.0; cap],
            pos: 0,
            len: 1,
        }
    }

    fn process(&mut self, x: f32, want_len: usize) -> f32 {
        if self.pos == 0 {
            self.len = want_len.clamp(1, self.write.len());
        }
        let len = self.len;
        self.write[self.pos] = x;
        let fade = (len / 8).clamp(1, 480);
        let edge = self.pos.min(len - 1 - self.pos).min(fade);
        let out = self.read[len - 1 - self.pos] * edge as f32 / fade as f32;
        self.pos += 1;
        if self.pos >= len {
            self.pos = 0;
            core::mem::swap(&mut self.write, &mut self.read);
        }
        out
    }

    fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        f(&self.write);
        f(&self.read);
    }

    fn clear(&mut self) {
        self.zero();
        self.pos = 0;
    }

    /// ためた音だけを消す。区間の位置は残す（入力に関係なく進む状態なので、戻すと区間の切れ目がずれる）。
    fn zero(&mut self) {
        self.write.fill(0.0);
        self.read.fill(0.0);
    }
}

/// センドのバスに入れるリバーブ（プリディレイとシマーを含む）。
pub(crate) struct ReverbFx {
    /// 前の Freeverb 型のルーム（`rev_type` 5）。
    reverb: Reverb,
    /// 前の Freeverb 型のプレート（`rev_type` 6）。
    plate: Reverb,
    /// ホール（`rev_type` 4）の響き。
    hall: Hall,
    /// ルーム（`rev_type` 0。ゲート 2・リバース 3 もこの響き）とプレート（1）。ホールと同じ FDN。
    room: Hall,
    plate_fdn: Hall,
    /// 曲の頭（`clear`）からのサンプル数。ホールのゆらぎの位置で、無音で飛ばすあいだも進める。
    t: u64,
    gate: Gate,
    reverse: Reverse,
    /// リバーブの前の遅れ（プリディレイ、最大 200ms）。
    pre: DelayLine,
    shimmer: Shimmer,
    /// シマーを一度でも使ったか（使う前は計算を省き、音を 1 サンプルも変えない）。
    shim_active: bool,
    /// 前のサンプルでずらした残響（次のサンプルでリバーブに戻す）。
    shim_fb: f32,
    /// 残響の低域（左右）を取り出す一次ローパスの状態（`rev_low`）。
    low: [f32; 2],
    /// `clear` のあとに、一度でも 0 以外の音が入ったか。入るまでは遅延線も状態もすべて 0 なので、
    /// 入力に関係なく動く状態（リバース・シマー）を使っていなければ、処理を飛ばして無音を返す。
    active: bool,
    /// 入力が止まったあと、尾が聞こえないほど小さくなったかの見張り。
    watch: TailWatch,
}

impl Tail for ReverbFx {
    fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        self.reverb.regions(f);
        self.plate.regions(f);
        self.hall.regions(f);
        self.room.regions(f);
        self.plate_fdn.regions(f);
        self.reverse.regions(f);
        f(self.pre.raw());
        self.shimmer.regions(f);
        f(&[self.shim_fb, self.low[0], self.low[1], self.gate.gain]);
    }
}

impl ReverbFx {
    /// テスト用：飛ばす側（一度も音が入っていない、または尾を 0 にした状態）か。
    #[cfg(test)]
    pub(crate) fn is_idle(&self) -> bool {
        !self.active
    }

    /// テスト用：尾を 0 にしない側にする。
    #[cfg(test)]
    pub(crate) fn disable_tail_flush(&mut self) {
        self.watch.disable();
    }

    /// テスト用：飛ばさずに毎回処理する側にする。
    #[cfg(test)]
    pub(crate) fn force_active(&mut self) {
        self.active = true;
    }

    pub(crate) fn new(sample_rate: u32) -> Self {
        ReverbFx {
            reverb: Reverb::new(sample_rate),
            plate: Reverb::with_tuning(sample_rate, &PLATE),
            hall: Hall::new(sample_rate),
            room: Hall::with_space(sample_rate, super::hall::ROOM_SPACE),
            plate_fdn: Hall::with_space(sample_rate, super::hall::PLATE_SPACE),
            t: 0,
            gate: Gate {
                hold_left: 0,
                gain: 0.0,
            },
            reverse: Reverse::new(sample_rate),
            // 最大 200ms
            pre: DelayLine::new(sample_rate as usize / 5 + 2),
            shimmer: Shimmer::new(sample_rate),
            shim_active: false,
            shim_fb: 0.0,
            low: [0.0; 2],
            active: false,
            watch: TailWatch::default(),
        }
    }

    /// 尾が聞こえないほど小さくなったとき：中身を 0 にして、飛ばす側へ戻す。リバースの区間の位置は
    /// 入力に関係なく進む状態なので残す（`clear` との違い）。
    fn flush_tail(&mut self, shimmer_on: bool) {
        self.reverb.clear();
        self.plate.clear();
        self.hall.clear();
        self.room.clear();
        self.plate_fdn.clear();
        self.gate.clear();
        self.reverse.zero();
        self.pre.clear();
        // シマーを使っているあいだは、窓の位相を進め続ける（`shim_active` を保つ）。
        // 位相が止まると、尾を続けた場合と音が来たときの位相が食い違う
        self.shimmer.flush();
        if !shimmer_on {
            self.shim_active = false;
        }
        self.shim_fb = 0.0;
        self.low = [0.0; 2];
        self.active = false;
    }

    /// 1 サンプルの処理本体（尾の見張りは [`SendFx::process`] が行う）。
    fn step(&mut self, p: &Params<'_>, input: f32, ctx: &SendCtx) -> [f32; 2] {
        let kind = p.get_hi(param::REV_TYPE) as u32;
        let t = self.t;
        self.t = self.t.wrapping_add(1);
        if input != 0.0 {
            self.active = true;
        } else if !self.active && kind != 3 && !self.shim_active && p.get(param::SHIMMER) <= 0.0 {
            // まだ一度も音が入っていない：状態はすべて 0 で、1 サンプル処理しても 0 のまま
            return [0.0, 0.0];
        }
        let len = (p.get_hi(param::REV_LEN) / 100.0 * ctx.sample_rate) as usize;
        let mut rev_in = input;
        // リバース：送られた音を区間ごとに逆向きにしてからリバーブへ入れる
        if kind == 3 {
            rev_in = self.reverse.process(rev_in, len);
        }
        // シマー：前のサンプルでずらした残響をリバーブに戻す
        let shimmer = p.get(param::SHIMMER) / 100.0;
        if shimmer > 0.0 {
            self.shim_active = true;
        }
        if self.shim_active {
            let fb = reverb_feedback(p.get(param::REV_SIZE) / 100.0);
            let g = shimmer * SHIMMER_GAIN * (1.0 - fb * fb).sqrt();
            // 戻す音が大きくなりすぎたときだけ丸める（小さい音はほぼそのまま）
            rev_in += m::tanh(self.shim_fb * g);
        }
        let pre = p.get(param::REV_PRE);
        if pre > 0.0 {
            self.pre.push(rev_in);
            rev_in = self.pre.tap((pre / 1000.0 * ctx.sample_rate) as usize);
        }
        let (size, damp) = (
            p.get(param::REV_SIZE) / 100.0,
            p.get(param::REV_DAMP) / 100.0,
        );
        let mut rv = match kind {
            1 => self.plate_fdn.process(rev_in, size, damp, t),
            4 => self.hall.process(rev_in, size, damp, t),
            5 => self.reverb.process(rev_in, size, damp),
            6 => self.plate.process(rev_in, size, damp),
            _ => self.room.process(rev_in, size, damp, t),
        };
        // ゲート：送られた音が途切れてから `rev_len`（10ms 単位）だけ響かせて、ぶつっと切る
        if kind == 2 {
            let g = self.gate.process(input, len as u32, ctx.sample_rate);
            rv = [rv[0] * g, rv[1] * g];
        }
        if self.shim_active {
            let scale = match kind {
                1 => self.plate_fdn.shimmer_scale(),
                4..=6 => 1.0,
                _ => self.room.shimmer_scale(),
            };
            self.shim_fb = self.shimmer.process((rv[0] + rv[1]) * 0.5 * scale);
        }
        // 低域の持ち上げ：残響の 250Hz 以下を取り出して足す（`rev_low` 100 で低域が約 +10dB）
        let low = p.get(param::REV_LOW) / 100.0;
        if low > 0.0 {
            let a = (core::f32::consts::TAU * 250.0 / ctx.sample_rate).min(0.5);
            let mut out = rv;
            for (side, o) in out.iter_mut().enumerate() {
                self.low[side] += a * (*o - self.low[side]);
                *o += low * 2.0 * self.low[side];
            }
            return out;
        }
        rv
    }
}

impl SendFx for ReverbFx {
    fn process(&mut self, p: &Params<'_>, input: f32, ctx: &SendCtx) -> [f32; 2] {
        let out = self.step(p, input, ctx);
        // シマーも戻す音は 1 回りで増えない利得にしてある（`SHIMMER_GAIN`）ので、尾が敷居値を
        // 切れば 0 にしてよい（切らずにいると非正規化数の底で止まって重くなる）
        if input != 0.0 || !self.active {
            self.watch.reset();
            return out;
        }
        let mut watch = core::mem::take(&mut self.watch);
        let flush = watch.tick(&*self, ctx.sample_rate);
        self.watch = watch;
        if flush {
            self.flush_tail(p.get(param::SHIMMER) > 0.0);
        }
        out
    }

    fn clear(&mut self) {
        self.watch.reset();
        self.reverb.clear();
        self.plate.clear();
        self.hall.clear();
        self.room.clear();
        self.plate_fdn.clear();
        self.t = 0;
        self.gate.clear();
        self.reverse.clear();
        self.pre.clear();
        self.shimmer.clear();
        self.shim_active = false;
        self.shim_fb = 0.0;
        self.low = [0.0; 2];
        self.active = false;
    }
}
