//! ノイズで鳴らす管（`va` の `@18`）：曲から鳴らしたときの振る舞い（2 つの作り・単音・和音・
//! ポリフォニック・層）と、確保を使うトラックにだけ用意すること。音程と倍音の数値は
//! `engine/source/tube.rs` の単体テスト。
#![cfg(feature = "va")]

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), 48_000, 0)
}

fn peak(pcm: &[[f32; 2]]) -> f32 {
    pcm.iter().flatten().fold(0.0f32, |a, v| a.max(v.abs()))
}

/// 2 つの作りのどちらでも、単音・和音・ポリフォニックで鳴り、大きすぎない。
#[test]
fn tube_sounds_in_both_modes_and_voice_modes() {
    for mode in [0, 1] {
        for body in [
            "o4 l8 c d e g a4",
            "o4 l2 'c e g' 'f a >c<'",
            "%poly=1 o4 l2 'c e g' 'f a >c<'",
        ] {
            let src = format!("#synth va\nA t120 @18 %tube_mode={mode} {body}");
            let p = peak(&render(&src));
            assert!(p > 0.03 && p < 1.0, "{src}: 最大 {p}");
        }
    }
}

/// 鍵を離すと息を止める（音の後ろは静かになる）。
#[test]
fn releasing_stops_the_breath() {
    for mode in [0, 1] {
        let pcm = render(&format!("#synth va\nA t120 @18 %tube_mode={mode} o4 c4 r1"));
        let tail = peak(&pcm[48_000..]);
        assert!(tail < 0.01, "案 {mode}：{tail}");
    }
}

/// 管の状態は、曲の中で `@18` を選ぶトラックにだけ用意する（層でも鳴る）。
#[test]
fn tube_works_as_a_layer() {
    let pcm = render(
        "#synth va\n@layer air = @18 %tube_mode=0 %tube_q=20 %lay_level=100\nA t120 @3 %gain=0 @layer2 air o4 l4 c e g",
    );
    assert!(peak(&pcm) > 0.02, "{}", peak(&pcm));
}

/// 同じ曲は毎回同じ音（息のノイズは種の決まった乱数）。
#[test]
fn same_song_renders_the_same() {
    let src = "#synth va\nA t120 @18 o4 l8 c e g e\nB @18 %tube_mode=1 o5 l4 c d e";
    assert_eq!(render(src), render(src));
}

/// それぞれの作りは自分のパラメータだけを読む：管とジェットに共鳴の束のパラメータ（`tube_q`・
/// `tube_odd`・`tube_air`）を書いても、共鳴の束に管とジェットのパラメータ（`tube_breath`・`tube_blow`・
/// `tube_jet`・`tube_dark`）を書いても、音は変わらない。
#[test]
fn each_mode_reads_only_its_own_parameters() {
    let b = "#synth va\nA t120 @18 o4 l8 c e g";
    let b_other = "#synth va\nA t120 @18 %tube_q=5 %tube_odd=1 %tube_air=100 o4 l8 c e g";
    assert_eq!(render(b), render(b_other));
    let a = "#synth va\nA t120 @18 %tube_mode=0 o4 l8 c e g";
    let a_other =
        "#synth va\nA t120 @18 %tube_mode=0 %tube_breath=100 %tube_blow=5 %tube_jet=90 %tube_dark=0 o4 l8 c e g";
    assert_eq!(render(a), render(a_other));
}
