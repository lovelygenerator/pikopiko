//! 整数だけの計算の部品（2 の累乗、音程から位相の増分、正弦波、乱数）。
//!
//! 浮動小数点を使わないので、FPU のないマイコン（`thumbv6m-none-eabi`）でも軽く、
//! どの機種でも同じ結果になる。

use super::tables::{EXP2_3072, EXP2_48, SINE};

/// 1 半音を 2^32 とした音程（Q32）。
pub(crate) const SEMI: i64 = 1 << 32;

/// `2^(j / 3072)` を 2^30 倍した値（`j` は 1/256 半音の単位、0〜3071）。
fn exp2_frac(j: u32) -> u64 {
    let hi = EXP2_48[(j / 64) as usize] as u64;
    let lo = EXP2_3072[(j % 64) as usize] as u64;
    (hi * lo) >> 30
}

/// `2^(x / 3072)` を 2^16 倍した値（`x` は 1/3072 オクターブの単位）。範囲外は飽和する。
pub(crate) fn exp2_q16(x: i64) -> u64 {
    let oct = x.div_euclid(3072);
    let frac = exp2_frac(x.rem_euclid(3072) as u32); // Q30
    if oct >= 30 {
        return u64::MAX >> 2;
    }
    let shift = oct - 14; // Q30 → Q16 は 14 ビット右
    if shift >= 0 {
        frac << shift
    } else if shift > -64 {
        frac >> (-shift)
    } else {
        0
    }
}

/// 音程（MIDI のノート番号を Q32 にしたもの。69 = A4 = 440Hz）から、1 サンプルあたりの
/// 位相の増分（1 周期 = 2^32）を求める。ナイキスト周波数を超える分は飽和する。
pub(crate) fn pitch_to_inc(key_q32: i64, sample_rate: u32) -> u32 {
    // 1/256 半音（= 1/3072 オクターブ）単位
    let j = (key_q32 - 69 * SEMI) >> 24;
    let oct = j.div_euclid(3072);
    let ratio = exp2_frac(j.rem_euclid(3072) as u32); // Q30、1〜2
    let base = (440u64 << 32) / sample_rate.max(1) as u64; // 440Hz の増分
    let v = ((base as u128 * ratio as u128) >> 30).min(u64::MAX as u128) as u64;
    let v = if oct >= 0 {
        if oct > 20 {
            u64::MAX
        } else {
            v.saturating_mul(1u64 << oct)
        }
    } else if oct > -64 {
        v >> (-oct)
    } else {
        0
    };
    v.min(0x7fff_ffff) as u32
}

/// 正弦波（位相は 1 周期 = 2^32、値は ±32767）。表の間は直線でつなぐ。
pub(crate) fn sine(phase: u32) -> i32 {
    let i = (phase >> 24) as usize;
    let f = ((phase >> 8) & 0xffff) as i32;
    let a = SINE[i] as i32;
    let b = SINE[(i + 1) & 255] as i32;
    a + (((b - a) * f) >> 16)
}

/// シード固定の乱数（xorshift64*）。同じシードなら、どの機種でも同じ並びになる。
/// 音源共通の部品。
pub use crate::kit::Rng;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a4_is_440hz() {
        let inc = pitch_to_inc(69 * SEMI, 44_100);
        // 440 / 44100 * 2^32 = 42852281.8
        assert!((inc as i64 - 42_852_282).abs() <= 2, "{inc}");
        // 1 オクターブ上は 2 倍
        let up = pitch_to_inc(81 * SEMI, 44_100);
        assert!((up as i64 - 2 * inc as i64).abs() <= 4);
        let down = pitch_to_inc(57 * SEMI, 44_100);
        assert!((2 * down as i64 - inc as i64).abs() <= 4);
    }

    #[test]
    fn exp2_q16_matches_powers_of_two() {
        assert_eq!(exp2_q16(0), 1 << 16);
        assert_eq!(exp2_q16(3072), 2 << 16);
        assert_eq!(exp2_q16(-3072), 1 << 15);
        assert_eq!(exp2_q16(3072 * 10), 1024 << 16);
    }

    #[test]
    fn sine_has_the_right_shape() {
        assert_eq!(sine(0), 0);
        assert!((sine(1 << 30) - 32767).abs() <= 1);
        assert!((sine(3 << 30) + 32767).abs() <= 1);
    }
}
