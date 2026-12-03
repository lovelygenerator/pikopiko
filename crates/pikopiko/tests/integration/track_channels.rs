//! トラックの番号（＝音源のチャンネル）は、書いた順ではなくトラック名で決まる（`A` = 0）。
//! 途中の名前を書かなければ空のトラックが入る。チャンネルごとに役目が違う音源（2A03 の三角波は
//! トラック C）で、名前どおりのチャンネルで鳴ることを確かめる。

use pikopiko::synth::compile as compile_all;
use pikopiko::{compile, EventKind, Song};

/// 誤りなく翻訳した曲。使うのは 2A03 で鳴らすテストだけなので、機能がないときは組み立てない
/// （`--no-default-features` で使われない関数の警告を出さないため）
#[cfg(feature = "apu2a03")]
fn song(src: &str) -> Song {
    let (song, d) = compile_all(src);
    assert!(!d.iter().any(|d| d.is_error()), "{d:?}");
    song.unwrap()
}

fn note_tracks(s: &Song) -> Vec<u8> {
    let mut t: Vec<u8> = s
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
        .map(|e| e.track)
        .collect();
    t.dedup();
    t
}

#[test]
fn the_name_selects_the_channel() {
    // 書いた順は D、A。番号は名前で A = 0、D = 3。B・C は空のトラック
    let s = compile("D c\nA d").unwrap();
    assert_eq!(s.tracks, ["A", "B", "C", "D"]);
    let mut t = note_tracks(&s);
    t.sort();
    assert_eq!(t, [0, 3]);
    // C だけを書くと 3 本（A・B は空）
    let s = compile("C c").unwrap();
    assert_eq!(s.tracks, ["A", "B", "C"]);
    assert_eq!(note_tracks(&s), [2]);
}

#[test]
fn empty_tracks_are_not_warned_about() {
    // 空のトラックは短いトラックの警告（W0107）の対象にしない
    let (_, d) = compile_all("C c1\nE c2 c2");
    assert!(d.is_empty(), "{d:?}");
}

#[test]
fn names_beyond_the_synth_channels_are_refused() {
    let (_, d) = compile_all("#synth ay\nD c");
    let codes: Vec<_> = d.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["E0503"]);
    // A〜C ならどれでもよい（C だけでも）
    assert!(compile_all("#synth ay\nC c").1.is_empty());
}

#[cfg(feature = "apu2a03")]
#[test]
fn track_c_alone_plays_the_triangle() {
    use std::sync::Arc;
    let render = |src: &str| {
        let mut p = pikopiko::synth::player(Arc::new(song(src)), 22_050);
        let mut out = vec![[0.0f32; 2]; 22_050];
        p.render(&mut out);
        out
    };
    // C だけを書いても、A・B を休符で書いたときと同じ音（三角波）になる
    let alone = render("#synth 2a03\nC t120 o3 l4 c e g c");
    let padded = render("#synth 2a03\nA r\nB r\nC t120 o3 l4 c e g c");
    assert!(alone.iter().any(|f| f[0].abs() > 0.01), "音が出る");
    assert!(
        alone == padded,
        "C だけでも 3 本目のチャンネル（三角波）で鳴る"
    );
}
