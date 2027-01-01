//! [`Analyzer::update`] と [`StereoSpectrum::update`] がメモリを確保しないことを確かめる。
//!
//! 画面のフレームごと（ゲームでは毎フレーム）に呼ぶので、FFT の作業用の配列や表は作るときに確保し、
//! 更新では確保しない約束にしている。確保を数えるグローバルアロケータはプロセスに 1 つなので、
//! ほかのテストとは別の実行ファイルにしてある。

use pikopiko_runtime::kit::testing::{allocations, Counting};
use pikopiko_visualizer::{Analyzer, Config, StereoSpectrum, MAX_FFT_SIZE, MIN_FFT_SIZE};

#[global_allocator]
static A: Counting = Counting;

/// 220Hz の正弦波（窓の長さ `n`、振幅 0.5、48kHz）。
fn sine(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 * (std::f32::consts::TAU * 220.0 * i as f32 / 48_000.0).sin())
        .collect()
}

#[test]
fn updates_do_not_allocate() {
    for n in [MIN_FFT_SIZE, 2048, MAX_FFT_SIZE] {
        let config = Config::default().with_fft_size(n);
        let wave = sine(n);
        let mut mono = Analyzer::new(48_000, config);
        let mut stereo = StereoSpectrum::new(48_000, config);
        // 1 回目も含めて数える（最初の更新で遅れて確保するものもない）
        let count = allocations(|| {
            for _ in 0..4 {
                mono.update(&wave, 1.0 / 60.0);
                stereo.update(&wave, &wave, 1.0 / 60.0);
            }
            mono.relax(1.0 / 60.0);
            stereo.relax(1.0 / 60.0);
        });
        assert_eq!(count, 0, "窓 {n} で確保した");
        assert!(
            mono.bars().iter().any(|&b| b > 0.0),
            "窓 {n} で音を読めていない"
        );
    }
}
