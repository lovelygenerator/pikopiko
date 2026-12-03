//! 倍音の計算：FFT（回転の因子は 1 回だけ作る）、1 周期の波形の倍音、スペクトルのモーフ
//! （振幅と位相で混ぜる）と、中間の列が要るかの判定。

use super::*;

/// 直線で混ぜた真ん中と、スペクトルのモーフの真ん中の違いの許容（エネルギーの比、−20dB）。
/// これより小さければ、その組の間には中間の列を作らない（直線で混ぜても聴き分けられない）。
pub(super) const MORPH_SKIP: f32 = 0.01;

/// 隣り合う 2 列（倍音 `a`・`b`、振幅と位相 `pa`・`pb`）の間に中間の列が要るか。
///
/// 真ん中（割合 0.5）で、波形をそのまま混ぜた値（倍音ごとの複素数の平均）とスペクトルのモーフの値を
/// 比べ、違いのエネルギーがモーフの値の [`MORPH_SKIP`] を超えるときだけ要るとする。位相のそろった
/// 列どうし（よく配られている表の多く）や、倍音の重ならない列どうしは、直線で混ぜてもモーフと同じに
/// なるので作らない。違いが一番大きくなるのは真ん中なので、そこだけ調べる。
pub(super) fn needs_morph(
    a: &[C],
    b: &[C],
    pa: &[(f32, f32)],
    pb: &[(f32, f32)],
    scratch: &mut [C],
) -> bool {
    morph_harmonics(pa, pb, 0.5, scratch);
    let (mut diff, mut total) = (0.0f32, 0.0f32);
    for ((x, y), m) in a.iter().zip(b).zip(scratch.iter()) {
        let (re, im) = ((x.re + y.re) * 0.5 - m.re, (x.im + y.im) * 0.5 - m.im);
        diff += re * re + im * im;
        total += m.re * m.re + m.im * m.im;
    }
    total > 0.0 && diff > total * MORPH_SKIP
}

/// 倍音を振幅と位相（ラジアン）にしたもの。スペクトルのモーフで、元の列ごとに 1 回だけ求める
/// （中間の列ごとに `atan2` を計算し直さない）。位相は `m`（`libm`）で求め、機種をまたいで同じ値にする。
pub(super) fn polar(h: &[C]) -> Vec<(f32, f32)> {
    h.iter()
        .map(|c| ((c.re * c.re + c.im * c.im).sqrt(), m::atan2(c.im, c.re)))
        .collect()
}

/// スペクトルのモーフ：2 つの列の倍音（[`polar`] の形）`a`・`b` の、割合 `t`（0〜1）の中間。
///
/// 倍音ごとに、振幅は直線で、位相は近い向きに回して混ぜる。波形をそのまま混ぜると、位相の違う
/// 倍音が打ち消し合って途中で音がやせる（極端には消える）が、これなら振幅は両端の間を素直に動く。
/// 片方が無音の倍音は、もう片方の位相のまま振幅だけを動かす。
pub(super) fn morph_harmonics(a: &[(f32, f32)], b: &[(f32, f32)], t: f32, out: &mut [C]) {
    for ((o, &(ra, pa)), &(rb, pb)) in out.iter_mut().zip(a).zip(b) {
        let r = ra + (rb - ra) * t;
        if r <= 0.0 {
            *o = C::default();
            continue;
        }
        let p = if ra <= 1e-12 {
            pb
        } else if rb <= 1e-12 {
            pa
        } else {
            // 差を [−π, π) に収めて、近い向きに回す
            let mut d = pb - pa;
            let tau = core::f32::consts::TAU;
            d -= tau * ((d + core::f32::consts::PI) / tau).floor();
            pa + d * t
        };
        *o = C {
            re: r * m::cos(p),
            im: r * m::sin(p),
        };
    }
}

/// 複素数（倍音の係数）。
#[derive(Clone, Copy, Default)]
pub(super) struct C {
    pub(super) re: f32,
    pub(super) im: f32,
}

/// FFT の長さの上限。読み込む 1 周期の点の数の上限（4096）と、録音から取り出すときの
/// チャープ z 変換（窓の長さ＋倍音の数）が収まる長さ。
pub(super) const FFT_MAX: usize = 8192;

/// FFT の回転の因子 `e^{i2πk/N}`（N = [`FFT_MAX`]、k = 0〜N/2−1。[`FFT_MAX`] までの長さの変換に
/// 使える）。1 回だけ作って使い回す（FFT のたびに三角関数を計算すると、2048 点の変換で約 2,000 組に
/// なり、変換そのものより重い）。値は `m`（`libm`）で求め、機種をまたいで同じ表になる。
pub(super) fn twiddles() -> &'static [C] {
    static TW: std::sync::OnceLock<Vec<C>> = std::sync::OnceLock::new();
    TW.get_or_init(|| {
        (0..FFT_MAX / 2)
            .map(|k| {
                let a = core::f32::consts::TAU * k as f32 / FFT_MAX as f32;
                C {
                    re: m::cos(a),
                    im: m::sin(a),
                }
            })
            .collect()
    })
}

/// 長さ `n`（2 の冪）の FFT（その場で。`inverse` なら逆向き、正規化はしない）。
pub(super) fn fft(x: &mut [C], inverse: bool) {
    let n = x.len();
    debug_assert!(n.is_power_of_two() && n <= FFT_MAX);
    // ビットを逆順にした並べ替え
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            x.swap(i, j);
        }
    }
    let tw = twiddles();
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        // 長さ len の回転は、FFT_MAX 点の表の (FFT_MAX / len) 個おき
        let step = FFT_MAX / len;
        for k in 0..half {
            let t = tw[k * step];
            let w = if inverse {
                t
            } else {
                C {
                    re: t.re,
                    im: -t.im,
                }
            };
            let mut s = 0;
            while s < n {
                let u = x[s + k];
                let v = x[s + k + half];
                let t = C {
                    re: v.re * w.re - v.im * w.im,
                    im: v.re * w.im + v.im * w.re,
                };
                x[s + k] = C {
                    re: u.re + t.re,
                    im: u.im + t.im,
                };
                x[s + k + half] = C {
                    re: u.re - t.re,
                    im: u.im - t.im,
                };
                s += len;
            }
        }
        len <<= 1;
    }
}

/// 1 周期 `frame` 点の波形の倍音（1〜[`max_harmonic`]`(0)` 次、ほかは 0）。値は振幅が
/// `2|c|` の余弦になる正規化（`x[n] = Σ 2 Re(c_h e^{i2πhn/N})`）。
pub(super) fn harmonics(wave: &[f32]) -> Vec<C> {
    let n = wave.len();
    let top = max_harmonic(0).min(n / 2 - 1);
    let mut out = vec![C::default(); max_harmonic(0) + 1];
    if n.is_power_of_two() {
        let mut x: Vec<C> = wave.iter().map(|&re| C { re, im: 0.0 }).collect();
        fft(&mut x, false);
        for h in 1..=top {
            out[h] = C {
                re: x[h].re / n as f32,
                im: x[h].im / n as f32,
            };
        }
    } else {
        // 2 の冪でない長さは、倍音ごとに足し合わせる（取り込むときの 1 回だけ）
        for (h, o) in out.iter_mut().enumerate().take(top + 1).skip(1) {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, &v) in wave.iter().enumerate() {
                let a = core::f32::consts::TAU * ((h * i) % n) as f32 / n as f32;
                re += v * m::cos(a);
                im -= v * m::sin(a);
            }
            *o = C {
                re: re / n as f32,
                im: im / n as f32,
            };
        }
    }
    out
}
