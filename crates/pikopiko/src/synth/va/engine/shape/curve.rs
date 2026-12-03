//! エンベロープの段の曲がり具合（`acurve`・`dcurve`・`rcurve` など、0〜100、既定 50）。
//!
//! ## 何のためにあるか
//!
//! エンベロープの形は、立ち上がりが直線、減衰と余韻が指数で決まっていた。アナログシンセらしい上に凸の
//! 立ち上がり（すぐ立ち、最後にゆっくり着く）、下に凸の立ち上がり（逆再生のようなスウェル）、直線に近い
//! 減衰（チップ風）、強く曲がった減衰（プラックの「パチッ」の後の長い尾）が作れなかった。段ごとに曲がり
//! 具合を 1 つ持たせ、エディタのグラフで「その段の線だけを曲げる」操作に素直に対応させる。
//!
//! ## 形の作り方（目標を少し越えた所へ向かう 1 次の漸化式）
//!
//! アナログのエンベロープ回路と同じ考え方で、段の目標を少し越えた所（オーバーシュート）へ指数で近づき、
//! 目標に着いたら段を終える。越える量の割合 `r`（段の幅に対する割合）が曲がりを決める：小さいほど強く
//! 曲がり、大きいほど直線に近い。1 サンプルあたり掛け算と足し算 1 回で済む。
//!
//! - 上に凸の立ち上がり・減衰・余韻：`v += (目標 + 越える量 - v) × k`
//! - 下に凸の立ち上がり：0 から少し離した所から指数で育てる `v += (v + r) × (g - 1)`
//!
//! ## 守っている約束
//!
//! - **既定（50）は今までの計算をそのまま通る**（呼ぶ側が [`Curve::Default`] で分ける）。既存の曲の音は
//!   ビット単位で同じ（`tests/va/determinism.rs` のハッシュ）。
//! - **時間のパラメータの長さを変えない**：段の幅いっぱい（立ち上がりは 0 → 1、減衰は 1 → `sustain`、
//!   余韻は 1 → 0）を、時間のパラメータの秒でちょうど進むように係数を決める（`τ = 秒 / ln((1+r)/r)`）。
//!   幅の途中から始めた段（前の音の残りから立ち上がる、`sustain` より下から離すなど）は、その分早く着く
//!   （今までの直線の立ち上がりと同じ考え方）。着く時刻のずれは 1% 以内（強く曲げた段の終わりは、
//!   f32 の細かさで数サンプル遅れることがある）。
//! - 50 のすぐ隣の値でも形が飛ばないよう、減衰・余韻の 50 の `r` は今までの指数（時間で 98%）と同じ曲がり
//!   （`r = e⁻⁴ / (1 - e⁻⁴)`）にそろえてある。立ち上がりの 50 の隣はほぼ直線（`r` = 100）。
//! - `r` と `ln((1+r)/r)` は 0〜100 の整数ごとに 1 回だけ求めて表にする（毎サンプル対数を求めない）。
//!   指数・対数は `m`（`libm`）だけを使う（機種をまたいで同じ音）。

use super::*;
use std::sync::OnceLock;

/// 曲がり具合の既定（今までの形）。
pub(in crate::synth::va::engine) const CURVE_DEFAULT: u32 = 50;

/// 段の進め方（1 サンプルあたりの係数）。[`Curve::attack`]・[`Curve::fall`] で作る。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::synth::va::engine) enum Curve {
    /// 今までの計算（呼ぶ側の元の式を使う）。
    Default,
    /// 目標を越えた所へ近づく（上に凸の立ち上がり・減衰・余韻）。`over` は越える量の割合、`k` は係数。
    Toward { over: f32, k: f32 },
    /// 0 から少し離した所から育つ（下に凸の立ち上がり）。`off` は離す量、`grow` は 1 サンプルの増え方（g - 1）。
    Grow { off: f32, grow: f32 },
}

/// 0〜100 の整数ごとの（越える量の割合 `r`、`ln((1+r)/r)`）。立ち上がり用と、減衰・余韻用。
struct Tables {
    attack: [(f32, f32); 101],
    fall: [(f32, f32); 101],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let entry = |log10_r: f32| {
            let r = m::exp(log10_r * core::f32::consts::LN_10);
            (r, m::ln((1.0 + r) / r))
        };
        // 減衰・余韻の 50：今までの指数（時定数 = 時間 / 4）と同じ曲がり
        let e4 = m::exp(-4.0);
        let mid = m::log10(e4 / (1.0 - e4));
        let mut attack = [(0.0, 0.0); 101];
        let mut fall = [(0.0, 0.0); 101];
        for c in 0..=100usize {
            // 立ち上がり：50 からの離れ具合 0〜1 で、r を 100（ほぼ直線）から 0.001（強い曲がり）へ
            let s = (c as f32 - 50.0).abs() / 50.0;
            attack[c] = entry(2.0 - 5.0 * s);
            // 減衰・余韻：0 で r = 100（ほぼ直線）、50 で今までの曲がり、100 で r = 0.0001（強い曲がり）
            let l = if c <= 50 {
                2.0 + (mid - 2.0) * (c as f32 / 50.0)
            } else {
                mid + (-4.0 - mid) * ((c as f32 - 50.0) / 50.0)
            };
            fall[c] = entry(l);
        }
        Tables { attack, fall }
    })
}

/// `1 - e^(-x)`。1 サンプルあたりの `x` はとても小さい（長い段で 1e-7 ほど）ので、`1 - exp(-x)` を
/// そのまま求めると桁落ちで係数が 1 割ほどずれ、段の長さが変わってしまう。小さい `x` は級数で求める。
fn one_minus_exp_neg(x: f32) -> f32 {
    if x < 1e-3 {
        x * (1.0 - x * (0.5 - x / 6.0))
    } else {
        1.0 - m::exp(-x)
    }
}

/// `e^x - 1`（[`one_minus_exp_neg`] と同じ理由で、小さい `x` は級数で求める）。
fn exp_minus_one(x: f32) -> f32 {
    if x < 1e-3 {
        x * (1.0 + x * (0.5 + x / 6.0))
    } else {
        m::exp(x) - 1.0
    }
}

impl Curve {
    /// 立ち上がり（0 → 1 を `secs` 秒）の進め方。`curve` が 50 なら [`Curve::Default`]。`secs` が 0 以下でも
    /// [`Curve::Default`]（呼ぶ側がすぐ 1 にする）。
    pub(in crate::synth::va::engine) fn attack(curve: u32, secs: f32, sr: f32) -> Self {
        if curve == CURVE_DEFAULT || secs <= 0.0 {
            return Curve::Default;
        }
        let (r, l) = tables().attack[curve.min(100) as usize];
        let per = l / (secs * sr);
        if curve < CURVE_DEFAULT {
            Curve::Toward {
                over: r,
                k: one_minus_exp_neg(per),
            }
        } else {
            Curve::Grow {
                off: r,
                grow: exp_minus_one(per),
            }
        }
    }

    /// 減衰・余韻（幅いっぱいを `secs` 秒で下る）の進め方。`curve` が 50 なら [`Curve::Default`]。
    pub(in crate::synth::va::engine) fn fall(curve: u32, secs: f32, sr: f32) -> Self {
        if curve == CURVE_DEFAULT {
            return Curve::Default;
        }
        let (r, l) = tables().fall[curve.min(100) as usize];
        Curve::Toward {
            over: r,
            k: if secs > 0.0 {
                one_minus_exp_neg(l / (secs * sr))
            } else {
                1.0
            },
        }
    }

    /// 立ち上がりを 1 サンプル進める（[`Curve::Default`] では呼ばない）。1 に着いたら `true`（値は 1 にする）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn rise(self, v: &mut f32) -> bool {
        match self {
            Curve::Toward { over, k } => *v += (1.0 + over - *v) * k,
            Curve::Grow { off, grow } => *v += (*v + off) * grow,
            Curve::Default => {}
        }
        if *v >= 1.0 {
            *v = 1.0;
            true
        } else {
            false
        }
    }

    /// `from` から `to` へ下る段（減衰・余韻）を 1 サンプル進める（[`Curve::Default`] では呼ばない）。
    /// 越える量は段の幅（`from - to`）に対する割合。`to` に着いたら `true`（値は `to` にする）。
    /// 値が `to` より下にあるとき（前の音の残りなど）は、`to` へ上がって止める。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn descend(self, v: &mut f32, from: f32, to: f32) -> bool {
        let Curve::Toward { over, k } = self else {
            return false;
        };
        if *v <= to {
            *v = to;
            return true;
        }
        let target = to - over * (from - to).max(0.0);
        *v += (target - *v) * k;
        if *v <= to {
            *v = to;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// 0 → 1 の立ち上がりを `secs` 秒分進め、途中（半分の時刻）の値と、1 に着いたサンプルを返す。
    fn run_attack(curve: u32, secs: f32) -> (f32, usize) {
        let c = Curve::attack(curve, secs, SR);
        let n = (secs * SR) as usize;
        let mut v = 0.0;
        let mut half = 0.0;
        for i in 0..n * 2 {
            if i == n / 2 {
                half = v;
            }
            if c.rise(&mut v) {
                return (half, i + 1);
            }
        }
        (half, usize::MAX)
    }

    #[test]
    fn default_is_left_to_the_caller() {
        assert_eq!(Curve::attack(50, 0.1, SR), Curve::Default);
        assert_eq!(Curve::fall(50, 0.1, SR), Curve::Default);
        assert_eq!(Curve::attack(20, 0.0, SR), Curve::Default);
    }

    #[test]
    fn attack_bends_both_ways_and_keeps_its_length() {
        let n = (0.2 * SR) as usize;
        let (convex, at_c) = run_attack(10, 0.2);
        let (near, at_n) = run_attack(49, 0.2);
        let (concave, at_v) = run_attack(90, 0.2);
        assert!(convex > 0.6, "{convex}");
        assert!((near - 0.5).abs() < 0.01, "{near}");
        assert!(concave < 0.3, "{concave}");
        for at in [at_c, at_n, at_v] {
            // 1% 以内（強く曲げた終わりは、f32 の細かさで数サンプル遅れる）
            assert!(at.abs_diff(n) <= n / 100, "{at} {n}");
        }
    }

    #[test]
    fn fall_reaches_the_target_on_time() {
        let n = (0.3 * SR) as usize;
        for curve in [0, 25, 49, 51, 75, 100] {
            let c = Curve::fall(curve, 0.3, SR);
            let mut v = 1.0;
            let mut at = usize::MAX;
            for i in 0..n * 2 {
                if c.descend(&mut v, 1.0, 0.4) {
                    at = i + 1;
                    break;
                }
            }
            assert_eq!(v, 0.4);
            assert!(at.abs_diff(n) <= n / 100, "curve {curve}: {at} {n}");
        }
    }

    #[test]
    fn fall_bends_more_as_the_value_grows() {
        // 半分の時刻の値：0 は直線の近く、大きいほど小さい
        let half = |curve| {
            let c = Curve::fall(curve, 0.2, SR);
            let mut v = 1.0;
            for _ in 0..(0.1 * SR) as usize {
                c.descend(&mut v, 1.0, 0.0);
            }
            v
        };
        let (lin, mid, strong) = (half(0), half(51), half(100));
        assert!((lin - 0.5).abs() < 0.02, "{lin}");
        assert!(mid < 0.2 && mid > 0.05, "{mid}");
        assert!(strong < mid, "{strong} {mid}");
    }

    #[test]
    fn below_the_target_settles_there() {
        let c = Curve::fall(20, 0.1, SR);
        let mut v = 0.2;
        assert!(c.descend(&mut v, 1.0, 0.5));
        assert_eq!(v, 0.5);
    }
}
