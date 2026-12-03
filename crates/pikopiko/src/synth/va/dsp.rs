//! 音作りの部品。どれも作るときにだけメモリを確保し、1サンプルごとの処理では確保しない。

use crate::synth::va::m;

/// エフェクトと共有する部品（ノイズ・状態変数フィルター・時定数・2 倍のレート）。
/// 本体はトラックのミキサー（`crate::mixer::dsp`）にあり、`va` の中では今までどおり `dsp::…` で使う。
pub use crate::mixer::dsp::{coef, Noise, Oversample2x, Svf, SvfOut};

/// PolyBLEP の補正項。波形の段差の前後を滑らかにして、折り返しノイズを減らす。
pub fn poly_blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// 鋸歯状波(-1〜1)。`phase` は 0〜1、`dt` は 1サンプルあたりの位相の進み。
pub fn saw(phase: f32, dt: f32) -> f32 {
    2.0 * phase - 1.0 - poly_blep(phase, dt)
}

/// パルス波(矩形波)。`duty` は 1 周期のうち +1 でいる割合(0〜1、0.5 で普通の矩形波)。
/// 直流分を引いて中心を 0 にそろえる(`duty` が 0.5 なら直流分は 0)。
pub fn pulse(phase: f32, dt: f32, duty: f32) -> f32 {
    let v = if phase < duty { 1.0 } else { -1.0 };
    let p2 = phase + (1.0 - duty);
    let p2 = if p2 >= 1.0 { p2 - 1.0 } else { p2 };
    v + poly_blep(phase, dt) - poly_blep(p2, dt) - (2.0 * duty - 1.0)
}

/// 位相を進めて 0〜1 に戻す。
pub fn advance(phase: &mut f32, dt: f32) {
    *phase += dt;
    if *phase >= 1.0 {
        *phase -= 1.0;
    }
}

/// LFO(ゆっくり周期的に揺れる値、-1〜1)。位相は 0〜1。
///
/// 値は「位相 + 始める位置（`offset`、0〜1）」で読む（`lfo_phase`）。1 回だけの形（`once`）では、
/// 頭から 1 周したところで止まり、その値を保つ（エンベロープのように使う）。
#[derive(Clone, Copy)]
pub struct Lfo {
    phase: f32,
    held: f32,
    rand: Noise,
    /// 1 回だけの形で、頭から進んだ量（周）。1 に届いたら止まる。
    run: f32,
}

/// LFO の波形。
pub mod lfo_wave {
    pub const SINE: u32 = 0;
    pub const TRIANGLE: u32 = 1;
    pub const SAW_DOWN: u32 = 2;
    pub const SQUARE: u32 = 3;
    /// 1 周期ごとに乱数を取り直して保つ(サンプル&ホールド)。
    pub const RANDOM: u32 = 4;
}

impl Lfo {
    pub const fn new(seed: u32) -> Self {
        Lfo {
            phase: 0.0,
            held: 0.0,
            rand: Noise::new(seed),
            run: 0.0,
        }
    }

    /// 位相を頭に戻す(音ごとにそろえるとき)。
    pub fn restart(&mut self, wave: u32) {
        self.phase = 0.0;
        self.run = 0.0;
        if wave == lfo_wave::RANDOM {
            self.held = self.rand.next();
        }
    }

    /// 今の値を返し、`hz` の速さで 1 サンプル進める。`offset` は始める位置（0〜1）、`once` は
    /// 1 回だけの形。
    pub fn next(&mut self, wave: u32, hz: f32, sample_rate: f32, offset: f32, once: bool) -> f32 {
        let v = self.value(wave, offset);
        self.advance(wave, hz, sample_rate, once);
        v
    }

    /// 今の位相での値（-1〜1）。状態は変えない。
    fn value(&self, wave: u32, offset: f32) -> f32 {
        let mut p = self.phase + offset;
        if p >= 1.0 {
            p -= 1.0;
        }
        match wave {
            lfo_wave::TRIANGLE => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            lfo_wave::SAW_DOWN => 1.0 - 2.0 * p,
            lfo_wave::SQUARE => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            lfo_wave::RANDOM => self.held,
            lfo_wave::SINE => m::sin(p * core::f32::consts::TAU),
            // 範囲外(パラメータの検査で起きない)
            _ => 0.0,
        }
    }

    /// 値を求めずに、`hz` の速さで 1 サンプル進める（[`Lfo::next`] と同じ位相・保持値になる）。
    /// 値が使われないあいだ、位相だけを進めて、正弦波の計算などを省くのに使う。
    pub fn advance(&mut self, wave: u32, hz: f32, sample_rate: f32, once: bool) {
        let step = (hz / sample_rate).max(0.0);
        if once {
            // 1 回だけ：1 周の手前で止める（止まった後は値が変わらない）
            if self.run >= 1.0 {
                return;
            }
            let room = (1.0 - self.run - 1e-6).max(0.0);
            let step = step.min(room);
            self.run += step;
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
            }
            if self.run >= 1.0 - 1e-6 {
                self.run = 1.0;
            }
            return;
        }
        self.phase += step;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
            if wave == lfo_wave::RANDOM {
                self.held = self.rand.next();
            }
        }
    }
}

#[cfg(test)]
mod lfo_tests {
    use super::*;

    /// `advance` は `next` と同じ位相・保持値になる（値が使われないあいだ、`next` の代わりに呼べる）。
    #[test]
    fn advance_keeps_the_same_state_as_next() {
        for wave in [
            lfo_wave::SINE,
            lfo_wave::TRIANGLE,
            lfo_wave::SAW_DOWN,
            lfo_wave::SQUARE,
            lfo_wave::RANDOM,
        ] {
            let (mut a, mut b) = (Lfo::new(7), Lfo::new(7));
            for i in 0..200_000u32 {
                // 速さも途中で変える（同期の切り替え・テンポの変化）
                let hz = 0.3 + (i / 1_000 % 40) as f32 * 0.5;
                let v = a.next(wave, hz, 44_100.0, 0.0, false);
                b.advance(wave, hz, 44_100.0, false);
                assert_eq!(a.phase.to_bits(), b.phase.to_bits(), "{wave} {i}");
                assert_eq!(a.held.to_bits(), b.held.to_bits(), "{wave} {i}");
                // 次のサンプルで値を求めれば、同じ値になる
                if i % 997 == 0 {
                    assert_eq!(a.value(wave, 0.0).to_bits(), b.value(wave, 0.0).to_bits());
                    let _ = v;
                }
            }
        }
    }
}

#[cfg(test)]
mod lfo_shape_tests {
    use super::*;

    /// 始める位置：のこぎり波を 0.5 から読むと 0 から始まる。1 回だけ：1 周で止まり、終わりの値
    /// （のこぎり波なら -1 の近く）を保つ。
    #[test]
    fn phase_offset_and_one_shot() {
        let mut l = Lfo::new(1);
        l.restart(lfo_wave::SAW_DOWN);
        assert!(l.value(lfo_wave::SAW_DOWN, 0.5).abs() < 1e-6);
        let mut last = 0.0;
        for _ in 0..30_000 {
            last = l.next(lfo_wave::SAW_DOWN, 2.0, 48_000.0, 0.0, true);
        }
        // 2Hz なので 0.5 秒（24000 サンプル）で 1 周し、その後は止まる
        assert!(last < -0.999, "{last}");
        let held = l.next(lfo_wave::SAW_DOWN, 2.0, 48_000.0, 0.0, true);
        assert_eq!(held, last);
        // 頭から始め直すと、また動く
        l.restart(lfo_wave::SAW_DOWN);
        assert!(l.next(lfo_wave::SAW_DOWN, 2.0, 48_000.0, 0.0, true) > 0.999);
    }
}
