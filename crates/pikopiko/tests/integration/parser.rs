use pikopiko::compiler::ast::{Length, Node, Pitch};
use pikopiko::{parse, Severity, Span};

fn codes(src: &str) -> Vec<&'static str> {
    parse(src).1.iter().map(|d| d.code).collect()
}

#[test]
fn parses_notes_with_length_and_accidentals() {
    let (ast, diags) = parse("A c4. d+8 e-");
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(ast.tracks.len(), 1);
    assert_eq!(ast.tracks[0].name, "A");
    assert_eq!(
        ast.tracks[0].nodes,
        vec![
            Node::Note {
                pitch: Pitch {
                    letter: 'c',
                    accidental: 0
                },
                len: Length {
                    value: Some(4),
                    dots: 1,
                    ticks: None,
                },
                span: Span::new(1, 3, 3),
            },
            Node::Note {
                pitch: Pitch {
                    letter: 'd',
                    accidental: 1
                },
                len: Length {
                    value: Some(8),
                    dots: 0,
                    ticks: None,
                },
                span: Span::new(1, 7, 3),
            },
            Node::Note {
                pitch: Pitch {
                    letter: 'e',
                    accidental: -1
                },
                len: Length {
                    value: None,
                    dots: 0,
                    ticks: None,
                },
                span: Span::new(1, 11, 2),
            },
        ]
    );
}

#[test]
fn track_lines_concatenate_and_multi_track_header() {
    let (ast, diags) = parse("A c\nB d\nA e\nAB f");
    assert!(diags.is_empty(), "{diags:?}");
    let names: Vec<_> = ast.tracks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["A", "B"]);
    assert_eq!(ast.tracks[0].nodes.len(), 3);
    assert_eq!(ast.tracks[1].nodes.len(), 2);
}

#[test]
fn duplicate_names_in_header_count_once() {
    let (ast, _) = parse("AA c");
    assert_eq!(ast.tracks.len(), 1);
    assert_eq!(ast.tracks[0].nodes.len(), 1);
}

#[test]
fn comments_and_blank_lines_are_ignored() {
    let (ast, diags) = parse("; header\n\n   \nA c ; trailing\n");
    assert!(diags.is_empty());
    assert_eq!(ast.tracks[0].nodes.len(), 1);
}

#[test]
fn loop_with_break_and_count() {
    let (ast, diags) = parse("A [c|d]3");
    assert!(diags.is_empty(), "{diags:?}");
    match &ast.tracks[0].nodes[0] {
        Node::Loop {
            body,
            break_at,
            count,
            ..
        } => {
            assert_eq!(body.len(), 2);
            assert_eq!(*break_at, Some(1));
            assert_eq!(*count, 3);
        }
        n => panic!("unexpected {n:?}"),
    }
}

#[test]
fn loop_may_span_lines_of_the_same_track() {
    let (_, diags) = parse("A [c\nA d]2");
    assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn macro_definition_and_reference() {
    let (ast, diags) = parse("$a_1 = c d\nA $a_1");
    assert!(diags.is_empty(), "{diags:?}");
    assert_eq!(ast.macros.len(), 1);
    assert_eq!(ast.macros[0].name, "a_1");
    assert_eq!(ast.macros[0].nodes.len(), 2);
    assert!(matches!(&ast.tracks[0].nodes[0], Node::MacroRef { name, .. } if name == "a_1"));
}

#[test]
fn reports_positions() {
    let (_, diags) = parse("A cde\nA v99");
    assert_eq!(diags.len(), 1);
    let d = &diags[0];
    assert_eq!(d.code, "E0301");
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.span, Span::new(2, 3, 3));
    assert_eq!(d.suggestion.as_deref(), Some("v15"));
}

#[test]
fn recovers_and_reports_all_errors_at_once() {
    let c = codes("A c# x v99\ncdef\nA [c\nA C");
    assert_eq!(c, ["E0104", "E0101", "E0301", "E0201", "E0207", "E0102"]);
}

#[test]
fn uppercase_command_is_error_with_suggestion() {
    let (_, d) = parse("A c D");
    assert_eq!(d[0].code, "E0102");
    assert_eq!(d[0].suggestion.as_deref(), Some("d"));
}

#[test]
fn track_name_needs_space() {
    assert_eq!(codes("Acde"), ["E0214"]);
}

#[test]
fn numbers_must_be_glued() {
    assert_eq!(codes("A c 4"), ["E0212"]);
    assert_eq!(codes("A o 4"), ["E0202", "E0212"]);
}

#[test]
fn length_validation() {
    // 全音符 40320 tickを割り切れる 1920 以下の数。7 連符（28）・9 連符（36）も書ける
    assert!(codes("A c3 c5 c7 c28 c36 c1920").is_empty());
    assert_eq!(codes("A c11"), ["E0302"]);
    assert_eq!(codes("A c0"), ["E0302"]);
    assert_eq!(codes("A c2016"), ["E0302"]); // 40320 の約数だが 1920 より大きい
    assert_eq!(codes("A c1920."), ["E0302"]);
}

#[test]
fn loop_errors() {
    assert_eq!(codes("A [c]"), ["E0203"]);
    assert_eq!(codes("A c]2"), ["E0208"]);
    assert_eq!(codes("A c|d"), ["E0205"]);
    assert_eq!(codes("A [c|d|e]2"), ["E0206"]);
    assert_eq!(codes("A [c]0"), ["E0301"]);
    assert_eq!(codes("A [c]256"), ["E0301"]);
}

#[test]
fn macro_errors_in_parse() {
    assert_eq!(codes("$ = c"), ["E0209"]);
    assert_eq!(codes("A $"), ["E0209"]);
    assert_eq!(codes("$a = c\n$a = d"), ["E0403"]);
}

#[test]
fn double_accidental() {
    assert_eq!(codes("A c++"), ["E0213"]);
}

#[test]
fn huge_number() {
    assert!(codes("A c99999999999").contains(&"E0103"));
}

#[test]
fn ranges_accept_bounds() {
    assert!(codes("A o0 o9 t1 t999 v0 v15 q1 q8 @0 @4 [c]1 [c]255").is_empty());
    assert_eq!(codes("A o10"), ["E0301"]);
    assert_eq!(codes("A t0"), ["E0301"]);
    assert_eq!(codes("A q0"), ["E0301"]);
    assert_eq!(codes("A @256"), ["E0301"]);
    assert!(codes("A @5").is_empty()); // 使える音色は音源ごとに展開で確かめる
}

#[test]
fn multibyte_columns_are_counted_in_chars() {
    // 全角文字は使えない文字だが、列は文字単位で数える
    let (_, d) = parse("A cあd v99");
    assert_eq!(d[0].code, "E0101");
    assert_eq!(d[0].span, Span::new(1, 4, 1));
    assert_eq!(d[1].span, Span::new(1, 7, 3));
}
