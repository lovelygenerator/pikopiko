//! 引数つきマクロ `$名前(仮引数, …) = 本文`：呼び出しが、引数を当てはめた本文を手で書いたのと同じになること、
//! 前打音 `$riff(e)d4` との読み分け、誤り（E0237・E0425）と位置、方言・`#include`・編集・エディタでの扱い。

use pikopiko::compiler::ast::{Ast, Node};
use pikopiko::compiler::diagnostic::Message;
use pikopiko::compiler::include::{Include, Included, Sources};
use pikopiko::composer::complete::completions;
use pikopiko::composer::edit::{
    delete_note, format, notes, octave_at, timbres, transpose, FormatOptions, NoteEditError,
};
use pikopiko::language::{Analysis, DefKind, Definition, HoverContext, TokenKind as Kind};
use pikopiko::{
    compile, compile_with, compile_with_diagnostics, parse, CompileOptions, Diagnostic, EventKind,
};

fn opts() -> CompileOptions<'static> {
    CompileOptions::default()
}

fn diags(src: &str) -> Vec<Diagnostic> {
    compile_with_diagnostics(src).1
}

fn codes(src: &str) -> Vec<&'static str> {
    diags(src).iter().map(|d| d.code).collect()
}

/// `Debug` の文から位置を除く。
fn without_spans(s: &str) -> String {
    let mut parts = s.split("Span {");
    let mut out = parts.next().unwrap_or("").to_string();
    for p in parts {
        out.push_str(&p[p.find('}').unwrap() + 1..]);
    }
    out
}

/// 呼び出しを中身に置き換えた、位置のない構文木。
fn show(ast: &Ast, nodes: &[Node]) -> String {
    nodes
        .iter()
        .map(|n| match n {
            Node::MacroCall { index, .. } => show(ast, &ast.expansions[*index as usize].nodes),
            Node::Loop {
                body,
                break_at,
                count,
                until,
                ..
            } => format!(
                "[{} {break_at:?} {count} {:?}]\n",
                show(ast, body),
                until.map(|u| u.bar)
            ),
            n => without_spans(&format!("{n:?}")) + "\n",
        })
        .collect()
}

/// `call`（定義と `A` の行）の `A` が、手で書いた `plain` と同じ構文木になる。
#[track_caller]
fn same(call: &str, plain: &str) {
    let tree = |src: &str| {
        let (ast, d) = parse(src);
        assert!(d.is_empty(), "{src}: {d:?}");
        show(&ast, &ast.tracks[0].nodes)
    };
    assert_eq!(tree(call), tree(plain), "{call}");
}

#[test]
fn a_call_is_the_body_with_the_arguments_written_in() {
    // 音・和音・休符。引数の中の空白は自由
    same(
        "$stab(x) = '$x' r '$x' r\nA l4 $stab(f a > c e) $stab( g  b > d )",
        "A l4 'f a > c e' r 'f a > c e' r 'g b > d' r 'g b > d' r",
    );
    // `${x}` の後ろに音長
    same(
        "$hit(x) = ${x}4 r8 ${x}8. r4 ${x}%120\nA $hit(c+) $hit('c e g')",
        "A c+4 r8 c+8. r4 c+%120 'c e g'4 r8 'c e g'8. r4 'c e g'%120",
    );
    // マクロの名前を渡す。渡した先で引数つきの呼び出しにもなる
    same(
        "$prog(p, h) = k0 $p k-4 $h k0\n$a = c d\nA $prog($a, $a)",
        "$a = c d\nA k0 $a k-4 $a k0",
    );
    same(
        "$twice(f) = $f(c) $f(d)\n$n(x) = ${x}8 r8\nA $twice($n)",
        "A c8 r8 d8 r8",
    );
    // 数：オクターブ・音量・音長・ループの回数・行き先の小節・テンポ・移調
    same(
        "$f(n, m) = o$n v$n l$n [c]$n [d1]:$m k-$n q$n c$n.\nA $f(4, 9)",
        "A o4 v4 l4 [c]4 [d1]:9 k-4 q4 c4.",
    );
    // ループの中・本文の中のループと `|`
    same("$f(x, y) = [$x | $y]3\nA [$f(c d, e)]2", "A [[c d | e]3]2");
    // `( )` の中の `,` は区切りにならない（前打音・入れ子の呼び出し）
    same(
        "$f(x, y) = $x $y\n$g(a, b) = $b $a\nA $f((e)d4, $g(c, d))",
        "A (e)d4 d c",
    );
    // 使う行より後の定義。1 行に 8 個まで
    same(
        "A $f(c,d,e,f,g,a,b,r)\n$f(a,b,c,d,e,f,g,h) = $h $g $f $e $d $c $b $a",
        "A r b a g f e d c",
    );
}

#[test]
fn state_changes_and_ties_go_through_a_call() {
    let events = |src: &str| -> Vec<_> {
        let song = compile(src).unwrap_or_else(|e| panic!("{src}: {e:?}"));
        song.events.iter().map(|e| (e.tick, e.kind)).collect()
    };
    // 今のマクロと同じく、オクターブ・`l` は呼んだ後も残る
    assert_eq!(
        events("$up(n) = > l$n\nA c4 $up(8) c c"),
        events("A c4 > l8 c c")
    );
    // `&` と `^` は呼び出しをまたぐ
    assert_eq!(
        events("$f(x) = $x\nA c4&$f(c8) $f(d4&)d8 $f(e4) ^8"),
        events("A c4&c8 d4&d8 e4 ^8")
    );
    // ショットの右辺でも呼べる
    assert_eq!(
        compile("$f(x) = ${x}16\n@shot s = basic $f(c)\nA c4 !s c4")
            .unwrap()
            .shots[0]
            .song
            .length_ticks,
        compile("@shot s = basic c16\nA c4 !s c4").unwrap().shots[0]
            .song
            .length_ticks
    );
}

#[test]
fn parameters_win_over_macros_only_inside_the_body() {
    // 同じ名前のマクロがあっても、本文の中では仮引数。呼んだ側の引数の中では、マクロのまま
    same(
        "$x = g\n$f(x) = $x c\nA $f(d) $x $f($x)",
        "$x = g\nA d c $x $x c",
    );
    // 呼ぶ側の本文に仮引数があれば、先に当てはめる
    same("$f(x) = $x e\n$g(x) = $f($x $x)\nA $g(c)", "A c c e");
}

#[test]
fn parentheses_stay_grace_notes_without_parameters() {
    same("$riff = c\nA $riff(e)d4", "$riff = c\nA $riff (e)d4");
    // 引数のつもりで書いた `( )` には、仮引数がないことも案内する
    for (src, call) in [
        ("$riff = c\nA $riff(c g) d4", "`$riff(x) = …`"),
        ("$riff = c\nA $riff(c g", "`$riff(x) = …`"),
    ] {
        let d = diags(src);
        assert_eq!(codes(src), ["E0236"], "{src}");
        assert!(d[0].message_in("ja").contains(call), "{d:?}");
    }
    // マクロの直後でなければ、今までの文
    assert!(diags("$riff = c\nA $riff (c g) d4")[0]
        .message_in("ja")
        .contains("本音符"));
    // トラック名を書き忘れた行は、定義と読み違えない
    assert_eq!(codes("$riff(e)d4"), ["E0201"]);
}

#[test]
fn definition_errors() {
    for (src, part) in [
        ("$f() = c\nA $f(c)", "`$f = …`"),
        ("$f(x = c\nA $f(c)", "閉じていない"),
        ("$f(x, x) = $x\nA $f(c, d)", "2 つある"),
        ("$f(x-y) = c\nA $f(c)", "`x-y`"),
        ("$f(x,) = $x\nA $f(c)", "正しくない"),
        ("$f(a,b,c,d,e,f,g,h,i) = c\nA $f(c)", "8 個まで"),
        ("$f(x) = [$x\nA $f(c)", "対が合わない"),
        ("$f(x) = $x | c\nA [$f(c)]2", "ループの外"),
        ("$f(x) = ${y}4\nA $f(c)", "`y` は仮引数ではない"),
        ("$f(x) = ${x\nA $f(c)", "`${x}4`"),
    ] {
        // 定義の誤りは 1 つだけ（呼び出しで重ねて出さない）
        assert_eq!(codes(src), ["E0237"], "{src}");
        let d = &diags(src)[0];
        assert_eq!(d.span.line, 1, "{src}");
        assert!(d.message_in("ja").contains(part), "{}", d.message_in("ja"));
    }
    // `${ }` は引数つきマクロの本文だけ
    assert_eq!(codes("$m = c\nA $m ${m}4"), ["E0237"]);
    assert_eq!(codes("$f(x) = $x\n$f(y) = $y\nA $f(c)"), ["E0403"]);
    // 一度も呼ばなければ、ほかのマクロと同じ警告
    assert_eq!(codes("$f(x) = $x\nA c"), ["W0101"]);
}

#[test]
fn call_errors_point_at_the_call() {
    for (src, code, cols) in [
        ("$f(x) = $x\nA c $f d", "E0425", (5, 2)),
        ("$f(x) = $x\nA $f (c g)", "E0425", (3, 4)),
        ("$f(x) = $x\nA $f(c, d)", "E0425", (3, 8)),
        ("$f(x) = $x\nA $f()", "E0425", (3, 4)),
        ("$f(x) = $x\nA $f(c", "E0237", (3, 3)),
        ("$f(x, y) = $x $y\nA $f(c, )", "E0237", (3, 7)),
        ("$f(x) = $x\nA $f([c)", "E0237", (6, 1)),
        ("$f(x) = $x\nA $f(c | d)", "E0237", (8, 1)),
    ] {
        // 「使われていない」の警告も重ねない
        let d = diags(src);
        assert_eq!(codes(src), [code], "{src}");
        assert_eq!(
            (d[0].span.line, d[0].span.col, d[0].span.len),
            (2, cols.0, cols.1),
            "{src}"
        );
        assert!(d[0].call.is_none());
    }
    // 空白を取る候補
    assert_eq!(
        diags("$f(x) = $x\nA $f (c g)")[0].suggestion.as_deref(),
        Some("$f(")
    );
}

#[test]
fn errors_in_the_body_name_the_call_once() {
    // 引数を変えて何度呼んでも、本文の同じ誤りは 1 つ
    let src = "$f(x) = $x c999\nA c\nA $f(c) $f(d) $f(e)";
    let d = diags(src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert_eq!((d[0].code, d[0].span.line), ("E0302", 1));
    assert!(d[0]
        .message_in("ja")
        .ends_with("（3 行目の `$f` の呼び出しで）"));
    assert!(d[0]
        .message_in("en")
        .ends_with("(in the call of `$f` on line 3)"));
    // 入れ子なら、曲に書いた呼び出し。展開のときの誤りも同じ
    let d = diags("$g(n) = o$n > > c\n$f(n) = $g($n)\nA $f(9)");
    assert_eq!(d[0].code, "E0305", "{d:?}");
    assert_eq!(d[0].call.as_ref().map(|c| c.span.line), Some(3), "{d:?}");
    // 引数の誤りは引数を指すので、呼び出しの行は添えない
    let d = diags("$f(x) = $x\nA $f(c999)");
    assert_eq!((d[0].span.line, d[0].span.col), (2, 7), "{d:?}");
    assert!(d[0].call.is_none());
}

#[test]
fn recursion_and_growth_are_stopped() {
    let codes = |src: &str| -> Vec<&'static str> {
        let errors = diags(src).into_iter().filter(|d| d.is_error());
        errors.map(|d| d.code).collect()
    };
    assert_eq!(codes("$f(x) = $x $f($x)\nA $f(c)"), ["E0402"]);
    assert_eq!(codes("$f(x) = $g($x)\n$g(x) = $f($x)\nA $f(c)"), ["E0402"]);
    assert_eq!(codes("$m = $f(c)\n$f(x) = $x $m\nA $m"), ["E0402"]);
    // 1 段ごとに倍になる入れ子
    let mut src = String::from("$f0(x) = $x\n");
    for i in 1..31 {
        src += &format!("$f{i}(x) = $f{}($x $x)\n", i - 1);
    }
    assert_eq!(codes(&(src + "A $f30(c)")), ["E0404"]);
    // 深すぎる入れ子
    let mut src = String::from("$f0(x) = $x\n");
    for i in 1..200 {
        src += &format!("$f{i}(x) = $f{}($x)\n", i - 1);
    }
    assert_eq!(codes(&(src + "A $f199(c)")), ["E0404"]);
}

#[test]
fn markers_and_the_loop_point_follow_macros() {
    assert_eq!(codes("$f(x) = @mark a $x\nA $f(c)"), ["E0414"]);
    assert_eq!(codes("$f(x) = $x * d\nA $f(c) $f(e)"), ["E0405"]);
    assert!(codes("$f(x) = ${x}1 @bar\nA $f(c) $f(d) @bar 3").is_empty());
}

#[test]
fn dialects_keep_the_meaning_of_each_side() {
    // 呼ぶ側の classic の書き方（空白をはさんだ数・大文字・`#`・省いた回数）
    same(
        "#dialect classic\n$f(x) = $x R\nA $f(C# 4 [D 8]) E",
        "#dialect classic\nA C# 4 [D 8] R E",
    );
    // 標準の方言で書いた定義を classic の曲で使う。引数は classic、本文は標準の意味
    let o = CompileOptions::default().with_include(Some(&UserTones));
    let (song, d) = compile_with(
        "#dialect classic-reversed\n#include \"@my/lead\"\nA $up(C 8 [D 8] < E 8)",
        &o,
    );
    let song = song.unwrap_or_else(|| panic!("{d:?}"));
    let keys: Vec<u8> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some(key),
            _ => None,
        })
        .collect();
    // 本文の `>` は標準の方言なので上がる。引数の `<` は classic-reversed なので上がる
    assert_eq!(keys, [72, 74, 74, 88]);
}

/// 音色集 `@my/lead` だけを持つ読み込みの口（音色集は標準の方言で読む）。
struct UserTones;

impl Include for UserTones {
    fn load(&self, path: &str, _: Option<&str>) -> Result<Included, Message> {
        Err(format!("{path} がない").into())
    }
    fn load_library(&self, name: &str) -> Option<Result<Included, Message>> {
        (name == "my/lead").then(|| {
            Ok(Included {
                name: "@my/lead".into(),
                text: "$up(x) = > $x".into(),
            })
        })
    }
}

#[test]
fn definitions_can_be_included() {
    let lib = Sources::new([
        (
            "a.mml",
            "#include \"b.mml\"\n$two(x) = $one($x) $one($x)\n$used = $one(g)",
        ),
        ("b.mml", "$one(x) = ${x}8 c999"),
        ("ok.mml", "$one(x) = ${x}8 r8"),
    ]);
    let o = CompileOptions::default().with_include(Some(&lib));
    let (song, d) = compile_with("#include \"ok.mml\"\nA $one(c) $one(d)", &o);
    let song = song.unwrap_or_else(|| panic!("{d:?}"));
    // 引数から来た音は曲の本文、本文の休符などは読み込んだものを指す
    assert!(song
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::NoteOn { .. }))
        .all(|e| e.span.is_main() && e.span.line == 2));
    // 読み込んだ本文の誤りには、そのファイルの名前と、曲の中の呼び出し
    let (_, d) = compile_with("#include \"a.mml\"\nA $two(c)", &o);
    let e: Vec<_> = d.iter().filter(|d| d.code == "E0302").collect();
    assert_eq!(e.len(), 1, "{d:?}");
    assert_eq!(e[0].file.as_deref(), Some("b.mml"));
    assert!(e[0].message_in("ja").contains("呼び出しで"), "{e:?}");
}

#[test]
fn editing_tools_leave_calls_alone() {
    let o = opts();
    let src = "$f(x) = $x d4\nA c4 $f(e4) g4";
    // 移調は、引数も本文も書き換えずに知らせる
    let t = transpose(src, 0..src.chars().count(), 2, &o).unwrap();
    assert_eq!(t.text, "$f(x) = $x d4\nA d4 $f(e4) a4");
    assert_eq!(t.skipped_macro_refs.len(), 1);
    // 音符の編集は、呼び出しの中の音を断り、その後ろの位置を数えられる
    let ns = notes(src, &o);
    let at = |key: u8| ns.iter().find(|n| n.key == key).unwrap();
    assert_eq!(
        delete_note(src, at(64).span, &o),
        Err(NoteEditError::InMacro)
    );
    assert_eq!(
        delete_note(src, at(62).span, &o),
        Err(NoteEditError::InMacro)
    );
    assert_eq!(
        delete_note(src, at(67).span, &o).unwrap(),
        src.replace("g4", "r4")
    );
    // カーソルの位置のオクターブ
    let src = "$f(x) = > $x\nA $f(>) c";
    assert_eq!(octave_at(src, src.chars().count() - 1, &o), Some(6));
    // 引数つきマクロは音色として扱わない
    let src = "$t(n) = @$n\nA @1 $t(2) @3 c";
    let list = timbres(src, &o);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].tone, Some(1));
}

#[test]
fn format_does_not_break_inside_a_call() {
    let args = "c d e f g a b ".repeat(8);
    let src = format!("$f(x, y) = $x $y\nA l8 c d e $f({args}, {args}) f g a\n");
    let out = format(&src, &FormatOptions::default().with_width(40), &opts()).unwrap();
    let call = out.lines().find(|l| l.contains("$f(c")).unwrap();
    assert!(call.contains(')'), "{out}");
    same(&out, &src);
}

#[test]
fn editors_color_complete_and_explain() {
    let src = "$x = g\n$hit(x, y) = ${x}4 $y r8 [c]$y [d1]:$y\nA $hit(c d, 9) $x";
    let a = Analysis::new(src, 1, &opts());
    let tokens: Vec<(&str, Kind)> = a
        .tokens()
        .iter()
        .filter(|t| t.span.line == 2)
        .map(|t| (&src[t.bytes.clone()], t.kind))
        .collect();
    assert_eq!(
        tokens[..8],
        [
            ("$hit", Kind::Macro),
            ("(", Kind::Command),
            ("x", Kind::Macro),
            ("y", Kind::Macro),
            (")", Kind::Command),
            ("${x}", Kind::Macro),
            ("4", Kind::Number),
            ("$y", Kind::Macro),
        ]
    );
    assert!(tokens.contains(&("]", Kind::Loop)) && tokens.contains(&("]:", Kind::Loop)));
    // 定義へ移動：本文の仮引数は定義の `( )` の中、ほかの行の同じ名前はマクロ
    let line_col = |byte: usize| match a.definition(byte) {
        Some(Definition::Source { kind, location }) => {
            assert_eq!(kind, DefKind::Macro);
            (location.span.line, location.span.col)
        }
        d => panic!("{d:?}"),
    };
    assert_eq!(line_col(src.find("${x}").unwrap() + 2), (2, 6));
    assert_eq!(line_col(src.find("$y r").unwrap() + 1), (2, 9));
    assert_eq!(line_col(src.rfind("$x").unwrap() + 1), (1, 1));
    assert_eq!(line_col(src.rfind("$hit").unwrap() + 1), (2, 1));
    // ホバー
    let none = |_: &str| None;
    let hover = |byte: usize, lang: &str| {
        let ctx = HoverContext::new(lang, pikopiko::synth::BUILTIN, &none);
        a.hover(byte, &ctx).unwrap().markdown
    };
    let p = src.find("${x}").unwrap() + 2;
    assert!(hover(p, "ja").contains("仮引数") && hover(p, "en").contains("Parameter"));
    assert!(hover(src.rfind("$hit").unwrap() + 1, "ja").contains("$hit(x, y) ="));
    // 補完：引数つきは `(` まで入れ、本文では仮引数を先に出す
    let items = |src: &str| -> Vec<(String, String)> {
        let cursor = src.chars().position(|c| c == '~').unwrap();
        let text = src.replace('~', "");
        completions(&text, cursor, &opts())
            .items
            .into_iter()
            .map(|i| (i.label, i.insert))
            .collect()
    };
    let s = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        items("$riff = c\n$hit(x, y) = $x\nA $~"),
        [s("$riff", "$riff"), s("$hit(x, y)", "$hit(")]
    );
    assert_eq!(
        items("$xx = c\n$hit(x, y) = c $x~"),
        [s("$x", "$x"), s("$xx", "$xx")]
    );
    assert_eq!(
        items("$xx = c\n$hit(x, y) = c ${~"),
        [s("${x}", "${x}"), s("${y}", "${y}")]
    );
}
