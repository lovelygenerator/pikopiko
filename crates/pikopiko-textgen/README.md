# pikopiko-textgen

[![crates.io](https://img.shields.io/crates/v/pikopiko-textgen.svg)](https://crates.io/crates/pikopiko-textgen)
[![docs.rs](https://img.shields.io/docsrs/pikopiko-textgen)](https://docs.rs/pikopiko-textgen)
[![License](https://img.shields.io/crates/l/pikopiko-textgen.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.82%2B-orange.svg)](https://www.rust-lang.org)

> **English**: A build-time helper for pikopiko crates. It reads the crate's `locales/*.ftl` (Fluent) and writes static tables of messages, so that `no_std`, heap-free code can print them.

pikopiko の各クレートが `build.rs` から使う部品。クレートの `locales/<種類>-<言語>.ftl`（Fluent の書き方）を読み、キーと文の静的な表を `OUT_DIR` に書き出す。表は `pikopiko_runtime::text` の `Catalog` で、`no_std`・ヒープなしのコードでも文を組み立てられる。

```toml
[build-dependencies]
pikopiko-textgen = "0.3"
```

```rust,ignore
// build.rs
fn main() {
    pikopiko_textgen::generate("locales", "text.rs");
}
```

```rust,ignore
// src/lib.rs
mod text_table {
    use pikopiko_runtime::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text.rs"));
}
```

一部のファイルだけを別の表にするとき（機能で入れる部分など）は、種類（ファイル名から `-<言語>` を除いた部分）で選ぶ：

```rust,ignore
// build.rs
fn main() {
    pikopiko_textgen::generate_except("locales", &["synths-extra"], "text.rs");
    pikopiko_textgen::generate_only("locales", &["synths-extra"], "text-extra.rs");
}
```

使える書き方は Fluent の一部：`キー = 文`、字下げで続ける複数行の文、値の場所 `{ $名前 }`、文字としての `{ "{" }` などの文字列の式。選択式（`->`）・属性・ほかのメッセージの参照・関数は使えない（見つけたらファイルと行を示してビルドを止める）。どの言語も同じキーを持つことも確かめる。

## ドキュメント

- [API リファレンス（docs.rs）](https://docs.rs/pikopiko-textgen)
- [リポジトリ](https://github.com/lovelygenerator/pikopiko)

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（`LICENSE-MIT`、`LICENSE-APACHE`）。
