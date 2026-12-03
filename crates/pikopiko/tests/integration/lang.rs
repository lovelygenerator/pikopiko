//! `pikopiko::lang`：言語の決め方、入出力のエラーの文、`fluent` 機能の `I18n`（使う側の `.ftl` と、
//! コア・音源の文の上書き）。

use pikopiko::lang::{io_error, pick, resolve, LANGUAGES};

/// かな・漢字を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
    })
}

#[test]
fn resolve_picks_the_language_part() {
    assert_eq!(resolve("ja-JP"), "ja");
    assert_eq!(resolve("ja_JP.UTF-8"), "ja");
    assert_eq!(resolve("JA"), "ja");
    assert_eq!(resolve("en-US"), "en");
    assert_eq!(resolve("fr-FR"), "en");
    assert_eq!(resolve(""), "en");
    assert_eq!(resolve("C"), "en");
    assert_eq!(resolve("POSIX"), "en");
}

#[test]
fn pick_prefers_the_environment_variable_then_the_os() {
    assert_eq!(pick(Some("ja"), Some("en-US")), "ja");
    assert_eq!(pick(Some("en"), Some("ja-JP")), "en");
    assert_eq!(pick(Some(""), Some("ja-JP")), "ja");
    assert_eq!(pick(Some("  "), Some("ja-JP")), "ja");
    assert_eq!(pick(None, Some("ja_JP.UTF-8")), "ja");
    assert_eq!(pick(None, Some("de-DE")), "en");
    assert_eq!(pick(None, None), "en");
}

/// 選べる言語は、どれもこのクレートの文の表を持つ（診断・エラーがその言語で出る）。
#[test]
fn every_language_in_the_list_has_core_texts() {
    use pikopiko::compiler::diagnostic::lookup;
    for (tag, _) in LANGUAGES {
        let s = pikopiko::lang::io_error(&std::io::Error::from(std::io::ErrorKind::NotFound), tag);
        assert!(!s.starts_with("io-"), "{tag}");
        assert!(lookup(tag, "term-volume").is_some(), "{tag}");
    }
}

/// 入出力のエラーは、よくある種類ならその言語の文だけになり、OS の文を混ぜない。
#[test]
fn io_errors_use_our_own_text_for_common_kinds() {
    use std::io::{Error, ErrorKind};
    for kind in [
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::AlreadyExists,
        ErrorKind::InvalidData,
        ErrorKind::UnexpectedEof,
        ErrorKind::BrokenPipe,
        ErrorKind::OutOfMemory,
        ErrorKind::Unsupported,
    ] {
        // OS の文に見立てて、ほかの言語の文を入れておく
        let e = Error::new(kind, "見つかりません / No such file");
        let s = io_error(&e, "en");
        assert!(
            !has_japanese(&s) && !s.contains("No such") && !s.starts_with("io-"),
            "{kind:?}: {s}"
        );
        let s = io_error(&e, "ja");
        assert!(has_japanese(&s) && !s.contains("No such"), "{kind:?}: {s}");
    }
    // 実際の OS のエラー（見つからない）
    let e = std::fs::read_to_string("/no/such/file/for/pikopiko").unwrap_err();
    assert_eq!(io_error(&e, "en"), "file not found");
    assert_eq!(io_error(&e, "ja"), "ファイルが見つからない");
    // ほかの種類は、決まった文に元の文を添える
    let e = Error::other("boom");
    assert_eq!(io_error(&e, "en"), "input/output error (boom)");
    assert_eq!(io_error(&e, "ja"), "入出力のエラー（boom）");
}

#[cfg(feature = "fluent")]
mod fluent {
    use pikopiko::lang::{Arg, I18n};

    /// 使う側の `.ftl`。`app-*` は自分の文言、ほかはコア・音源の文の上書き・追加。
    const APP: &[(&str, &[&str])] = &[
        (
            "en",
            &["app-title = Title { $n }\n\
               app-only-en = English only\n\
               app-count = { $n ->\n    [one] 1 item\n   *[other] { $n } items\n}\n\
               term-octave = OCTAVE\n\
               err-encode-no-tracks = Nothing to encode\n\
               io-not-found = no such file here"],
        ),
        (
            "ja",
            &["app-title = 題 { $n }\n\
               app-count = { $n } 個\n\
               diag-E0301-value = 値 { $value } は `{ $cmd }` に使えない\n\
               synth-basic = 標準の音源（上書き）"],
        ),
        ("fr", &["app-title = Titre"]),
    ];

    /// 使う側の `.ftl` は言語ごとに引け、足りないキーは英語、英語にもなければキー名に戻る。
    #[test]
    fn app_resources_are_added_per_language() {
        let ja = I18n::new("ja", APP);
        assert_eq!(ja.lang(), "ja");
        assert_eq!(ja.tr_args("app-title", &[("n", 1u32.into())]), "題 1");
        assert_eq!(ja.tr("app-only-en"), "English only");
        assert!(ja.has("app-title") && !ja.has("app-only-en"));
        assert_eq!(ja.tr("no-such-key"), "no-such-key");
        let en = I18n::new("en-US", APP);
        assert_eq!(en.tr_args("app-title", &[("n", 2u32.into())]), "Title 2");
        // Fluent の選択式（複数形）も使える
        assert_eq!(en.tr_args("app-count", &[("n", Arg::from(1u32))]), "1 item");
        assert_eq!(
            en.tr_args("app-count", &[("n", Arg::from(3u32))]),
            "3 items"
        );
        // 一覧にない言語は英語
        assert_eq!(I18n::new("fr", APP).lang(), "en");
        // 値の前後に見えない制御文字を入れない
        assert!(!en
            .tr_args("app-title", &[("n", "x".into())])
            .contains('\u{2068}'));
    }

    /// 使う側の `.ftl` どうしでキーが重なると止まる。
    #[test]
    #[should_panic(expected = "重複")]
    fn app_resources_must_not_repeat_keys() {
        let _ = I18n::new("en", &[("en", &["a-b = x", "a-b = y"])]);
    }

    /// 診断：使う側の `.ftl` に `diag-<キー>` があればそれ、言葉（`term-…`）も上書きでき、
    /// なければコアの表の文。
    #[test]
    fn diagnostics_can_be_overridden_by_the_app() {
        use pikopiko::compiler::diagnostic::{DiagArg, Message};
        let (_, diags) = pikopiko::compile_with_diagnostics("A v99");
        let vol = &diags[0];
        assert_eq!(vol.key, "E0301-value");
        let ja = I18n::new("ja", APP);
        let en = I18n::new("en", APP);
        // 文の型の上書き（日本語だけ）
        assert_eq!(ja.diagnostic(vol), "値 99 は `v` に使えない");
        assert_eq!(en.diagnostic(vol), vol.message_in("en"));
        // 言葉の上書き（英語だけ）。日本語はコアの表の言葉
        let d = pikopiko::Diagnostic::error(
            "E0301",
            vol.span,
            Message::new(
                "E0301-value",
                vec![
                    ("cmd", DiagArg::term("term-octave", "octave")),
                    ("value", DiagArg::Int(12)),
                    ("min", DiagArg::Int(0)),
                    ("max", DiagArg::Int(9)),
                ],
            ),
        );
        assert!(
            en.diagnostic(&d).contains("OCTAVE"),
            "{}",
            en.diagnostic(&d)
        );
        assert!(!d.message_in("en").contains("OCTAVE"));
        let core_ja = I18n::new("ja", &[]).diagnostic(&d);
        assert_eq!(core_ja, d.message_in("ja"));
        // キーのない診断は作った文のまま
        let plain = pikopiko::Diagnostic::error("E0101", vol.span, "plain");
        assert_eq!(ja.diagnostic(&plain), "plain");
    }

    /// エラー・音源の説明・入出力のエラーも、使う側の `.ftl` の同じキーで上書きできる。
    #[test]
    fn errors_synths_and_io_can_be_overridden_by_the_app() {
        use pikopiko::export::binary::EncodeError;
        use pikopiko::text::InLang;
        let en = I18n::new("en", APP);
        let ja = I18n::new("ja", APP);
        assert_eq!(en.error(&EncodeError::NoTracks), "Nothing to encode");
        assert_eq!(
            ja.error(&EncodeError::NoTracks),
            InLang(&EncodeError::NoTracks, "ja").to_string()
        );
        let basic = pikopiko::synth::BUILTIN[0];
        let key = pikopiko::synth::text_key::synth(basic.name);
        assert_eq!(ja.synth_text(basic, &key), "標準の音源（上書き）");
        assert_eq!(en.synth_text(basic, &key), basic.description("en"));
        let cat =
            pikopiko::report::synth_catalog_with(&[basic], "ja", &mut |k| ja.override_text(k));
        assert_eq!(cat[0].description, "標準の音源（上書き）");
        let nf = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(en.io_error(&nf), "no such file here");
        assert_eq!(ja.io_error(&nf), "ファイルが見つからない");
    }
}
