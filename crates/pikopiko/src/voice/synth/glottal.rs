//! 声帯の音：Rosenberg のパルスの微分を倍音ごとの振幅と位相にした表（歌う前に 1 回作る）。

use super::*;

/// 表に持つ倍音の数（ド＝60Hz の声でも上限まで届く数）。
const HARMONICS: usize = 170;
/// Rosenberg のパルスの微分を 1 周期の表にして、倍音ごとの `(振幅×cos 位相, 振幅×sin 位相)` に分ける
/// （歌う前に 1 回）。最大の倍音の振幅で割ってそろえる。
pub(super) fn glottal_harmonics(open_q: f32) -> Vec<(f32, f32)> {
    const N: usize = 4096;
    let (tp, tn) = (open_q * 0.6, open_q * 0.4); // 開いていく時間・閉じていく時間（周期に対する割合）
    let flow: Vec<f32> = (0..N)
        .map(|i| {
            let t = i as f32 / N as f32;
            if t < tp {
                0.5 * (1.0 - m::cos(PI * t / tp))
            } else if t < tp + tn {
                m::cos(PI * (t - tp) / (2.0 * tn))
            } else {
                0.0
            }
        })
        .collect();
    let d: Vec<f32> = (0..N).map(|i| flow[(i + 1) % N] - flow[i]).collect();
    let h: Vec<(f32, f32)> = (1..=HARMONICS)
        .map(|h| {
            let (mut re, mut im) = (0.0_f32, 0.0_f32);
            for (i, x) in d.iter().enumerate() {
                let w = 2.0 * PI * ((h * i) % N) as f32 / N as f32;
                re += x * m::cos(w);
                im -= x * m::sin(w);
            }
            (re, im)
        })
        .collect();
    let peak = h
        .iter()
        .map(|(re, im)| (re * re + im * im).sqrt())
        .fold(0.0, f32::max)
        .max(1e-9);
    h.into_iter()
        .map(|(re, im)| (re / peak, im / peak))
        .collect()
}

/// 声帯の倍音の表（`oq` ごと）。[`Singer::set_harmonics`] に渡す。時間がかかり、確保する。
pub(crate) fn harmonics(open_q: f32) -> Vec<(f32, f32)> {
    glottal_harmonics(open_q)
}
