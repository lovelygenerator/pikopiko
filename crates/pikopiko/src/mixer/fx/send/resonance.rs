//! 共鳴（センド。`%reso` で送り、`%reso_decay` で長さ）。鳴っている音に反応して、ほかの弦が
//! 共鳴して鳴る響きを作る。
//!
//! 88 本の弦（A0〜C8、平均律）それぞれを 2 極の共振器にし、送られた音（モノラル）を全部に入れて
//! 足す。弦の基音に近い成分（倍音を含む）だけが強く反応するので、弾いた音と倍音関係にある弦が
//! 自然に鳴り、和音が溜まるほど響きが濃くなる。
//!
//! ピアノでは、ダンパー（フェルト）が下りている弦は共鳴しない。ダンパーが上がるのは、ペダルを
//! 踏んでいる間（全部の弦）と、鍵を押さえている間（その鍵の弦だけ）。そこで弦ごとに「自由」かどうかを
//! 受け取り（`free`、鍵の番号 21〜108 を下位から並べたビット列）、自由な弦は長く鳴らして入力を全部
//! 受け、ダンパーが下りた弦は短く止めて入力を小さくする。低い弦ほど長く、高い弦ほど短く鳴る
//! （実際の弦も、低いほど減衰が遅い）。
//!
//! 共振器は入力の利得を `2(1-r)·sin ω` にして、共鳴の頂点がおよそ 1（0dB）になるようにしてある。
//! 計算は足し算と掛け算だけ（三角関数は作るときと減衰の変更時だけ `m` で求める）で、確保しない。

use crate::mixer::fx::send::{SendCtx, SendFx};
use crate::mixer::fx::Params;
use crate::mixer::m;
use crate::mixer::param;

/// 弦の数（A0 = MIDI 21 から C8 = 108）。
const STRINGS: usize = 88;
const LOWEST_KEY: f32 = 21.0;
/// 出力の大きさ（共鳴の頂点が 0dB の弦が多数重なるので、全体を絞る）。
const OUT_GAIN: f32 = 1.2;
/// ダンパーが下りた弦の、-60dB になる秒数と、入力の受けやすさ（自由な弦を 1 として）。
const DAMPED_T60: f32 = 0.3;
const DAMPED_IN: f32 = 0.15;
/// 音の高さによる減衰の長さの違い：鍵が 48 本（4 オクターブ）上がるごとに半分。中央の C（鍵 60）が 1 で、
/// 0.5〜[`SCALE_MAX`] に収める。
const SCALE_MAX: f32 = 1.6;
/// 全部の弦が自由（ペダルを踏んだ状態）のビット列。
pub(crate) const ALL_FREE: u128 = (1u128 << STRINGS) - 1;
/// 入力の高域の持ち上げ：[`PRE_HZ`] より上を `1 + PRE_BOOST` 倍（約 +12dB）にする。弾いた音は低い成分が
/// 強く、そのままだと共鳴が低音を強めるだけで、聞き取りやすい中域の響きが足されない。持ち上げると、
/// 倍音に反応する上の弦が十分に鳴る（150Hz〜2kHz の足される量が約 −20dB から約 −11dB になった）。
const PRE_HZ: f32 = 400.0;
const PRE_BOOST: f32 = 3.0;
/// 入力が止まり、出力が [`QUIET`] 未満の状態がこのサンプル数続いたら、計算を止める。
const IDLE_SAMPLES: u32 = 24_000;
const QUIET: f32 = 1e-6;

/// 減衰（`reso_decay` 0〜100）から、-60dB になる秒数。
fn t60(decay: f32) -> f32 {
    0.5 + decay / 100.0 * 7.5
}

/// 88 本の共振器。
pub(crate) struct ResonanceFx {
    sin_w: [f32; STRINGS],
    cos_w: [f32; STRINGS],
    /// 弦ごとの減衰の長さの倍率（低い弦ほど大きい）。
    scale: [f32; STRINGS],
    /// 弦ごとの極の半径（自由なとき・ダンパーが下りたとき）。自由なほうは減衰が変わったとき作り直す。
    r_free: [f32; STRINGS],
    r_damp: [f32; STRINGS],
    /// 係数（自由かどうかと減衰が変わったとき、その弦だけ作り直す）。
    c1: [f32; STRINGS],
    gain: [f32; STRINGS],
    r2: [f32; STRINGS],
    /// 今、自由な弦のビット列。
    free: u128,
    decay: f32,
    y1: [f32; STRINGS],
    y2: [f32; STRINGS],
    idle: u32,
    active: bool,
    /// 入力の高域を持ち上げる一次ローパスの状態と係数。
    lp: f32,
    lp_a: f32,
}

impl ResonanceFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let mut sin_w = [0.0; STRINGS];
        let mut cos_w = [0.0; STRINGS];
        for (i, (s, c)) in sin_w.iter_mut().zip(&mut cos_w).enumerate() {
            let hz = 440.0 * m::exp2((LOWEST_KEY + i as f32 - 69.0) / 12.0);
            let w = core::f32::consts::TAU * hz / sample_rate as f32;
            *s = m::sin(w);
            *c = m::cos(w);
        }
        let mut scale = [1.0; STRINGS];
        let mut r_damp = [0.0; STRINGS];
        for (i, (sc, rd)) in scale.iter_mut().zip(&mut r_damp).enumerate() {
            let key = LOWEST_KEY + i as f32;
            *sc = m::exp2((60.0 - key) / 48.0).clamp(0.5, SCALE_MAX);
            *rd = m::exp(-6.908 / (DAMPED_T60 * sample_rate as f32));
        }
        let mut fx = ResonanceFx {
            sin_w,
            cos_w,
            scale,
            r_free: [0.0; STRINGS],
            r_damp,
            c1: [0.0; STRINGS],
            gain: [0.0; STRINGS],
            r2: [0.0; STRINGS],
            free: 0,
            decay: -1.0,
            y1: [0.0; STRINGS],
            y2: [0.0; STRINGS],
            idle: 0,
            active: false,
            lp: 0.0,
            lp_a: 1.0 - m::exp(-core::f32::consts::TAU * PRE_HZ / sample_rate as f32),
        };
        fx.set_decay(50.0, sample_rate as f32);
        fx
    }

    /// 減衰（`reso_decay`）から、自由な弦の半径を決め直す。
    fn set_decay(&mut self, decay: f32, sr: f32) {
        self.decay = decay;
        for i in 0..STRINGS {
            self.r_free[i] = m::exp(-6.908 / (t60(decay) * self.scale[i] * sr));
            self.apply(i);
        }
    }

    /// 弦 `i` の係数を、今の自由かどうかと半径から作り直す。ダンパーが下りた弦は入力を小さく受ける。
    fn apply(&mut self, i: usize) {
        let free = self.free >> i & 1 == 1;
        let r = if free { self.r_free[i] } else { self.r_damp[i] };
        let take = if free { 1.0 } else { DAMPED_IN };
        self.c1[i] = 2.0 * r * self.cos_w[i];
        self.gain[i] = 2.0 * (1.0 - r) * self.sin_w[i] * take;
        self.r2[i] = r * r;
    }

    /// 自由な弦のビット列が変わった弦だけ、係数を作り直す。
    fn set_free(&mut self, free: u128) {
        let mut diff = (free ^ self.free) & ALL_FREE;
        self.free = free;
        while diff != 0 {
            let i = diff.trailing_zeros() as usize;
            diff &= diff - 1;
            self.apply(i);
        }
    }

    /// 1 サンプルを処理する。`free` は今ダンパーが上がっている弦（[`ALL_FREE`] は全部）。
    pub(crate) fn process_keys(
        &mut self,
        p: &Params<'_>,
        input: f32,
        free: u128,
        ctx: &SendCtx,
    ) -> [f32; 2] {
        if input == 0.0 && !self.active {
            return [0.0, 0.0];
        }
        self.active = true;
        // 送られた音そのもの。高域を持ち上げたあとの入力は、一次ローパスが最小の非正規化数で止まったままに
        // なる（`a × lp` が丸めで 0 になる）ので、音が止まっても 0 にならない
        let dry = input;
        let decay = p.get_hi(param::RESO_DECAY);
        if decay != self.decay {
            self.set_decay(decay, ctx.sample_rate);
        }
        if free != self.free {
            self.set_free(free);
        }
        self.lp += self.lp_a * (input - self.lp);
        let input = input + PRE_BOOST * (input - self.lp);
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for i in 0..STRINGS {
            let y = self.gain[i] * input + self.c1[i] * self.y1[i] - self.r2[i] * self.y2[i];
            self.y2[i] = self.y1[i];
            self.y1[i] = y;
            // 弦ごとに左右へ少しずらして広げる
            if i % 2 == 0 {
                l += y;
                r += y * 0.7;
            } else {
                l += y * 0.7;
                r += y;
            }
        }
        let out = [l * OUT_GAIN, r * OUT_GAIN];
        if dry == 0.0 && out[0].abs() < QUIET && out[1].abs() < QUIET {
            self.idle += 1;
            if self.idle >= IDLE_SAMPLES {
                self.clear();
            }
        } else {
            self.idle = 0;
        }
        out
    }
}

impl SendFx for ResonanceFx {
    /// 全部の弦が自由なものとして処理する（ペダルを踏んだ状態）。
    fn process(&mut self, p: &Params<'_>, input: f32, ctx: &SendCtx) -> [f32; 2] {
        self.process_keys(p, input, ALL_FREE, ctx)
    }

    fn clear(&mut self) {
        self.y1 = [0.0; STRINGS];
        self.y2 = [0.0; STRINGS];
        self.idle = 0;
        self.active = false;
    }
}

/// 共鳴の余韻（-60dB まで）の秒数。曲の終わりの見積もりに使う（一番長い弦）。
pub(crate) fn tail_secs(decay: f32) -> f32 {
    t60(decay) * SCALE_MAX
}

// `va` の曲で確かめるテスト（ミキサーは `va` 以外の音源でも組み込むので、`va` の機能があるときだけ）
#[cfg(all(test, feature = "va"))]
mod tests {
    use super::*;
    use crate::synth::va::VA;

    /// 音が止まって出力が聞こえないほど小さくなったら、計算を止めて初めての状態に戻る。
    /// 入力の高域を持ち上げる一次ローパスは、入力が 0 になっても最小の非正規化数で止まったままになるので、
    /// 持ち上げたあとの入力ではなく、送られた入力そのものが 0 かで見る。
    #[test]
    fn stops_after_the_tail_is_quiet() {
        const SR: u32 = 8_000;
        let ctx = SendCtx {
            sample_rate: SR as f32,
            bpm: 120.0,
        };
        let mut vals: Vec<u32> = VA.params.iter().map(|p| p.default).collect();
        vals[usize::from(param::RESO_DECAY)] = 0;
        let p = Params::new(&vals);
        let mut fx = ResonanceFx::new(SR);
        for i in 0..200 {
            fx.process(&p, ((i % 40) as f32 / 20.0 - 1.0) * 0.5, &ctx);
        }
        assert!(fx.active);
        // 余韻（最長 0.8 秒）+ 止める判断の 3 秒（24,000 サンプル）+ 余裕
        for _ in 0..(SR as usize * 8) {
            fx.process(&p, 0.0, &ctx);
        }
        assert!(!fx.active, "尾が消えても計算を続けている");
        assert_eq!(fx.y1, [0.0; STRINGS]);
    }
}
