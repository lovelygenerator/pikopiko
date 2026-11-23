//! 弦楽器向けの部品：胴の共鳴（`BodyFilter`、5 つの山でヴァイオリン〜コントラバスの胴を真似る）と
//! 弓のノイズ（`BowNoise`、こすれる音と弾き始めのざらつき）。
//!
//! どちらも既定値（0）では計算を省き、今までの音を 1 サンプルも変えない。

use super::*;

/// 弦楽器の胴の共鳴（`body`・`body_shift`）。
///
/// ヴァイオリンの音色は、弦の振動（鋸歯状波に近い）が胴を通るときに、いくつかの帯域が強められて決まる。
/// その帯域（下の [`BODY_HZ`]）をバンドパスで並べて足し、元の音と混ぜる。母音のフィルター（`formant`）と
/// 同じ作りだが、母音は声の 3 つの帯域を「選ぶ」のに対し、胴は元の音を残したまま「色を付ける」ので、
/// 元の音の一部（[`BODY_DRY`]）を通したまま帯域を足す。`body_shift` で全部の帯域をまとめて下げると、
/// 大きな楽器（ヴィオラ・チェロ・コントラバス）の胴に近づく。
/// 係数は `body_shift` が変わったときだけ決め直す（帯域の位置は音の高さによらない）。
#[derive(Clone, Copy, Default)]
pub(super) struct BodyFilter {
    pub(super) bands: [[Svf; BODY_BANDS]; 2],
    /// 係数を決めたときの `body_shift`（`None` はまだ決めていない）。
    pub(super) shift: Option<u32>,
}

/// 胴の共鳴の帯域の数。
pub(super) const BODY_BANDS: usize = 5;

/// ヴァイオリンの胴の共鳴の周波数(Hz)：空気の共鳴（A0）、板の共鳴 2 つ（B1-・B1+）、
/// 中域の小さな山、駒の共鳴（「ブリッジヒル」、広い山）。文献のおおよその値。
pub(super) const BODY_HZ: [f32; BODY_BANDS] = [275.0, 460.0, 540.0, 1100.0, 2900.0];

/// 帯域の幅（状態変数フィルターの k。小さいほど鋭い）と音量。
pub(super) const BODY_K: [f32; BODY_BANDS] = [0.18, 0.1, 0.1, 0.6, 0.9];

pub(super) const BODY_GAIN: [f32; BODY_BANDS] = [0.7, 1.0, 0.9, 0.35, 0.8];

/// 胴を通した音に残す、元の音の割合。
pub(super) const BODY_DRY: f32 = 0.3;

/// 胴を通した音を、通す前とおおよそ同じ大きさにする倍率（鋸歯状波の G3〜E6 で測って決めた）。
pub(super) const BODY_MAKEUP: f32 = 1.3;

impl BodyFilter {
    /// 1 サンプル(左右)を通す。`amount` は 0〜1（`body` / 100）、`shift` は `body_shift`（24 = ずれなし、半音）。
    pub(super) fn process(
        &mut self,
        l: f32,
        r: f32,
        amount: f32,
        shift: u32,
        sr: f32,
    ) -> (f32, f32) {
        if self.shift != Some(shift) {
            let k = m::exp2((shift as f32 - 24.0) / 12.0);
            for side in &mut self.bands {
                for ((f, &hz), &q) in side.iter_mut().zip(&BODY_HZ).zip(&BODY_K) {
                    f.set(hz * k, q, sr);
                }
            }
            self.shift = Some(shift);
        }
        let mut out = [l, r];
        for (x, side) in out.iter_mut().zip(&mut self.bands) {
            let mut y = *x * BODY_DRY;
            for ((f, &q), &g) in side.iter_mut().zip(&BODY_K).zip(&BODY_GAIN) {
                // バンドパスの出力に k を掛けると、中心の周波数で大きさ 1 になる
                y += f.process(*x).bp * q * g;
            }
            *x = *x * (1.0 - amount) + y * BODY_MAKEUP * amount;
        }
        (out[0], out[1])
    }

    pub(super) fn clear(&mut self) {
        for f in self.bands.iter_mut().flatten() {
            f.clear();
        }
    }
}

/// 弓のノイズ（`bow`・`scratch`）。
///
/// 弓で弦をこすると、音の高さを持つ振動のほかに、松脂がこすれる息のような高い音（`bow`、鳴っている間ずっと）と、
/// 弾き始めに弦がまだ周期的に振動していない間のざらついた音（`scratch`、頭の数十 ms）が出る。
/// 白色ノイズをそれぞれのバンドパスに通して作り、発振器の音に足してからフィルターと音量のエンベロープを
/// 通す（エンベロープに従うので、弓を離せば消える）。フィルターの係数は決まった値で、使い始めに 1 回だけ決める。
/// 乱数は音色のノイズ（`@4`）と別に持つので、使わない曲の音は変わらない。
#[derive(Clone, Copy)]
pub(super) struct BowNoise {
    pub(super) noise: Noise,
    pub(super) hiss: Svf,
    pub(super) grit: Svf,
    pub(super) ready: bool,
}

/// こすれる音・ざらつきのバンドパスの中心(Hz)と幅（k）。
pub(super) const BOW_HISS_HZ: f32 = 3200.0;

pub(super) const BOW_HISS_K: f32 = 1.2;

pub(super) const BOW_GRIT_HZ: f32 = 900.0;

pub(super) const BOW_GRIT_K: f32 = 1.0;

/// `bow` 100・`scratch` 100 のときの大きさ（鋸歯状波に足して聞こえる程度。テストで測る）。
pub(super) const BOW_HISS_GAIN: f32 = 0.5;

pub(super) const BOW_GRIT_GAIN: f32 = 1.6;

/// 弾き始めのざらつきが減っていく時定数(秒)。
pub(super) const BOW_GRIT_SECS: f32 = 0.04;

impl BowNoise {
    pub(super) fn new(seed: u32) -> Self {
        BowNoise {
            noise: Noise::new(seed),
            hiss: Svf::default(),
            grit: Svf::default(),
            ready: false,
        }
    }

    /// 1 サンプル。`bow`・`scratch` は 0〜1、`t` は音を鳴らしてからの秒数。
    pub(super) fn next(&mut self, bow: f32, scratch: f32, t: f32, sr: f32) -> f32 {
        if !self.ready {
            self.hiss.set(BOW_HISS_HZ, BOW_HISS_K, sr);
            self.grit.set(BOW_GRIT_HZ, BOW_GRIT_K, sr);
            self.ready = true;
        }
        let n = self.noise.next();
        let mut v = 0.0;
        if bow > 0.0 {
            v += self.hiss.process(n).bp * BOW_HISS_K * BOW_HISS_GAIN * bow;
        }
        if scratch > 0.0 {
            let e = m::exp(-t / BOW_GRIT_SECS);
            v += self.grit.process(n).bp * BOW_GRIT_K * BOW_GRIT_GAIN * scratch * e;
        }
        v
    }
}
