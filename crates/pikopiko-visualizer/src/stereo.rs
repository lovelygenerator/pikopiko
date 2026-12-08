//! ステレオの広がりの計算：位相の相関・左右の偏り・広がり・ゴニオメーター（リサージュ）の点。
//!
//! なぜ必要か：スペクトラムやメーターは左右を混ぜた値しか見えない。ステレオの音の作りを確かめるには、
//! 左右が同じ音か（モノラルに混ぜて消えないか）、片側に寄っていないか、広がりすぎていないかを見る
//! 道具が要る。ここは数値だけを返し、図形・色は使う側が決める。
//!
//! - **相関**（[`StereoFrame::correlation`]）：+1 は左右が同じ（モノラル）、0 は無関係（広いステレオ）、
//!   −1 は逆位相（モノラルに混ぜると消える）。
//! - **偏り**（[`StereoFrame::balance`]）：−1 は左だけ、+1 は右だけ。
//! - **広がり**（[`StereoFrame::width`]）：中央成分に対する左右の差の成分の割合。0 は完全なモノラル、
//!   1 は差の成分だけ（逆位相）。
//! - **ゴニオメーター**（[`goniometer`]）：左右を斜めの軸に回した点の列。モノラルは縦の線、
//!   左右が無関係なら丸く広がり、逆位相は横の線になる。
//!
//! 無音のときは、相関・偏り・広がりはすべて 0。時間は呼び出し側が渡す（内部で時計を読まない）。

/// 値を滑らかにする時定数（秒）。メーターの針のように、読みやすい速さ。
const SMOOTH_SECS: f32 = 0.15;

/// これより小さいエネルギーは無音として扱う（0 での割り算を避ける）。
const SILENCE: f64 = 1.0e-12;

/// ステレオの測定値。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct StereoFrame {
    /// 位相の相関（−1〜+1）。
    pub correlation: f32,
    /// 左右の偏り（−1 = 左だけ、+1 = 右だけ）。
    pub balance: f32,
    /// 広がり（0〜1）。
    pub width: f32,
}

crate::with_setters!(impl StereoFrame {
    with_correlation => correlation: f32,
    with_balance => balance: f32,
    with_width => width: f32,
});

/// 1 ブロックの左右の波形から、その瞬間のステレオの測定値を求める（滑らかにしない）。
/// 長さは短いほうに合わせる。NaN や無限大のサンプルは 0 として扱う。
pub fn measure(left: &[f32], right: &[f32]) -> StereoFrame {
    let (mut ll, mut rr, mut lr) = (0.0f64, 0.0f64, 0.0f64);
    for (&l, &r) in left.iter().zip(right) {
        let (l, r) = (finite(l) as f64, finite(r) as f64);
        ll += l * l;
        rr += r * r;
        lr += l * r;
    }
    if ll + rr < SILENCE {
        return StereoFrame::default();
    }
    let correlation = if ll < SILENCE || rr < SILENCE {
        0.0
    } else {
        lr / (ll * rr).sqrt()
    };
    // 偏りは左右の実効値（エネルギーの平方根）の差の割合
    let (rl, rrms) = (ll.sqrt(), rr.sqrt());
    let balance = (rrms - rl) / (rrms + rl);
    // 中央 (L+R)/√2 と 差 (L−R)/√2 のエネルギー
    let mid = (ll + rr + 2.0 * lr).max(0.0) * 0.5;
    let side = (ll + rr - 2.0 * lr).max(0.0) * 0.5;
    let width = side / (mid + side);
    StereoFrame {
        correlation: correlation.clamp(-1.0, 1.0) as f32,
        balance: balance.clamp(-1.0, 1.0) as f32,
        width: width.clamp(0.0, 1.0) as f32,
    }
}

/// 画面のフレームごとに [`measure`] を滑らかにつないだ、ステレオの測定器。
#[derive(Debug, Clone, Default)]
pub struct Stereo {
    frame: StereoFrame,
}

impl Stereo {
    /// 新しい測定器（無音から始まる）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 直近の左右の波形で進める。`dt` は前の呼び出しからの秒数（0 以下・非有限なら何もしない）。
    pub fn update(&mut self, left: &[f32], right: &[f32], dt: f32) {
        if !(dt.is_finite() && dt > 0.0) {
            return;
        }
        let target = measure(left, right);
        let k = 1.0 - (-dt / SMOOTH_SECS).exp();
        let f = &mut self.frame;
        f.correlation += (target.correlation - f.correlation) * k;
        f.balance += (target.balance - f.balance) * k;
        f.width += (target.width - f.width) * k;
    }

    /// いまの値。
    pub fn frame(&self) -> StereoFrame {
        self.frame
    }

    /// 無音の状態に戻す。
    pub fn reset(&mut self) {
        self.frame = StereoFrame::default();
    }
}

/// 左右の波形を、ゴニオメーターの点（x, y。どちらも −1〜1）に変える。`out` の長さと
/// 波形の短いほうまで書き、書いた数を返す。
///
/// 向きは一般的なものにそろえる：x = (L − R)/√2、y = (L + R)/√2（上が正相）。
/// 左右が ±1 に収まっていれば、点は ±1 の範囲に入る（√2 の割り戻しで菱形の外へ出ない）。
pub fn goniometer(left: &[f32], right: &[f32], out: &mut [[f32; 2]]) -> usize {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let n = left.len().min(right.len()).min(out.len());
    for i in 0..n {
        let (l, r) = (finite(left[i]), finite(right[i]));
        out[i] = [
            ((l - r) * k).clamp(-1.0, 1.0),
            ((l + r) * k).clamp(-1.0, 1.0),
        ];
    }
    n
}

fn finite(x: f32) -> f32 {
    if x.is_finite() {
        x
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(n: usize, f: f32, amp: f32, phase: f32) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (std::f32::consts::TAU * f * i as f32 / 48_000.0 + phase).sin())
            .collect()
    }

    #[test]
    fn mono_is_fully_correlated_and_centered() {
        let a = sine(2048, 440.0, 0.5, 0.0);
        let m = measure(&a, &a);
        assert!((m.correlation - 1.0).abs() < 1e-6);
        assert!(m.balance.abs() < 1e-6);
        assert!(m.width < 1e-6);
    }

    #[test]
    fn inverted_is_anti_correlated_and_all_side() {
        let a = sine(2048, 440.0, 0.5, 0.0);
        let b: Vec<f32> = a.iter().map(|x| -x).collect();
        let m = measure(&a, &b);
        assert!((m.correlation + 1.0).abs() < 1e-6);
        assert!((m.width - 1.0).abs() < 1e-6);
    }

    #[test]
    fn quadrature_is_uncorrelated() {
        let a = sine(4800, 480.0, 0.5, 0.0);
        let b = sine(4800, 480.0, 0.5, std::f32::consts::FRAC_PI_2);
        let m = measure(&a, &b);
        assert!(m.correlation.abs() < 0.01, "{}", m.correlation);
        assert!((m.width - 0.5).abs() < 0.01);
    }

    #[test]
    fn one_sided_signal_has_full_balance() {
        let a = sine(2048, 440.0, 0.5, 0.0);
        let z = vec![0.0; 2048];
        assert!((measure(&a, &z).balance + 1.0).abs() < 1e-6);
        assert!((measure(&z, &a).balance - 1.0).abs() < 1e-6);
        // 片側だけなら相関は決まらないので 0
        assert_eq!(measure(&a, &z).correlation, 0.0);
    }

    #[test]
    fn silence_and_garbage_are_zero() {
        assert_eq!(measure(&[0.0; 64], &[0.0; 64]), StereoFrame::default());
        let bad = [f32::NAN, f32::INFINITY, 0.0];
        assert_eq!(measure(&bad, &bad), StereoFrame::default());
        assert_eq!(measure(&[], &[]), StereoFrame::default());
    }

    #[test]
    fn smoothing_approaches_target_and_ignores_bad_dt() {
        let a = sine(2048, 440.0, 0.5, 0.0);
        let mut s = Stereo::new();
        s.update(&a, &a, 0.0);
        s.update(&a, &a, f32::NAN);
        assert_eq!(s.frame(), StereoFrame::default());
        s.update(&a, &a, 1.0 / 60.0);
        let first = s.frame().correlation;
        assert!(first > 0.0 && first < 1.0);
        for _ in 0..120 {
            s.update(&a, &a, 1.0 / 60.0);
        }
        assert!(s.frame().correlation > 0.999);
        s.reset();
        assert_eq!(s.frame(), StereoFrame::default());
    }

    #[test]
    fn goniometer_axes() {
        let a = [0.5f32, -0.5, 0.25];
        let mut out = [[9.0f32; 2]; 4];
        // モノラルは縦（x = 0）
        assert_eq!(goniometer(&a, &a, &mut out), 3);
        assert!(out[..3].iter().all(|p| p[0] == 0.0));
        assert!(out[0][1] > 0.0 && out[1][1] < 0.0);
        assert_eq!(out[3], [9.0, 9.0], "書かない所は触らない");
        // 逆位相は横（y = 0）
        let b: Vec<f32> = a.iter().map(|x| -x).collect();
        goniometer(&a, &b, &mut out);
        assert!(out[..3].iter().all(|p| p[1] == 0.0));
        // 満点でも範囲に収まる
        let mut o = [[0.0; 2]; 1];
        goniometer(&[1.0], &[-1.0], &mut o);
        assert!(o[0][0] <= 1.0 && o[0][0] > 0.99);
    }
}
