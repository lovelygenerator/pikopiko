//! MCP サーバーの文言（`locales/<言語>/mcp.ftl`）：言語ごとに同じキー、英語に日本語が混ざらない、値が入る。
//! キーはコア・音源の文のキーと重ねない（上書きは別のファイルに分ける）。言語ごとのキーの一致は
//! ビルドのときにも ftl-check が確かめる。
#![cfg(feature = "mcp")]

use pikopiko::lang::LANGUAGES;
use pikopiko_cli::text::Texts;
#[path = "support/ftl.rs"]
mod ftl;
use ftl::{has_japanese, keys, same_keys_in_every_language, source};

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
