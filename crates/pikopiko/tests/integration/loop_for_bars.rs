//! 小節の数で書くくり返し `[ … ]:+8`（ここから 8 小節分）：回数や `]:17` で書いた曲と同じになること、
//! 引数つきマクロでどこからでも使えること、小節の途中から始めた・割り切れないときの誤り（E0426）、`@bar` との
//! 関係、色付け・ホバー・整形・音符の編集での扱い。
//!
//! 行き先の小節で書く形（`]:17`）と共通の動きは `loop_until.rs` が見張る。

use pikopiko::compiler::ast::Node;
use pikopiko::composer::edit::{format, notes, octave_at, FormatOptions};
use pikopiko::language::{Analysis, HoverContext, TokenKind as Kind};
use pikopiko::{compile, parse, CompileOptions, Song, PPQ};

const BAR: u64 = PPQ as u64 * 4; // 4/4 の 1 小節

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
fn same(bars: &str, other: &str) {
    assert_eq!(codes(bars), codes(other), "{bars}");
    assert_eq!(
        content(&compile(bars).unwrap_or_else(|e| panic!("{bars}: {e:?}"))),
        content(&compile(other).unwrap()),
        "{bars}"
    );
}

#[test]
fn matches_the_loop_written_another_way() {
    // 続けて書くと、それぞれ始めた所から数える
    same("A l8 [[c]8]:+8 [[d]8]:+4 e", "A l8 [[c]8]8 [[d]8]4 e");
    same("A l4 [c d]:+8 [e f]:+4 g", "A l4 [c d]:9 [e f]:13 g");
    // 1 回だけ・255 回を超える
    same("A [c1]:+1 d", "A [c1]1 d");
    same("A l1 [c]:+300 d", "A l1 [[c]100]3 d");
    // 中でオクターブ・既定の音長が変わっても、1 回ずつ位置を見る（2 分・4 分・4 分 → 1 小節）
    same("A o3 l2 [c > l4]:+1 d", "A o3 l2 [c > l4]3 d");
    // 拍子で小節の長さが変わる
    same(
        "#meter 3/4\nA l4 [c d e]:+4 f",
        "#meter 3/4\nA l4 [c d e]4 f",
    );
    // `|` で抜ける所がちょうど着けばよい
    same(
        "A l4 [c d e f | g a b > c <]:+3 r",
        "A l4 [c d e f | g a b > c <]2 r",
    );
    // ループ点の手前と後ろ、休符、弱起（1 小節目の頭を休符で埋める）
    same("A [c1]:+2 * [d1]:+2", "A [c1]2 * [d1]2");
    same("A [r1]:+4 c", "A [r1]4 c");
    same("A r2. c4 [d1]:+2", "A r2. c4 [d1]2");
    // ショットの中の小節は、そのショットの頭から数える（曲の小節の途中で鳴らしてもよい）
    same(
        "@shot s = basic t240 [c8]:+2\nA c4 !s c2.",
        "@shot s = basic t240 [c8]16\nA c4 !s c2.",
    );
    // 緩い方言でも同じ
    same(
        "#dialect classic\nA L4 [C D E F]:+2 G",
        "#dialect classic\nA L4 [C D E F]2 G",
    );
}

#[test]
fn works_wherever_and_however_often_it_is_reached() {
    // 入れ子：通るたびに、その時の位置から数える（`]:3` は 2 回目に行き先を過ぎるので書けない）
    same("A [[c1]:+4 [d1]:+2]2 e", "A [[c1]4 [d1]2]2 e");
    same("A [[c2]:+2 d1]:7 e", "A [[c2]4 d1]2 e");
    // マクロ：同じ定義を、どのトラックのどこで何度呼んでもよい
    same(
        "$p = [c4 d4]:+2\nA $p $p e1 $p\nB r1 $p",
        "$p = [c4 d4]4\nA $p $p e1 $p\nB r1 $p",
    );
    // 引数つきマクロ：長さを引数で渡す
    let by_count = "A l8 [[c]8]8 [[c]8]4";
    same(
        "$hat = l8 [c]8\n$sec(p, n) = [$p]:+$n\nA $sec($hat, 8) $sec($hat, 4)",
        by_count,
    );
    // `]:$n` には、小節の番号も `+` と小節の数も渡せる
    same(
        "$hat = l8 [c]8\n$until(p, n) = [$p]:$n\nA $until($hat, +8) $until($hat, 13)",
        by_count,
    );
}

#[test]
fn is_kept_in_the_tree() {
    let until = |src: &str| {
        let (ast, diags) = parse(src);
        assert!(diags.is_empty(), "{src}: {diags:?}");
        match &ast.tracks[0].nodes[0] {
            Node::Loop {
                count,
                until: Some(u),
                ..
            } => (*count, u.bar, u.relative, u.span.col, u.span.len),
            n => panic!("{n:?}"),
        }
    };
    assert_eq!(until("A [c|d]:+17"), (0, 17, true, 7, 5));
    assert_eq!(until("A [c|d]:17"), (0, 17, false, 7, 4));
}

#[test]
fn needs_a_number_of_bars_right_after_the_plus() {
    for src in ["A [c1]:+", "A [c1]:+ 5", "A [c1]: +5", "A [c1]:+0"] {
        assert_eq!(codes(src).first(), Some(&"E0231"), "{src}");
    }
    // どの方言でも空白は入れられない
    for src in ["A [c1]:+ 5", "A [c1]: +5", "A [c1] :+5"] {
        assert!(
            compile(&format!("#dialect classic\n{src}")).is_err(),
            "{src}"
        );
    }
    assert!(messages("A [c1]:+", "ja")[0].contains("`]:+8`"));
    assert!(messages("A [c1]:+0", "ja")[0].contains("1 以上"));
    assert!(messages("A [c1]:+0", "en")[0].contains("1 or more"));
    // `]:8` の後の音符 b・a・r と読む今の意味は変えない
    same("A [c1]:8bar", "A [c1]:8 b a r");
}

#[test]
fn must_start_at_the_start_of_a_bar() {
    let m = messages("A c4 [d1]:+4 e", "ja");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(
        m[0].contains("トラック A の `]:+4`")
            && m[0].contains("1 小節目 2 拍目")
            && m[0].contains("`r4` の長さだけ後ろ"),
        "{m:?}"
    );
    let m = messages("A c4 [d1]:+4 e", "en");
    assert!(
        m[0].contains("bar 1, beat 2") && m[0].contains("`r4` after the start of the bar"),
        "{m:?}"
    );
    // 2 回目が小節の途中から始まる所は、1 回だけ知らせる
    assert_eq!(codes("A [[c1]:+2 d2]4"), ["E0426"]);
}

#[test]
fn must_fill_the_bars_exactly() {
    let m = messages("A c1 l4 [c d e]:+2", "ja");
    assert_eq!(m.len(), 1, "{m:?}");
    assert!(
        m[0].contains("2 小節分")
            && m[0].contains("1 回分は `r2^4`")
            && m[0].contains("2 回で残りが `r2`"),
        "{m:?}"
    );
    let m = messages("A c1 l4 [c d e]:+2", "en");
    assert!(
        m[0].contains("exactly 2 bars") && m[0].contains("after 2 passes `r2` is left"),
        "{m:?}"
    );
    // `|` が n 小節先に来ない
    let m = messages("A l4 [c d | e f]:+2", "ja");
    assert!(
        m.len() == 1 && m[0].contains("`|`") && m[0].contains("2 小節先"),
        "{m:?}"
    );
    // 時間が進まない
    let m = messages("A [o4]:+3", "ja");
    assert!(m.len() == 1 && m[0].contains("3 小節分"), "{m:?}");
    // 長すぎる曲は今までの上限で止まる
    assert_eq!(codes("A [c1]:+4000000000"), ["E0404"]);
}

#[test]
fn one_miscount_is_reported_once() {
    // 割り切れなかった後は n 小節先から続けるので、後ろの確認には響かない
    assert_eq!(
        codes("A l4 [c d e]:+2 @bar 3 [c d e f]:+2 @bar 5"),
        ["E0426"]
    );
    // 途中から始めた後は、小節の頭に戻るまで続けて知らせない
    assert_eq!(
        codes("A c4 [d1]:+2 [e1]:+2 @bar [f1]:9 @bar 9 g"),
        ["E0426"]
    );
    // 戻った（番号つきの `@bar` が合った）後のずれは、また知らせる
    assert_eq!(
        codes("A c4 [d1]:+2 r2. @bar 2 c4 [e1]:+2"),
        ["E0426", "E0426"]
    );
    // 手前の `@bar` の警告だけがあるときは、誤りも出す（警告だけのまま、ずれた曲が通らないように）
    assert_eq!(codes("A c4 @bar [d1]:+2"), ["W0113", "E0426"]);
    // マクロの中では、使ったトラックごとに 1 回
    let m = messages("$p = l4 [c d e]:+2\nA $p\nB $p", "ja");
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(
        m[0].starts_with("トラック A ") && m[1].starts_with("トラック B "),
        "{m:?}"
    );
}

#[test]
fn landing_does_not_vouch_for_the_bar_number() {
    // 手前で小節まるごと数え違えると気付けない。番号つきの `@bar` が見つける
    assert_eq!(codes("A [c1]:+7 [d1]:+4"), [""; 0]);
    assert_eq!(codes("A [c1]:+7 @bar 9 [d1]:+4"), ["W0113"]);
    // 着いても、前のずれの覚えは消さない：同じずれの `@bar 13` は続けて知らせない
    assert_eq!(codes("A [c1]:+7 @bar 9 [d1]:+4 @bar 13"), ["W0113"]);
    // `]:番号` は消す（次のずれをまた知らせる）
    assert_eq!(
        codes("A [c1]:+7 @bar 9 [d1]:13 e4 @bar 14"),
        ["W0113", "W0113"]
    );
}

#[test]
fn editors_read_it_as_one_token() {
    let src = "$p = [c1]:+4\n$f(n) = [d1]:+$n\nA $p [d2]:+4 [e1 | f1]:+3\nB $p $f(2)";
    let a = Analysis::new(src, 1, &CompileOptions::default());
    let loops: Vec<&str> = a
        .tokens()
        .iter()
        .filter(|t| t.kind == Kind::Loop)
        .map(|t| &src[t.bytes.clone()])
        .collect();
    assert_eq!(
        loops,
        ["[", "]:+4", "[", "]:+", "[", "]:+4", "[", "|", "]:+3"]
    );
    let none = |_: &str| None;
    let hover = |at: usize, lang: &str| {
        let ctx = HoverContext::new(lang, pikopiko::synth::BUILTIN, &none);
        a.hover(at + 1, &ctx).unwrap().markdown
    };
    let ja = hover(src.find("]:+4").unwrap(), "ja");
    assert!(ja.contains("小節分だけ") && ja.ends_with("回数: 4"), "{ja}");
    let en = hover(src.rfind("]:+4").unwrap(), "en");
    assert!(
        en.contains("number of bars") && en.ends_with("Passes: 8"),
        "{en}"
    );
    let en = hover(src.find("]:+3").unwrap(), "en");
    assert!(en.ends_with("Passes: 2"), "{en}");
    let en = hover(src.find("]:+$").unwrap(), "en");
    assert!(en.ends_with("Passes: 2"), "{en}");
}

#[test]
fn format_keeps_it() {
    let opts = CompileOptions::default();
    let src = "A  l8   [c d e f]:+4   [g   a]:+8\n";
    let out = format(src, &FormatOptions::default(), &opts).unwrap();
    assert_eq!(out, "A l8 [c d e f]:+4 [g a]:+8\n");
    // 折り返しても、`]:+1` の途中では切らない
    let long = format!("A l1 {}\n", "[c]:+1 ".repeat(40));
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
    // 8 回くり返した後のオクターブは 9 で頭打ちになり、1 つ下がる
    let src = "A o3 l4 [c >]:+2 < d r e";
    assert_eq!(octave_at(src, src.find('d').unwrap(), &o), Some(8));
    // `]:+2` の途中は、まだくり返しの中（`]:3` の途中と同じ）
    let inside = |src: &str, end: &str| octave_at(src, src.find(end).unwrap() + end.len() - 1, &o);
    assert_eq!(
        inside("A o3 l4 [c >]:+2 < d", "]:+2"),
        inside("A o3 l4 [c >]:3 < d", "]:3")
    );
    // くり返しの後の音符は、位置が分かるので直せる
    let edits = |src: &str| -> Vec<(u64, bool)> {
        notes(src, &o)
            .iter()
            .map(|n| (n.tick, n.editable))
            .collect()
    };
    let after = edits("A r1 l1 [c]:+2 d e");
    assert!(
        after.contains(&(3 * BAR, true)) && after.contains(&(4 * BAR, true)),
        "{after:?}"
    );
}
