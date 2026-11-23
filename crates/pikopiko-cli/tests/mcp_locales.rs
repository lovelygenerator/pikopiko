//! MCP サーバーの文言（`locales/<言語>/mcp.ftl`）：言語ごとに同じキー、英語に日本語が混ざらない、値が入る。
//! キーはコア・音源の文のキーと重ねない（上書きは別のファイルに分ける）。言語ごとのキーの一致は
//! ビルドのときにも ftl-check が確かめる。
#![cfg(feature = "mcp")]

use pikopiko::lang::LANGUAGES;
use pikopiko_cli::text::Texts;
use pikopiko_cli::LOCALES;

/// 埋め込んだ `.ftl`（`locales/<言語>/<file>`）の中身。
fn source(lang: &str, file: &str) -> &'static str {
    LOCALES
        .resources
        .iter()
        .find(|(l, _)| *l == lang)
        .and_then(|(_, files)| files.iter().find(|(n, _)| n.ends_with(file)))
        .map(|(_, s)| *s)
        .unwrap_or_else(|| panic!("{lang}/{file} がない"))
}

/// `.ftl` から `key =` で始まる行のキーを集める（複数行の値の続きの行と、コメントは除く）。
fn keys(src: &str) -> Vec<String> {
    let mut k: Vec<String> = src
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with([' ', '\t']))
        .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim().to_string()))
        .filter(|k| {
            !k.is_empty()
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .collect();
    k.sort();
    k
}

fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
    })
}

fn same_keys_in_every_language(file: &str) -> Vec<String> {
    let base = keys(source("en", file));
    let mut dedup = base.clone();
    dedup.dedup();
    assert_eq!(dedup, base, "en/{file} にキーの重複がある");
    for (tag, _) in LANGUAGES {
        assert_eq!(
            keys(source(tag, file)),
            base,
            "{tag}/{file} のキーが en と違う"
        );
    }
    base
}

#[test]
fn every_language_has_exactly_the_keys_of_english() {
    assert!(same_keys_in_every_language("mcp.ftl").len() > 10);
}

/// キーはどれも `mcp-` で始まり、コア・音源の文のキーと重ならない（重なると、その文を知らない
/// うちに上書きしてしまう）。上書きするときは別のファイル（`overrides.ftl`）に分けて足す。
#[test]
fn keys_do_not_shadow_core_texts() {
    for k in keys(source("en", "mcp.ftl")) {
        assert!(k.starts_with("mcp-"), "{k}");
        assert!(
            pikopiko::compiler::diagnostic::lookup("en", &k).is_none(),
            "{k} はコアの文と重なる"
        );
    }
}

#[test]
fn english_strings_have_no_japanese() {
    for line in source("en", "mcp.ftl")
        .lines()
        .filter(|l| !l.starts_with('#'))
    {
        assert!(!has_japanese(line), "{line}");
    }
}

#[test]
fn tool_errors_format_in_every_language() {
    for (tag, _) in LANGUAGES {
        let t = Texts::for_lang(tag);
        assert!(t.has("mcp-tool-failed"), "{tag}");
        let s = t.tr_args(
            "mcp-tool-failed",
            &[("what", "x".into()), ("errors", "1".into())],
        );
        assert!(!s.contains('{'), "{tag}: {s}");
    }
}
