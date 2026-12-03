//! 移調 `k` と相対音量 `v+` `v-`。どちらも展開のときに解決する。

use pikopiko::{compile, compile_with_diagnostics, EventKind, Song, Span};

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

fn no_spans(src: &str) -> Song {
    let mut song = compile(src).unwrap();
    for e in &mut song.events {
        e.span = Span::new(0, 0, 0);
    }
    song
}

/// 音を鳴らすイベントの (鍵, 音量)。和音は全部の音。
fn notes(src: &str) -> Vec<(u8, u8)> {
    compile(src)
        .unwrap()
        .events
        .iter()
        .flat_map(|e| match e.kind {
            EventKind::NoteOn { key, vel } => vec![(key, vel)],
            EventKind::Chord { keys, vel, .. } => {
                keys.as_slice().iter().map(|&k| (k, vel)).collect()
            }
            _ => vec![],
        })
        .collect()
}

fn keys(src: &str) -> Vec<u8> {
    notes(src).into_iter().map(|(k, _)| k).collect()
}

#[test]
fn transpose_shifts_following_notes_by_semitones() {
    assert_eq!(keys("A c k2 c d k-12 c k0 c"), [60, 62, 64, 48, 60]);
    // 絶対値：前の k に足さない
    assert_eq!(keys("A k3 k3 c"), [63]);
    // ポルタメントの両方の音（動く幅は変わらない）
    let song = no_spans("A k2 {c e}4");
    let p = song
        .events
        .iter()
        .find_map(|e| match e.kind {
            EventKind::Portamento { cents, .. } => Some(cents),
            _ => None,
        })
        .unwrap();
    assert_eq!((keys("A k2 {c e}4"), p), (vec![62], 400));
}

#[test]
fn transpose_in_a_macro_is_absolute_and_stays() {
    // マクロの中の k は呼ぶ側の k に足さない。o と同じく、マクロの後にも残る
    assert_eq!(keys("$up = k5 c\nA k2 c $up d"), [62, 65, 67]);
    // ループの中でも同じ値（足し合わさらない）
    assert_eq!(keys("A [k1 c]3"), [61, 61, 61]);
}

#[test]
fn transpose_is_the_same_as_writing_the_notes() {
    assert_eq!(no_spans("A k2 l8 c d e"), no_spans("A l8 d e f+"));
    assert_eq!(no_spans("A k-12 o5 c"), no_spans("A o4 c"));
}

#[test]
fn transpose_out_of_range() {
    assert_eq!(codes("A k25 c"), ["E0301"]);
    assert_eq!(codes("A k-24 o1 c"), Vec::<&str>::new());
    assert_eq!(codes("A k-24 o0 c"), ["E0304"]);
    assert_eq!(codes("A k24 o9 g"), ["E0304"]);
    assert_eq!(codes("A k+3 c"), ["E0212"]);
    assert_eq!(codes("A k c"), ["E0202"]);
    assert_eq!(codes("A k- c"), ["E0202"]);
    assert_eq!(codes("A K2 c"), ["E0102"]);
    let (_, d) = compile_with_diagnostics("A k+3 c");
    assert_eq!(d[0].suggestion.as_deref(), Some("k3"));
}

#[test]
fn classic_dialect_reads_uppercase_k() {
    assert_eq!(keys("#dialect classic\nA K-2 C"), keys("A k-2 c"));
}

#[test]
fn relative_volume_adds_and_clamps() {
    let vels: Vec<u8> = notes("A v8 c v+2 c v-5 c v-1 c")
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    assert_eq!(vels, [8, 10, 5, 4]);
    // ループの中なら回るたびに効く（フェードアウト）
    let vels: Vec<u8> = notes("A v12 [v-2 c]4")
        .into_iter()
        .map(|(_, v)| v)
        .collect();
    assert_eq!(vels, [10, 8, 6, 4]);
    // 0〜15 の外は端で止めて W0108
    assert_eq!(codes("A v14 v+3 c"), ["W0108"]);
    assert_eq!(codes("A v1 [v-1 c]3"), ["W0108"]);
    let vels: Vec<u8> = notes("A v1 [v-1 c]3").into_iter().map(|(_, v)| v).collect();
    assert_eq!(vels, [0, 0, 0]);
    // 増減の幅は 1〜15
    assert_eq!(codes("A v+0 c"), ["E0301"]);
    assert_eq!(codes("A v-16 c"), ["E0301"]);
    assert_eq!(codes("A v+ c"), ["E0202"]);
}

#[test]
fn relative_volume_is_the_same_as_absolute() {
    assert_eq!(
        no_spans("A v10 c v+2 d v-4 e"),
        no_spans("A v10 c v12 d v8 e")
    );
}
