//! ショットの中身に拡張音源 `va`・`sfx-hd` を使う、`duck` で `va` を沈める。
#![cfg(all(feature = "va", feature = "sfx-hd"))]

use pikopiko::synth;

fn rms(pcm: &[[f32; 2]]) -> f32 {
    (pcm.iter().map(|f| f[0] * f[0]).sum::<f32>() / pcm.len().max(1) as f32).sqrt()
}

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = synth::compile(src);
    assert!(!diags.iter().any(|d| d.is_error()), "{diags:?}");
    synth::render(&song.unwrap(), 48_000, 0)
}

#[test]
fn va_and_sfx_hd_shots_sound() {
    let pcm = render(
        "@shot sub = va @11 %decay=40 o1 g8\n@shot snap = sfx-hd @0 o4 c16\nA t140 r4 !sub r4 !snap r4",
    );
    assert!(rms(&pcm) > 0.01);
}

#[test]
fn duck_shot_ducks_the_va_pad() {
    // 持続する和音に、0.5 秒の位置でキックのショットを重ねる。`duck` を付けると和音が沈む
    let pad = "A t120 @1 %duck=100 %duck_release=40 %attack=0 %sustain=100 %release=1 o4 'c e g'1";
    let window = |pcm: &[[f32; 2]]| rms(&pcm[24_500..30_000]);
    // キックの音そのものを除くため、音量 0 のショットで比べる
    let ducked = render(&format!(
        "#synth va\n@shot k duck = va @3 o2 c16\n{pad}\nB r4 !k,0 r2."
    ));
    let plain = render(&format!(
        "#synth va\n@shot k = va @3 o2 c16\n{pad}\nB r4 !k,0 r2."
    ));
    let (d, p) = (window(&ducked), window(&plain));
    assert!(d < p * 0.7, "ducked {d} plain {p}");
}

/// `va` はショットをリミッターの前に混ぜるので、上限まで鳴っている曲に重ねても割れない。
#[test]
fn shots_go_through_the_va_limiter() {
    let loud = "A t120 @1 %voices=15 %gain=200 %master=200 v15 o3 l1 'c e g > c' 'c e g > c'\nB !boom r2 !boom r2 !boom r1";
    let pcm = render(&format!(
        "#synth va\n@shot boom = va @11 %decay=60 %gain=200 v15 o1 c4\n{loud}"
    ));
    let peak = pcm.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak <= 0.951, "{peak}");
    // 曲の音源がショットを受け取らなければ（basic）、今までどおり出力に足す
    let shot = render("@shot hit = basic @1 o4 c16\nA t120 r4");
    let both = render("@shot hit = basic @1 o4 c16\nA t120 !hit r4");
    let (song, _) = synth::compile("@shot hit = basic @1 o4 c16\nA t120 r4");
    let only_song = synth::render(&song.unwrap(), 48_000, 0);
    assert_eq!(shot, only_song);
    assert!(both.iter().flatten().any(|s| s.abs() > 0.01));
}
