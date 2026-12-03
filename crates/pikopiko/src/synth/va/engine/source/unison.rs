//! 重ね方（ユニゾン）と波形の口：少しずつずらした声を重ねる処理を 1 か所にまとめる。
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
//!   発振器の `Osc2Voices` は `osc.rs`）。表や補正を 1 つに寄せると音が変わるので、寄せるのは処理の部分だけにする。
//!
//! 守っている約束：ずらし方・足す順・掛け算の順は整理の前と同じにしてある（`tests/va/determinism.rs` と
//! 音色集・`@0`〜`@19`・デモ曲を書き出したハッシュで確かめた）。[`Wave::sample`] と [`Voicing`] のメソッドは
//! メモリを確保しない・パニックしない。三角関数・指数関数は `m`（`libm`）だけを使う。
//!
//! 関係するもの：声の表 `supersaw_voice`・`unison_voice`・`UniCache`（`osc.rs`）、ドリフト `fm_drift`。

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
