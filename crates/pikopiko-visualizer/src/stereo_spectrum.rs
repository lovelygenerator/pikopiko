//! 左右別のスペクトラム。
//!
//! [`Analyzer`] は左右を混ぜた 1 本の波形を見る。ここでは左右それぞれに同じ設定の [`Analyzer`] を
//! 持たせ、バーを左右別に出す。あわせて、バーごとの左右の偏り（[`StereoSpectrum::balance`]）を出すので、
//! 「低音は中央、高音は左右に広い」といった周波数ごとの定位を描ける（ゴニオメーターは全帯域をまとめた
//! 1 つの図なので、帯域ごとの違いは分からない）。
//!
//! [`Frame`](crate::Frame)・[`Config`] には項目を足さず、別の型にしてある。左右別が要らないアプリは
//! 今までどおり [`Analyzer`] だけを使え、計算も増えない（この型は FFT を左右で 2 回行う）。
//!
//! 左右の FFT は、それぞれ実数入力の FFT（長さ n/2 の複素 FFT と後処理）で別々に回す。左右を実部と虚部に
//! 入れて長さ n の複素 FFT 1 回にまとめる形もあるが、ここでは実数入力の FFT 2 回より遅く、分けたあとの誤差が
//! 大きいほうのチャンネルの強さに比例する（左だけ鳴っているとき、ほぼ無音の右に左の丸めの誤差が乗る）ので
//! 使わない。
//! バーの数・周波数の範囲・高域の持ち上げ・attack/release・窓の長さは [`Config`] で、左右とも同じ。

use crate::{Analyzer, Config};

/// 偏りを出す最小のバーの強さ。これより小さいバー（左右とも）は、偏りを 0（中央）とする。
/// ほぼ無音のバーの偏りは、ノイズで -1〜1 に暴れて見えるため。
const BALANCE_FLOOR: f32 = 0.02;

/// 左右別のスペクトラム。使い方は [`Analyzer`] と同じで、波形が左右の 2 本になる。
pub struct StereoSpectrum {
    left: Analyzer,
    right: Analyzer,
    balance: Vec<f32>,
}

impl StereoSpectrum {
    /// `sample_rate` と `config` は [`Analyzer::new`] と同じ（左右とも同じ設定で作る）。
    pub fn new(sample_rate: u32, config: Config) -> Self {
        let left = Analyzer::new(sample_rate, config);
        let right = Analyzer::new(sample_rate, config);
        let balance = vec![0.0; left.bars().len()];
        Self {
            left,
            right,
            balance,
        }
    }

    /// 1 回の更新で渡す波形の長さ（左右とも。[`Analyzer::window_len`] と同じ）。
    pub fn window_len(&self) -> usize {
        self.left.window_len()
    }

    /// 直近 [`StereoSpectrum::window_len`] サンプルの左右の波形（古いものが先）で状態を進める。
    ///
    /// # Panics
    ///
    /// `left`・`right` の長さが [`StereoSpectrum::window_len`] と違うとき。
    pub fn update(&mut self, left: &[f32], right: &[f32], dt: f32) {
        self.left.update(left, dt);
        self.right.update(right, dt);
        self.refresh_balance();
    }

    /// 音が出ていないとき（止まっているとき）に、左右のバーをなめらかに下げる（[`Analyzer::relax`]）。
    pub fn relax(&mut self, dt: f32) {
        self.left.relax(dt);
        self.right.relax(dt);
        self.refresh_balance();
    }

    fn refresh_balance(&mut self) {
        for ((b, &l), &r) in self
            .balance
            .iter_mut()
            .zip(self.left.bars())
            .zip(self.right.bars())
        {
            let top = l.max(r);
            *b = if top < BALANCE_FLOOR {
                0.0
            } else {
                ((r - l) / top).clamp(-1.0, 1.0)
            };
        }
    }

    /// 左のバー（0〜1。並びと数は [`Analyzer::bars`] と同じ）。
    pub fn bars_left(&self) -> &[f32] {
        self.left.bars()
    }

    /// 右のバー（0〜1。並びと数は左と同じ）。
    pub fn bars_right(&self) -> &[f32] {
        self.right.bars()
    }

    /// バーごとの左右の偏り。-1 が左だけ、0 が同じ強さ（または無音）、+1 が右だけ。
    /// 強いほうに対する差（`(右 - 左) / 強いほう`）で、バーの強さは dB の位置なので、
    /// 偏りも「何 dB 違うか」に比例する。ほぼ無音のバーは 0。
    pub fn balance(&self) -> &[f32] {
        &self.balance
    }

    /// 左の [`Analyzer`]（ピークの印・帯域など、左だけの値を読むとき）。
    pub fn left(&self) -> &Analyzer {
        &self.left
    }

    /// 右の [`Analyzer`]。
    pub fn right(&self) -> &Analyzer {
        &self.right
    }

    /// どちらかのバーが出ているか（止まったあとに減衰が終わったかの判断に使う）。
    pub fn is_active(&self) -> bool {
        self.left.is_active() || self.right.is_active()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 48_000;

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (std::f32::consts::TAU * hz * i as f32 / SR as f32).sin())
            .collect()
    }

    /// `wave` が一番強く出るバーの番号。
    fn bar_of(spec: &StereoSpectrum, wave: &[f32]) -> usize {
        let mut a = Analyzer::new(SR, Config::default());
        a.update(wave, 1.0);
        a.bars()
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(y.1))
            .map(|(i, _)| i)
            .unwrap_or(0)
            .min(spec.bars_left().len() - 1)
    }

    fn run(spec: &mut StereoSpectrum, l: &[f32], r: &[f32]) {
        for _ in 0..30 {
            spec.update(l, r, 1.0 / 60.0);
        }
    }

    #[test]
    fn a_tone_on_one_side_leans_that_way() {
        let n = Config::default().fft_size;
        let wave = sine(1000.0, 0.5, n);
        let silent = vec![0.0; n];
        let mut spec = StereoSpectrum::new(SR, Config::default());
        let bar = bar_of(&spec, &wave);

        run(&mut spec, &wave, &silent);
        assert!(spec.bars_left()[bar] > 0.3);
        assert_eq!(spec.bars_right()[bar], 0.0);
        assert_eq!(spec.balance()[bar], -1.0, "左だけ");

        let mut spec = StereoSpectrum::new(SR, Config::default());
        run(&mut spec, &silent, &wave);
        assert_eq!(spec.balance()[bar], 1.0, "右だけ");
    }

    #[test]
    fn the_same_wave_on_both_sides_is_centered() {
        let n = Config::default().fft_size;
        let wave = sine(1000.0, 0.5, n);
        let mut spec = StereoSpectrum::new(SR, Config::default());
        run(&mut spec, &wave, &wave);
        assert_eq!(spec.bars_left(), spec.bars_right());
        assert!(spec.balance().iter().all(|&b| b == 0.0));
    }

    #[test]
    fn each_band_can_lean_a_different_way() {
        // 低音は左、高音は右：全体を混ぜた 1 本では分からない違い
        let n = Config::default().fft_size;
        let low = sine(100.0, 0.5, n);
        let high = sine(4000.0, 0.5, n);
        let mut spec = StereoSpectrum::new(SR, Config::default());
        run(&mut spec, &low, &high);
        let low_bar = bar_of(&spec, &low);
        let high_bar = bar_of(&spec, &high);
        assert!(low_bar < high_bar);
        assert_eq!(spec.balance()[low_bar], -1.0);
        assert_eq!(spec.balance()[high_bar], 1.0);
    }

    #[test]
    fn a_quieter_side_leans_partway() {
        let n = Config::default().fft_size;
        let loud = sine(1000.0, 0.5, n);
        let soft = sine(1000.0, 0.25, n);
        let mut spec = StereoSpectrum::new(SR, Config::default());
        run(&mut spec, &loud, &soft);
        let bar = bar_of(&spec, &loud);
        let b = spec.balance()[bar];
        // 左が大きいので負。右が半分（約 6 dB 小さい）でも、完全には片寄らない
        assert!(b < 0.0 && b > -0.5, "左へ少しだけ: {b}");
    }

    #[test]
    fn silence_and_relax_settle_to_zero() {
        let n = Config::default().fft_size;
        let wave = sine(1000.0, 0.5, n);
        let mut spec = StereoSpectrum::new(SR, Config::default());
        run(&mut spec, &wave, &wave);
        assert!(spec.is_active());
        for _ in 0..600 {
            spec.relax(1.0 / 60.0);
        }
        assert!(!spec.is_active());
        assert!(spec.balance().iter().all(|&b| b == 0.0));
    }

    #[test]
    #[should_panic(expected = "窓の長さが違う")]
    fn a_wrong_length_is_rejected() {
        let mut spec = StereoSpectrum::new(SR, Config::default());
        spec.update(&[0.0; 10], &[0.0; 10], 0.016);
    }

    #[test]
    fn a_long_window_is_shared_by_both_sides() {
        let config = Config {
            fft_size: 4096,
            ..Config::default()
        };
        let spec = StereoSpectrum::new(SR, config);
        assert_eq!(spec.window_len(), 4096);
        assert_eq!(spec.left().window_len(), spec.right().window_len());
        assert_eq!(spec.balance().len(), spec.bars_left().len());
    }
}
