//! リードで鳴らす管と自由リード（`va` の `@26`）：曲から鳴らしたときの振る舞い（2 つの作り・単音・和音・
//! ポリフォニック・層）と、息を止めること・同じ曲が同じ音になること。音程と倍音の数値は
//! `engine/source/reed.rs` の単体テスト。
#![cfg(feature = "va")]

use super::util::render;

fn peak(pcm: &[[f32; 2]]) -> f32 {
    pcm.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()))
}

/// どの作りでも、単音・和音・ポリフォニックで鳴り、大きすぎない。
#[test]
fn reed_sounds_in_every_mode_and_voice_mode() {
    for mode in ["", "%reed_bore=1", "%reed_mode=1"] {
        for body in [
            "o4 l8 c d e g a4",
            "o4 l2 'c e g' 'f a >c<'",
            "%poly=1 o4 l2 'c e g' 'f a >c<'",
        ] {
            let src = format!("#synth va\nA t120 @26 {mode} {body}");
            let p = peak(&render(&src));
            assert!(p > 0.03 && p < 1.0, "{src}: 最大 {p}");
        }
    }
}

/// 鍵を離すと息を止める（音の後ろは静かになる）。
#[test]
fn releasing_stops_the_breath() {
    for mode in [0, 1] {
        let pcm = render(&format!("#synth va\nA t120 @26 %reed_mode={mode} o4 c4 r1"));
        let tail = peak(&pcm[48_000..]);
        assert!(tail < 0.01, "作り {mode}：{tail}");
    }
}

/// 層でも鳴る（状態は層の隠れたトラックにも用意する）。
#[test]
fn reed_works_as_a_layer() {
    let pcm = render(
        "#synth va\n@layer r = @26 %reed_mode=1 %lay_cent=60 %lay_level=100\nA t120 @3 %gain=0 @layer2 r o4 l4 c e g",
    );
    assert!(peak(&pcm) > 0.02, "{}", peak(&pcm));
}

/// 同じ曲は毎回同じ音（揺らぎと乱れは種の決まった乱数）。
#[test]
fn same_song_renders_the_same() {
    let src =
        "#synth va\nA t120 @26 %reed_wobble=100 o4 l8 c e g e\nB @26 %reed_mode=1 o5 l4 c d e";
    assert_eq!(render(src), render(src));
}

/// 自由リードは管の形（`reed_bore`）を読まない。揺らぎ 0 では音ごとのばらつきもない（同じ音を 2 回鳴らすと、
/// 揺らぎがあるときより似ている）。
#[test]
fn free_reed_ignores_bore_and_wobble_spreads_notes() {
    let a = "#synth va\nA t120 @26 %reed_mode=1 o4 l8 c e g";
    let b = "#synth va\nA t120 @26 %reed_mode=1 %reed_bore=1 o4 l8 c e g";
    assert_eq!(render(a), render(b));
    // 同じ高さの 2 つの音（間を空けて静かな状態から）の差
    let diff = |wobble: u32| {
        let pcm = render(&format!(
            "#synth va\nA t120 @26 %reed_wobble={wobble} %release=1 o4 c4 r4 c4 r4"
        ));
        let n = 24_000 / 2;
        let one = &pcm[2_000..2_000 + n];
        let two = &pcm[26_000..26_000 + n];
        one.iter()
            .zip(two)
            .map(|(x, y)| (x[0] - y[0]).abs())
            .sum::<f32>()
    };
    assert!(diff(100) > diff(0), "{} {}", diff(100), diff(0));
}
