//! ビットクラッシャー（`%crush_bits`・`%crush_rate`）。音を粗くして 8bit 機やサンプラーの質感を出す。
//!
//! 合成の部品 [`Crusher`] と、トラックのチェーンに入れるエフェクト [`CrusherFx`] を置く。
//! 状態が小さく、使わないときは何もしないので「一度でも使ったか」は覚えない。

use crate::mixer::fx::{Effect, Params};
use crate::mixer::param;

/// ビットクラッシャー（トラックごと）。音を粗い段に丸め（ビット数を落とす）、
/// 低いサンプルレートで取り直して保つ（サンプルレートを落とす）。
/// 四則演算と丸めだけなので、どの環境でも同じ値になる。
#[derive(Clone, Copy)]
pub struct Crusher {
    /// 取り直すまでの進み具合（0〜1）。
    phase: f32,
    held: [f32; 2],
}

impl Crusher {
    pub const fn new() -> Self {
        Crusher {
            phase: 1.0,
            held: [0.0; 2],
        }
    }

    /// `bits` は 1〜16（0 なら丸めない）、`rate_hz` は取り直す速さ（0 なら毎サンプル）。
    pub fn process(&mut self, x: [f32; 2], bits: u32, rate_hz: f32, sample_rate: f32) -> [f32; 2] {
        if rate_hz > 0.0 {
            self.phase += rate_hz / sample_rate;
            if self.phase >= 1.0 {
                self.phase -= self.phase.floor();
                self.held = x;
            }
        } else {
            self.held = x;
        }
        if bits == 0 {
            return self.held;
        }
        // 符号つきの bits ビット：±1 を 2^(bits-1) 段に
        let steps = (1u32 << (bits.clamp(1, 16) - 1)) as f32;
        [
            (self.held[0] * steps).round() / steps,
            (self.held[1] * steps).round() / steps,
        ]
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// チェーンに入れるビットクラッシャー。パラメータは `crush_bits`（1〜16、0 で丸めない）と
/// `crush_rate`（取り直す速さ、値 × 100Hz。0 で毎サンプル）。
pub(crate) struct CrusherFx {
    dsp: Crusher,
    bits: u32,
    rate_hz: f32,
}

impl CrusherFx {
    pub(crate) const fn new() -> Self {
        CrusherFx {
            dsp: Crusher::new(),
            bits: 0,
            rate_hz: 0.0,
        }
    }
}

impl Effect for CrusherFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        self.bits = p.raw(param::CRUSH_BITS);
        self.rate_hz = p.get(param::CRUSH_RATE) * 100.0;
        self.bits > 0 || self.rate_hz > 0.0
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        self.dsp.process(x, self.bits, self.rate_hz, sample_rate)
    }

    fn clear(&mut self) {
        self.dsp.clear();
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for CrusherFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::CRUSH_BITS),
        crate::mixer::param::id8(param::CRUSH_RATE),
    ];
}
