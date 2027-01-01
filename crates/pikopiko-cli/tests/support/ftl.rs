//! 文言の表（`locales/<言語>/*.ftl`）を確かめるテストが共有する補助：埋め込んだ表の中身 [`source`]、
//! キーの一覧 [`keys`]、言語ごとにキーがそろっていること [`same_keys_in_every_language`]、
//! 日本語の文字を含むか [`has_japanese`]。
//!
//! 何のためにあるか：CLI・MCP・LSP の文言のテスト（`cli_locales.rs`・`mcp_locales.rs`・`lsp.rs`）と、
//! 実行ファイルの出力を確かめるテスト（`cli/`・`mcp_protocol/`）が同じ補助を少しずつ違う形で写していた。
//! ここに 1 つにまとめ、どれも厳しいほうの形（キーの重複を許さない、日本語の文字の範囲を広く取る）で
//! 確かめる。どれも別の実行ファイルなので、`#[path]` でこのファイルを読み込む。

// 読み込む実行ファイルによっては使わない補助がある
#![allow(dead_code)]

use pikopiko::lang::LANGUAGES;
use pikopiko_cli::LOCALES;

/// 埋め込んだ `.ftl`（`locales/<言語>/<file>`）の中身。
pub fn source(lang: &str, file: &str) -> &'static str {
    LOCALES
        .resources
        .iter()
        .find(|(l, _)| *l == lang)
        .and_then(|(_, files)| files.iter().find(|(n, _)| n.ends_with(file)))
        .map(|(_, s)| *s)
        .unwrap_or_else(|| panic!("{lang}/{file} がない"))
}

/// `.ftl` から `key =` で始まる行のキーを集めて並べる（複数行の値の続きの行と、コメントは除く）。
pub fn keys(src: &str) -> Vec<String> {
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

/// 英語の `file` のキーに重複がなく、どの言語も英語とちょうど同じキーを持つことを確かめ、英語のキーを返す。
pub fn same_keys_in_every_language(file: &str) -> Vec<String> {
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

/// 日本語の文字（かな・漢字・和文の記号・全角の英数字と記号）を含むか。英語の文に混ざらないことを
/// 確かめるのに使うので、範囲は広めに取る（CJK の記号と句読点 U+3000 から漢字の終わり U+9FFF まで、
/// 全角と半角の形 U+FF00〜U+FFEF）。
pub fn has_japanese(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{3000}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}'))
}
