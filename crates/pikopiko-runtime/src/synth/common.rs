//! チップの音源（`ay`・`sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`）の共通の部品：パンの振り分けと
//! チャンネルの混ぜ方、波形メモリの内蔵波形。`#![no_std]`・ヒープなし。
//!
//! 何のためにあるか：
//! - パンと混ぜ方：どのチップも、チャンネルの音に音源ごとの倍率とバランス方式の `%pan` を掛けて
//!   左右に混ぜる（[`Synth::next`](crate::Synth::next)）か、混ぜずにチャンネルごとに出す
//!   （[`Synth::next_tracks`](crate::Synth::next_tracks)）。この 2 つは同じ値を出す約束（`next_tracks` の
//!   和が `next`）なので、式を 1 か所（クレートの中の関数 `mix`・`spread`）に置いて、音源ごとに書き写さないようにする。
//!   音源を足すときは、チャンネルの音（倍率とパンの前）を作る処理だけを書き、ここを呼ぶ。
//! - 波形：`scc`・`dmg` が同じ形の 32 個の波形（符号つき 8 ビット）を持つので、数値をそろえる。
//!
//! 約束：式（掛ける順）を変えると、すべてのチップの音がサンプル単位で変わる（各音源の音のハッシュが見張る）。

#![forbid(unsafe_code)]

/// パン位置の範囲（0〜`PAN_MAX`、中央は `PAN_CENTER`）。実機にはない拡張（音源の外での振り分け）。
pub const PAN_MAX: u8 = 16;
pub const PAN_CENTER: u8 = 8;

/// パン位置から左右の音量（バランス方式：中央は左右とも 1.0、端へ寄せると反対側だけが下がる）。
pub fn pan_gains(pos: u8) -> (f32, f32) {
    let p = pos.min(PAN_MAX) as f32;
    let c = PAN_CENTER as f32;
    (((PAN_MAX as f32 - p) / c).min(1.0), (p / c).min(1.0))
}

/// チャンネルの音 `out` に倍率 `gain` とパン（`pans`、チャンネルの順）を掛けて左右に混ぜる
/// （[`Synth::next`](crate::Synth::next) の形）。`out` と `pans` の短い方の数だけ混ぜる。
///
/// 1 つの値は `s × gain × 左右の音量` の順に掛ける（[`spread`] と同じ順。順を変えると丸めが変わる）。
// チャンネルを混ぜるチップの音源（`mixing_chip`）を 1 つも入れないビルド（`buzzer`・`sfx` だけなど）では使わない
#[cfg_attr(not(mixing_chip), allow(dead_code))]
pub(crate) fn mix(out: &[f32], pans: impl IntoIterator<Item = u8>, gain: f32) -> [f32; 2] {
    let mut l = 0.0f32;
    let mut r = 0.0f32;
    for (s, pan) in out.iter().zip(pans) {
        let (gl, gr) = pan_gains(pan);
        l += s * gain * gl;
        r += s * gain * gr;
    }
    [l, r]
}

/// [`mix`] と同じ値を、混ぜずにチャンネルごとに `dst` へ書く（[`Synth::next_tracks`](crate::Synth::next_tracks)
/// の形）。`dst` の残りのチャンネルは書かない。
// チャンネルを混ぜるチップの音源（`mixing_chip`）を 1 つも入れないビルド（`buzzer`・`sfx` だけなど）では使わない
#[cfg_attr(not(mixing_chip), allow(dead_code))]
pub(crate) fn spread(
    out: &[f32],
    pans: impl IntoIterator<Item = u8>,
    gain: f32,
    dst: &mut [[f32; 2]],
) {
    for ((d, s), pan) in dst.iter_mut().zip(out.iter()).zip(pans) {
        let (gl, gr) = pan_gains(pan);
        *d = [s * gain * gl, s * gain * gr];
    }
}

/// 波形メモリの長さ（SCC・ゲームボーイの波形チャンネルとも 32 個）。
pub use crate::WAVE_LEN;

/// 内蔵の波形の数。`set_tone` の番号 0〜`BUILTIN_WAVES - 1`。
pub const BUILTIN_WAVES: u8 = 8;

/// 内蔵の波形（0 サイン、1 三角、2 のこぎり、3 矩形 50%、4 矩形 25%、5 矩形 12.5%、
/// 6 オルガン、7 奇数倍音）。番号が範囲外なら矩形 50% を返す。
pub fn builtin_wave(tone: u8) -> &'static [i8; WAVE_LEN] {
    match tone {
        0 => &SINE,
        1 => &TRIANGLE,
        2 => &SAW,
        4 => &PULSE25,
        5 => &PULSE12,
        6 => &ORGAN,
        7 => &ODD,
        _ => &SQUARE,
    }
}

/// `wave`（`@wave` の値）を 32 個の波形に写す。短ければ 0 で埋め、長ければ先頭の 32 個だけを使う。
pub fn load_wave(dst: &mut [i8; WAVE_LEN], wave: &[i8]) {
    for (i, d) in dst.iter_mut().enumerate() {
        *d = wave.get(i).copied().unwrap_or(0);
    }
}

const SINE: [i8; 32] = [
    0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49, 25, 0, -25, -49, -71, -90,
    -106, -117, -125, -127, -125, -117, -106, -90, -71, -49, -25,
];
const TRIANGLE: [i8; 32] = [
    0, 15, 31, 47, 63, 79, 95, 111, 127, 112, 96, 80, 64, 48, 32, 16, 0, -15, -31, -47, -63, -79,
    -95, -111, -127, -112, -96, -80, -64, -48, -32, -16,
];
const SAW: [i8; 32] = [
    -128, -120, -112, -104, -96, -87, -79, -71, -63, -54, -46, -38, -30, -22, -13, -5, 3, 11, 20,
    28, 36, 44, 52, 61, 69, 77, 85, 94, 102, 110, 118, 127,
];
const SQUARE: [i8; 32] = [
    127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, 127, -128, -128,
    -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
];
const PULSE25: [i8; 32] = [
    127, 127, 127, 127, 127, 127, 127, 127, -128, -128, -128, -128, -128, -128, -128, -128, -128,
    -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
];
const PULSE12: [i8; 32] = [
    127, 127, 127, 127, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
    -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128, -128,
];
const ORGAN: [i8; 32] = [
    0, 49, 90, 117, 127, 121, 104, 82, 63, 48, 41, 38, 38, 35, 28, 15, 0, -15, -28, -35, -38, -38,
    -41, -48, -63, -82, -104, -121, -127, -117, -90, -49,
];
const ODD: [i8; 32] = [
    0, 75, 120, 127, 110, 97, 99, 113, 120, 113, 99, 97, 110, 127, 120, 75, 0, -75, -120, -127,
    -110, -97, -99, -113, -120, -113, -99, -97, -110, -127, -120, -75,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_is_balanced() {
        assert_eq!(pan_gains(PAN_CENTER), (1.0, 1.0));
        assert_eq!(pan_gains(0), (1.0, 0.0));
        assert_eq!(pan_gains(99), (0.0, 1.0));
    }

    #[test]
    fn spread_sums_to_mix() {
        let out = [0.3f32, -0.7, 0.11, 0.5];
        let pans = [0u8, 5, 8, 16];
        let mut dst = [[9.0f32; 2]; 5];
        spread(&out, pans, 0.35, &mut dst);
        let sum = dst[..4]
            .iter()
            .fold([0.0f32; 2], |a, d| [a[0] + d[0], a[1] + d[1]]);
        assert_eq!(sum, mix(&out, pans, 0.35));
        // 足りないチャンネルの先は書かない
        assert_eq!(dst[4], [9.0; 2]);
    }

    #[test]
    fn load_wave_pads_and_truncates() {
        let mut w = [5i8; WAVE_LEN];
        load_wave(&mut w, &[1, 2, 3]);
        assert_eq!(&w[..4], &[1, 2, 3, 0]);
        let long = [9i8; 40];
        load_wave(&mut w, &long);
        assert!(w.iter().all(|&x| x == 9));
    }

    #[test]
    fn builtin_waves_are_distinct() {
        for a in 0..BUILTIN_WAVES {
            for b in (a + 1)..BUILTIN_WAVES {
                assert_ne!(builtin_wave(a), builtin_wave(b), "{a} {b}");
            }
        }
    }
}
