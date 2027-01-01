//! FFT（外部のクレートを使わない）。窓をかけた実数の波形から、ビンごとのパワー（`|X[k]|²`、k = 0..=n/2）を求める。
//!
//! - [`Plan`]：基数 2 の複素 FFT（その場で計算）。窓の長さを固定にして、ビット反転で入れ替える組と、段ごとに
//!   並べ直した回転因子を作るときに持つ。毎回の計算では表を引くだけにして、添字の計算と配列の範囲の検査を内側の
//!   ループから外す（内側のループは連続した配列を並べて進むので、コンパイラーがまとめて計算しやすい）。
//!   計算の中身（どの値にどの回転因子を、どの順で掛けて足すか）は、表を持たずに毎回求める素直な形と同じで、
//!   結果はビット単位で同じ（`tests` が見張る）。
//! - [`RealFft`]：実数の入力向けの FFT。長さ n の実数の波形を、偶数番目を実部・奇数番目を虚部にした長さ n/2 の
//!   複素数の列にして [`Plan`] で 1 回変換し、後処理で偶数番目と奇数番目のスペクトルに分けてから長さ n の
//!   スペクトルに合わせる（実数入力の FFT のよく知られた形）。長さ n の複素 FFT に虚部 0 を入れて回すより、
//!   計算がおよそ半分になる。
//!
//! 実数入力の形は、長さ n の複素 FFT とは足し算の順が違うので、結果は丸めの分だけ違う（ビット単位では
//! 一致しない）。違いは一番強いビンに対して −100 dB 以内（`tests` が f64 の素直な DFT と比べて見張る。
//! バーの強さは下限 −66 dB からの位置なので、見た目には出ない大きさ）。

use std::f32::consts::TAU;

/// 長さ `n`（2 の冪）の回転因子 `exp(-2πik/n)`（k = 0..n/2）を作る。
fn twiddles(n: usize) -> Vec<(f32, f32)> {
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

/// 長さを決めた複素 FFT の表。作るときに確保し、[`Plan::run`] は確保しない。
pub(crate) struct Plan {
    n: usize,
    /// ビット反転の並べ替えで入れ替える組（`i < j`）。並べ替えの順に並ぶ。
    swaps: Vec<(u32, u32)>,
    /// 段ごとの回転因子を、段の順につないだもの。長さ `len` の段の分は `len / 2` 個で、
    /// k 番目は長さ `n` の回転因子の `k * (n / len)` 番目（表を持たない形で引く値と同じ）。
    stage_re: Vec<f32>,
    stage_im: Vec<f32>,
}

impl Plan {
    /// 長さ `n`（2 の冪、2 以上）の表を作る。
    pub(crate) fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n >= 2);
        let mut swaps = Vec::new();
        let mut j = 0;
        for i in 1..n {
            let mut bit = n >> 1;
            while j & bit != 0 {
                j ^= bit;
                bit >>= 1;
            }
            j |= bit;
            if i < j {
                swaps.push((i as u32, j as u32));
            }
        }
        let twiddle = twiddles(n);
        let (mut stage_re, mut stage_im) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let mut len = 2;
        while len <= n {
            let step = n / len;
            for k in 0..len / 2 {
                let (wr, wi) = twiddle[k * step];
                stage_re.push(wr);
                stage_im.push(wi);
            }
            len <<= 1;
        }
        Plan {
            n,
            swaps,
            stage_re,
            stage_im,
        }
    }

    /// `re`・`im`（長さは [`Plan::new`] の `n`）をその場で周波数領域にする。
    pub(crate) fn run(&self, re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        assert!(re.len() == n && im.len() == n);
        for &(i, j) in &self.swaps {
            re.swap(i as usize, j as usize);
            im.swap(i as usize, j as usize);
        }
        let mut len = 2;
        let mut offset = 0;
        while len <= n {
            let half = len / 2;
            let (wr, wi) = (
                &self.stage_re[offset..offset + half],
                &self.stage_im[offset..offset + half],
            );
            for (chunk_re, chunk_im) in re.chunks_exact_mut(len).zip(im.chunks_exact_mut(len)) {
                let (a_re, b_re) = chunk_re.split_at_mut(half);
                let (a_im, b_im) = chunk_im.split_at_mut(half);
                // どれも長さ `half` なので、下の添字の範囲の検査はコンパイラーが外せる
                let (b_re, a_im, b_im) = (&mut b_re[..half], &mut a_im[..half], &mut b_im[..half]);
                for k in 0..half {
                    let (wr, wi) = (wr[k], wi[k]);
                    let tr = b_re[k] * wr - b_im[k] * wi;
                    let ti = b_re[k] * wi + b_im[k] * wr;
                    b_re[k] = a_re[k] - tr;
                    b_im[k] = a_im[k] - ti;
                    a_re[k] += tr;
                    a_im[k] += ti;
                }
            }
            offset += half;
            len <<= 1;
        }
    }
}

/// 実数の波形（長さ `n`）からビンごとのパワーを求める FFT。作るときに表と作業用の配列を確保し、
/// [`RealFft::power`] は確保しない。
///
/// 長さ n の複素 FFT の代わりに、長さ n/2 の複素 FFT（[`Plan`]）1 回と後処理で同じスペクトルを求める
/// （速さのため。結果の違いは丸めの分だけ。モジュールの説明を参照）。
pub(crate) struct RealFft {
    n: usize,
    /// 長さ n/2 の複素 FFT の表。
    half: Plan,
    /// 後処理の回転因子 `exp(-2πik/n)`（k = 0..n/2）。角度の丸めが結果の誤差に乗らないよう f64 で求めて
    /// f32 に丸める（作るときだけの計算）。
    post_re: Vec<f32>,
    post_im: Vec<f32>,
    /// 作業用（長さ n/2）。偶数番目のサンプルを実部、奇数番目を虚部に入れて変換する。
    re: Vec<f32>,
    im: Vec<f32>,
}

impl RealFft {
    /// 長さ `n`（2 の冪、4 以上）の表を作る。
    pub(crate) fn new(n: usize) -> Self {
        debug_assert!(n.is_power_of_two() && n >= 4);
        let m = n / 2;
        let (post_re, post_im) = (0..m)
            .map(|k| {
                let a = -std::f64::consts::TAU * k as f64 / n as f64;
                (a.cos() as f32, a.sin() as f32)
            })
            .unzip();
        RealFft {
            n,
            half: Plan::new(m),
            post_re,
            post_im,
            re: vec![0.0; m],
            im: vec![0.0; m],
        }
    }

    /// `samples` に `window` をかけた波形のパワー `|X[k]|²`（k = 0..=n/2、正規化しない）を `power` に書く。
    /// 有限でないサンプル（NaN・無限大）は 0 として扱う。
    ///
    /// # Panics
    ///
    /// `samples`・`window` の長さが n でないとき、`power` の長さが n/2 + 1 でないとき。
    pub(crate) fn power(&mut self, samples: &[f32], window: &[f32], power: &mut [f32]) {
        let (n, m) = (self.n, self.n / 2);
        assert!(samples.len() == n && window.len() == n && power.len() == m + 1);
        // 窓をかけ、偶数番目を実部・奇数番目を虚部にした長さ n/2 の複素数の列 z にする
        for (((r, i), s), w) in self
            .re
            .iter_mut()
            .zip(&mut self.im)
            .zip(samples.chunks_exact(2))
            .zip(window.chunks_exact(2))
        {
            *r = if s[0].is_finite() { s[0] * w[0] } else { 0.0 };
            *i = if s[1].is_finite() { s[1] * w[1] } else { 0.0 };
        }
        self.half.run(&mut self.re, &mut self.im);

        // 後処理。Z = FFT(z) から、偶数番目のスペクトル E[k] = (Z[k] + conj(Z[m-k])) / 2 と
        // 奇数番目のスペクトル O[k] = (Z[k] - conj(Z[m-k])) / 2i に分け、X[k] = E[k] + W^k O[k]
        // （W = exp(-2πi/n)）で合わせる。k = 0 と k = m は Z[0] の実部と虚部の和と差になる
        let (re, im) = (&self.re[..], &self.im[..]);
        power[0] = (re[0] + im[0]) * (re[0] + im[0]);
        power[m] = (re[0] - im[0]) * (re[0] - im[0]);
        // k = 1..m と、その相手 m-k（後ろから逆の順）を並べて進む
        for ((((p, (&zr, &zi)), (&cr, &ci)), &wr), &wi) in power[1..m]
            .iter_mut()
            .zip(re[1..].iter().zip(&im[1..]))
            .zip(re[1..].iter().rev().zip(im[1..].iter().rev()))
            .zip(&self.post_re[1..])
            .zip(&self.post_im[1..])
        {
            // (cr, ci) は Z[m-k]。その共役を使うので、虚部の符号を逆にして読む
            let ci = -ci;
            let (er, ei) = (0.5 * (zr + cr), 0.5 * (zi + ci));
            let (or, oi) = (0.5 * (zi - ci), -0.5 * (zr - cr));
            let xr = er + (or * wr - oi * wi);
            let xi = ei + (or * wi + oi * wr);
            *p = xr * xr + xi * xi;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 表を持たずに毎回求める素直な形。[`Plan::run`] がこれとビット単位で同じ結果になることを見張る。
    fn reference(re: &mut [f32], im: &mut [f32], twiddle: &[(f32, f32)]) {
        let n = re.len();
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

    /// シード固定の -0.5〜0.5 の乱数の列。
    fn noise(n: usize, seed: u32) -> Vec<f32> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x >> 8) as f32 / (1u32 << 24) as f32 - 0.5
            })
            .collect()
    }

    #[test]
    fn plan_matches_the_plain_form_bit_for_bit() {
        for n in [2usize, 4, 8, 256, 2048, 8192] {
            let src = noise(n, 12345);
            let (mut re, mut im) = (src.clone(), vec![0.0f32; n]);
            let (mut re2, mut im2) = (src, vec![0.0f32; n]);
            Plan::new(n).run(&mut re, &mut im);
            reference(&mut re2, &mut im2, &twiddles(n));
            let bits = |v: &[f32]| v.iter().map(|f| f.to_bits()).collect::<Vec<_>>();
            assert_eq!(bits(&re), bits(&re2), "re n={n}");
            assert_eq!(bits(&im), bits(&im2), "im n={n}");
        }
    }

    /// 実数入力の FFT の許す誤差：大きさ（パワーの平方根）の差を、一番強いビンの大きさに対する比で見て
    /// 1e-5（−100 dB）まで。測ると −130〜−165 dB（f32 の丸め）で、余裕を 30 dB 取る。バーの強さは −66 dB を下限にした dB の位置なので、この差は見た目に出ない。
    const TOLERANCE: f64 = 1e-5;

    /// `power` と、f64 で求めた参照のパワー `expected` の、大きさの差の最大（一番強いビンに対する比）。
    fn worst_relative_error(power: &[f32], expected: &[f64]) -> f64 {
        let peak = expected.iter().fold(0.0f64, |m, &p| m.max(p.sqrt()));
        power
            .iter()
            .zip(expected)
            .map(|(&p, &q)| ((p as f64).sqrt() - q.sqrt()).abs())
            .fold(0.0, f64::max)
            / peak
    }

    /// 窓をかけた波形（有限でないサンプルは 0）を f64 にしたもの。
    fn windowed(samples: &[f32], window: &[f32]) -> Vec<f64> {
        samples
            .iter()
            .zip(window)
            .map(|(&s, &w)| if s.is_finite() { (s * w) as f64 } else { 0.0 })
            .collect()
    }

    /// f64 で素直に求めた DFT のパワー（k = 0..=n/2）。
    fn dft_power(x: &[f64]) -> Vec<f64> {
        let n = x.len();
        let (cos, sin): (Vec<f64>, Vec<f64>) = (0..n)
            .map(|j| {
                let a = -std::f64::consts::TAU * j as f64 / n as f64;
                (a.cos(), a.sin())
            })
            .unzip();
        (0..=n / 2)
            .map(|k| {
                let (mut re, mut im) = (0.0f64, 0.0f64);
                for (j, &v) in x.iter().enumerate() {
                    let t = (j * k) % n;
                    re += v * cos[t];
                    im += v * sin[t];
                }
                re * re + im * im
            })
            .collect()
    }

    /// 確かめる波形：乱数、直流を足した乱数（0 番のビン）、ビンの上に乗る正弦波と最後のビン（n/2）に乗る
    /// 交互の符号、有限でない値を含む波形。
    fn signals(n: usize) -> Vec<Vec<f32>> {
        let mut broken = noise(n, 99);
        broken[3] = f32::NAN;
        broken[n / 2 + 1] = f32::INFINITY;
        vec![
            noise(n, 1),
            noise(n, 2).iter().map(|v| v + 0.3).collect(),
            (0..n)
                .map(|i| {
                    let alt = if i % 2 == 0 { 0.2 } else { -0.2 };
                    0.7 * (TAU * (n / 8) as f32 * i as f32 / n as f32).sin() + alt
                })
                .collect(),
            broken,
        ]
    }

    #[test]
    fn real_fft_matches_a_plain_dft_within_tolerance() {
        // f64 の DFT は窓の長さの 2 乗かかるので、既定の窓（2048）まで
        for n in [4usize, 8, 256, 2048] {
            let window = hann(n);
            let mut fft = RealFft::new(n);
            let mut power = vec![0.0f32; n / 2 + 1];
            for (i, x) in signals(n).iter().enumerate() {
                fft.power(x, &window, &mut power);
                let err = worst_relative_error(&power, &dft_power(&windowed(x, &window)));
                assert!(err <= TOLERANCE, "n={n} 波形 {i}: {err:e}");
            }
        }
    }

    /// f64 の複素 FFT（素直な再帰の形）。長い窓の参照に使う。
    fn fft_f64(x: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let n = x.len();
        if n == 1 {
            return x.to_vec();
        }
        let even: Vec<_> = x.iter().step_by(2).copied().collect();
        let odd: Vec<_> = x.iter().skip(1).step_by(2).copied().collect();
        let (e, o) = (fft_f64(&even), fft_f64(&odd));
        let mut out = vec![(0.0, 0.0); n];
        for k in 0..n / 2 {
            let a = -std::f64::consts::TAU * k as f64 / n as f64;
            let (wr, wi) = (a.cos(), a.sin());
            let (or, oi) = (o[k].0 * wr - o[k].1 * wi, o[k].0 * wi + o[k].1 * wr);
            out[k] = (e[k].0 + or, e[k].1 + oi);
            out[k + n / 2] = (e[k].0 - or, e[k].1 - oi);
        }
        out
    }

    #[test]
    fn real_fft_matches_an_f64_complex_fft_within_tolerance() {
        // 最も長い窓まで。参照は虚部 0 の長さ n の複素 FFT を f64 で求めたもの
        for n in [256usize, 2048, 8192] {
            let window = hann(n);
            let mut fft = RealFft::new(n);
            let mut power = vec![0.0f32; n / 2 + 1];
            for (i, x) in signals(n).iter().enumerate() {
                fft.power(x, &window, &mut power);
                let z: Vec<(f64, f64)> = windowed(x, &window).iter().map(|&v| (v, 0.0)).collect();
                let expected: Vec<f64> = fft_f64(&z)[..=n / 2]
                    .iter()
                    .map(|&(re, im)| re * re + im * im)
                    .collect();
                let err = worst_relative_error(&power, &expected);
                assert!(err <= TOLERANCE, "n={n} 波形 {i}: {err:e}");
            }
        }
    }
}
