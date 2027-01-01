//! 小節までのくり返し `[ … ]:17`：同じ回数で書いた `[ … ]n` と同じ曲になること、着かないときの誤り（E0426）、
//! 後ろの小節の確認との関係、色付け・ホバー・整形・音符の編集での扱い。

use pikopiko::compiler::ast::Node;
use pikopiko::composer::edit::{format, notes, octave_at, set_note_length, FormatOptions};
use pikopiko::language::{Analysis, HoverContext, TokenKind as Kind};
use pikopiko::{compile, parse, CompileOptions, Song, PPQ};

const Q: u64 = PPQ as u64; // 4 分音符

fn codes(src: &str) -> Vec<&'static str> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

fn messages(src: &str, lang: &str) -> Vec<String> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.message_in(lang))
        .collect()
}

/// 書いた位置（span）を除いた曲の中身。
fn content(song: &Song) -> impl PartialEq + std::fmt::Debug {
    let events: Vec<_> = song.events.iter().map(|e| (e.tick, e.kind)).collect();
    (events, song.length_ticks, song.loop_tick)
}

#[track_caller]
fn same(until: &str, count: &str) {
    assert_eq!(codes(until), codes(count), "{until}");
    assert_eq!(
        content(&compile(until).unwrap_or_else(|e| panic!("{until}: {e:?}"))),
        content(&compile(count).unwrap()),
        "{until}"
    );
}

#[test]
fn matches_the_loop_written_with_a_count() {
    same("A l4 [c d e f]:17 g", "A l4 [c d e f]16 g");
    // 途中の小節から。続けて書くと、それぞれの行き先まで
    same("A l1 c d [e]:9 [f]:17", "A l1 c d [e]6 [f]8");
    // 1 回だけ・255 回を超える
    same("A [c1]:2 d", "A [c1]1 d");
    same("A l1 [c]:301 d", "A l1 [[c]100]3 d");
    // 中でオクターブ・既定の音長が変わっても、1 回ずつ位置を見る（2 分・4 分・4 分 → 1 小節）
    same("A o3 l2 [c > l4]:2 d", "A o3 l2 [c > l4]3 d");
    // 拍子で小節の長さが変わる
    same(
        "#meter 3/4\nA l4 [c d e]:5 f",
        "#meter 3/4\nA l4 [c d e]4 f",
    );
    // 入れ子・マクロの中・いくつものトラック
    same("A l4 [[c d]2 r1]:9", "A l4 [[c d]2 r1]4");
    same(
        "$p = [c4 d4]:5\nA $p e\nB $p g",
        "$p = [c4 d4]8\nA $p e\nB $p g",
    );
    // ループ点の手前と後ろ
    same("A [c1]:3 * [d1]:5", "A [c1]2 * [d1]2");
    // 音にタイがかかる・`^` で伸ばす
    same("A [c2&c2]:3 ^4", "A [c2&c2]2 ^4");
    // `|` の後の長さが違っても、抜ける所がちょうど着けばよい
    same(
        "A l4 [c d e f | g a b > c <]:4 r",
        "A l4 [c d e f | g a b > c <]2 r",
    );
    // ショットの中の小節は、そのショットの頭から数える
    same(
        "@shot s = basic t240 [c8]:2\nA c1 !s c1",
        "@shot s = basic t240 [c8]8\nA c1 !s c1",
    );
    // 緩い方言でも同じ
    same(
        "#dialect classic\nA L4 [C D E F]:3 G",
        "#dialect classic\nA L4 [C D E F]2 G",
    );
}

#[test]
fn is_kept_in_the_tree() {
    let (ast, diags) = parse("A [c|d]:17");
    assert!(diags.is_empty(), "{diags:?}");
    let Node::Loop {
        body,
        break_at,
        count,
        until: Some(until),
        ..
    } = &ast.tracks[0].nodes[0]
    else {
        panic!("{:?}", ast.tracks[0].nodes[0]);
    };
    assert_eq!((body.len(), *break_at, *count), (2, Some(1), 0));
    assert_eq!((until.bar, until.span.col, until.span.len), (17, 7, 4));
    // 回数で書いたループには行き先がない
    let (ast, _) = parse("A [c]3");
    assert!(matches!(
        &ast.tracks[0].nodes[0],
        Node::Loop { until: None, .. }
    ));
}

#[test]
fn needs_a_bar_number_right_after_the_colon() {
    for src in ["A [c1]:", "A [c1]: 5", "A [c1]:0"] {
        assert_eq!(codes(src).first(), Some(&"E0231"), "{src}");
    }
    // `]` と `:` の間に空白は入れられない（どの方言でも）
    assert_eq!(codes("A [c1] :5").first(), Some(&"E0203"));
    assert!(compile("#dialect classic\nA [c1] :5").is_err());
    assert!(messages("A [c1]:", "ja")[0].contains("`]:17`"));
    assert!(messages("A [c1]:0", "en")[0].contains("counts from 1"));
}

#[test]
fn must_land_exactly_on_the_bar() {
    // 割り切れない：1 回分・入る回数・残り
    let m = messages("A l4 [c d e]:3", "ja");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(
        m[0].contains("トラック A")
            && m[0].contains("3 小節目")
            && m[0].contains("1 回分は `r2^4`"),
        "{m:?}"
    );
    assert!(m[0].contains("2 回で残りが `r2`"), "{m:?}");
    let m = messages("A l4 [c d e]:3", "en");
    assert!(m[0].contains("after 2 passes `r2` is left"), "{m:?}");
    // `|` が行き先の頭に来ない
    let m = messages("A l4 [c d | e f]:3", "ja");
    assert!(
        m.len() == 1 && m[0].contains("`|`") && m[0].contains("`r2`"),
        "{m:?}"
    );
    // もう着いている・過ぎている
    let m = messages("A c1 [d1]:2", "ja");
    assert!(m.len() == 1 && m[0].contains("2 小節目 1 拍目"), "{m:?}");
    assert_eq!(codes("A l1 c d e [f]:3"), ["E0426"]);
    assert_eq!(codes("A [c1]:1"), ["E0426"]);
    // 時間が進まない
    assert_eq!(codes("A c4 [o4]:3"), ["E0426"]);
    // 2 回以上通る所では、2 回目にはもう過ぎている
    assert_eq!(codes("A [[c1]:3]2"), ["E0426"]);
    // 長すぎる曲は今までの上限で止まる
    assert_eq!(codes("A [c1]:4000000000"), ["E0404"]);
}

#[test]
fn one_miscount_is_reported_once() {
    // 着かなかった後は行き先の頭から続けるので、後ろの確認には響かない
    assert_eq!(codes("A l4 [c d e]:3 @bar 3 [c d e f]:5 @bar 5"), ["E0426"]);
    assert_eq!(codes("A l4 [c d e&]:3 @bar 3 f"), ["E0426"]);
    // 過ぎてしまった後の行き先・小節の確認は、小節の頭に戻るまで続けて知らせない
    assert_eq!(codes("A l1 c d e [f]:3 g4 @bar 5 [f]:4 @bar 9"), ["E0426"]);
    // マクロの中では、使ったトラックごとに 1 回
    let m = messages("$p = l4 [c d e]:3\nA $p\nB $p", "ja");
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(
        m[0].starts_with("トラック A ") && m[1].starts_with("トラック B "),
        "{m:?}"
    );
}

#[test]
fn landing_counts_as_a_bar_check() {
    // 手前のずれの覚えは、着いた所で消える（次のずれはまた知らせる）
    assert_eq!(
        codes("A l4 c d e @bar 2 r4 c d e f @bar [r8]:4 c d e @bar 5"),
        ["W0113", "W0113"]
    );
}

#[test]
fn editors_read_it_as_one_token() {
    let src = "$p = [c1]:5\nA $p [d2]:9 [e1 | f1]:12\nB $p";
    let a = Analysis::new(src, 1, &CompileOptions::default());
    let loops: Vec<&str> = a
        .tokens()
        .iter()
        .filter(|t| t.kind == Kind::Loop)
        .map(|t| &src[t.bytes.clone()])
        .collect();
    assert_eq!(loops, ["[", "]:5", "[", "]:9", "[", "|", "]:12"]);
    let none = |_: &str| None;
    let hover = |needle: &str, lang: &str| {
        let ctx = HoverContext::new(lang, pikopiko::synth::BUILTIN, &none);
        a.hover(src.find(needle).unwrap() + 1, &ctx)
            .unwrap()
            .markdown
    };
    let ja = hover("]:5", "ja");
    assert!(ja.contains("小節の頭") && ja.ends_with("回数: 4"), "{ja}");
    assert!(
        hover("]:9", "en").ends_with("Passes: 8"),
        "{}",
        hover("]:9", "en")
    );
    assert!(
        hover("]:12", "en").ends_with("Passes: 2"),
        "{}",
        hover("]:12", "en")
    );
}

#[test]
fn format_keeps_it() {
    let opts = CompileOptions::default();
    let src = "A  l8   [c d e f]:9   [g   a]:17 | \n".replace(" | ", "");
    let out = format(&src, &FormatOptions::default(), &opts).unwrap();
    assert_eq!(out, "A l8 [c d e f]:9 [g a]:17\n");
    // 折り返しても、`]:17` の途中では切らない
    let long = format!(
        "A l1 {}\n",
        (1..40)
            .map(|i| format!("[c]:{} ", i + 1))
            .collect::<String>()
    );
    let out = format(&long, &FormatOptions::default().with_width(40), &opts).unwrap();
    assert!(out.lines().count() > 3, "{out}");
    assert_eq!(
        content(&compile(&out).unwrap()),
        content(&compile(&long).unwrap())
    );
}

#[test]
fn note_edits_see_the_time_after_it() {
    let o = CompileOptions::default();
    let src = "A o3 l4 [c >]:3 < d r e";
    // 8 回くり返した後のオクターブは 9 で頭打ちになり、1 つ下がる
    assert_eq!(octave_at(src, src.find('d').unwrap(), &o), Some(8));
    let src = "A l4 [c]:3 d r e";
    let ns = notes(src, &o);
    let d = ns.iter().find(|n| n.tick == 8 * Q).unwrap();
    assert!(d.editable && ns.iter().filter(|n| n.tick < 8 * Q).all(|n| !n.editable));
    assert_eq!(
        set_note_length(src, d.span, 2 * Q, &o).unwrap(),
        "A l4 [c]:3 d2 e"
    );
}
