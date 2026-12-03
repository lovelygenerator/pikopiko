//! ロール `e1:32` / `'d a'1:32,15`：展開・強弱・診断・移調・言語サービス。
//!
//! ロールは翻訳のときに打つ長さの音符へ展開するので、手で並べた書き方と同じイベントになることを
//! 中心に確かめる（位置 `span` は書き方で違うので比べない）。

use pikopiko::composer::edit::transpose;
use pikopiko::language::{Analysis, TokenKind};
use pikopiko::{compile, compile_with_diagnostics, CompileOptions, EventKind, Song, Span};

fn no_spans(src: &str) -> Song {
    let mut song = compile(src).unwrap_or_else(|d| panic!("{src}: {d:?}"));
    for e in &mut song.events {
        e.span = Span::new(0, 0, 0);
    }
    song
}

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

/// 音を鳴らすイベントの (tick, 鍵, 音量)。
fn hits(src: &str) -> Vec<(u64, u8, u8)> {
    compile(src)
        .unwrap()
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, vel } => Some((e.tick, key, vel)),
            _ => None,
        })
        .collect()
}

#[test]
fn roll_is_the_same_as_repeated_notes() {
    assert_eq!(no_spans("A o2 e1:32 c4"), no_spans("A o2 [e32]32 c4"));
    // 付点・tick の音長・`l` の既定の音長・3 連符の分割
    assert_eq!(no_spans("A e2.:16"), no_spans("A [e16]12"));
    assert_eq!(no_spans("A e%480:%60"), no_spans("A [e%60]8"));
    assert_eq!(no_spans("A l2 e:16 d"), no_spans("A l2 [e16]8 d"));
    assert_eq!(no_spans("A e2:12"), no_spans("A [e12]6"));
    // q は 1 打ずつ、k とオクターブは元の音符と同じ
    assert_eq!(no_spans("A q4 k3 o5 c4:16"), no_spans("A q4 k3 o5 [c16]4"));
}

#[test]
fn target_moves_volume_each_stroke_and_stays() {
    assert_eq!(
        no_spans("A v5 e4:16,14 e4"),
        no_spans("A v5 e16 v8 e16 v11 e16 v14 e16 e4")
    );
    let v: Vec<u8> = hits("A v12 c2:16,6").iter().map(|h| h.2).collect();
    assert_eq!(v, [12, 11, 10, 9, 9, 8, 7, 6]);
    // 1 打だけなら目標で打つ
    assert_eq!(hits("A v3 c4:4,10")[0].2, 10);
    // 目標を付けなければ音量は変えない
    assert!(hits("A v9 c4:16").iter().all(|h| h.2 == 9));
}

#[cfg(feature = "va")]
#[test]
fn chord_roll_repeats_the_chord() {
    let va = |src: &str| {
        let (song, d) = pikopiko::synth::compile(src);
        let mut song = song.unwrap_or_else(|| panic!("{src}: {d:?}"));
        for e in &mut song.events {
            e.span = Span::new(0, 0, 0);
        }
        song
    };
    assert_eq!(
        va("#synth va\nA 'd a'2:8,15 c"),
        va("#synth va\nA v12 'd a'8 v13 'd a'8 v14 'd a'8 v15 'd a'8 c")
    );
}

#[test]
fn bad_rolls_are_errors_and_keep_time() {
    // 割り切れない・打つ長さのほうが長い（元の音符を 1 つ鳴らして時間は進める）
    assert_eq!(codes("A c4:6"), ["E0233"]);
    assert_eq!(codes("A c8:4"), ["E0233"]);
    // 時間は書いたとおりに進む（小節の確認がずれない）
    assert_eq!(codes("A c4:6 d4 d2 @bar 2 c8:4"), ["E0233", "E0233"]);
    // 形の誤り
    assert_eq!(codes("A c4:"), ["E0233"]);
    assert_eq!(codes("A c4:16,16"), ["E0233"]);
    assert_eq!(codes("A c4:16,"), ["E0233"]);
    assert_eq!(codes("A r4:16"), ["E0233"]);
    assert_eq!(codes("A {c e}4:16"), ["E0233"]);
    assert_eq!(codes("A c4 :16,3 d"), ["E0233"]);
    // ロールの後に ^ や & は付けられない、& の後にも置けない
    assert_eq!(codes("A c4:16^8"), ["E0204"]);
    assert_eq!(codes("A c4:16&c4"), ["E0210"]);
    assert_eq!(codes("A c4&c4:16"), ["E0210"]);
}

#[test]
fn too_many_strokes_warn() {
    assert_eq!(codes("A c1^1:%1"), ["E0233"]);
    assert_eq!(codes("A c%1920:%5"), ["W0119"]);
    assert!(codes("A c%3840:%15").is_empty());
}

#[test]
fn transpose_moves_the_rolled_note_only() {
    let src = "A e1:32,15 c2:8";
    let t = transpose(src, 0..src.len(), 2, &CompileOptions::default()).unwrap();
    assert_eq!(t.text, "A f+1:32,15 d2:8");
}

#[test]
fn language_colors_and_explains_the_roll() {
    let src = "A e1:32,15 c";
    let a = Analysis::new(src, 1, &CompileOptions::default());
    let at = src.find(':').unwrap() + 1;
    let t = a.token_at(at).expect("roll token");
    assert_eq!(t.kind, TokenKind::Command);
    assert_eq!(&src[t.bytes.clone()], ":32,15");
}
