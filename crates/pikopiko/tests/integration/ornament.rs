//! 装飾音（前打音 `(e)d4`・名前つきの装飾 `d4:cut` `d4:tap` `d4.:roll` `d4.:cran` `d4:slide`・前打音の長さ `@grace`）：
//! 展開・診断・移調・言語サービス。
//!
//! 装飾音は翻訳のときに、前打音と本音符を `&` でつないだ音符へ展開するので、手で書いた形と同じ
//! イベントになることを中心に確かめる（位置 `span` は書き方で違うので比べない）。

use pikopiko::composer::edit::transpose;
use pikopiko::language::{Analysis, HoverContext, TokenKind};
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

/// 音を鳴らすイベントの (tick, 鍵)。tick は表記上の tick（全音符 = 1920）。
fn hits(src: &str) -> Vec<(u64, u8)> {
    compile(src)
        .unwrap()
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.tick / 21, key)),
            _ => None,
        })
        .collect()
}

#[test]
fn grace_notes_are_slurred_short_notes_taken_from_the_main_note() {
    assert_eq!(no_spans("A (e)d4 c4"), no_spans("A e%30&d%450 c4"));
    // 複数の前打音・中の `>` `<` は外に残らない・臨時記号
    assert_eq!(
        hits("A o5 (>c< b)a4 a4"),
        [(0, 84), (30, 83), (60, 81), (480, 81)]
    );
    assert_eq!(no_spans("A (f+)e8"), no_spans("A f+%30&e%210"));
    // `l` の既定の音長・`k`・`q`
    assert_eq!(
        no_spans("A l8 q6 k2 (e)d"),
        no_spans("A l8 q6 k2 e%30&d%210")
    );
    // 本音符は `^` で伸ばせ、`&` でつなげる。`&` の後にも置ける
    assert_eq!(no_spans("A (e)d4^8"), no_spans("A e%30&d%450^8"));
    assert_eq!(no_spans("A c4&(e)d4"), no_spans("A c4&e%30&d%450"));
}

#[test]
fn grace_length_changes_with_at_grace() {
    assert_eq!(no_spans("A @grace 32 (e)d4"), no_spans("A e32&d%420"));
    assert_eq!(no_spans("A @grace %20 (e)d4"), no_spans("A e%20&d%460"));
}

#[test]
fn cut_and_tap_are_two_semitones_away() {
    assert_eq!(no_spans("A d4:cut"), no_spans("A (e)d4"));
    assert_eq!(no_spans("A d4:tap"), no_spans("A (c)d4"));
    assert_eq!(
        hits("A o5 c4:cut c4:tap"),
        [(0, 74), (30, 72), (480, 70), (510, 72)]
    );
}

#[test]
fn rolls_split_the_note_with_a_cut_and_a_tap() {
    // 付点はロング・ロール（3 つ）、ほかはショート・ロール（2 つ）
    assert_eq!(
        no_spans("A d4.:roll"),
        no_spans("A d8&e%30&d%210&c%30&d%210")
    );
    assert_eq!(no_spans("A d4:roll"), no_spans("A e%30&d%210&c%30&d%210"));
    assert_eq!(
        no_spans("A l4. d:roll d2.:roll"),
        no_spans("A l4. d8&e%30&d%210&c%30&d%210 d4&e%30&d%450&c%30&d%450")
    );
}

#[test]
fn bad_ornaments_are_errors_and_keep_time() {
    // 前打音が本音符より長い・ロールを分けられない（装飾なしで 1 つ鳴らして時間は進める）
    assert_eq!(codes("A @grace 16 (e d)d8 c4 c4 c4 r8 @bar 2"), ["E0236"]);
    assert_eq!(codes("A @grace 8 d8:cut r8 r4 r2 @bar 2"), ["E0236"]);
    assert_eq!(codes("A d%7:roll r2.. r%233 @bar 2"), ["E0236"]);
    // 形の誤り
    assert_eq!(codes("A (e) d4"), ["E0236"]);
    assert_eq!(codes("A (e"), ["E0236"]);
    assert_eq!(codes("A e)d4"), ["E0236"]);
    assert_eq!(codes("A ()d4"), ["E0236"]);
    assert_eq!(codes("A (e8)d4"), ["E0236"]);
    assert_eq!(codes("A (e)d4:16"), ["E0236"]);
    // 和音（既定の音源は 1 音なので E0506 も出る）
    assert!(codes("A 'c e'4:cut").contains(&"E0236"));
    assert_eq!(codes("A d4:trill"), ["E0236"]);
    assert_eq!(codes("A :cut"), ["E0236"]);
    assert_eq!(codes("A @grace c4"), ["E0236"]);
}

#[test]
fn transpose_moves_grace_notes_with_the_main_note() {
    let t = |src: &str, n: i32| {
        transpose(src, 0..src.len(), n, &CompileOptions::default())
            .unwrap()
            .text
    };
    assert_eq!(t("A (e)d4 c4:cut d4.:roll", 2), "A (f+)e4 d4:cut e4.:roll");
    // 本音符が上のオクターブへ繰り上がるときは装飾音全体を囲み、前打音は囲んだ後から書く
    assert_eq!(t("A o4 (>c<)b4", 1), "A o4 >(c+)c4<");
    assert_eq!(no_spans("A o4 >(c+)c4<"), no_spans("A o5 (c+)c4 o4"));
}

#[test]
fn language_colors_and_explains_ornaments() {
    let src = "A @grace 32 (e)d4 c4:roll";
    let a = Analysis::new(src, 1, &CompileOptions::default());
    let t = a
        .token_at(src.find(":roll").unwrap() + 1)
        .expect("ornament");
    assert_eq!(t.kind, TokenKind::Command);
    assert_eq!(&src[t.bytes.clone()], ":roll");
    let t = a.token_at(src.find('(').unwrap()).expect("grace");
    assert_eq!(t.kind, TokenKind::Command);
    let none = |_: &str| None;
    for lang in ["ja", "en"] {
        let ctx = HoverContext::new(lang, pikopiko::synth::BUILTIN, &none);
        for at in [src.find(":roll").unwrap() + 1, src.find('(').unwrap(), 3] {
            let h = a.hover(at, &ctx).expect("hover");
            assert!(h.markdown.contains('`'), "{lang} {at}: {}", h.markdown);
        }
    }
}

#[test]
fn crans_split_the_note_into_four_with_three_cuts() {
    // 4 つに分け、2〜4 つ目の頭に 7・5・4 半音上のカット（端数は最後の 1 つ）
    assert_eq!(
        no_spans("A d4.:cran"),
        no_spans("A d%180&a%30&d%150&g%30&d%150&f+%30&d%150")
    );
    // 4 で割り切れない長さは、端数を最後の 1 つに足す（内部の tick で分けるので、表記上は 1 ずれて見える）
    assert_eq!(
        hits("A d%242:cran"),
        [
            (0, 62),
            (60, 69),
            (90, 62),
            (120, 67),
            (150, 62),
            (181, 66),
            (211, 62)
        ]
    );
    // 前打音が分けた 1 つより長いときは E0236
    assert_eq!(codes("A @grace 16 d8:cran"), ["E0236"]);
}

#[test]
fn slides_glide_up_from_two_semitones_below() {
    // 2 半音下から前打音 2 つ分で滑り上がり（`{c d}%60` と同じ速さ）、残りを本音符でつなぐ
    let frames = |src: &str| {
        compile(src)
            .unwrap()
            .events
            .iter()
            .find_map(|e| match e.kind {
                EventKind::Portamento { frames, .. } => Some(frames),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(frames("A d4:slide"), frames("A {c d}%60"));
    assert_eq!(hits("A @grace %20 e4:slide"), [(0, 62), (40, 64)]);
    let song = compile("A o5 d4:slide").unwrap();
    let kinds: Vec<_> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some(format!("on {key} @{}", e.tick / 21)),
            EventKind::Portamento { cents, frames } => {
                assert!(frames > 0);
                Some(format!("glide {cents} @{}", e.tick / 21))
            }
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["on 72 @0", "glide 200 @0", "on 74 @60"]);
    // 滑る長さが本音符以上なら E0236
    assert_eq!(codes("A @grace 16 d16:slide"), ["E0236"]);
}
