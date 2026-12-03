use pikopiko::{compile, compile_with, parse_with, CompileOptions, Dialect, EventKind, Song};

fn notes(song: &Song) -> Vec<(u64, u8, u8)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.tick, e.track, key)),
            _ => None,
        })
        .collect()
}

fn with(dialect: Dialect, src: &str) -> (Option<Song>, Vec<&'static str>) {
    let opts = CompileOptions {
        dialect,
        ..CompileOptions::default()
    };
    let (s, d) = compile_with(src, &opts);
    (s, d.iter().map(|d| d.code).collect())
}

fn err_codes(src: &str) -> Vec<&'static str> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn classic_accepts_loose_writing_and_matches_strict() {
    let strict = compile("A t140 o4 l8 c+ d4 [e f]2 > c").unwrap();
    let (loose, d) = with(Dialect::CLASSIC, "A T140 O4 L8 C# D 4 [E F] > C");
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(notes(&loose.unwrap()), notes(&strict));
}

#[test]
fn directive_selects_dialect() {
    let strict = compile("A c+ d").unwrap();
    let loose = compile("#dialect classic\nA C# D").unwrap();
    assert_eq!(notes(&loose), notes(&strict));
}

#[test]
fn directive_overrides_api_dialect() {
    let (_, d) = with(Dialect::CLASSIC, "#dialect pikopiko\nA C");
    assert_eq!(d, ["E0102"]);
}

#[test]
fn reversed_octave_dialect() {
    let s = compile("#dialect classic-reversed\nA o4 c < c > c").unwrap();
    let keys: Vec<u8> = notes(&s).iter().map(|n| n.2).collect();
    assert_eq!(keys, [60, 72, 60]);
}

#[test]
fn uppercase_at_line_start_is_still_a_track_in_classic() {
    let s = compile("#dialect classic\nAB C D").unwrap();
    assert_eq!(s.tracks, ["A", "B"]);
    assert_eq!(notes(&s).len(), 4);
}

#[test]
fn custom_dialect_via_api() {
    let mine = Dialect {
        name: "mine",
        hash_sharp: true,
        ..Dialect::PIKOPIKO
    };
    let (s, d) = with(mine, "A c# d");
    assert!(d.is_empty());
    assert_eq!(notes(&s.unwrap())[0].2, 61);
    // ほかの点は厳密なまま
    assert_eq!(with(mine, "A C").1, ["E0102"]);
}

#[test]
fn ast_records_dialect() {
    let (ast, _) = parse_with("A c", &Dialect::CLASSIC);
    assert_eq!(ast.dialect, "classic");
    let (ast, _) = pikopiko::parse("#dialect classic\nA c");
    assert_eq!(ast.dialect, "classic");
}

#[test]
fn directive_errors() {
    assert_eq!(err_codes("#dialect clasic\nA c"), ["E0216"]);
    let (_, d) = pikopiko::compile_with_diagnostics("#dialect clasic\nA c");
    assert_eq!(d[0].suggestion.as_deref(), Some("classic"));
    assert_eq!(err_codes("#dialect\nA c"), ["E0216"]);
    assert_eq!(err_codes("A c\n#dialect classic"), ["E0217"]);
    assert_eq!(
        err_codes("#dialect classic\n#dialect pikopiko\nA c"),
        ["E0218"]
    );
    assert_eq!(err_codes("#tittle foo\nA c"), ["E0215"]);
}

/// 以前の名前 `#chip` は、どの方言でも誤りにして `#synth` を案内する（黙って `basic` で鳴らさない）。
#[test]
fn former_chip_directive_points_to_synth() {
    for src in ["#chip ay\nA c", "#dialect classic\n#chip ay\nA c"] {
        let (s, d) = pikopiko::compile_with_diagnostics(src);
        assert!(s.is_none(), "{src}");
        assert_eq!(d.len(), 1, "{src}");
        assert_eq!(d[0].code, "E0215");
        assert_eq!(d[0].suggestion.as_deref(), Some("#synth"));
        assert_eq!(
            d[0].message_in("en"),
            "The directive `#chip` was renamed to `#synth`"
        );
    }
    assert!(pikopiko::compile("#synth ay\nA c").is_ok());
}

#[test]
fn classic_ignores_foreign_directives_with_warning() {
    let (s, d) = pikopiko::compile_with_diagnostics("#dialect classic\n#PROGRAMER me\nA c");
    assert!(s.is_some());
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["W0102"]);
}

#[test]
fn strict_dialect_keeps_hash_error_mid_line() {
    assert_eq!(err_codes("A c#"), ["E0104"]);
}
