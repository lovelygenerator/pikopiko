//! 1 段の双二次フィルター（biquad）の係数と、左右の状態。
//!
//! 係数の計算（[`super::band`]）と、サンプルごとの処理（ここ）を分けてある。係数は
//! 呼び出し側のスレッドで前もって作り、オーディオスレッドでは掛け算と足し算だけをする
//! （三角関数を呼ばない・確保しない）。

/// 1 段の係数。`a0` で割ってそろえた形で持つ。
///
/// `y[n] = b0·x[n] + b1·x[n-1] + b2·x[n-2] − a1·y[n-1] − a2·y[n-2]`
///
/// 1 次のフィルターは `b2 = a2 = 0` として同じ形に入れる。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Coeffs {
    pub(super) b0: f32,
    pub(super) b1: f32,
    pub(super) b2: f32,
    pub(super) a1: f32,
    pub(super) a2: f32,
}

impl Coeffs {
    /// 何もしない（入力をそのまま出す）係数。
    pub(super) const IDENTITY: Coeffs = Coeffs {
        b0: 1.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
    };

    /// 係数がすべて有限の値か。設計の計算で NaN・無限大が出たときに、何もしない係数へ戻すのに使う。
    pub(super) fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }
}

/// 1 段・1 チャンネルの状態（転置直接形 II。係数を差し替えても発散しにくく、状態が 2 つで済む）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct State {
    z1: f32,
    z2: f32,
}

/// これより小さい状態は 0 にする。無音が続いたときに非正規化数になり、
/// 機種によっては計算がとても遅くなる（オーディオスレッドの時間切れ）のを防ぐ。
const DENORMAL: f32 = 1.0e-20;

impl State {
    /// 1 サンプル進める。
    #[inline]
    pub(super) fn process(&mut self, c: &Coeffs, x: f32) -> f32 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        if self.z1.abs() < DENORMAL {
            self.z1 = 0.0;
        }
        if self.z2.abs() < DENORMAL {
            self.z2 = 0.0;
        }
        y
    }

    /// 状態を消す（無音から始め直す）。
    pub(super) fn clear(&mut self) {
        *self = State::default();
    }
}

#[cfg(test)]
mod tests {
    use super::{Coeffs, State};

    #[test]
    fn identity_passes_input_through() {
        let mut s = State::default();
        for x in [0.5, -0.25, 1.0, 0.0] {
            assert_eq!(s.process(&Coeffs::IDENTITY, x), x);
        }
    }

    #[test]
    fn tiny_state_is_flushed_to_zero() {
        // 1 次のローパス相当の係数で、ごく小さい入力の後に無音を続けると状態は 0 になる
        let c = Coeffs {
            b0: 0.5,
            b1: 0.5,
            b2: 0.0,
            a1: -0.5,
            a2: 0.0,
        };
        let mut s = State::default();
        s.process(&c, 1.0e-19);
        for _ in 0..200 {
            s.process(&c, 0.0);
        }
        assert_eq!(s, State::default());
    }
}
