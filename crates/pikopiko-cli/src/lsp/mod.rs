//! # 言語サーバー（`lsp` 機能、実行ファイル `pikopiko-lsp`）
//!
//! VS Code・Zed などの外のエディタで MML を書くための言語サーバー（LSP）。標準入出力で話す。
//! 中身は本体の言語サービスの層（`pikopiko::language`）で、ここはそれを LSP の型（`lsp-types`）に
//! 変えて送るだけ（エディタなどの使う側は、言語サーバーと通信せずに言語サービスの層を直接呼ぶ）。
//!
//! 受け持つこと：
//!
//! | LSP | 中身 |
//! | --- | --- |
//! | `textDocument/publishDiagnostics` | 開いた・変えたときの診断（`Analysis::diagnostics`） |
//! | `textDocument/semanticTokens/full` | 色付けの区間（`Analysis::tokens`。種類の対応は [`convert::token_types`]） |
//! | `textDocument/completion` | 補完（`Analysis::complete`） |
//! | `textDocument/hover` | ホバー（`Analysis::hover`） |
//! | `textDocument/definition` | 定義へ移動（`Analysis::definition`。`#include` の行では読み込む先のファイル） |
//! | `pikopiko/notesAt`（独自） | 位置の音がいつ・どのトラックで鳴るか（`Analysis::notes_at`） |
//! | `pikopiko/soundingAt`（独自） | その tick に鳴っている音とソースの位置（`Analysis::sounding_at`） |
//!
//! 作り：`lsp-server`（同期で動く小さな部品。メッセージの読み書きと初期化の手順だけを持つ）の上で、
//! 要求を 1 つずつ順に処理する。文書は全文の同期（`TextDocumentSyncKind::FULL`）で受け、変わる
//! たびに全体を解析し直す（言語サービスの層の方針と同じ）。`#include` はその文書のファイルのある
//! フォルダーから読む。音源は本体の全部の音源（`pikopiko::synth::all()`。入っている機能のもの）。
//!
//! 文の言語：診断・ホバーの文は表示の言語（`--lang`、環境変数 `PIKOPIKO_LANG` など、クライアントの
//! `locale`、OS の言語の順）。このクレートの `.ftl` での上書きが効く（[`crate::text::Texts`]）。
//!
//! LSP の型は [`lsp_types`]（出し直し）。変換の口は [`convert`]。

pub mod convert;
mod server;
mod uri;

pub use lsp_types;
pub use server::{run, serve_stdio, Config};

#[cfg(test)]
mod tests;
