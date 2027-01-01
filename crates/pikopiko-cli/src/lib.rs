//! pikopiko のコマンドラインのアプリ（実行ファイル `pikopiko`・`pikopiko-mcp`・`pikopiko-lsp`）。
//!
//! ## Overview (English)
//!
//! The command-line apps of pikopiko (the `pikopiko`, `pikopiko-mcp` and `pikopiko-lsp`
//! executables). As a library it exposes the parts they share: the language server ([`lsp`]), the
//! MCP server ([`mcp`]), command-line arguments ([`args`]) and the messages ([`text`], [`LOCALES`]).
//! The documentation below is written in Japanese.
//!
//! ライブラリとして公開するのは、実行ファイルで共有する部品と、エディタなどの使う側も使う口：
//! 言語サーバーの部品と LSP の型への変換の口 [`lsp`]（`lsp` 機能）、MCP サーバーの部品
//! [`mcp`]（`mcp` 機能）、コマンドライン引数の形 [`args`]（clap。`cli`・`mcp` 機能）、試聴の音のファイルの形式
//! [`audio_file`]（WAV・MP3）、参照音（WAV）の読み込みと測定 [`reference`](mod@reference)、出力の EQ の文字の書き方 [`eq`]、書き出す音の仕上げ（フェード・ラウドネス・音割れの検査・VGM） [`finish`]（`cli`・`mcp` 機能）、曲の仕上がりの測定 [`mix`]（`cli`・`mcp` 機能）、CLI と MCP で同じに保つ引数の範囲と試聴の設定 [`options`]（`cli`・`mcp` 機能）、画面の文言と表示の言語 [`text`]、利用者の音色集（フォルダー）の読み込み [`tones`] と定義ファイルの音源 [`synthdefs`]（`defs` 機能。`cli`・`mcp`・`lsp` が入れる）、埋め込んだ文言 [`LOCALES`]（`locales/<言語>/*.ftl`）。コマンドライン `pikopiko` の
//! 中身は実行ファイルの側（`src/main.rs`）にある。
//!
//! 文言は lingokit で扱う。`build.rs` が `.ftl` を ftl-check で検査して埋め込み、ここで
//! `LOCALES` と型付きの関数 `msg` を定義する。どの機能でも、全部の `.ftl`（`cli`・`mcp`・`lsp`）を
//! まとめて検査して埋め込む（使わない文の関数は生成されたモジュールが警告を止めている）。
//!
//! 機能の分け方：`cli` だけが使う依存（clap・toml・pikopiko-visualizer）は `cli` 機能で入れ、`lsp`
//! 機能は `cli`・`mcp`・`audio` に依存しない（`--no-default-features --features lsp` で
//! 言語サーバーと変換の口だけを使える）。

#[cfg(any(feature = "cli", feature = "mcp"))]
pub mod args;
pub mod audio_file;
pub mod eq;
#[cfg(test)]
mod error_keys;
#[cfg(any(feature = "cli", feature = "mcp"))]
pub mod finish;
pub mod inline;
#[cfg(feature = "lsp")]
pub mod lsp;
#[cfg(feature = "mcp")]
pub mod mcp;
#[cfg(any(feature = "cli", feature = "mcp"))]
pub mod mix;
#[cfg(any(feature = "cli", feature = "mcp"))]
pub mod options;
pub mod reference;
#[cfg(feature = "defs")]
pub mod synthdefs;
pub mod text;
#[cfg(feature = "defs")]
pub mod tones;

lingokit::include_locales!();
