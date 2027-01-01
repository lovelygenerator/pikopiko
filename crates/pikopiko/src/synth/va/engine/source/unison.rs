//! 重ね方（ユニゾン）と波形の口、声の表：少しずつずらした声を重ねる処理と、声ごとのずれ・左右・音量の表（スーパーソウ・
//! `uni_curve`・`uni_blend`）・最初の位相を 1 か所にまとめる。
//!
//! 何のためにあるか：スーパーソウ・ウェーブテーブル・2 オペレーターの FM・多オペレーターの FM・加算合成は、
//! どれも「声ごとに音程をずらし、左右に置き、音量を掛けて足し、声の数で音量をそろえる」同じ形のループを
//! 持っていた（2 つ目の発振器 `osc2` も同じ形）。違うのは (1) 1 声の波形の作り方と (2) 声の並べ方（ずれ・左右・音量の表、ドリフト、音量の補正）
//! だけなので、(1) を [`Wave`]、(2) を [`Voicing`] に分け、ループは [`stack`] だけに書く。新しい旋律の音色
//! （矩形波やサイン波を重ねる音色など）は、波形と並べ方を選んで組み合わせれば作れる。
//!
//! なぜこの形か：
//! - 音を作る途中で呼ぶので、`dyn` の呼び出しや確保はしない。総称型（`stack::<V, W>`）にしてコンパイラに
//!   組み合わせごとに展開させるので、手で書いたループと同じ計算・同じ速さになる。
//! - 並べ方の表は 3 種類あり、それぞれが今の音を決めている（[`CachedVoices`]・[`FixedVoices`]、2 つ目の
//!   発振器の `Osc2Voices` は `osc/layer.rs`）。表や補正を 1 つに寄せると音が変わるので、寄せるのは処理の部分だけにする。
//!
//! 守っている約束：ずらし方・足す順・掛け算の順は整理の前と同じにしてある（`tests/va/determinism.rs` と
//! 音色集・`@0`〜`@19`・デモ曲を書き出したハッシュで確かめた）。[`Wave::sample`] と [`Voicing`] のメソッドは
//! メモリを確保しない・パニックしない。三角関数・指数関数は `m`（`libm`）だけを使う。
//!
//! 関係するもの：声の表 `supersaw_voice`・`unison_voice`・`UniCache`（このファイルの後半）、ドリフト `fm_drift`（`osc/melodic.rs`）。

use super::*;

/// 1 声の並べ方：（音程のずれの比率 −1〜1、左右の位置 −1〜1、音量）。
pub(in crate::synth::va::engine) type VoiceShape = (f32, f32, f32);

/// 1 声の波形を作るときに渡す、その声の高さ。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct VoiceStep {
    /// 1 サンプルで進める位相（周期に対する割合）。ずれを含む。
    pub(in crate::synth::va::engine) dt: f32,
    /// その声のずれ（セント、デチューンとドリフトの和）。取り込んだウェーブテーブルが段を選ぶのに使う。
    pub(in crate::synth::va::engine) cents: f32,
}

/// 声の並べ方（ずれ・左右・音量の表、ドリフト、高さの求め方、声の数による音量の補正）。
///
/// 約束：同じ声の数・同じパラメータなら毎回同じ値を返す（決定的）。確保しない。
pub(in crate::synth::va::engine) trait Voicing {
    /// `i` 声目の並べ方。
    fn voice(&self, i: usize) -> VoiceShape;
    /// `i` 声目のドリフト（−1〜1。ドリフトの量を掛ける前の値）。ドリフトの量が 0 のときは呼ばれない。
    fn drift(&self, i: usize) -> f32;
    /// 基準の位相の進み `dt` と、その声のずれ `cents` から、その声の位相の進みを求める。
    fn step(&self, dt: f32, cents: f32) -> f32;
    /// `n` 声を足した後に掛ける、音量の補正。
    fn norm(&self, n: usize) -> f32;
}

/// 1 声の波形。声ごとの状態（位相など）は実装する型が借りて持つ。
///
/// 約束：`sample` は `i` 声目の状態を 1 サンプル分進め、その声の値（左右に置く前、音量を掛ける前）を返す。
/// 声の音量（[`VoiceShape`] の 3 つ目）は [`stack`] が掛ける。確保しない・パニックしない。
pub(in crate::synth::va::engine) trait Wave {
    fn sample(&mut self, i: usize, step: VoiceStep) -> f32;
}

/// 重ね方の量（パラメータから読んだもの）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Spread {
    /// 声の数（1 以上）。
    pub(in crate::synth::va::engine) n: usize,
    /// 端の声のずれ（セント）。
    pub(in crate::synth::va::engine) detune_cents: f32,
    /// ドリフトの量（セント）。0 ならドリフトを足さない。
    pub(in crate::synth::va::engine) drift_cents: f32,
    /// 左右の広がり（0〜1、`width`）。
    pub(in crate::synth::va::engine) width: f32,
}

/// スーパーソウ・ウェーブテーブルの重ね方のパラメータ（`voices`・`detune`・`uni_drift`・`width`・
/// `uni_curve`・`uni_blend`）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct UnisonParams {
    pub(in crate::synth::va::engine) spread: Spread,
    /// 声のずれの曲線（`uni_curve`、50 で曲げない）。
    pub(in crate::synth::va::engine) curve: u32,
    /// 中央の声と端の声の割合（`uni_blend`、50 で変えない）。
    pub(in crate::synth::va::engine) blend: u32,
}

impl ReadsParams for UnisonParams {
    const USES: &'static [usize] = &[
        id8(param::DETUNE),
        id8(param::WIDTH),
        id8(param::VOICES),
        id16(param::UNI_CURVE),
        id16(param::UNI_BLEND),
        id16(param::UNI_DRIFT),
    ];
}

impl PartParams for UnisonParams {
    #[inline(always)]
    fn read(p: ParamView<'_>) -> Self {
        let detune_cents = p.get(param::DETUNE) * 0.6;
        let width = p.get(param::WIDTH) / 100.0;
        let n = (p.raw(param::VOICES) as usize).clamp(1, MAX_VOICES);
        let curve = p.raw(param::UNI_CURVE);
        let blend = p.raw(param::UNI_BLEND);
        let drift_cents = p.raw(param::UNI_DRIFT) as f32 / 100.0 * FM_DRIFT_CENTS;
        UnisonParams {
            spread: Spread {
                n,
                detune_cents,
                drift_cents,
                width,
            },
            curve,
            blend,
        }
    }
}

/// FM（`@12`・`@15`）と加算合成（`@16`）の重ね方のパラメータ（`fm_uni`・`fm_det`・`fm_drift`・`width`）。
/// 加算合成は声のずれを倍音の高さに入れるので、ここからは声の数と広がりだけを使う。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct FmUnisonParams {
    pub(in crate::synth::va::engine) spread: Spread,
}

impl ReadsParams for FmUnisonParams {
    const USES: &'static [usize] = &[
        id8(param::FM_UNI),
        id8(param::FM_DET),
        id8(param::FM_DRIFT),
        id8(param::WIDTH),
    ];
}

impl PartParams for FmUnisonParams {
    #[inline(always)]
    fn read(p: ParamView<'_>) -> Self {
        let n = (p.raw(param::FM_UNI) as usize).clamp(1, FM_MAX_UNISON);
        FmUnisonParams {
            spread: Spread {
                n,
                detune_cents: p.get(param::FM_DET) * 0.6,
                drift_cents: p.get(param::FM_DRIFT) / 100.0 * FM_DRIFT_CENTS,
                width: p.get(param::WIDTH) / 100.0,
            },
        }
    }
}

/// `n` 声を重ねた 1 サンプル（左右）。基準の位相の進みは `dt`。
///
/// 声ごとに：ずれ（デチューン × 表のずれ ＋ ドリフト）→ 位相の進み → 波形 × 声の音量 → 左右に置いて足す。
/// 最後に声の数による補正を掛ける。補正が 1 のときも掛ける（1 を掛けても値はビット単位で変わらない）。
#[inline(always)]
pub(in crate::synth::va::engine) fn stack<V: Voicing, W: Wave>(
    v: &V,
    w: &mut W,
    s: Spread,
    dt: f32,
) -> (f32, f32) {
    let (mut l, mut r) = (0.0f32, 0.0f32);
    for i in 0..s.n {
        let (spread, pan, mix) = v.voice(i);
        let mut cents = spread * s.detune_cents;
        if s.drift_cents > 0.0 {
            cents += s.drift_cents * v.drift(i);
        }
        let step = VoiceStep {
            dt: v.step(dt, cents),
            cents,
        };
        let x = w.sample(i, step) * mix;
        let pan = pan * s.width;
        l += x * (1.0 - pan).min(1.0);
        r += x * (1.0 + pan).min(1.0);
    }
    let g = v.norm(s.n);
    (l * g, r * g)
}

/// スーパーソウ・ウェーブテーブルの並べ方：`uni_curve`・`uni_blend` 込みの表（[`UniCache`]）と、
/// 格子点の間をつなぐドリフト。高さは常に `exp2` で求めて 0.49 で止め、7 声で 0.3 になる補正を掛ける。
pub(in crate::synth::va::engine) struct CachedVoices<'a> {
    pub(in crate::synth::va::engine) cache: &'a UniCache,
    /// ドリフトの格子点の間の割合（`UniCache::drift_prepare` の戻り値。ドリフトを使わないなら 0）。
    pub(in crate::synth::va::engine) frac: f32,
}

impl Voicing for CachedVoices<'_> {
    #[inline(always)]
    fn voice(&self, i: usize) -> VoiceShape {
        (self.cache.spread[i], self.cache.pan[i], self.cache.mix[i])
    }
    #[inline(always)]
    fn drift(&self, i: usize) -> f32 {
        self.cache.drift(i, self.frac)
    }
    #[inline(always)]
    fn step(&self, dt: f32, cents: f32) -> f32 {
        (dt * m::exp2(cents / 1200.0)).min(0.49)
    }
    #[inline(always)]
    fn norm(&self, n: usize) -> f32 {
        // 数が変わっても音量がそろうように（7 声のときは 0.3）。`uni_blend` の分も補正する
        (if n == 7 {
            0.3
        } else {
            0.3 * (7.0 / n as f32).sqrt()
        }) * self.cache.comp
    }
}

/// FM（`@12`・`@15`）と加算合成（`@16`）の並べ方：曲線を掛けない表（`supersaw_voice`）と、その場で求める
/// ドリフト。ずれがなければ高さを求めず、0.49 で止めない（オペレーターの側で止める）。補正は 1/√n。
pub(in crate::synth::va::engine) struct FixedVoices {
    pub(in crate::synth::va::engine) n: usize,
    /// 鳴らしてからの秒数（ドリフトの位置）。
    pub(in crate::synth::va::engine) t: f32,
}

impl Voicing for FixedVoices {
    #[inline(always)]
    fn voice(&self, i: usize) -> VoiceShape {
        supersaw_voice(self.n, i)
    }
    #[inline(always)]
    fn drift(&self, i: usize) -> f32 {
        fm_drift(i, self.t)
    }
    #[inline(always)]
    fn step(&self, dt: f32, cents: f32) -> f32 {
        if cents == 0.0 {
            dt
        } else {
            dt * m::exp2(cents / 1200.0)
        }
    }
    #[inline(always)]
    fn norm(&self, n: usize) -> f32 {
        if n == 1 {
            1.0
        } else {
            1.0 / (n as f32).sqrt()
        }
    }
}

/// 鋸歯状波を声ごとの位相で鳴らす波形（スーパーソウ `@1`）。
pub(in crate::synth::va::engine) struct SawWave<'a> {
    pub(in crate::synth::va::engine) phases: &'a mut [f32; MAX_VOICES],
}

impl Wave for SawWave<'_> {
    #[inline(always)]
    fn sample(&mut self, i: usize, s: VoiceStep) -> f32 {
        let phase = &mut self.phases[i];
        let v = dsp::saw(*phase, s.dt);
        dsp::advance(phase, s.dt);
        v
    }
}

/// 矩形波を声ごとの位相で鳴らす波形（スーパーパルス `@20`）。幅は声によらず同じ。
///
/// 1 声の矩形波（`@2`）と同じ大きさ（0.8 倍）にして、`@0` と `@1` の関係と同じく `@2` と並べて使えるようにする。
pub(in crate::synth::va::engine) struct PulseWave<'a> {
    pub(in crate::synth::va::engine) phases: &'a mut [f32; MAX_VOICES],
    /// 幅（0〜1。LFO を足した後）。
    pub(in crate::synth::va::engine) duty: f32,
}

impl Wave for PulseWave<'_> {
    #[inline(always)]
    fn sample(&mut self, i: usize, s: VoiceStep) -> f32 {
        let phase = &mut self.phases[i];
        let v = dsp::pulse(*phase, s.dt, self.duty) * 0.8;
        dsp::advance(phase, s.dt);
        v
    }
}

// ---- 声の表（スーパーソウの並べ方・ユニゾンの曲線と補正・表の使い回し・最初の位相） ----

/// スーパーソウの7音の音程のずれ(detune を 1 としたときの比率)。
pub(in crate::synth::va::engine) const SUPERSAW_SPREAD: [f32; 7] =
    [-1.0, -0.62, -0.31, 0.0, 0.29, 0.6, 0.97];

/// スーパーソウの7音の左右の位置(-1 = 左、1 = 右)。
pub(in crate::synth::va::engine) const SUPERSAW_PAN: [f32; 7] =
    [-1.0, 0.66, -0.33, 0.0, 0.33, -0.66, 1.0];

/// スーパーソウの7音の音量(中心を少し大きく)。
pub(in crate::synth::va::engine) const SUPERSAW_MIX: [f32; 7] =
    [0.7, 0.75, 0.85, 1.0, 0.85, 0.75, 0.7];

/// スーパーソウの各音の最初の位相(毎回同じにして、決定的な音にする)。最初の7つは7音のとき。
pub(in crate::synth::va::engine) const SUPERSAW_PHASE: [f32; MAX_VOICES] = [
    0.0, 0.13, 0.71, 0.37, 0.53, 0.89, 0.27, 0.61, 0.07, 0.45, 0.83, 0.19, 0.95, 0.33, 0.77,
];

/// スーパーソウで重ねられる最大の数。
pub(in crate::synth::va::engine) const MAX_VOICES: usize = 15;

/// スーパーソウの `i` 番目の音の(音程のずれの比率、左右の位置、音量)。
/// 7音のときは調整済みの表を使い、それ以外は数から作る(中心ほど大きく、左右に交互に広げる)。
pub(in crate::synth::va::engine) fn supersaw_voice(n: usize, i: usize) -> (f32, f32, f32) {
    if n == 7 {
        return (SUPERSAW_SPREAD[i], SUPERSAW_PAN[i], SUPERSAW_MIX[i]);
    }
    if n == 1 {
        return (0.0, 0.0, 1.0);
    }
    let x = -1.0 + 2.0 * i as f32 / (n - 1) as f32;
    let pan = if i % 2 == 0 { x } else { -x };
    (x, pan, 1.0 - 0.3 * x.abs())
}

/// `uni_curve`・`uni_blend` 込みの、スーパーソウの `i` 番目の音の（音程のずれの比率、左右の位置、音量）。
///
/// 50（既定）のときは [`supersaw_voice`] の値をそのまま返す（従来の音を変えない）。
/// - `curve`：ずれを `sign × |ずれ|^γ`（γ = 2^((curve−50)/25)）にする。端の最大のずれは変わらず、上げると
///   中央付近が狭く外側が広い配置になり、等間隔のずれの周期的なうなりが崩れる
/// - `blend`：音量に `1 + (blend−50)/50 × (1 − |ずれ|)` を掛ける。中央ほど効き、端の声は変わらない
///   （50 超で中央が大きく芯が立ち、50 未満で中央が小さく広がりだけが残る）
pub(in crate::synth::va::engine) fn unison_voice(
    n: usize,
    i: usize,
    curve: u32,
    blend: u32,
) -> (f32, f32, f32) {
    let (mut spread, pan, mut mix) = supersaw_voice(n, i);
    let near = 1.0 - spread.abs().min(1.0);
    if curve != 50 && spread != 0.0 {
        let gamma = m::exp2((curve as f32 - 50.0) / 25.0);
        spread = spread.signum() * m::powf(spread.abs().min(1.0), gamma);
    }
    if blend != 50 {
        mix *= (1.0 + (blend as f32 - 50.0) / 50.0 * near).max(0.0);
    }
    (spread, pan, mix)
}

/// `uni_blend` を変えたときの音量の補正（声は互いにほぼ無相関として、声の音量の 2 乗の和を保つ）。
/// 50（既定）なら 1 を返し、従来の音を変えない。上げても下げても全体の大きさはほぼそのままで、
/// 変わるのは中央の声と端の声の割合（音の芯と広がり）だけになる。
pub(in crate::synth::va::engine) fn blend_comp(n: usize, blend: u32) -> f32 {
    if blend == 50 {
        return 1.0;
    }
    let (mut before, mut after) = (0.0f32, 0.0f32);
    for i in 0..n {
        let (_, _, base) = supersaw_voice(n, i);
        let (_, _, mixed) = unison_voice(n, i, 50, blend);
        before += base * base;
        after += mixed * mixed;
    }
    if after <= 1e-6 {
        1.0
    } else {
        m::powf(before / after, 0.5)
    }
}

/// `unison_voice`・`blend_comp` の結果を、声の数・`uni_curve`・`uni_blend` が変わるまで持っておく表。
///
/// 値は時間によらずパラメータだけで決まるのに、サンプルごと・声ごとに `powf`・`exp2` を呼ぶと、
/// 15 声の和音で曲線を効かせたとき全体の速さが 2〜3 倍遅くなった。ここで 1 度だけ求めて使い回す。
/// 表の中身は `unison_voice`・`blend_comp` と同じ式の結果なので、音は変わらない（既定では 1 声ごとの値も補正も従来と同じ）。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct UniCache {
    key: u32,
    pub(in crate::synth::va::engine) spread: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) pan: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) mix: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) comp: f32,
    /// ドリフト（`uni_drift`）の表：`DRIFT_STEP` 秒ごとの格子点の値。`drift_block` 番目と次の点
    drift_block: u32,
    drift0: [f32; MAX_VOICES],
    drift1: [f32; MAX_VOICES],
}

/// ドリフトを求める格子の間隔（秒）。ドリフトの周期は数秒（0.07〜0.33Hz）なので、10ms ごとの点を直線でつなげば
/// 誤差は 0.01% 未満で、声ごと・サンプルごとにサイン波を 2 つ計算せずに済む。
const DRIFT_STEP: f32 = 0.01;

impl UniCache {
    pub(in crate::synth::va::engine) const fn new() -> Self {
        Self {
            key: u32::MAX,
            spread: [0.0; MAX_VOICES],
            pan: [0.0; MAX_VOICES],
            mix: [0.0; MAX_VOICES],
            comp: 1.0,
            drift_block: u32::MAX,
            drift0: [0.0; MAX_VOICES],
            drift1: [0.0; MAX_VOICES],
        }
    }

    /// 鳴らしてからの秒数 `t` の位置の、格子点の間の割合（0〜1）を返す。格子点が変わったときだけ `fm_drift` を求め直す。
    pub(in crate::synth::va::engine) fn drift_prepare(&mut self, t: f32) -> f32 {
        let x = t.max(0.0) / DRIFT_STEP;
        let block = x as u32;
        if block != self.drift_block {
            if self.drift_block != u32::MAX && block == self.drift_block.wrapping_add(1) {
                self.drift0 = self.drift1;
            } else {
                for (i, v) in self.drift0.iter_mut().enumerate() {
                    *v = fm_drift(i, block as f32 * DRIFT_STEP);
                }
            }
            for (i, v) in self.drift1.iter_mut().enumerate() {
                *v = fm_drift(i, (block + 1) as f32 * DRIFT_STEP);
            }
            self.drift_block = block;
        }
        x - block as f32
    }

    /// `i` 声目のドリフト（-1〜1）。`drift_prepare` の割合 `frac` で格子点の間を直線でつなぐ。
    pub(in crate::synth::va::engine) fn drift(&self, i: usize, frac: f32) -> f32 {
        let (a, b) = (self.drift0[i], self.drift1[i]);
        a + (b - a) * frac
    }

    /// `n` 声・`curve`・`blend` の表を返す（前回と同じ組なら求め直さない。確保しない）。
    pub(in crate::synth::va::engine) fn get(&mut self, n: usize, curve: u32, blend: u32) -> &Self {
        let key = ((n as u32) << 16) | (curve.min(255) << 8) | blend.min(255);
        if self.key != key {
            for i in 0..n.min(MAX_VOICES) {
                let (spread, pan, mix) = unison_voice(n, i, curve, blend);
                self.spread[i] = spread;
                self.pan[i] = pan;
                self.mix[i] = mix;
            }
            self.comp = blend_comp(n, blend);
            self.key = key;
        }
        self
    }
}

/// 発音のたびに引き直す位相のばらつき（`phase_mode` 1）の、声ごとの最初の位相（0〜1）。
/// `seed`（トラックごと）と `seq`（何音目か）だけで決まるので、同じ曲は毎回同じ音になる。
pub(in crate::synth::va::engine) fn random_phases(seed: u32, seq: u32) -> [f32; MAX_VOICES] {
    let mut rng = Noise::new(seed ^ seq.wrapping_mul(0x85EB_CA6B).wrapping_add(0x27D4_EB2F));
    let mut out = [0.0; MAX_VOICES];
    for v in &mut out {
        *v = rng.next() * 0.5 + 0.5;
    }
    out
}

/// free-run（`phase_mode` 2）の、声ごとの最初の位相。鳴っていない間も同じ高さで回り続けていた発振器の位相
/// （曲の経過秒 × 音の高さ × 声のずれ）を、状態を持たずに求める。経過秒は 64 ビットの浮動小数点で掛けて、
/// 長い曲でも位相の細かさを保つ。
pub(in crate::synth::va::engine) fn free_run_phases(
    pv: ParamView<'_>,
    freq: f32,
    secs: f64,
) -> [f32; MAX_VOICES] {
    let n = (pv.raw(param::VOICES) as usize).clamp(1, MAX_VOICES);
    let detune_cents = pv.raw(param::DETUNE) as f32 * 0.6;
    let curve = pv.raw(param::UNI_CURVE);
    let mut out = SUPERSAW_PHASE;
    for (i, v) in out.iter_mut().enumerate().take(n) {
        let (spread, _, _) = unison_voice(n, i, curve, 50);
        let hz = freq as f64 * m::exp2(spread * detune_cents / 1200.0) as f64;
        let x = secs * hz;
        *v = (x - (x as u64) as f64) as f32;
    }
    out
}

/// 無音から鳴らすときの発振器の位相。FM は出だしのプチノイズを出さないよう、キャリアと変調を 0 から始める
/// （ほかの音色は以前と同じ。スーパーソウは決まった位相で毎回同じ音にする）。
pub(in crate::synth::va::engine) fn start_phases(tone: u8) -> [f32; MAX_VOICES] {
    if tone_def(tone).osc.uses_fm_pair() {
        [0.0; MAX_VOICES]
    } else {
        SUPERSAW_PHASE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 波形を 1 にして、並べ方と補正だけを見る。
    struct One;
    impl Wave for One {
        fn sample(&mut self, _i: usize, _s: VoiceStep) -> f32 {
            1.0
        }
    }

    #[test]
    fn one_voice_is_centered_and_unscaled() {
        let v = FixedVoices { n: 1, t: 0.0 };
        let s = Spread {
            n: 1,
            detune_cents: 30.0,
            drift_cents: 0.0,
            width: 1.0,
        };
        assert_eq!(stack(&v, &mut One, s, 0.01), (1.0, 1.0));
    }

    #[test]
    fn seven_voices_balance_left_and_right() {
        // 7 声は調整済みの表で、左右が対になっている
        let v = FixedVoices { n: 7, t: 0.0 };
        let s = Spread {
            n: 7,
            detune_cents: 0.0,
            drift_cents: 0.0,
            width: 1.0,
        };
        let (l, r) = stack(&v, &mut One, s, 0.01);
        assert!((l - r).abs() < 1e-5, "{l} {r}");
    }
}
