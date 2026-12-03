//! `va` の和音（同時発音）。2 音目から先は発振器だけを重ね、
//! エンベロープ・フィルター・LFO はトラックで 1 つを共有する（パラフォニック）。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    let p = s1 * s1 + s2 * s2 - k * s1 * s2;
    p.max(0.0).sqrt() / (b - a) as f32
}

/// 左チャンネルの隣り合うサンプルの差の最大値（プチノイズの目安）。
fn max_jump(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b]
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0, f32::max)
}

const C4: f32 = 261.63;
const D4: f32 = 293.66;
const E4: f32 = 329.63;
const G4: f32 = 392.0;

#[test]
fn va_has_polyphony() {
    let spec = pikopiko::synth::va::VA;
    assert_eq!(spec.polyphony, 8);
    // 8 音まで書ける（内蔵音源では E0506）
    render("#synth va\nA o3 'c e g b > d f a > c'2");
    let (_, d) = pikopiko::compile_with_diagnostics("A 'c e g'4");
    assert_eq!(d[0].code, "E0506");
}

#[test]
fn chord_sounds_every_note() {
    // サイン波（@3）。t60 の全音符は 4 秒
    let chord = render("#synth va\nA t60 @3 o4 'c e g'1");
    let single = render("#synth va\nA t60 @3 o4 c1");
    let (c, e, g, d) = (
        tone_at(&chord, 1.0, 3.0, C4),
        tone_at(&chord, 1.0, 3.0, E4),
        tone_at(&chord, 1.0, 3.0, G4),
        tone_at(&chord, 1.0, 3.0, D4),
    );
    assert!(c > 0.02 && e > 0.02 && g > 0.02, "{c} {e} {g}");
    // 鳴らしていない d はほとんどない。3 音はほぼ同じ大きさ
    assert!(d < c * 0.05, "{d} {c}");
    assert!(
        (e / c - 1.0).abs() < 0.2 && (g / c - 1.0).abs() < 0.2,
        "{c} {e} {g}"
    );
    // 単音には e と g がない
    let (sc, se) = (
        tone_at(&single, 1.0, 3.0, C4),
        tone_at(&single, 1.0, 3.0, E4),
    );
    assert!(se < sc * 0.05, "{se} {sc}");
    // 3 音重ねても、1 音ずつは単音より小さく（全体が大きくなりすぎない）
    assert!(c < sc, "{c} {sc}");
}

#[test]
fn chord_with_supersaw_and_layers_is_bounded_and_deterministic() {
    let src = "#synth va\nA t138 @1 %osc2=1 %sub=40 %cutoff=90 %fenv=30 o4 l2 'c e g' 'c f a' 'd g b' 'c e g > c'\nB @0 o2 l8 [c c >c< c]4";
    let a = render(src);
    let b = render(src);
    assert_eq!(a, b);
    assert!(a.iter().flatten().all(|s| s.is_finite() && s.abs() <= 1.0));
    assert!(a.iter().flatten().any(|s| s.abs() > 0.05));
}

#[test]
fn legato_chords_do_not_click_or_retrigger() {
    // `&` でつないだ和音は離さずにつなぐ（legato）。エンベロープを始め直さないので、
    // アタックの遅いパッドでも音量が途中で 0 に戻らない
    let src =
        "#synth va\nA t120 @3 %attack=40 %release=20 o4 l2 'c e g' & 'c f a' & 'd g b' & 'c e g'";
    let pcm = render(src);
    // つなぎ目（1・2・3 秒）の前後 5ms の跳びが、鳴り続けている間の跳びと同じくらい
    let steady = max_jump(&pcm, 1.3, 1.7).max(max_jump(&pcm, 2.3, 2.7));
    for t in [1.0, 2.0, 3.0] {
        let jump = max_jump(&pcm, t - 0.005, t + 0.005);
        assert!(jump < steady * 1.2, "{t}: {jump} / {steady}");
    }
    // つなぎ目（1 秒）の前後で音量が落ち込まない
    let rms = |from: f32, to: f32| {
        let a = (from * SR as f32) as usize;
        let b = (to * SR as f32) as usize;
        (pcm[a..b].iter().map(|f| f[0] * f[0]).sum::<f32>() / (b - a) as f32).sqrt()
    };
    let before = rms(0.9, 0.99);
    let at = rms(1.0, 1.05);
    assert!(at > before * 0.8, "{before} {at}");
    // つながない（`&` なし）と鳴らし直すので、アタックからやり直して一度小さくなる
    // （前の和音の余韻が重ならないよう、余韻を短くして比べる）
    let gap = render(&src.replace(" & ", " ").replace("%release=20", "%release=1"));
    let a = (1.0 * SR as f32) as usize;
    let b = (1.03 * SR as f32) as usize;
    let gap_rms = (gap[a..b].iter().map(|f| f[0] * f[0]).sum::<f32>() / (b - a) as f32).sqrt();
    assert!(gap_rms < at * 0.8, "{gap_rms} {at}");
}

#[test]
fn chord_to_single_note_and_back_does_not_click() {
    // パラフォニックの和音 → 単音（鳴らし直し）→ 和音。足す音・外す音は短い時間で音量を動かす
    let pcm = render("#synth va\nA t120 @3 %poly=0 o4 l4 'c e g' c 'c e g' e 'c e g >c'2");
    let steady = max_jump(&pcm, 0.1, 0.45);
    for t in [0.5, 1.0, 1.5, 2.0] {
        let jump = max_jump(&pcm, t - 0.005, t + 0.005);
        assert!(jump < steady * 1.2, "{t}: {jump} / {steady}");
    }
    // 単音の間（0.5〜1.0 秒）は e と g が消えている
    let (c, e) = (tone_at(&pcm, 0.6, 0.95, C4), tone_at(&pcm, 0.6, 0.95, E4));
    assert!(e < c * 0.1, "{e} {c}");
}

#[test]
fn single_notes_are_unchanged() {
    // 和音を使わない曲は、和音のある曲の単音部分と同じ音（和音の処理が単音に混ざらない）
    let a = render("#synth va\nA t120 @1 o4 l4 c d e f");
    let b = render("#synth va\nA t120 @1 o4 l4 c d e f\nB r1 'c e g'4");
    let n = (1.9 * SR as f32) as usize;
    assert_eq!(&a[..n], &b[..n]);
}

#[test]
fn chord_with_arpeggio_and_detune_moves_every_note() {
    // アルペジオ（+12）は和音の全部の音に効く
    let pcm = render("#synth va\n@arp up = 12\nA t60 @3 @arp up o3 'c e g'1");
    let (c, e) = (tone_at(&pcm, 1.0, 3.0, C4), tone_at(&pcm, 1.0, 3.0, E4));
    assert!(c > 0.02 && e > 0.02, "{c} {e}");
    assert!(tone_at(&pcm, 1.0, 3.0, C4 / 2.0) < c * 0.05);
}

#[test]
fn drums_play_only_the_first_note_of_a_chord() {
    let chord = render("#synth va\nA t120 @5 o2 'c g'4");
    let single = render("#synth va\nA t120 @5 o2 c4");
    assert_eq!(chord, single);
}
