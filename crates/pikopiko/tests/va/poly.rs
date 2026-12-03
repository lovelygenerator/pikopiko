//! `va` のポリフォニック（`poly` 1）：和音の音ごとに音量のエンベロープ・フィルターを持つ。
//! 和音の音が別々に始まり・消えること、離した音の余韻が次の音と重なること、`humanize` のばらつき、
//! 大きさ・プチノイズ・既定値で音を変えないことを確かめる。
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
const E4: f32 = 329.63;
const G4: f32 = 392.0;
const A4: f32 = 440.0;

/// 和音の全部の音が鳴り、大きさはパラフォニックの和音とおおよそ同じ。
#[test]
fn poly_chord_sounds_every_note() {
    let poly = render("#synth va\nA t60 @3 %poly=1 o4 'c e g'1");
    let para = render("#synth va\nA t60 @3 o4 'c e g'1");
    for hz in [C4, E4, G4] {
        assert!(tone_at(&poly, 0.5, 3.0, hz) > 0.05, "{hz}");
    }
    let db = 20.0 * (rms(&poly, 0.5, 3.0) / rms(&para, 0.5, 3.0)).log10();
    assert!(db.abs() < 1.5, "{db}dB");
}

/// `&` でつないだ和音で 1 音だけ変えると、残る音は鳴り続け、足した音だけが出だし（`attack`）から鳴る。
/// パラフォニックでは足した音もすぐ（2ms で）鳴る。
#[test]
fn poly_legato_chord_starts_only_the_new_note() {
    let src =
        |poly: u32| format!("#synth va\nA t60 @3 %attack=80 %poly={poly} o4 l1 'c e g' & 'c e a'");
    let poly = render(&src(1));
    let para = render(&src(0));
    // 2 つ目の和音は 4 秒から。直後の 0.1 秒で、足した a はまだ小さく、残った c は大きいまま
    let (a, c) = (tone_at(&poly, 4.0, 4.1, A4), tone_at(&poly, 4.0, 4.1, C4));
    assert!(a < c * 0.3, "poly a {a} c {c}");
    let (a, c) = (tone_at(&para, 4.0, 4.1, A4), tone_at(&para, 4.0, 4.1, C4));
    assert!(a > c * 0.7, "para a {a} c {c}");
    // 外した g は release で消えていく（すぐには消えない）
    let poly_rel =
        render("#synth va\nA t60 @3 %attack=80 %release=60 %poly=1 o4 l1 'c e g' & 'c e a'");
    assert!(tone_at(&poly_rel, 4.0, 4.1, G4) > tone_at(&poly_rel, 3.5, 3.9, G4) * 0.3);
    assert!(tone_at(&poly_rel, 6.0, 7.5, G4) < tone_at(&poly_rel, 3.5, 3.9, G4) * 0.05);
}

/// 離した音の余韻は、次の音と重なって鳴る（単音の形では次の音の高さに変わる）。
#[test]
fn poly_release_overlaps_the_next_note() {
    let src = |poly: u32| format!("#synth va\nA t60 @3 %release=100 %poly={poly} o4 l1 c e");
    let poly = render(&src(1));
    let mono = render(&src(0));
    // 2 音目（e）が鳴り始めた 4.05〜4.3 秒にも、1 音目（c）の余韻が残る
    assert!(tone_at(&poly, 4.05, 4.3, C4) > tone_at(&poly, 4.05, 4.3, E4) * 0.2);
    assert!(tone_at(&mono, 4.05, 4.3, C4) < tone_at(&mono, 4.05, 4.3, E4) * 0.02);
}

/// `humanize` は和音の 2 音目から先を少し遅らせ（1 音目はそろえる）、音程を少しずらす。
/// 乱数はシード固定で、毎回同じ音になる。
#[test]
fn humanize_spreads_the_chord() {
    let src = "#synth va\nA t60 @0 %poly=1 %humanize=100 o4 'c e g'1";
    let a = render(src);
    let b = render(src);
    assert_eq!(a, b);
    let tight = render("#synth va\nA t60 @0 %poly=1 o4 'c e g'1");
    assert_ne!(a, tight);
    // 最初の 2ms は 1 音目だけが鳴るので、ばらつきのない和音より小さい
    assert!(rms(&a, 0.0, 0.002) < rms(&tight, 0.0, 0.002) * 0.9);
    // 鳴りそろった後の大きさは同じくらい
    let db = 20.0 * (rms(&a, 0.5, 3.0) / rms(&tight, 0.5, 3.0)).log10();
    assert!(db.abs() < 1.5, "{db}dB");
}

/// つないだ音（`&`）は高さだけを変え、エンベロープを始め直さない（単音の形と同じ）。
#[test]
fn poly_tie_changes_only_the_pitch() {
    let pcm = render("#synth va\nA t60 @3 %attack=80 %poly=1 o4 c1&e1");
    // つないだ後もすぐに大きいまま（出だしから鳴らし直していない）
    let before = rms(&pcm, 3.5, 3.9);
    let after = rms(&pcm, 4.0, 4.1);
    assert!(after > before * 0.8, "{before} {after}");
    assert!(tone_at(&pcm, 4.1, 4.5, E4) > tone_at(&pcm, 4.1, 4.5, C4) * 10.0);
}

/// 和音の切り替え・和音と単音の行き来・音の使い回しでプチノイズが出ない。
#[test]
fn poly_does_not_click() {
    let pcm = render(
        "#synth va\nA t120 @3 %poly=1 %release=40 o4 l4 'c e g' 'c f a' c 'c e g' e 'c e g >c'2 l16 [c d e f g a b >c<]2",
    );
    let steady = max_jump(&pcm, 0.1, 0.45);
    for i in 1..8 {
        let t = i as f32 * 0.5;
        let jump = max_jump(&pcm, t - 0.005, t + 0.005);
        assert!(jump < steady * 2.5 + 0.02, "{t}: {jump} {steady}");
    }
    assert!(pcm.iter().all(|f| f[0].abs() <= 1.0 && f[1].abs() <= 1.0));
}

/// 曲の途中で `poly` を切り替えても、音は途切れず暴れない（切り替えた所は、新しい音を無音から鳴らすのと同じ）。
#[test]
fn switching_poly_mid_song_is_bounded() {
    let pcm = render("#synth va\nA t120 @1 %release=40 o4 l4 'c e g' %poly=1 'c f a' c %poly=0 'c e g' e %poly=1 c");
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[0].abs() <= 1.0));
    for i in 0..6 {
        let t = i as f32 * 0.5;
        assert!(rms(&pcm, t + 0.1, t + 0.4) > 0.02, "{t}");
    }
}

/// 弓のノイズ・フィルターのエンベロープ・2 つ目の発振器・サブも音ごとに鳴る。
#[test]
fn poly_works_with_the_other_parts() {
    let pcm = render(
        "#synth va\nA t60 @1 %poly=1 %osc2=1 %sub=30 %cutoff=60 %fenv=50 %bow=40 %scratch=60 %body=80 %lfo_dest=0 %lfo_depth=10 %lfo_fade=50 o4 'c e g'1",
    );
    assert!(rms(&pcm, 0.5, 3.0) > 0.02);
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[0].abs() <= 1.0));
}

/// `poly` 0 はパラフォニック（`humanize` は効かない）。ドラムは `poly` 1 でも 1 音目だけ鳴らす。
#[test]
fn poly_off_and_drums_are_unchanged() {
    let a = render("#synth va\nA t120 @1 %poly=0 o4 l4 'c e g' c 'c f a'");
    let b = render("#synth va\nA t120 @1 %poly=0 %humanize=100 o4 l4 'c e g' c 'c f a'");
    assert_eq!(a, b);
    let drum = render("#synth va\nA t120 @5 o2 'c g'4");
    let drum_poly = render("#synth va\nA t120 @5 %poly=1 o2 'c g'4");
    assert_eq!(drum, drum_poly);
}

/// ポリフォニックのつないだ音の滑り（`glide`）は、高さを移した音にだけ掛かる。前に離した音（c）の
/// 余韻は、g から e へつないだときの滑りに引きずられず、c の高さのまま消える。
#[test]
fn poly_glide_moves_only_the_held_note() {
    let pcm = render("#synth va\nA t120 @3 %poly=1 %glide=60 %release=80 o4 c8 > g4 & e4 r4");
    let c = 261.63;
    // 滑りに引きずられると c の高さから外れ（3 半音上から戻ってくる）、c の成分がつないだ直後に消える
    let (before, after) = (tone_at(&pcm, 0.66, 0.74, c), tone_at(&pcm, 0.76, 0.84, c));
    assert!(
        after > before * 0.5,
        "つなぐ前 {before} / つないだ後 {after}"
    );
}
