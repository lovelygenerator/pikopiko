//! マスターのリミッター（先読みつき）。音源全体の音が上限（0.95）を超えないよう、ピークの少し前から
//! なめらかにゲインを下げ、ゆっくり戻す。
//!
//! 合成の部品 [`Limiter`] と、チェーンに入れるエフェクト [`LimiterFx`] を置く。パラメータは持たず、
//! いつもかかる。マスターのチェーン（[`FxChain::master`](super::FxChain::master)）の最後に置き、
//! その前で音量が上がっても（重低音・サチュレーション・ショットの音）割れないようにする。
//!
//! # 先読みの仕組み（遅れ [`LOOKAHEAD_SECS`]）
//!
//! 入ってきた音を遅延線に通し、遅れて出す。ピークがいつ出口に着くかは分かっているので、その手前から
//! ゲインを下げ始められる。
//!
//! 1. 入ってきたサンプルごとに「上限に収めるのに必要なゲイン」`g`（収まっていれば 1）を求める。
//! 2. 直近 `L + 1` 個（`L` = 遅れのサンプル数）の `g` の最小値を取る（このあとの `L` サンプルの
//!    ピークに備えて、早めに下げておくため）。
//! 3. 最小値へは瞬時に下げ、戻るときは 80ms でゆっくり戻す（`env`）。
//! 4. `env` を直近 `L` 個の平均にして（箱形のなめらかさ）、遅れて出る音にかける。
//!
//! 2 の窓を `L + 1` にすると、出口に着く音のゲインは、その音に必要なゲイン以下になる（平均に入る
//! どの `env` も、窓がその音を含むため）。つまり先読みの範囲に収まるピークは上限を超えない。
//! 保険として最後に ±1 に収める。トゥルーピーク（サンプルの間の山）は見ない。
//!
//! 遅れは [`lookahead_frames`] で分かる。音源（`VaSynth`）は `Synth::latency_frames` で
//! 再生側に知らせ、再生側が先に進めて捨てることで打ち消す。

use crate::synth::va::dsp::coef;
use crate::synth::va::fx::{Effect, Params};

/// 先読みの長さ（秒）。長いほど滑らかに下げられるが、遅れが増える。
pub(crate) const LOOKAHEAD_SECS: f32 = 0.002;

/// 上限（これを超えないよう下げる）。
const CEILING: f32 = 0.95;

/// サンプルレートに対する先読みのサンプル数（1 以上）。
pub(crate) fn lookahead_frames(sample_rate: u32) -> usize {
    ((LOOKAHEAD_SECS * sample_rate as f32).ceil() as usize).max(1)
}

/// マスターのリミッター。ピークが `CEILING` を超えないよう、先読みしてなめらかに下げる。
pub struct Limiter {
    /// 遅れのサンプル数 `L`。
    look: usize,
    /// 遅れて出す音の遅延線（長さ `L`）。
    delay: Vec<[f32; 2]>,
    /// 直近 `L + 1` 個の `g` の最小値を求める単調な待ち行列（値は先頭から後ろへ増える）。
    /// 長さ `L + 1` の輪で、窓に残る候補だけを持つ（毎サンプルの最小値の探索を、定数時間にする）。
    min_val: Vec<f32>,
    /// `min_val` の各候補が入ってきたサンプルの通し番号。
    min_at: Vec<u64>,
    /// 待ち行列の先頭の位置と、候補の数。
    min_head: usize,
    min_len: usize,
    /// 入ってきたサンプルの通し番号（`clear` で 0 に戻る）。
    count: u64,
    /// 最小値を戻りの速さで追いかけた値 `env` の履歴（長さ `L`）。
    env_hist: Vec<f32>,
    /// 書き込む位置（遅延線と `env` の履歴で共通の進み方。長さが違うので別々に剰余を取る）。
    pos: usize,
    /// 今の `env`。
    env: f32,
    release: f32,
}

impl Limiter {
    pub fn new(sample_rate: u32) -> Self {
        let look = lookahead_frames(sample_rate);
        Limiter {
            look,
            delay: vec![[0.0; 2]; look],
            min_val: vec![1.0; look + 1],
            min_at: vec![0; look + 1],
            min_head: 0,
            min_len: 0,
            count: 0,
            env_hist: vec![1.0; look],
            pos: 0,
            env: 1.0,
            release: coef(0.08, sample_rate as f32),
        }
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let look = self.look;
        // 1. このサンプルに必要なゲイン
        let peak = x[0].abs().max(x[1].abs());
        let g = if peak > CEILING { CEILING / peak } else { 1.0 };
        // 2. 直近 L + 1 個の最小値（`g` は 1 以下なので、最初の 1.0 から始めた探索と同じ値になる）
        let min = self.push_min(g);
        // 3. 瞬時に下げ、ゆっくり戻す
        if min < self.env {
            self.env = min;
        } else {
            self.env += (min - self.env) * self.release;
        }
        self.env_hist[self.pos % look] = self.env;
        // 4. 直近 L 個の平均（今書いた分を含む）を、遅れて出る音にかける
        let gain = self.env_hist.iter().sum::<f32>() / look as f32;
        let slot = self.pos % look;
        let out = self.delay[slot];
        self.delay[slot] = x;
        self.pos = (self.pos + 1) % (look * (look + 1));
        [
            (out[0] * gain).clamp(-1.0, 1.0),
            (out[1] * gain).clamp(-1.0, 1.0),
        ]
    }

    /// `g` を窓（直近 `L + 1` 個）に入れて、窓の最小値を返す。`g` 以上の古い候補は、`g` より先に
    /// 窓から出るので最小にならない。捨てる。
    fn push_min(&mut self, g: f32) -> f32 {
        let cap = self.min_val.len();
        while self.min_len > 0 {
            let back = (self.min_head + self.min_len - 1) % cap;
            if self.min_val[back] >= g {
                self.min_len -= 1;
            } else {
                break;
            }
        }
        let at = (self.min_head + self.min_len) % cap;
        self.min_val[at] = g;
        self.min_at[at] = self.count;
        self.min_len += 1;
        // 窓から出た先頭を捨てる
        while self.count - self.min_at[self.min_head] >= cap as u64 {
            self.min_head = (self.min_head + 1) % cap;
            self.min_len -= 1;
        }
        self.count += 1;
        self.min_val[self.min_head]
    }

    pub fn clear(&mut self) {
        self.delay.fill([0.0; 2]);
        self.min_head = 0;
        self.min_len = 0;
        self.count = 0;
        self.env_hist.fill(1.0);
        self.pos = 0;
        self.env = 1.0;
    }
}

/// チェーンに入れるリミッター。パラメータは読まず、いつもかける。
pub(crate) struct LimiterFx {
    dsp: Limiter,
}

impl LimiterFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        LimiterFx {
            dsp: Limiter::new(sample_rate),
        }
    }
}

impl Effect for LimiterFx {
    fn update(&mut self, _p: &Params<'_>, _sample_rate: f32) -> bool {
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        self.dsp.process(x)
    }

    fn clear(&mut self) {
        self.dsp.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn run(l: &mut Limiter, xs: &[[f32; 2]]) -> Vec<[f32; 2]> {
        xs.iter().map(|&x| l.process(x)).collect()
    }

    #[test]
    fn delays_a_quiet_signal_without_changing_it() {
        let mut l = Limiter::new(SR);
        let n = l.look;
        let xs: Vec<[f32; 2]> = (0..2000)
            .map(|i| [0.3 * (i as f32 * 0.05).sin(); 2])
            .collect();
        let ys = run(&mut l, &xs);
        for i in n..xs.len() {
            assert_eq!(ys[i], xs[i - n], "音は遅れだけ変わる（i = {i}）");
        }
        assert!(ys[..n].iter().all(|y| *y == [0.0; 2]));
    }

    #[test]
    fn never_exceeds_ceiling_on_a_sudden_peak() {
        let mut l = Limiter::new(SR);
        // 静かな音から、いきなり 3 倍のピークの音へ
        let mut xs = vec![[0.2, 0.2]; 600];
        xs.extend(vec![[3.0, -3.0]; 600]);
        xs.extend(vec![[0.2, 0.2]; 600]);
        let ys = run(&mut l, &xs);
        let max = ys
            .iter()
            .flat_map(|y| y.iter())
            .fold(0.0f32, |a, &b| a.max(b.abs()));
        assert!(max <= CEILING + 1e-4, "上限を超えた: {max}");
    }

    #[test]
    fn eases_down_before_the_peak_reaches_the_output() {
        let mut l = Limiter::new(SR);
        let n = l.look;
        let mut xs = vec![[0.5, 0.5]; 400];
        xs.extend(vec![[2.0, 2.0]; 400]);
        let ys = run(&mut l, &xs);
        // ピーク（入力の 400 番目）が出口に着くのは 400 + n。その手前から 0.5 が小さくなり始める
        let before = ys[400 + n - 1][0];
        assert!(before < 0.5 - 1e-3, "ピークの前に下がっていない: {before}");
        assert!(before > 0.0);
    }

    #[test]
    fn recovers_slowly_after_the_peak() {
        let mut l = Limiter::new(SR);
        let mut xs = vec![[2.0, 2.0]; 200];
        xs.extend(vec![[0.2, 0.2]; 12_000]);
        let ys = run(&mut l, &xs);
        let early = ys[600][0];
        let late = ys[11_000][0];
        assert!(early < 0.19, "戻りが速すぎる: {early}");
        assert!(late > early, "戻っていない");
    }

    /// 待ち行列で求める最小値は、窓の全部を見る探索と同じ値（ビット単位で）。
    #[test]
    fn window_min_matches_brute_force() {
        let mut l = Limiter::new(SR);
        let cap = l.look + 1;
        let mut hist: Vec<f32> = Vec::new();
        let mut seed = 12345u32;
        for i in 0..20_000 {
            if i == 9_000 {
                l.clear();
                hist.clear();
            }
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            // 1 のまま・少し下がる・大きく下がるを混ぜる
            let g = match seed >> 28 {
                0..=7 => 1.0,
                8..=13 => 0.95 + (seed & 0xff) as f32 / 4_000.0,
                _ => 0.2 + (seed & 0xff) as f32 / 400.0,
            };
            hist.push(g);
            let want = hist[hist.len().saturating_sub(cap)..]
                .iter()
                .fold(1.0f32, |a, &b| a.min(b));
            assert_eq!(l.push_min(g).to_bits(), want.to_bits(), "i = {i}");
        }
    }

    #[test]
    fn clear_forgets_everything() {
        let mut l = Limiter::new(SR);
        run(&mut l, &vec![[2.0, 2.0]; 500]);
        l.clear();
        let ys = run(&mut l, &vec![[0.2, 0.2]; 500]);
        let n = l.look;
        assert_eq!(ys[n], [0.2, 0.2]);
    }
}
