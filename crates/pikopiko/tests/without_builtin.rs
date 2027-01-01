//! 内蔵の音源 `basic`・`ay`・`buzzer` の機能を外したとき（`default-features = false`）、一覧にも翻訳にも
//! 出てこないこと。`#synth` のない曲は、一覧の先頭の音源で鳴る。
//!
//! 機能を外して組み立てたときだけ走る（push の前の検査が `--no-default-features --features fm4` で回す）。
#![cfg(not(any(feature = "basic", feature = "ay", feature = "buzzer")))]

use pikopiko::synth::{default_of, ALL, BUILTIN};

#[test]
fn builtin_list_is_empty() {
    assert!(BUILTIN.is_empty());
    assert!(ALL
        .iter()
        .all(|s| !matches!(s.name, "basic" | "ay-3-8912" | "ym2149" | "buzzer")));
}

#[test]
fn removed_synths_are_not_translated() {
    for name in ["basic", "ay-3-8912", "ay", "ym2149", "buzzer"] {
        let src = format!("#synth {name}\nA c");
        assert!(
            pikopiko::synth::compile(&src).0.is_none(),
            "{name} が翻訳できた"
        );
    }
}

/// `#synth` のない曲は一覧の先頭（ここでは `fm4`）で鳴る。
#[cfg(feature = "fm4")]
#[test]
fn a_song_without_synth_uses_the_first_of_the_list() {
    assert_eq!(default_of(ALL).map(|s| s.name), Some("fm4"));
    let song = pikopiko::synth::compile("A l8 cdef").0.unwrap();
    assert_eq!(song.primary_synth().name, "fm4");
    let wav = pikopiko::synth::render(&song, 8_000, 0);
    assert!(wav.iter().any(|f| f[0] != 0.0));
}

/// 一覧が空でも、翻訳と再生は止まらない（音は出ない）。
#[test]
fn an_empty_list_still_translates() {
    let opts = pikopiko::CompileOptions::default().with_synths(&[]);
    assert!(default_of(&[]).is_none());
    let song = pikopiko::compile_with("A l8 cdef", &opts).0.unwrap();
    let mut p = pikopiko::Player::new(std::sync::Arc::new(song), 8_000);
    let mut out = [[1.0f32; 2]; 64];
    p.render(&mut out);
    assert!(out.iter().all(|f| f[0] == 0.0));
}
