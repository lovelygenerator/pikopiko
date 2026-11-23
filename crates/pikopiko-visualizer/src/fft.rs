//! 基数 2 の FFT（その場で計算）。外部のクレートを使わず、窓の長さを固定にして小さく保つ。

use std::f32::consts::TAU;

/// 長さ `n`（2 の冪）の回転因子 `exp(-2πik/n)`（k = 0..n/2）を作る。
pub(crate) fn twiddles(n: usize) -> Vec<(f32, f32)> {
    (0..n / 2)
        .map(|k| {
            let a = -TAU * k as f32 / n as f32;
            (a.cos(), a.sin())
        })
        .collect()
}

/// ハン窓。
pub(crate) fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (TAU * i as f32 / n as f32).cos())
        .collect()
}

/// `re`・`im`（同じ長さ、2 の冪）をその場で周波数領域にする。`twiddle` は [`twiddles`] の結果。
pub(crate) fn fft(re: &mut [f32], im: &mut [f32], twiddle: &[(f32, f32)]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n && twiddle.len() == n / 2);
    // ビット反転の並べ替え
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let step = n / len;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = twiddle[k * step];
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}
