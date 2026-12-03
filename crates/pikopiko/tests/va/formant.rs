//! `va` のフォルマント（母音）のフィルター。母音ごとの帯域・大きさ・LFO・既定値で音を変えないことを確かめる。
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
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b];
    (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len() as f32).sqrt()
}

/// 鋸歯状波 o3 c（約 130.8Hz）の `n` 倍音の大きさ。
fn harmonic(pcm: &[[f32; 2]], n: f32) -> f32 {
    tone_at(pcm, 0.3, 1.0, 130.81 * n)
}

fn vowel(v: u32) -> Vec<[f32; 2]> {
    render(&format!(
        "#synth va\nA t120 @0 %formant=100 %vowel={v} o3 c1"
    ))
}

/// 「あ」は第 1 フォルマント（約 800Hz）が、「い」は第 2 フォルマント（約 2300Hz）が強い。
#[test]
fn vowels_shape_the_spectrum() {
    let a = vowel(0);
    let i = vowel(100);
    // 6 倍音 ≒ 785Hz、18 倍音 ≒ 2355Hz
    assert!(harmonic(&a, 6.0) > harmonic(&i, 6.0) * 3.0);
    assert!(harmonic(&i, 18.0) > harmonic(&a, 18.0) * 3.0);
    // 「う」「お」は第 2 フォルマントが低い（10 倍音 ≒ 1308Hz と 7 倍音 ≒ 916Hz）
    let o = vowel(400);
    assert!(harmonic(&o, 7.0) > harmonic(&i, 7.0) * 3.0);
}

/// フォルマントを通しても、大きさは通す前とおおよそ同じ（±8dB 以内）。
#[test]
fn formant_keeps_the_loudness() {
    for (tone, o) in [(0, 3), (1, 5), (2, 4)] {
        let dry = render(&format!("#synth va\nA t120 @{tone} o{o} c1"));
        let d = rms(&dry, 0.3, 1.0);
        for v in [0, 100, 200, 300, 400] {
            let wet = render(&format!(
                "#synth va\nA t120 @{tone} %formant=100 %vowel={v} o{o} c1"
            ));
            let w = rms(&wet, 0.3, 1.0);
            assert!(
                w > d * 0.4 && w < d * 2.5,
                "@{tone} o{o} vowel {v}: {d} {w}"
            );
        }
    }
}

/// 間の値は隣り合う母音の間。`formant_shift` で全体の高さがずれる。
#[test]
fn vowel_morph_and_shift() {
    let a = vowel(0);
    let ai = vowel(50);
    let i = vowel(100);
    let h = harmonic(&ai, 6.0);
    assert!(h < harmonic(&a, 6.0) && h > harmonic(&i, 6.0));
    // 1 オクターブ上へずらした「あ」は、第 1 フォルマントが約 1600Hz（12 倍音）
    let up = render("#synth va\nA t120 @0 %formant=100 %vowel=0 %formant_shift=24 o3 c1");
    assert!(harmonic(&up, 12.0) > harmonic(&a, 12.0) * 3.0);
}

/// LFO で母音を動かせる（行き先 7）。かかり具合 0 は通さない（既定と同じ音）。
#[test]
fn lfo_moves_the_vowel_and_zero_is_off() {
    let pcm = render(
        "#synth va\nA t120 @0 %formant=100 %vowel=50 %lfo_dest=7 %lfo_depth=25 %lfo_wave=3 %lfo_sync=8 o3 c1",
    );
    // 前半は「い」寄り（100）、後半は「あ」（0）
    let first = tone_at(&pcm, 0.1, 0.45, 130.81 * 6.0);
    let second = tone_at(&pcm, 0.6, 0.95, 130.81 * 6.0);
    assert!(second > first * 2.0, "{first} {second}");
    assert_eq!(
        render("#synth va\nA t120 @0 %formant=0 %vowel=300 o3 c1"),
        render("#synth va\nA t120 @0 o3 c1")
    );
}

/// 鳴っている途中でかけ始めても、すぐ効く（係数を待たない）。値は有限。
#[test]
fn turning_on_mid_note_works() {
    let pcm = render("#synth va\nA t120 @1 o4 l4 c %formant=100 %vowel=200 c c c");
    assert!(pcm.iter().flatten().all(|s| s.is_finite()));
    assert!(rms(&pcm, 0.55, 0.6) > 0.01);
}
