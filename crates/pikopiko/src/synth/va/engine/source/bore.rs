//! 息で鳴らす物理モデル（管 `@18` の `tube.rs`・リード `@26` の `reed.rs`）が共有する部品。
//!
//! **何のためか**：どちらも「息の強さが立ち上がり、管の遅延線を音が往復し、直流を除いて出す」作りで、
//! 遅延線の読み方・反射のローパスの遅れの補正・直流を除くフィルター・息の動きは同じ式になる。式を 2 か所に
//! 書くと、片方だけ直して音程や音の消え方がずれるので、ここに 1 つだけ置く。音色ごとに違う所（リードや
//! ジェットの非線形・定数・乱数の種）はそれぞれのファイルに残す。
//!
//! 約束：
//! - 状態は呼ぶ側の枠が持ち、ここでは確保しない。毎サンプル呼ぶものは `#[inline(always)]`。
//! - 三角関数は `m` だけ。計算の順も音のうち（変えると下の桁が変わる。`tests/va/determinism.rs` の
//!   ハッシュが見張る）。

use super::*;

/// 息の強さ・振れ幅をこれより小さくなったら 0 にする（非正規化数で計算が遅くならないように）。
const SILENT: f32 = 1e-9;

/// 直流を除くフィルター（`mixer::fx::drive` の `DcBlock`）の係数。管の中の値から直流を除く分なので、
/// サンプルレートによらず決まった値にする（音色の一部。変えると音が変わる）。
pub(in crate::synth::va::engine) const DC_POLE: f32 = 0.995;

/// 息の強さ `level`（0〜1）を 1 サンプル進める。鍵を押している間（`gate`）は 1 へ時定数 `attack` 秒で、
/// 離すと 0 へ `release` 秒で近づく。
#[inline(always)]
pub(in crate::synth::va::engine) fn blow(
    level: &mut f32,
    gate: bool,
    attack: f32,
    release: f32,
    sr: f32,
) {
    let (target, t) = if gate { (1.0, attack) } else { (0.0, release) };
    *level += (target - *level) / (t * sr);
    if *level < SILENT {
        *level = 0.0;
    }
}

/// 枠 `slot` の乱数の種：トラックの種 `seed` を枠ごとにずらし、音色の目印 `salt` を混ぜる（同じトラック・
/// 同じ枠でも、管とリードで別の並びになる）。
pub(in crate::synth::va::engine) fn slot_seed(seed: u32, slot: usize, salt: u32) -> u32 {
    seed ^ (slot as u32).wrapping_mul(0x9E37_79B9) ^ salt
}

/// 1 次のローパス `y = (1−pole)·x + pole·y₁` の、角周波数 `w0`（ラジアン / サンプル）での遅れ（サンプル）。
/// ループの長さからこれを引くと、反射を暗くしても音程が変わらない。
pub(in crate::synth::va::engine) fn lowpass_delay(pole: f32, w0: f32) -> f32 {
    m::atan2(pole * m::sin(w0), 1.0 - pole * m::cos(w0)) / w0
}

/// 長さが 2 の累乗の遅延線（書く位置 `w`、`mask` = 長さ − 1）を `delay` サンプル前から読む（直線の補間）。
#[inline(always)]
pub(in crate::synth::va::engine) fn read_delay(
    buf: &[f32],
    w: usize,
    delay: f32,
    mask: usize,
) -> f32 {
    let i = delay as usize;
    let f = delay - i as f32;
    let a = buf[w.wrapping_sub(i) & mask];
    let b = buf[w.wrapping_sub(i + 1) & mask];
    a + (b - a) * f
}

/// 物理モデル（弦・管・リード）の単体テストが共有する補助。
#[cfg(test)]
pub(in crate::synth::va::engine) mod testing {
    use super::*;

    /// 全部のパラメータを既定値にした配列。
    pub(in crate::synth::va::engine) fn default_params() -> [u32; param::COUNT] {
        let mut p = [0u32; param::COUNT];
        for (v, info) in p.iter_mut().zip(PARAMS.iter()) {
            *v = info.default;
        }
        p
    }

    /// サンプルレート `sr` の音の、周波数 `hz` の大きさ（Goertzel。窓なし、比べるだけに使う）。
    pub(in crate::synth::va::engine) fn power_at(out: &[f32], sr: f32, hz: f32) -> f64 {
        let coef = 2.0 * (core::f64::consts::TAU * f64::from(hz) / f64::from(sr)).cos();
        let (mut s1, mut s2) = (0.0f64, 0.0f64);
        for &v in out {
            let s0 = f64::from(v) + coef * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coef * s1 * s2
    }
}
