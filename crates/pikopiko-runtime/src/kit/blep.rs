//! 帯域制限した段差（2 点の polyBLEP）。チップ音源の矩形波・段の波形の折り返しを減らす。
//!
//! 何のためにあるか：チップ音源は、波形の値をサンプルの時点で拾うだけだと、高い音で折り返しの
//! ざらつきが出る（実機の出力にはない、まねたときだけの雑音）。値が飛ぶ（段差）たびに、その時刻が
//! サンプルの間のどこだったか（`ago`）から、前後 2 つのサンプルを 2 次式で補って、段差をなめらかに
//! する。一般的なエミュレーターの帯域制限した段差の合成（BLEP）を、いちばん軽い形にしたもの。
//!
//! 守っている約束：
//! - 出す音は 1 サンプル遅れる（段差の前のサンプルも補うため）。補わない（段差がない）なら、値は
//!   遅れるだけで変わらない。
//! - `no_std`・ヒープなし・四則演算だけ（どの機種でも同じ値）。
//!
//! 使い方：サンプルを作る途中で、段差のたびに [`Blep::step`] を呼び、最後に素の値（段差の後の値）を
//! [`Blep::process`] に渡すと、1 サンプル前の補った値が返る。

/// 1 本の音の流れの、帯域制限した段差の状態。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Blep {
    /// まだ出していない 1 つ前のサンプル（補う前の値）と、それに足す補い。
    prev: f32,
    prev_corr: f32,
    /// 今のサンプルに足す補い。
    cur_corr: f32,
}

impl Blep {
    /// 状態が空のもの（`const` で使える）。
    pub const NEW: Blep = Blep {
        prev: 0.0,
        prev_corr: 0.0,
        cur_corr: 0.0,
    };

    /// 今のサンプルの `ago` サンプル前（0〜1）に、高さ `h`（後 − 前）の段差があった。
    #[inline(always)]
    pub fn step(&mut self, h: f32, ago: f32) {
        let a = ago.clamp(0.0, 1.0);
        let b = 1.0 - a;
        self.prev_corr += 0.5 * h * a * a;
        self.cur_corr -= 0.5 * h * b * b;
    }

    /// 今のサンプルの素の値 `naive` を受け取り、1 サンプル前の補った値を返す。
    #[inline(always)]
    pub fn process(&mut self, naive: f32) -> f32 {
        let out = self.prev + self.prev_corr;
        self.prev = naive + self.cur_corr;
        self.prev_corr = 0.0;
        self.cur_corr = 0.0;
        out
    }

    /// 段の波形（`size` 段。矩形波のデューティ列・波形メモリ）を 1 サンプル分進める。`counter` に
    /// 1 サンプルのクロック数 `clock` を足し、`period` を超えるたびに段を 1 つ進め、段の値
    /// `level(段)` が変わったら、その時刻（残ったカウンタ ÷ `clock` サンプル前）で段差を補う。
    ///
    /// 単位：`counter`・`period`・`clock` は同じ単位（チップ音源の「クロック数 × サンプルレート」）。
    /// `band_limit` が偽のとき、または 1 サンプルに [`Blep::MAX_STEPS`] を超えて進む（周波数が
    /// サンプルレートよりずっと高い）ときは、割り算で一度に進めて補わない（1 段ずつ進めたときと
    /// 同じ段になる）。
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        counter: &mut u64,
        period: u64,
        clock: u64,
        step: &mut u8,
        size: u8,
        band_limit: bool,
        level: impl Fn(u8) -> f32,
    ) {
        *counter += clock;
        if period == 0 || *counter < period {
            return;
        }
        let steps = *counter / period;
        if band_limit && steps <= Self::MAX_STEPS {
            for _ in 0..steps {
                *counter -= period;
                let old = level(*step);
                *step = (*step + 1) % size;
                let h = level(*step) - old;
                if h != 0.0 {
                    self.step(h, *counter as f32 / clock as f32);
                }
            }
        } else {
            *counter -= steps * period;
            *step = ((*step as u64 + steps) % size as u64) as u8;
        }
    }

    /// [`Blep::advance`] が 1 段ずつ進めて補う、1 サンプルあたりの段の数の上限。
    pub const MAX_STEPS: u64 = 64;
}

/// テスト用：`x` の `hz` の成分の大きさ（Goertzel）。チップ音源の折り返しのテストで使う。
#[cfg(test)]
pub(crate) fn tone_at(x: &[f32], hz: f32, sample_rate: f32) -> f32 {
    let w = 2.0 * core::f32::consts::PI * hz / sample_rate;
    // cos は 2 次の漸化式で求める（テスト用なので精度は足りる）
    let k = 2.0 * cos_approx(w);
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &v in x {
        let s0 = v + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let p = s1 * s1 + s2 * s2 - k * s1 * s2;
    if p > 0.0 {
        sqrt_approx(p) / x.len() as f32
    } else {
        0.0
    }
}

#[cfg(test)]
fn cos_approx(x: f32) -> f32 {
    // テイラー展開（0〜π の範囲で十分な精度になるまで項を足す）
    let mut sum = 1.0f32;
    let mut term = 1.0f32;
    for n in 1..20 {
        term *= -x * x / ((2 * n - 1) * (2 * n)) as f32;
        sum += term;
    }
    sum
}

#[cfg(test)]
fn sqrt_approx(v: f32) -> f32 {
    let mut x = v.max(1e-30);
    for _ in 0..30 {
        x = 0.5 * (x + v / x);
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 段差がなければ 1 サンプル遅れるだけ。段差はサンプルの間の位置に応じて前後に分かれ、
    /// ちょうどサンプルの時点なら半分ずつ補う。
    #[test]
    fn delays_and_smooths_steps() {
        let mut b = Blep::NEW;
        assert_eq!(b.process(0.3), 0.0);
        assert_eq!(b.process(0.3), 0.3);
        // 今のサンプルの直前（ago 0）に 0 → 1：前は変わらず、今は半分
        let mut b = Blep::NEW;
        b.process(0.0);
        b.step(1.0, 0.0);
        let before = b.process(1.0);
        let at = b.process(1.0);
        assert_eq!(before, 0.0);
        assert_eq!(at, 0.5);
        // 1 つ前のサンプルの直後（ago 1）：前が半分、今は 1
        let mut b = Blep::NEW;
        b.process(0.0);
        b.step(1.0, 1.0);
        assert_eq!(b.process(1.0), 0.5);
        assert_eq!(b.process(1.0), 1.0);
    }
}
