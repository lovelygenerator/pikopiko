//! `va` の FM の音色（`@12`）。周波数の成分・出だしのエンベロープ・帰還・和音を確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a).max(1) as f32
}

/// 高音の多さの目安（隣り合うサンプルの差の RMS ÷ RMS）。
fn brightness(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b];
    let rms = (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len() as f32).sqrt();
    let d = (s
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).powi(2))
        .sum::<f32>()
        / s.len() as f32)
        .sqrt();
    d / rms
}

const A4: f32 = 440.0;

/// 深さ 0 ならサイン波（`@3`）と同じ高さの音で、倍音が無い。
#[test]
fn zero_index_is_a_sine() {
    let pcm = render("#synth va\nA t120 @12 %fm_index=0 o4 a1");
    let base = tone_at(&pcm, 0.2, 1.0, A4);
    assert!(base > 0.1, "{base}");
    for h in [2.0, 3.0] {
        assert!(tone_at(&pcm, 0.2, 1.0, A4 * h) < base * 0.001, "{h}");
    }
}

/// 深さを上げると、キャリア ± 変調の周波数の側波が出る。比 2 なら 3 倍音が出る。
#[test]
fn index_adds_sidebands_at_the_ratio() {
    let pcm = render("#synth va\nA t120 @12 %fm_ratio=200 %fm_index=20 o4 a1");
    let base = tone_at(&pcm, 0.2, 1.0, A4);
    let third = tone_at(&pcm, 0.2, 1.0, A4 * 3.0);
    assert!(third > base * 0.2, "{base} {third}");
    // 比 2 の側波は奇数倍音だけ（偶数倍音は出ない）
    assert!(tone_at(&pcm, 0.2, 1.0, A4 * 2.0) < base * 0.01);
    // 比 3.5 は整数倍でない成分（ベルの響き）を出す
    let bell = render("#synth va\nA t120 @12 %fm_ratio=350 %fm_index=20 o4 a1");
    assert!(tone_at(&bell, 0.2, 1.0, A4 * 4.5) > tone_at(&bell, 0.2, 1.0, A4) * 0.1);
}

/// 出だしで深さを足すエンベロープ：頭は明るく、減ると暗くなる。
#[test]
fn fm_envelope_is_bright_at_the_start() {
    let pcm =
        render("#synth va\nA t120 @12 %fm_ratio=100 %fm_index=0 %fm_env=60 %fm_decay=10 o4 a1");
    let (head, tail) = (brightness(&pcm, 0.0, 0.03), brightness(&pcm, 0.8, 1.0));
    assert!(head > tail * 2.0, "{head} {tail}");
    // 後はほぼサイン波
    assert!(tone_at(&pcm, 0.8, 1.0, A4 * 2.0) < tone_at(&pcm, 0.8, 1.0, A4) * 0.01);
}

/// 帰還で倍音が増える（鋸歯状波に近づく）。
#[test]
fn feedback_adds_harmonics() {
    let plain = render("#synth va\nA t120 @12 %fm_index=20 o4 a1");
    let fb = render("#synth va\nA t120 @12 %fm_index=20 %fm_fb=100 o4 a1");
    let (b0, b1) = (brightness(&plain, 0.2, 1.0), brightness(&fb, 0.2, 1.0));
    assert!(b1 > b0 * 1.2, "{b0} {b1}");
    assert!(fb.iter().flatten().all(|s| s.is_finite() && s.abs() <= 1.0));
}

/// 無音から鳴らすとき、出だしで波形が跳ばない（位相を 0 から始める）。
#[test]
fn starts_without_a_click() {
    let pcm = render("#synth va\nA t120 @12 %fm_index=30 o4 a4");
    assert!(pcm[0][0].abs() < 0.01, "{}", pcm[0][0]);
    let jump = pcm[..200]
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 0.1, "{jump}");
}

/// 和音でも鳴る（全部の音の成分が出る）。LFO で深さを揺らせる（行き先 6）。
#[test]
fn chords_and_lfo() {
    let pcm = render("#synth va\nA t120 @12 %fm_index=5 o4 'a > c+ e'1");
    for hz in [440.0, 554.37, 659.26] {
        assert!(tone_at(&pcm, 0.2, 1.0, hz) > 0.02, "{hz}");
    }
    let flat = render("#synth va\nA t120 @12 %fm_index=10 o4 a1");
    let lfo = render(
        "#synth va\nA t120 @12 %fm_index=10 %lfo_dest=6 %lfo_depth=100 %lfo_wave=3 %lfo_sync=8 o4 a1",
    );
    assert_ne!(flat, lfo);
    // 前半（深さ +5）は後半（深さ 0）より明るい
    assert!(brightness(&lfo, 0.05, 0.45) > brightness(&lfo, 0.55, 0.95) * 1.5);
}
