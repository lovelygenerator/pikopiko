//! 画面の文言（`locales/<言語>/*.ftl`）を埋め込む。
//!
//! lingokit-build が ftl-check で検査し（誤りがあればビルドを止める）、`LOCALES`（埋め込んだ
//! `.ftl`）と型付きの関数 `msg` を `OUT_DIR` に書く。`src/lib.rs` の
//! `lingokit::include_locales!()` が読み込む。環境変数の前置きは `PIKOPIKO`
//! （`PIKOPIKO_LANG`・`PIKOPIKO_MCP_LOCALIZE_SCHEMA`。パッケージ名から作る既定の
//! `PIKOPIKO_CLI` にしないのは、本体やエディタと同じ環境変数で言語をそろえるため）。

fn main() {
    lingokit_build::Config::new("locales")
        .env_prefix("PIKOPIKO")
        .generate();
}
