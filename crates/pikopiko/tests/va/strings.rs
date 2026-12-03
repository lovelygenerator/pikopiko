//! `va` の弦楽器向けの部品：胴の共鳴（`body`・`body_shift`）、弓のノイズ（`bow`・`scratch`）、
//! LFO のフェードイン（`lfo_fade`・`lfo2_fade`）。帯域・大きさ・時間の変化と、既定値で音を変えないことを確かめる。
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

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b];
    (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

/// 鋸歯状波 o3 c（約 130.8Hz）の `n` 倍音の大きさ。
fn harmonic(pcm: &[[f32; 2]], n: f32) -> f32 {
    tone_at(pcm, 0.3, 1.0, 130.81 * n)
}

/// 胴の共鳴は、板の共鳴（約 460〜540Hz）を、その間の谷（約 1500Hz）より強める。
/// `body_shift` を下げると共鳴が低くなる（チェロ寄り）。
#[test]
fn body_colors_the_spectrum() {
    let dry = render("#synth va\nA t120 @0 o3 c1");
    let body = render("#synth va\nA t120 @0 %body=100 o3 c1");
    // 4 倍音 ≒ 523Hz（板の共鳴）、11 倍音 ≒ 1439Hz（谷）
    let gain = |pcm: &[[f32; 2]], n: f32| harmonic(pcm, n) / harmonic(&dry, n);
    assert!(
        gain(&body, 4.0) > gain(&body, 11.0) * 1.4,
        "{} {}",
        gain(&body, 4.0),
        gain(&body, 11.0)
    );
    // 1 オクターブ下げると、強まる所が 4 倍音（≒ 523Hz）から 2 倍音（≒ 262Hz）の側へ移る
    let low = render("#synth va\nA t120 @0 %body=100 %body_shift=12 o3 c1");
    let tilt = |pcm: &[[f32; 2]]| gain(pcm, 2.0) / gain(pcm, 4.0);
    assert!(
        tilt(&low) > tilt(&body) * 1.3,
        "{} {}",
        tilt(&low),
        tilt(&body)
    );
}

/// 胴を通しても、大きさは通す前とおおよそ同じ（ヴァイオリンの音域で ±6dB 以内）。
#[test]
fn body_keeps_the_loudness() {
    for o in ["o3 g", "o4 d", "o4 a", "o5 e", "o6 c"] {
        let d = rms(&render(&format!("#synth va\nA t120 @0 {o}1")), 0.3, 1.0);
        let w = rms(
            &render(&format!("#synth va\nA t120 @0 %body=100 {o}1")),
            0.3,
            1.0,
        );
        let db = 20.0 * (w / d).log10();
        assert!(db.abs() < 6.0, "{o}: {db}dB");
    }
}

/// `body` 0（既定）は、`body_shift` を変えても音が変わらない。
#[test]
fn body_off_is_unchanged() {
    let a = render("#synth va\nA t120 @0 o4 l4 c e g");
    let b = render("#synth va\nA t120 @0 %body_shift=7 o4 l4 c e g");
    assert_eq!(a, b);
}

/// 弓のこすれる音（`bow`）は、サイン波にない高い帯域（約 3200Hz）を足し、音を離せば消える。
#[test]
fn bow_adds_noise_that_follows_the_envelope() {
    let sine = render("#synth va\nA t120 @3 o4 a2 r2");
    let bowed = render("#synth va\nA t120 @3 %bow=60 o4 a2 r2");
    let hiss = |pcm: &[[f32; 2]], a, b| tone_at(pcm, a, b, 3200.0) + tone_at(pcm, a, b, 3500.0);
    assert!(hiss(&bowed, 0.2, 0.9) > hiss(&sine, 0.2, 0.9) * 20.0);
    // 音の高さはそのまま
    let f = |pcm: &[[f32; 2]]| tone_at(pcm, 0.2, 0.9, 440.0);
    assert!((f(&bowed) / f(&sine) - 1.0).abs() < 0.1);
    // 離した後（余韻が終わった後）は鳴らない
    assert!(rms(&bowed, 1.5, 1.9) < 1e-4);
}

/// 弾き始めのざらつき（`scratch`）は頭の数十 ms だけで、伸ばした所では消えている。
#[test]
fn scratch_is_only_at_the_start() {
    let pcm = render("#synth va\nA t120 @3 %scratch=100 o4 a1");
    let plain = render("#synth va\nA t120 @3 o4 a1");
    let noise = |a: f32, b: f32| {
        let (x, y) = (rms(&pcm, a, b), rms(&plain, a, b));
        (x * x - y * y).max(0.0).sqrt()
    };
    assert!(noise(0.0, 0.03) > noise(0.5, 0.8) * 10.0);
}

/// 短い区間ごとの大きさのばらつき（音量の揺れの深さの目安）。
fn wobble(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let step = 0.01;
    let mut v = Vec::new();
    let mut t = from;
    while t + step <= to {
        v.push(rms(pcm, t, t + step));
        t += step;
    }
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / v.len() as f32).sqrt() / mean
}

/// `lfo_fade` は新しい音の頭から LFO の深さを少しずつ上げる。0（既定）ならすぐ全部の深さ。
#[test]
fn lfo_fade_grows_the_depth() {
    let lfo = "@3 %lfo_dest=2 %lfo_depth=80 %lfo_rate=50";
    let now = render(&format!("#synth va\nA t60 {lfo} o4 a1"));
    let faded = render(&format!("#synth va\nA t60 {lfo} %lfo_fade=150 o4 a1"));
    // 頭の 0.4 秒は浅く、1.6 秒より後は同じ深さ
    assert!(wobble(&faded, 0.05, 0.45) < wobble(&now, 0.05, 0.45) * 0.5);
    let (a, b) = (wobble(&faded, 1.6, 3.0), wobble(&now, 1.6, 3.0));
    assert!((a / b - 1.0).abs() < 0.15, "{a} {b}");
    // 2 つ目の LFO も同じ
    let now2 = render("#synth va\nA t60 @3 %lfo2_dest=2 %lfo2_depth=80 %lfo2_rate=50 o4 a1");
    let faded2 = render(
        "#synth va\nA t60 @3 %lfo2_dest=2 %lfo2_depth=80 %lfo2_rate=50 %lfo2_fade=150 o4 a1",
    );
    assert!(wobble(&faded2, 0.05, 0.45) < wobble(&now2, 0.05, 0.45) * 0.5);
}

/// 新しい音ごとに始め直し、つないだ音（`&`）では始め直さない。
#[test]
fn lfo_fade_restarts_per_note() {
    let lfo = "@3 %lfo_dest=2 %lfo_depth=80 %lfo_rate=50 %lfo_fade=150";
    let notes = render(&format!("#synth va\nA t60 {lfo} o4 a1 a1"));
    let tied = render(&format!("#synth va\nA t60 {lfo} o4 a1&a1"));
    // 2 音目の頭（4 秒〜）：新しい音なら浅く、つないだ音なら深いまま
    assert!(wobble(&notes, 4.05, 4.45) < wobble(&tied, 4.05, 4.45) * 0.5);
}
