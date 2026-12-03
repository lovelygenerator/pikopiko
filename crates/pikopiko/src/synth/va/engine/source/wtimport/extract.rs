//! 録音から 1 周期ずつ取り出して表の列にする（`#wavetable … extract=N`）。
//!
//! 何のためにあるか：声や楽器の録音の、時間とともに変わる音色を、そのまま `wt_pos` で動かせる表にする。
//! すべて読み込むときの処理で、`render` には入らない（作った表は [`cached`] で覚える）。
//!
//! ## 手順
//!
//! 1. 音のある所（512 点ごとの大きさが、一番大きい所の −40dB を超える範囲）を N 等分し、それぞれの
//!    真ん中を取り出す位置にする。
//! 2. 各位置で音の高さを推定する（YIN：差分関数を累積平均で正規化し、閾値を下回る最初の谷。差分関数は
//!    FFT の相互相関で求める）。周期の端数は谷の前後 3 点の放物線で求める。推定できない位置（無音・
//!    ノイズ）は前後の推定できた位置から埋める。どこも推定できなければ取り込めない（E0605）。
//!    周期の並びを 3 点の中央値でならし、1 か所だけのオクターブの取り違えを消す。
//! 3. 各位置で、推定した周期のちょうど 2 周期分にハン窓をかけ、倍音ごとの振幅と位相を求める（窓の長さが
//!    2 周期なので、隣の倍音は窓のスペクトルの零点に来て、周期の端数があってもきれいに分かれる）。
//!    倍音は、録音のナイキストを超えない所まで。
//! 4. 基音の位相を 0 にそろえる（h 次の倍音を h × 基音の位相だけ戻す）。列ごとに波形の始まりがずれると、
//!    列の間を混ぜたときに打ち消し合って音がやせるため。
//! 5. 倍音から 2048 点の 1 周期を逆 FFT で作り、ほかの取り込みと同じ作り方（段ごとの表・最大値を
//!    そろえる）に渡す。
//!
//! 三角関数は `m`（`libm`）だけを使い、どの機種でも同じ表になる。

use super::*;

// 取り出せる列の数の上限は、表の列の上限と同じ
const _: () = assert!(crate::synth::WAVETABLE_EXTRACT_MAX as usize == MAX_FRAMES);

/// 推定する音の高さの範囲（Hz）。声・楽器の基音をおおむね含む。
const F0_MIN: f32 = 40.0;
const F0_MAX: f32 = 2000.0;
/// YIN の閾値（正規化した差分がこれを下回る最初の谷を周期とする）。
const YIN_THRESHOLD: f32 = 0.15;
/// 音のある所の判定：一番大きい所に対する大きさの割合（−40dB）。
const VOICED_LEVEL: f32 = 0.01;
/// 大きさを測る区切り（点）。
const BLOCK: usize = 512;
/// 差分関数を求める FFT の長さ（窓の長さ＋最大の周期 ≤ これ）。
const YIN_FFT: usize = FRAME_MAX;

/// 録音 `pcm`（モノラル、サンプルレート `rate`）から `n` 列を取り出し、2048 点ずつ並べて返す。
/// `n` の範囲（2〜[`WAVETABLE_EXTRACT_MAX`](crate::synth::WAVETABLE_EXTRACT_MAX)、表の列の上限と同じ）は
/// 翻訳が確かめている。
pub(super) fn extract(pcm: &[f32], rate: u32, n: usize) -> Result<Vec<f32>, ImportError> {
    let rate = rate as f32;
    let (start, end) = voiced_range(pcm).ok_or(ImportError::NoPitch)?;
    // 周期の探す範囲（点）。窓と最大の周期が FFT に収まるように、最大の周期は FFT の半分まで
    let tau_min = ((rate / F0_MAX).floor() as usize).max(2);
    let tau_max = ((rate / F0_MIN).ceil() as usize).min(YIN_FFT / 2);
    let centers: Vec<usize> = (0..n)
        .map(|i| start + ((end - start) as f32 * (i as f32 + 0.5) / n as f32) as usize)
        .collect();
    let mut periods: Vec<Option<f32>> = centers
        .iter()
        .map(|&c| yin(pcm, c, tau_min, tau_max))
        .collect();
    if periods.iter().all(Option::is_none) {
        return Err(ImportError::NoPitch);
    }
    fill_gaps(&mut periods);
    let periods: Vec<f32> = smooth(&periods.into_iter().flatten().collect::<Vec<_>>());
    let mut out = Vec::with_capacity(n * SIZE);
    let mut buf = vec![C::default(); SIZE];
    for (&c, &p) in centers.iter().zip(&periods) {
        let h = aligned_harmonics(pcm, c as f32, p);
        buf.iter_mut().for_each(|x| *x = C::default());
        for (i, &v) in h.iter().enumerate().skip(1) {
            buf[i] = v;
            buf[SIZE - i] = C {
                re: v.re,
                im: -v.im,
            };
        }
        fft(&mut buf, true);
        out.extend(buf.iter().map(|x| x.re));
    }
    Ok(out)
}

/// 音のある所 `[始め, 終わり)`。どこも小さすぎれば `None`。
fn voiced_range(pcm: &[f32]) -> Option<(usize, usize)> {
    let levels: Vec<f32> = pcm
        .chunks(BLOCK)
        .map(|b| (b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).sqrt())
        .collect();
    let peak = levels.iter().fold(0.0f32, |m, &v| m.max(v));
    if peak <= 1e-6 {
        return None;
    }
    let on = |v: &f32| *v > peak * VOICED_LEVEL;
    let first = levels.iter().position(on)?;
    let last = levels.iter().rposition(on)?;
    Some((first * BLOCK, ((last + 1) * BLOCK).min(pcm.len())))
}

/// 位置 `c` の周期（点、端数つき）。周期らしい谷がなければ `None`。
///
/// YIN の差分関数 `d(τ) = Σ (x_j − x_{j+τ})²`（j は窓の中、窓の長さは `tau_max`）を、エネルギーの
/// 累積和と、FFT で求めた相互相関 `r(τ)` から `e(0) + e(τ) − 2 r(τ)` で計算する（そのまま足すと
/// 1 位置で数百万回の掛け算になる）。
fn yin(pcm: &[f32], c: usize, tau_min: usize, tau_max: usize) -> Option<f32> {
    let w = tau_max;
    let len = w + tau_max;
    let from = c as isize - (len / 2) as isize;
    let at = |i: usize| {
        let j = from + i as isize;
        if j < 0 {
            0.0
        } else {
            pcm.get(j as usize).copied().unwrap_or(0.0)
        }
    };
    let x: Vec<f32> = (0..len).map(at).collect();
    // 相互相関 r(τ) = Σ_{j<w} x_j x_{j+τ}
    let mut a = vec![C::default(); YIN_FFT];
    let mut b = vec![C::default(); YIN_FFT];
    for j in 0..w {
        a[j].re = x[j];
    }
    for (j, &v) in x.iter().enumerate() {
        b[j].re = v;
    }
    fft(&mut a, false);
    fft(&mut b, false);
    for (p, q) in a.iter_mut().zip(&b) {
        // conj(A) × B
        *p = C {
            re: p.re * q.re + p.im * q.im,
            im: p.re * q.im - p.im * q.re,
        };
    }
    fft(&mut a, true);
    let r = |tau: usize| a[tau].re / YIN_FFT as f32;
    // エネルギーの累積和
    let mut sq = vec![0.0f32; len + 1];
    for (j, &v) in x.iter().enumerate() {
        sq[j + 1] = sq[j] + v * v;
    }
    let e0 = sq[w];
    if e0 <= 1e-9 {
        return None;
    }
    let mut d = vec![0.0f32; tau_max + 2];
    for (tau, v) in d.iter_mut().enumerate().take(tau_max + 1).skip(1) {
        let et = sq[w + tau] - sq[tau];
        *v = (e0 + et - 2.0 * r(tau)).max(0.0);
    }
    // 累積平均で正規化
    let mut nd = vec![1.0f32; tau_max + 2];
    let mut sum = 0.0f32;
    for tau in 1..=tau_max {
        sum += d[tau];
        nd[tau] = if sum > 0.0 {
            d[tau] * tau as f32 / sum
        } else {
            1.0
        };
    }
    let mut tau = tau_min;
    while tau < tau_max && nd[tau] >= YIN_THRESHOLD {
        tau += 1;
    }
    if tau >= tau_max {
        return None;
    }
    // 谷の底まで進む
    while tau + 1 < tau_max && nd[tau + 1] < nd[tau] {
        tau += 1;
    }
    // 放物線で端数を求める
    let (y0, y1, y2) = (nd[tau - 1], nd[tau], nd[tau + 1]);
    let den = y0 - 2.0 * y1 + y2;
    let off = if den.abs() > 1e-12 {
        (0.5 * (y0 - y2) / den).clamp(-0.5, 0.5)
    } else {
        0.0
    };
    Some(tau as f32 + off)
}

/// 推定できなかった位置を、前後の推定できた位置から埋める（両側にあれば周期の対数で直線、片側だけ
/// ならその値）。少なくとも 1 か所は推定できている前提。
fn fill_gaps(p: &mut [Option<f32>]) {
    let known: Vec<(usize, f32)> = p
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (i, v)))
        .collect();
    for (i, v) in p.iter_mut().enumerate() {
        if v.is_some() {
            continue;
        }
        let before = known.iter().rev().find(|(j, _)| *j < i);
        let after = known.iter().find(|(j, _)| *j > i);
        *v = Some(match (before, after) {
            (Some(&(a, va)), Some(&(b, vb))) => {
                let t = (i - a) as f32 / (b - a) as f32;
                m::exp(m::ln(va) + (m::ln(vb) - m::ln(va)) * t)
            }
            (Some(&(_, v)), None) | (None, Some(&(_, v))) => v,
            (None, None) => unreachable!("推定できた位置がある"),
        });
    }
}

/// 3 点の中央値でならす（両端はそのまま）。1 か所だけのオクターブの取り違えを消すため。
fn smooth(p: &[f32]) -> Vec<f32> {
    (0..p.len())
        .map(|i| {
            if i == 0 || i + 1 == p.len() {
                p[i]
            } else {
                let mut v = [p[i - 1], p[i], p[i + 1]];
                v.sort_by(|a, b| a.total_cmp(b));
                v[1]
            }
        })
        .collect()
}

/// 位置 `c`・周期 `period`（点）の倍音（1〜1023 次、録音のナイキストを超える倍音は 0）を、基音の
/// 位相が 0 になるようにそろえて返す。値は [`harmonics`] と同じ正規化（`x = Σ 2 Re(c_h e^{iθ})`）。
///
/// 倍音の周波数は周期の端数のため FFT の点に乗らないので、ブルースタインの方法（チャープ z 変換）で、
/// 倍音の周波数ちょうどの値を 3 回の FFT でまとめて求める（倍音ごとに足すと、低い音では 1 位置で
/// 百万回近い掛け算になる）。窓の始まりのずれは倍音の次数に比例する位相になり、最後に基音の位相を
/// そろえるときに一緒に消えるので、ここでは扱わない。
fn aligned_harmonics(pcm: &[f32], c: f32, period: f32) -> Vec<C> {
    let mut out = vec![C::default(); max_harmonic(0) + 1];
    // ナイキストを超えない倍音（h × 基音 < レート / 2 ⇔ h < 周期 / 2）
    let top = ((period / 2.0).ceil() as usize)
        .saturating_sub(1)
        .min(max_harmonic(0));
    let first = (c - period).ceil().max(0.0) as usize;
    let last = ((c + period).floor().max(0.0) as usize).min(pcm.len().saturating_sub(1));
    if first > last || top == 0 {
        return out;
    }
    // ハン窓（2 周期で 0 から 0 へ）をかけた区間と、窓の和
    let x: Vec<f32> = (first..=last)
        .map(|n| pcm[n] * 0.5 * (1.0 + m::cos(core::f32::consts::PI * (n as f32 - c) / period)))
        .collect();
    let wsum: f32 = (first..=last)
        .map(|n| 0.5 * (1.0 + m::cos(core::f32::consts::PI * (n as f32 - c) / period)))
        .sum();
    if wsum <= 0.0 {
        return out;
    }
    let l = x.len();
    let size = (l + top + 1).next_power_of_two();
    if size > FFT_MAX {
        return out;
    }
    // チャープ w(k) = e^{-iπ k² / 周期}。k² は大きいので、角度は倍精度で 2π の範囲に戻してから求める
    let chirp = |k: usize| {
        let q = ((k as f64 * k as f64) / period as f64).rem_euclid(2.0);
        let a = -(core::f32::consts::PI) * q as f32;
        C {
            re: m::cos(a),
            im: m::sin(a),
        }
    };
    let mul = |a: C, b: C| C {
        re: a.re * b.re - a.im * b.im,
        im: a.re * b.im + a.im * b.re,
    };
    let conj = |a: C| C {
        re: a.re,
        im: -a.im,
    };
    // a_n = x_n w(n)、b_m = conj(w(m))（m は −(l−1)〜top、負の m は size + m に置く）
    let mut a = vec![C::default(); size];
    for (n, &v) in x.iter().enumerate() {
        let w = chirp(n);
        a[n] = C {
            re: v * w.re,
            im: v * w.im,
        };
    }
    let mut b = vec![C::default(); size];
    for k in 0..=top.max(l - 1) {
        let w = conj(chirp(k));
        if k <= top {
            b[k] = w;
        }
        if k > 0 && k < l {
            b[size - k] = w;
        }
    }
    fft(&mut a, false);
    fft(&mut b, false);
    for (p, q) in a.iter_mut().zip(&b) {
        *p = mul(*p, *q);
    }
    fft(&mut a, true);
    let norm = 1.0 / (size as f32 * wsum);
    for (h, o) in out.iter_mut().enumerate().take(top + 1).skip(1) {
        let y = mul(a[h], chirp(h));
        *o = C {
            re: y.re * norm,
            im: y.im * norm,
        };
    }
    // 基音の位相を 0 にそろえる（窓の始まりのずれによる、次数に比例する位相もここで消える）
    let p1 = m::atan2(out[1].im, out[1].re);
    for (h, o) in out.iter_mut().enumerate().skip(1) {
        let a = -(h as f32) * p1;
        *o = mul(
            *o,
            C {
                re: m::cos(a),
                im: m::sin(a),
            },
        );
    }
    out
}

#[cfg(test)]
pub(super) fn yin_for_test(pcm: &[f32], c: usize, tau_min: usize, tau_max: usize) -> Option<f32> {
    yin(pcm, c, tau_min, tau_max)
}

#[cfg(test)]
pub(super) fn extract_for_test(pcm: &[f32], rate: u32, n: usize) -> Result<Vec<f32>, ImportError> {
    extract(pcm, rate, n)
}

#[cfg(test)]
pub(super) fn smooth_for_test(p: &[f32]) -> Vec<f32> {
    smooth(p)
}
