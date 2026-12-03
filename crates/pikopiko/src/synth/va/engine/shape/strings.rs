//! 弦楽器向けの部品：胴の共鳴（`BodyFilter`、5 つの山でヴァイオリン〜コントラバス・アコースティック
//! ギター・響板を真似る）と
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
/// 胴の種類（`body_type`）で山の並びを選ぶ：0 ヴァイオリン系（今までの値）、1 アコースティックギター、
/// 2 響板（ピアノ・ハープ）。係数は `body_shift` か種類が変わったときだけ決め直す（帯域の位置は音の
/// 高さによらない）。
#[derive(Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct BodyFilter {
    pub(in crate::synth::va::engine) bands: [[Svf; BODY_BANDS]; 2],
    /// 係数を決めたときの `body_shift` と種類（`None` はまだ決めていない）。
    pub(in crate::synth::va::engine) shift: Option<(u32, u32)>,
}

/// 胴の種類ごとの山の並び（周波数・幅・音量）と、通す前とおおよそ同じ大きさにする倍率。
pub(in crate::synth::va::engine) struct BodyShape {
    pub(in crate::synth::va::engine) hz: [f32; BODY_BANDS],
    pub(in crate::synth::va::engine) k: [f32; BODY_BANDS],
    pub(in crate::synth::va::engine) gain: [f32; BODY_BANDS],
    pub(in crate::synth::va::engine) makeup: f32,
}

/// `body_type` 0〜2 の胴。0 は今までのヴァイオリン系（既定の音を変えない）。
pub(in crate::synth::va::engine) const BODY_SHAPES: [BodyShape; 3] = [
    BodyShape {
        hz: BODY_HZ,
        k: BODY_K,
        gain: BODY_GAIN,
        makeup: BODY_MAKEUP,
    },
    // アコースティックギター：胴の空気の共鳴（約 100Hz）、表板の共鳴（約 200Hz）、その上の板の共鳴
    // （約 400Hz）、中域の広い山、高域の広い山。文献のおおよその値
    BodyShape {
        hz: [100.0, 205.0, 400.0, 1200.0, 3000.0],
        k: [0.12, 0.1, 0.25, 0.8, 1.0],
        gain: [0.9, 1.0, 0.6, 0.35, 0.5],
        makeup: GUITAR_MAKEUP,
    },
    // 響板：広い山がなだらかに並ぶ（ピアノ・ハープの板）。特定の音だけが強くならないよう幅を広く
    BodyShape {
        hz: [110.0, 280.0, 600.0, 1500.0, 3500.0],
        k: [0.5, 0.5, 0.6, 0.8, 1.0],
        gain: [0.6, 0.7, 0.6, 0.4, 0.3],
        makeup: BOARD_MAKEUP,
    },
];

/// ギターと響板の倍率。鋸歯状波の G3〜E6 で、ヴァイオリン系（[`BODY_MAKEUP`]）と同じ音量の関係になる
/// ように測って決めた（通す前と後の RMS の比：ヴァイオリン系 0.96、ギター 1.08、響板 0.97 を合わせる）。
pub(in crate::synth::va::engine) const GUITAR_MAKEUP: f32 = 1.47;
pub(in crate::synth::va::engine) const BOARD_MAKEUP: f32 = 1.32;

/// 胴の共鳴の帯域の数。
pub(in crate::synth::va::engine) const BODY_BANDS: usize = 5;

/// ヴァイオリンの胴の共鳴の周波数(Hz)：空気の共鳴（A0）、板の共鳴 2 つ（B1-・B1+）、
/// 中域の小さな山、駒の共鳴（「ブリッジヒル」、広い山）。文献のおおよその値。
pub(in crate::synth::va::engine) const BODY_HZ: [f32; BODY_BANDS] =
    [275.0, 460.0, 540.0, 1100.0, 2900.0];

/// 帯域の幅（状態変数フィルターの k。小さいほど鋭い）と音量。
pub(in crate::synth::va::engine) const BODY_K: [f32; BODY_BANDS] = [0.18, 0.1, 0.1, 0.6, 0.9];

pub(in crate::synth::va::engine) const BODY_GAIN: [f32; BODY_BANDS] = [0.7, 1.0, 0.9, 0.35, 0.8];

/// 胴を通した音に残す、元の音の割合。
pub(in crate::synth::va::engine) const BODY_DRY: f32 = 0.3;

/// 胴を通した音を、通す前とおおよそ同じ大きさにする倍率（鋸歯状波の G3〜E6 で測って決めた）。
pub(in crate::synth::va::engine) const BODY_MAKEUP: f32 = 1.3;

impl BodyFilter {
    /// 1 サンプル(左右)を通す。`amount` は 0〜1（`body` / 100）、`shift` は `body_shift`（24 = ずれなし、半音）、
    /// `kind` は `body_type`（[`BODY_SHAPES`] の番号）。
    pub(in crate::synth::va::engine) fn process(
        &mut self,
        l: f32,
        r: f32,
        amount: f32,
        shift: u32,
        kind: u32,
        sr: f32,
    ) -> (f32, f32) {
        let shape = &BODY_SHAPES[(kind as usize).min(BODY_SHAPES.len() - 1)];
        if self.shift != Some((shift, kind)) {
            let k = m::exp2((shift as f32 - 24.0) / 12.0);
            for side in &mut self.bands {
                for ((f, &hz), &q) in side.iter_mut().zip(&shape.hz).zip(&shape.k) {
                    f.set(hz * k, q, sr);
                }
            }
            self.shift = Some((shift, kind));
        }
        let mut out = [l, r];
        for (x, side) in out.iter_mut().zip(&mut self.bands) {
            let mut y = *x * BODY_DRY;
            for ((f, &q), &g) in side.iter_mut().zip(&shape.k).zip(&shape.gain) {
                // バンドパスの出力に k を掛けると、中心の周波数で大きさ 1 になる
                y += f.process(*x).bp * q * g;
            }
            *x = *x * (1.0 - amount) + y * shape.makeup * amount;
        }
        (out[0], out[1])
    }

    pub(in crate::synth::va::engine) fn clear(&mut self) {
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
pub(in crate::synth::va::engine) struct BowNoise {
    pub(in crate::synth::va::engine) noise: Noise,
    pub(in crate::synth::va::engine) hiss: Svf,
    pub(in crate::synth::va::engine) grit: Svf,
    pub(in crate::synth::va::engine) ready: bool,
}

/// こすれる音・ざらつきのバンドパスの中心(Hz)と幅（k）。
pub(in crate::synth::va::engine) const BOW_HISS_HZ: f32 = 3200.0;

pub(in crate::synth::va::engine) const BOW_HISS_K: f32 = 1.2;

pub(in crate::synth::va::engine) const BOW_GRIT_HZ: f32 = 900.0;

pub(in crate::synth::va::engine) const BOW_GRIT_K: f32 = 1.0;

/// `bow` 100・`scratch` 100 のときの大きさ（鋸歯状波に足して聞こえる程度。テストで測る）。
pub(in crate::synth::va::engine) const BOW_HISS_GAIN: f32 = 0.5;

pub(in crate::synth::va::engine) const BOW_GRIT_GAIN: f32 = 1.6;

/// 弾き始めのざらつきが減っていく時定数(秒)。
pub(in crate::synth::va::engine) const BOW_GRIT_SECS: f32 = 0.04;

impl BowNoise {
    pub(in crate::synth::va::engine) fn new(seed: u32) -> Self {
        BowNoise {
            noise: Noise::new(seed),
            hiss: Svf::default(),
            grit: Svf::default(),
            ready: false,
        }
    }

    /// 1 サンプル。`bow`・`scratch` は 0〜1、`t` は音を鳴らしてからの秒数。
    pub(in crate::synth::va::engine) fn next(
        &mut self,
        bow: f32,
        scratch: f32,
        t: f32,
        sr: f32,
    ) -> f32 {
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
