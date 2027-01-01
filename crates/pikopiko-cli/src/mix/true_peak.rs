//! サンプルの間の山も含めた最大値（トゥルーピーク）。
//!
//! 何のためにあるか：サンプルの値が ±1 に収まっていても、つないだ波形はその間で ±1 を超えることがある。
//! 再生機器や MP3・AAC への変換で割れるのは、この山による。ITU-R BS.1770 と同じく 4 倍の細かさで間を求める。

/// サンプルの間を何等分して見るか。
const STEPS: usize = 4;
/// 間の値を求めるのに使う、片側のサンプルの数。
const HALF: usize = 12;
/// 間の山が、すぐ隣のサンプルの大きさの何倍まで高くなりうるとみなすか（これより小さい所は計算を省く）。
const NEAR_PEAK: f32 = 0.5;

/// 最大値（dBTP）。無音なら -120。
pub(super) fn true_peak_db(samples: &[[f32; 2]]) -> f32 {
    let peak = samples.iter().flatten().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak <= 0.0 {
        return -120.0;
    }
    let kernels = kernels();
    let mut max = peak;
    for ch in 0..2 {
        for i in 0..samples.len().saturating_sub(1) {
            // 山は大きいサンプルのそばにしかできない
            if samples[i][ch].abs().max(samples[i + 1][ch].abs()) < peak * NEAR_PEAK {
                continue;
            }
            for kernel in &kernels {
                let y: f32 = kernel
                    .iter()
                    .enumerate()
                    .map(|(k, w)| {
                        let at = (i + 1 + k).checked_sub(HALF);
                        at.and_then(|at| samples.get(at)).map_or(0.0, |f| f[ch] * w)
                    })
                    .sum();
                max = max.max(y.abs());
            }
        }
    }
    20.0 * max.log10()
}

/// 間の位置ごとの重み（ハン窓をかけた sinc）。`k` 番目は、左のサンプルから数えて `k + 1 - HALF` 番目に掛ける。
fn kernels() -> Vec<[f32; 2 * HALF]> {
    use std::f32::consts::PI;
    (1..STEPS)
        .map(|step| {
            let frac = step as f32 / STEPS as f32;
            std::array::from_fn(|k| {
                let x = k as f32 + 1.0 - HALF as f32 - frac;
                let window = 0.5 + 0.5 * (PI * x / HALF as f32).cos();
                (PI * x).sin() / (PI * x) * window
            })
        })
        .collect()
}
