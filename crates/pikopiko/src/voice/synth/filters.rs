//! 声の部品のフィルター：1 次の平滑化、ゆっくりした揺らぎ（[`Wander`]）、山形の持ち上げ（[`Peak`]）と
//! 高域の棚（[`Shelf`]）、フォルマントの共振器（[`Res2`]）、シード固定の乱数（[`Rng`]）。

use super::*;

/// 1 次の平滑化の係数（`hz` で 1 次の低域通過）。
fn lp_k(hz: f32, sr: f32) -> f32 {
    1.0 - m::exp(-2.0 * PI * hz / sr)
}

/// ゆっくりした揺らぎ：白色雑音を 1 次の低域通過に通し、標準偏差が約 1 になるよう倍率を掛ける。
pub(super) struct Wander {
    y: f32,
    k: f32,
    norm: f32,
}

impl Wander {
    pub(super) fn new(hz: f32, sr: f32) -> Self {
        let k = lp_k(hz, sr);
        // 一様乱数（-1〜1、標準偏差 1/√3）を通した後の標準偏差は (1/√3)·√(k/(2−k))
        let sd = (k / (2.0 - k)).sqrt() / 3f32.sqrt();
        Wander {
            y: 0.0,
            k,
            norm: 1.0 / sd,
        }
    }
    pub(super) fn next(&mut self, rng: &mut Rng) -> f32 {
        self.y += self.k * (rng.next() - self.y);
        self.y * self.norm
    }
}

/// 山形の持ち上げ（RBJ のピーキング）。明瞭さの帯域（`presence`）に使う。
pub(super) struct Peak {
    b: [f32; 3],
    a: [f32; 2],
    pub(super) z: [f32; 2],
}

impl Peak {
    pub(super) fn new(hz: f32, db: f32, q: f32, sr: f32) -> Self {
        let amp = m::powf(10.0, db / 40.0);
        let w = 2.0 * PI * hz / sr;
        let al = m::sin(w) / (2.0 * q);
        let a0 = 1.0 + al / amp;
        Peak {
            b: [
                (1.0 + al * amp) / a0,
                -2.0 * m::cos(w) / a0,
                (1.0 - al * amp) / a0,
            ],
            a: [-2.0 * m::cos(w) / a0, (1.0 - al / amp) / a0],
            z: [0.0; 2],
        }
    }
    pub(super) fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// 高域の棚（RBJ のハイシェルフ、傾き 1）。`air` に使う。係数の形は [`Peak`] と同じ。
pub(super) struct Shelf;

impl Shelf {
    #[allow(clippy::new_ret_no_self)]
    pub(super) fn new(hz: f32, db: f32, sr: f32) -> Peak {
        let a = m::powf(10.0, db / 40.0);
        let w = 2.0 * PI * hz / sr;
        let (c, sn) = (m::cos(w), m::sin(w));
        let al = sn / 2.0 * 2f32.sqrt();
        let sq = 2.0 * a.sqrt() * al;
        let a0 = (a + 1.0) - (a - 1.0) * c + sq;
        Peak {
            b: [
                a * ((a + 1.0) + (a - 1.0) * c + sq) / a0,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c) / a0,
                a * ((a + 1.0) + (a - 1.0) * c - sq) / a0,
            ],
            a: [
                2.0 * ((a - 1.0) - (a + 1.0) * c) / a0,
                ((a + 1.0) - (a - 1.0) * c - sq) / a0,
            ],
            z: [0.0; 2],
        }
    }
}

/// 2 次の共振器。係数をサンプルごとに作り直せる（フォルマントを滑らせるため）。
#[derive(Default)]
pub(super) struct Res2 {
    z1: f32,
    z2: f32,
}

impl Res2 {
    fn coef(hz: f32, bw: f32, sr: f32) -> (f32, f32, f32) {
        let r = m::exp(-PI * bw / sr);
        (-2.0 * r * m::cos(2.0 * PI * hz / sr), r * r, r)
    }
    /// 直流で 1 倍の共振（声道として縦につなぐ用）。
    pub(super) fn low_pass(&mut self, x: f32, hz: f32, bw: f32, sr: f32) -> f32 {
        let (a1, a2, _) = Self::coef(hz, bw, sr);
        self.run((1.0 + a1 + a2) * x, a1, a2)
    }
    /// 山の高さがおよそ 1 倍の帯域通過（子音のノイズを色づける用）。
    pub(super) fn band_pass(&mut self, x: f32, hz: f32, bw: f32, sr: f32) -> f32 {
        let (a1, a2, r) = Self::coef(hz, bw, sr);
        self.run((1.0 - r) * x, a1, a2)
    }
    fn run(&mut self, x: f32, a1: f32, a2: f32) -> f32 {
        let y = x - a1 * self.z1 - a2 * self.z2;
        self.z2 = self.z1;
        self.z1 = y;
        y
    }
}

/// シード固定の乱数（-1〜1）。同じ入力から同じ音にするため。
pub(super) struct Rng(pub(super) u32);

impl Rng {
    pub(super) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}
