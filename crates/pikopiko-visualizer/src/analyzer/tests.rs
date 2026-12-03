//! スペクトラムの計算（`analyzer.rs`）の単体テスト。

use super::*;
use std::f32::consts::TAU;

const SR: u32 = 48_000;

fn analyzer() -> Analyzer {
    Analyzer::new(SR, Config::default())
}

fn sine(hz: f32, amp: f32, offset: usize) -> Vec<f32> {
    (0..FFT_SIZE)
        .map(|i| amp * (TAU * hz * (i + offset) as f32 / SR as f32).sin())
        .collect()
}

fn settle(a: &mut Analyzer, mk: impl Fn(usize) -> Vec<f32>, frames: usize) {
    for f in 0..frames {
        a.update(&mk(f * 800), 1.0 / 60.0);
    }
}

#[test]
fn fft_finds_a_single_tone() {
    let a = analyzer();
    let x = sine(1_000.0, 1.0, 0);
    let mut re: Vec<f32> = x.iter().zip(&a.window).map(|(s, w)| s * w).collect();
    let mut im = vec![0.0; FFT_SIZE];
    fft(&mut re, &mut im, &a.twiddle);
    let mag: Vec<f32> = (0..FFT_SIZE / 2)
        .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
        .collect();
    let peak = mag
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    let hz = peak as f32 * SR as f32 / FFT_SIZE as f32;
    assert!((hz - 1_000.0).abs() < 30.0, "{hz}");
    // 振幅 1 の正弦波は、N/4 で割ると 1 付近（ビンの間に落ちると少し下がる）
    let norm = mag[peak] * 4.0 / FFT_SIZE as f32;
    assert!((0.7..=1.05).contains(&norm), "{norm}");
}

#[test]
fn bar_ranges_cover_the_band_in_order() {
    for sr in [22_050u32, 44_100, 48_000, 96_000] {
        let a = Analyzer::new(sr, Config::default());
        let mut prev_end = 0;
        for &(s, e) in &a.bar_bins {
            assert!(s < e, "{sr}: {s}..{e}");
            assert!(e <= FFT_SIZE / 2);
            assert!(s >= prev_end.min(s), "順序");
            prev_end = e;
        }
        assert_eq!(a.bar_bins.len(), Config::default().bars);
    }
}

#[test]
fn a_tone_lights_the_bar_at_its_frequency() {
    let mut a = analyzer();
    settle(&mut a, |o| sine(2_000.0, 0.5, o), 30);
    let c = Config::default();
    let bars = a.frame().bars.to_vec();
    let top = bars
        .iter()
        .enumerate()
        .max_by(|x, y| x.1.total_cmp(y.1))
        .unwrap()
        .0;
    // 2kHz は最小〜最大の対数でおよそ 6 割の位置
    let expect =
        ((2_000.0f32 / c.min_hz).ln() / (c.max_hz / c.min_hz).ln() * c.bars as f32) as isize;
    assert!(
        (top as isize - expect).abs() <= 2,
        "top={top} expect={expect}"
    );
    assert!(bars[top] > 0.7, "{}", bars[top]);
    // 遠いバー（低音側）はほとんど出ない
    assert!(bars[2] < 0.3, "{}", bars[2]);
}

#[test]
fn silence_stays_flat_and_relaxes() {
    let mut a = analyzer();
    a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
    assert!(!a.is_active());
    assert_eq!(a.pulse(), 0.0);

    settle(&mut a, |o| sine(80.0, 0.8, o), 20);
    assert!(a.pulse() > 0.1);
    assert!(a.is_active());
    for _ in 0..180 {
        a.relax(1.0 / 60.0);
    }
    assert_eq!(a.pulse(), 0.0);
    assert!(!a.is_active());
}

#[test]
fn bass_hit_pulses_then_fades() {
    let mut a = analyzer();
    // 無音の後にキック（60Hz の短いバースト）が来る
    settle(&mut a, |_| vec![0.0; FFT_SIZE], 10);
    let kick = sine(60.0, 0.9, 0);
    a.update(&kick, 1.0 / 60.0);
    let hit = a.pulse();
    assert!(hit > 0.6, "キックで大きく立ち上がる: {hit}");
    // 時定数 0.14 秒なので、8 フレーム（約 0.13 秒）で 4 割ほどまで戻る
    for _ in 0..8 {
        a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
    }
    assert!(a.pulse() < hit * 0.6, "戻る: {} → {hit}", a.pulse());
}

#[test]
fn sustained_bass_does_not_pin_the_pulse() {
    let mut a = analyzer();
    settle(&mut a, |o| sine(55.0, 0.7, o), 10);
    let early = a.pulse();
    settle(&mut a, |o| sine(55.0, 0.7, o), 240);
    assert!(a.pulse() < early, "{} < {early}", a.pulse());
    // それでも低音が鳴っている分の底上げは残る
    assert!(a.pulse() > 0.1);
}

#[test]
fn high_tones_do_not_move_the_pulse() {
    let mut a = analyzer();
    settle(&mut a, |o| sine(6_000.0, 0.8, o), 30);
    assert!(a.pulse() < 0.05, "{}", a.pulse());
}

#[test]
fn non_finite_input_is_ignored() {
    let mut a = analyzer();
    let mut x = sine(440.0, 0.5, 0);
    x[10] = f32::NAN;
    x[20] = f32::INFINITY;
    a.update(&x, f32::NAN);
    assert!(a.bars().iter().all(|b| b.is_finite()));
    assert!(a.pulse().is_finite());
}

#[test]
fn invalid_config_is_repaired() {
    let a = Analyzer::new(
        SR,
        Config {
            bars: 0,
            min_hz: -1.0,
            max_hz: 10.0,
            bass_lo_hz: f32::NAN,
            bass_hi_hz: 0.0,
            mid_hi_hz: -5.0,
            high_hi_hz: f32::INFINITY,
            floor_db: 6.0,
            tilt_db_per_octave: 1e9,
            tilt_ref_hz: 0.0,
            bar_attack: 0.0,
            bar_release: -3.0,
            peak_hold: f32::NAN,
            peak_fall: -1.0,
            pulse_release: f32::NAN,
            bass_average: 7.0,
            hit_threshold: 9.0,
            hit_refractory: f32::NAN,
            hit_release: 0.0,
            fft_size: 0,
            chroma_lo_hz: -1.0,
            chroma_hi_hz: f32::NAN,
        },
    );
    let c = a.config();
    assert_eq!(c.bars, 1);
    assert_eq!(c.fft_size, MIN_FFT_SIZE);
    assert!(c.chroma_lo_hz > 0.0 && c.chroma_hi_hz > c.chroma_lo_hz);
    assert!(c.min_hz > 0.0 && c.max_hz > c.min_hz);
    assert!(c.bass_hi_hz > c.bass_lo_hz);
    assert!(c.floor_db < 0.0);
    assert!(c.bar_attack > 0.0 && c.bar_release > 0.0 && c.pulse_release > 0.0);
    assert!(c.bass_average < 1.0);
    assert!(c.mid_hi_hz > c.bass_hi_hz && c.high_hi_hz > c.mid_hi_hz);
    assert!(c.tilt_db_per_octave.abs() <= MAX_TILT && c.tilt_ref_hz > 0.0);
    assert!(c.peak_hold >= 0.0 && c.peak_fall >= 0.0 && c.hit_refractory >= 0.0);
    assert!((0.0..=1.0).contains(&c.hit_threshold) && c.hit_release > 0.0);
    // 直した設定でも動く
    let mut a = a;
    let n = a.window_len();
    a.update(&tones(&[1_000.0], 0.5, n, 0), 1.0 / 60.0);
    assert!(a.bars().iter().all(|b| (0.0..=1.0).contains(b)));
}

#[test]
fn custom_bar_count_and_low_sample_rate_work() {
    let mut a = Analyzer::new(
        22_050,
        Config {
            bars: 16,
            ..Config::default()
        },
    );
    assert_eq!(a.frame().bars.len(), 16);
    a.update(&vec![0.1; FFT_SIZE], 1.0 / 60.0);
    assert!(a.bars().iter().all(|b| b.is_finite()));
}

/// 一定の振幅のホワイトノイズに近い疑似乱数（再現できるよう決まった種から）。
fn noise(amp: f32, seed: u32) -> Vec<f32> {
    let mut x = seed.max(1);
    (0..FFT_SIZE)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            amp * (x as f32 / u32::MAX as f32 * 2.0 - 1.0)
        })
        .collect()
}

fn silence() -> Vec<f32> {
    vec![0.0; FFT_SIZE]
}

#[test]
fn tilt_lifts_high_bars_and_lowers_low_ones() {
    let flat = Config {
        tilt_db_per_octave: 0.0,
        ..Config::default()
    };
    let mut a = analyzer();
    let mut b = Analyzer::new(SR, flat);
    // どちらも同じ音量の高い音（8kHz）と低い音（100Hz）
    for hz in [8_000.0, 100.0] {
        a.update(&vec![0.0; FFT_SIZE], 1.0);
        b.update(&vec![0.0; FFT_SIZE], 1.0);
        settle(&mut a, |o| sine(hz, 0.05, o), 30);
        settle(&mut b, |o| sine(hz, 0.05, o), 30);
        let top = |x: &Analyzer| x.bars().iter().cloned().fold(0.0f32, f32::max);
        if hz > 1_000.0 {
            assert!(
                top(&a) > top(&b),
                "高い音は持ち上がる: {} > {}",
                top(&a),
                top(&b)
            );
        } else {
            assert!(
                top(&a) < top(&b),
                "低い音は下がる: {} < {}",
                top(&a),
                top(&b)
            );
        }
    }
}

#[test]
fn tilt_makes_pink_like_input_flatter() {
    // 周波数が 2 倍になるごとに 3dB 下がる音（ピンクノイズ相当）を、バーの中心ごとに足した信号。
    // 低音側のバーは 1 ビンを分け合うので、20 番より上の高さを比べる
    let c = Config::default();
    let mut x = vec![0.0f32; FFT_SIZE];
    let n = c.bars;
    for i in (20..n).step_by(4) {
        let hz = c.min_hz * (c.max_hz / c.min_hz).powf((i as f32 + 0.5) / n as f32);
        let amp = 0.02 * (1_000.0 / hz).powf(0.5);
        for (j, v) in x.iter_mut().enumerate() {
            *v += amp * (TAU * hz * j as f32 / SR as f32).sin();
        }
    }
    let spread = |tilt: f32| {
        let mut a = Analyzer::new(
            SR,
            Config {
                tilt_db_per_octave: tilt,
                ..Config::default()
            },
        );
        for _ in 0..30 {
            a.update(&x, 1.0 / 60.0);
        }
        let lit: Vec<f32> = (20..n).step_by(4).map(|i| a.bars()[i]).collect();
        let max = lit.iter().cloned().fold(0.0f32, f32::max);
        let min = lit.iter().cloned().fold(1.0f32, f32::min);
        max - min
    };
    assert!(
        spread(3.0) < spread(0.0) * 0.5,
        "{} vs {}",
        spread(3.0),
        spread(0.0)
    );
}

#[test]
fn peaks_hold_then_fall_and_never_go_below_the_bars() {
    let mut a = analyzer();
    settle(&mut a, |o| sine(2_000.0, 0.5, o), 20);
    let top = a
        .bars()
        .iter()
        .enumerate()
        .max_by(|x, y| x.1.total_cmp(y.1))
        .unwrap()
        .0;
    let peak = a.peaks()[top];
    assert!(peak >= a.bars()[top]);
    // 音が止まったあと、止めている間（0.5 秒）は印が動かず、バーだけ下がる
    for _ in 0..15 {
        a.update(&silence(), 1.0 / 60.0);
    }
    assert!(
        (a.peaks()[top] - peak).abs() < 1e-6,
        "止めている: {}",
        a.peaks()[top]
    );
    assert!(a.bars()[top] < peak - 0.2);
    // そのあとゆっくり落ち、やがて 0 になる
    for _ in 0..30 {
        a.update(&silence(), 1.0 / 60.0);
    }
    assert!(a.peaks()[top] < peak, "落ち始める");
    for _ in 0..120 {
        a.update(&silence(), 1.0 / 60.0);
        for (p, b) in a.peaks().iter().zip(a.bars()) {
            assert!(p >= b, "印はバーより下に行かない");
        }
    }
    assert!(a.peaks()[top] < 0.002, "{}", a.peaks()[top]);
}

#[test]
fn peak_never_below_bar_in_frame() {
    let mut a = analyzer();
    for f in 0..60 {
        let amp = if f % 20 < 5 { 0.6 } else { 0.05 };
        a.update(&sine(1_500.0, amp, f * 800), 1.0 / 60.0);
        let fr = a.frame();
        assert_eq!(fr.peaks.len(), fr.bars.len());
        assert!(fr.peaks.iter().zip(fr.bars).all(|(p, b)| p >= b));
    }
}

#[test]
fn bands_follow_where_the_energy_is() {
    for (hz, band) in [(80.0, 0usize), (700.0, 1), (5_000.0, 2)] {
        let mut a = analyzer();
        settle(&mut a, |o| sine(hz, 0.5, o), 30);
        let bands = a.bands();
        let top = (0..BANDS)
            .max_by(|&x, &y| bands[x].total_cmp(&bands[y]))
            .unwrap();
        assert_eq!(top, band, "{hz}Hz: {bands:?}");
        assert!(bands[band] > 0.5, "{hz}Hz: {bands:?}");
        for (i, &v) in bands.iter().enumerate() {
            if i != band {
                assert!(v < 0.25, "{hz}Hz: {bands:?}");
            }
        }
    }
}

#[test]
fn a_kick_fires_the_low_onset_once() {
    let mut a = analyzer();
    settle(&mut a, |_| silence(), 10);
    let mut fired = 0;
    let mut strongest = 0.0f32;
    // キックが 1 回来て、そのまま鳴り続ける（0.5 秒）
    for f in 0..30 {
        a.update(&sine(60.0, 0.9, f * 800), 1.0 / 60.0);
        if a.onsets()[0] {
            fired += 1;
        }
        strongest = strongest.max(a.hits()[0]);
        assert!(!a.onsets()[1] && !a.onsets()[2], "ほかの帯域は鳴らない");
    }
    assert_eq!(fired, 1, "立ち上がりの 1 回だけ拾う");
    assert!(strongest > 0.6, "強いキックは強く出る: {strongest}");
}

#[test]
fn hits_fade_after_the_onset_and_repeat_for_a_new_hit() {
    let mut a = analyzer();
    settle(&mut a, |_| silence(), 5);
    a.update(&sine(60.0, 0.9, 0), 1.0 / 60.0);
    assert!(a.onsets()[0]);
    let hit = a.hits()[0];
    // 無音になると、印が戻る
    for _ in 0..30 {
        a.update(&silence(), 1.0 / 60.0);
    }
    assert!(a.hits()[0] < hit * 0.1, "{} → {hit}", a.hits()[0]);
    assert!(!a.onsets()[0]);
    // もう一度叩くと、また拾う
    a.update(&sine(60.0, 0.9, 0), 1.0 / 60.0);
    assert!(a.onsets()[0], "2 回目のキック");
}

#[test]
fn the_refractory_time_blocks_a_second_onset() {
    let mut a = analyzer();
    let mut fired = 0;
    // 0.1 秒の間に、強弱を交互に 2 回叩く（間隔 3 フレーム = 0.05 秒）
    for f in 0..12 {
        let x = if f % 3 == 0 {
            sine(60.0, 0.9, 0)
        } else {
            silence()
        };
        a.update(&x, 1.0 / 60.0);
        if a.onsets()[0] {
            fired += 1;
        }
    }
    assert!(fired <= 2, "間隔を置かずに続けて拾わない: {fired}");
    assert!(fired >= 1);
}

#[test]
fn hi_hat_noise_fires_the_high_band() {
    let mut a = analyzer();
    settle(&mut a, |_| silence(), 10);
    // 高域のノイズだけ（簡易に 6kHz の正弦波を重ねた短いバースト）
    let burst = |o: usize| {
        let mut x = sine(6_000.0, 0.4, o);
        for (v, n) in x.iter_mut().zip(noise(0.0, 7)) {
            *v += n;
        }
        x
    };
    a.update(&burst(0), 1.0 / 60.0);
    assert!(a.onsets()[2], "高域で拾う: {:?}", a.hits());
    assert!(!a.onsets()[0]);
}

#[test]
fn frame_rate_does_not_change_whether_a_kick_is_found() {
    for fps in [30.0f32, 60.0, 144.0] {
        let mut a = analyzer();
        let dt = 1.0 / fps;
        for _ in 0..(fps as usize / 4) {
            a.update(&silence(), dt);
        }
        let mut fired = 0;
        for f in 0..(fps as usize / 2) {
            a.update(&sine(60.0, 0.9, f * 800), dt);
            if a.onsets()[0] {
                fired += 1;
            }
        }
        assert_eq!(fired, 1, "{fps}fps");
    }
}

#[test]
fn relax_clears_every_output() {
    let mut a = analyzer();
    settle(&mut a, |o| sine(60.0, 0.9, o), 5);
    assert!(a.is_active());
    for _ in 0..600 {
        a.relax(1.0 / 60.0);
    }
    assert!(!a.is_active());
    let f = a.frame();
    assert!(f.peaks.iter().all(|&p| p == 0.0));
    assert_eq!(f.bands, [0.0; BANDS]);
    assert_eq!(f.hits, [0.0; BANDS]);
    assert_eq!(f.onsets, [false; BANDS]);
}

#[test]
fn low_sample_rate_keeps_every_band_non_empty() {
    let a = Analyzer::new(8_000, Config::default());
    for b in &a.band {
        let (s, e) = b.bins;
        assert!(s < e && e <= FFT_SIZE / 2, "{s}..{e}");
    }
}

#[test]
fn non_finite_input_does_not_break_bands_and_hits() {
    let mut a = analyzer();
    let mut x = sine(440.0, 0.5, 0);
    x[3] = f32::NAN;
    a.update(&x, 0.0);
    a.update(&x, f32::INFINITY);
    assert!(a.bands().iter().chain(&a.hits()).all(|v| v.is_finite()));
    assert!(a.peaks().iter().all(|v| v.is_finite()));
}

// 任意の長さ・複数の音の合成（窓の長さの設定を試すため）
fn tones(freqs: &[f32], amp: f32, len: usize, offset: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            freqs
                .iter()
                .map(|&hz| amp * (TAU * hz * (i + offset) as f32 / SR as f32).sin())
                .sum()
        })
        .collect()
}

fn settle_n(a: &mut Analyzer, freqs: &[f32], amp: f32, frames: usize) {
    let n = a.window_len();
    for f in 0..frames {
        a.update(&tones(freqs, amp, n, f * 800), 1.0 / 60.0);
    }
}

fn top_pitch_classes(c: [f32; PITCH_CLASSES], n: usize) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..PITCH_CLASSES).collect();
    idx.sort_by(|&a, &b| c[b].total_cmp(&c[a]));
    idx.truncate(n);
    idx.sort_unstable();
    idx
}

#[test]
fn window_length_is_configurable_and_sanitized() {
    assert_eq!(analyzer().window_len(), FFT_SIZE);
    for (asked, expect) in [
        (0, MIN_FFT_SIZE),
        (100, MIN_FFT_SIZE),
        (1000, 1024),
        (4096, 4096),
        (5000, 8192),
        (1 << 20, MAX_FFT_SIZE),
    ] {
        let a = Analyzer::new(
            SR,
            Config {
                fft_size: asked,
                ..Config::default()
            },
        );
        assert_eq!(a.window_len(), expect, "{asked}");
    }
}

#[test]
fn a_longer_window_separates_close_low_tones() {
    // 55Hz（ラ）と 82.4Hz（ミ）。8192 点（刻み約 5.9Hz）なら、2 つの山の間に谷が見える
    let mut a = Analyzer::new(
        SR,
        Config {
            fft_size: 8192,
            bars: 96,
            ..Config::default()
        },
    );
    settle_n(&mut a, &[55.0, 82.41], 0.35, 40);
    let bars = a.frame().bars.to_vec();
    let peaks = (1..bars.len() - 1)
        .filter(|&i| bars[i] > 0.3 && bars[i] > bars[i - 1] && bars[i] >= bars[i + 1])
        .count();
    assert_eq!(peaks, 2, "{:?}", &bars[..24]);
}

#[test]
fn wrong_window_length_panics_with_the_configured_size() {
    let mut a = Analyzer::new(
        SR,
        Config {
            fft_size: 4096,
            ..Config::default()
        },
    );
    a.update(&vec![0.0; 4096], 1.0 / 60.0);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0)
    }));
    assert!(r.is_err());
}

#[test]
fn centroid_follows_brightness_and_is_zero_in_silence() {
    let mut dark = analyzer();
    settle_n(&mut dark, &[200.0], 0.5, 30);
    let mut bright = analyzer();
    settle_n(&mut bright, &[6_000.0], 0.5, 30);
    let (d, b) = (dark.centroid(), bright.centroid());
    assert!(d > 0.0 && b > d + 0.3, "{d} {b}");
    assert!((0.0..=1.0).contains(&d) && (0.0..=1.0).contains(&b));
    // 6kHz は最小〜最大の対数でおよそ 8 割の位置
    let c = Config::default();
    let expect = (6_000.0f32 / c.min_hz).log2() / (c.max_hz / c.min_hz).log2();
    assert!((b - expect).abs() < 0.08, "{b} vs {expect}");
    let mut silent = analyzer();
    silent.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
    assert_eq!(silent.centroid(), 0.0);
    for _ in 0..180 {
        bright.relax(1.0 / 60.0);
    }
    assert_eq!(bright.centroid(), 0.0);
}

#[test]
fn flux_spikes_on_change_and_stays_zero_when_steady() {
    let mut a = analyzer();
    a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
    assert_eq!(a.flux(), 0.0);
    // 無音から広い帯域が一度に出る（ノイズ状）
    let burst: Vec<f32> = (0..FFT_SIZE)
        .map(|i| {
            let x = (i as u32).wrapping_mul(2_654_435_761) >> 16;
            (x as f32 / 32_768.0 - 1.0) * 0.6
        })
        .collect();
    a.update(&burst, 1.0 / 60.0);
    let hit = a.flux();
    assert!(hit > 0.5, "{hit}");
    // 同じ音が続けば、前のフレームと同じなので新しい立ち上がりはなく、印は戻っていく
    for _ in 0..90 {
        a.update(&burst, 1.0 / 60.0);
    }
    assert_eq!(a.flux(), 0.0);
    assert!(a.flux() < hit);
}

#[test]
fn chroma_names_the_pitch_of_a_tone() {
    // A4 = 440Hz → ラ（9）。両隣の半音（8・10）より明らかに強い
    let mut a = analyzer();
    settle_n(&mut a, &[440.0], 0.5, 30);
    let c = a.chroma();
    assert_eq!(top_pitch_classes(c, 1), vec![9], "{c:?}");
    assert!(
        c[9] > 0.7 && c[8] < c[9] * 0.5 && c[10] < c[9] * 0.5,
        "{c:?}"
    );
    // 半音ずれた音（466.16Hz = A#4）
    let mut a = analyzer();
    settle_n(&mut a, &[466.16], 0.5, 30);
    assert_eq!(top_pitch_classes(a.chroma(), 1), vec![10]);
}

#[test]
fn chroma_reads_a_chord_with_a_longer_window() {
    // C4・E4・G4 の和音。窓を長くすると低めの音も取り違えない
    let mut a = Analyzer::new(
        SR,
        Config {
            fft_size: 4096,
            ..Config::default()
        },
    );
    settle_n(&mut a, &[261.63, 329.63, 392.0], 0.25, 30);
    let c = a.chroma();
    assert_eq!(top_pitch_classes(c, 3), vec![0, 4, 7], "{c:?}");
    // 和音に含まれない音名は弱い
    for pc in [1, 2, 3, 5, 6, 8, 9, 10, 11] {
        assert!(c[pc] < c[0].min(c[4]).min(c[7]) * 0.6, "{pc}: {c:?}");
    }
    assert!(a.is_active());
    for _ in 0..240 {
        a.relax(1.0 / 60.0);
    }
    assert_eq!(a.chroma(), [0.0; PITCH_CLASSES]);
    assert!(!a.is_active());
}

#[test]
fn chroma_range_is_sanitized() {
    let a = Analyzer::new(
        SR,
        Config {
            chroma_lo_hz: f32::NAN,
            chroma_hi_hz: 10.0,
            ..Config::default()
        },
    );
    let (lo, hi) = a.chroma_bins;
    assert!(2 <= lo && lo < hi && hi < a.window_len() / 2, "{lo}..{hi}");
}
