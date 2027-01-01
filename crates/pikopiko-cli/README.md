# pikopiko-cli

[![crates.io](https://img.shields.io/crates/v/pikopiko-cli.svg)](https://crates.io/crates/pikopiko-cli)
[![docs.rs](https://img.shields.io/docsrs/pikopiko-cli)](https://docs.rs/pikopiko-cli)
[![License](https://img.shields.io/crates/l/pikopiko-cli.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.89%2B-orange.svg)](https://www.rust-lang.org)

> **English**: The `pikopiko` command line tool (check, describe, render, play and build MML), the `pikopiko-mcp` MCP server that lets AI agents do the same, and the `pikopiko-lsp` language server for editors. Output is in English or Japanese (`--lang`, `PIKOPIKO_LANG`, `LANG` or the OS setting).

コマンド `pikopiko`。MML の検査（`check`、`--json` あり）、書式の整形（`fmt`）、曲の概要（`info`）、WAV・VGM への書き出し（`render`）、再生（`play`）、イベント列バイナリへの変換（`build`）、文法仕様（`spec`）、音源の一覧（`synths`）、組み込みの音色集の一覧（`library`）、音色 1 つの試聴と測定（`tone`）、DX7 の音色の変換（`dx7`）。表示は英語と日本語。

もう 1 つの実行ファイル `pikopiko-mcp` は、生成 AI が pikopiko の MML を「書く → 検査する → 直す → 確かめる」を自分で回すための MCP（Model Context Protocol）サーバー（`mcp` 機能、既定で入る）。標準入出力で動き、文法仕様・音源の一覧・検査・概要・バイナリへの変換などのツールを持つ。Web 版の AI など手元にないクライアントから使うときは、HTTP で受けるリモートの MCP サーバーにできる（`mcp-http` 機能、既定では入らない。`cargo install pikopiko-cli --features mcp-http`）。

3 つ目の実行ファイル `pikopiko-lsp` は、エディタ向けの言語サーバー（`lsp` 機能、既定で入る）。診断・補完・ホバー・定義へ移動を返す。

```sh
cargo install pikopiko-cli   # pikopiko・pikopiko-mcp・pikopiko-lsp が入る（Rust 1.89 以上）
```

## ドキュメント

- [取扱説明書 CLI](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/09-cli.md)
- [取扱説明書 生成AIと組み合わせる（MCP サーバー）](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/10-ai.md)
- [取扱説明書 エディタで書く（言語サーバー）](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/12-editors.md)
- [リポジトリ](https://github.com/lovelygenerator/pikopiko)

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（`LICENSE-MIT`、`LICENSE-APACHE`）。
