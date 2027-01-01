//! 粒の音量の形（ハン窓の表・立ち上がりと消え際・力）と、粒をばらす乱数。

use super::*;

impl GranularFx {
    /// 0〜1 の一様な乱数。
    pub(super) fn unit(&mut self) -> f32 {
        (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// -1〜1 の一様な乱数。
    pub(super) fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// ハン窓の表を 0〜1 の位置 `t` で引く（直線補間）。
    pub(super) fn hann_at(&self, t: f32) -> f32 {
        let x = t.clamp(0.0, 1.0) * WIN_LEN as f32;
        let i = (x as usize).min(WIN_LEN - 1);
        let f = x - i as f32;
        self.hann[i] + (self.hann[i + 1] - self.hann[i]) * f
    }

    /// 粒の音量（`t` は粒の中の位置 0〜1）。立ち上がり `atk`・消え際 `dcy` の区間をハン窓の半分で
    /// 上げ下げし、その間は 1。曲がり具合 `curve` はその値のべき（1 ならハン窓のまま、1 より小さいと
    /// 早く上がって遅く下がる＝アタックの立った形、大きいと遅く上がる柔らかい形）。
    /// 既定（0.5・0.5・1）は `t` 全体のハン窓と同じ値になる。
    pub(super) fn envelope(&self, s: &Shape, t: f32) -> f32 {
        let v = if t < s.atk {
            self.hann_at(t / s.atk * 0.5)
        } else if t > 1.0 - s.dcy {
            self.hann_at(0.5 + (t - (1.0 - s.dcy)) / s.dcy * 0.5)
        } else {
            1.0
        };
        if s.curve == 1.0 {
            v
        } else {
            m::powf(v, s.curve)
        }
    }

    /// 粒の音量の形の力（2 乗の平均）。形が前と同じなら覚えている値を返す（音を作る途中で
    /// 毎回 [`POWER_STEPS`] 回の計算をしないため）。
    pub(super) fn window_power(&mut self, s: &Shape) -> f32 {
        let key = [s.atk, s.dcy, s.curve];
        if key != self.power_key {
            let sum: f32 = (0..POWER_STEPS)
                .map(|i| {
                    let v = self.envelope(s, (i as f32 + 0.5) / POWER_STEPS as f32);
                    v * v
                })
                .sum();
            self.power_key = key;
            self.power = (sum / POWER_STEPS as f32).max(1e-3);
        }
        self.power
    }
}
