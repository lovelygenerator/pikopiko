# pikopiko

[![crates.io](https://img.shields.io/crates/v/pikopiko.svg)](https://crates.io/crates/pikopiko)
[![docs.rs](https://img.shields.io/docsrs/pikopiko)](https://docs.rs/pikopiko)
[![License](https://img.shields.io/crates/l/pikopiko.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.82%2B-orange.svg)](https://www.rust-lang.org)

> **English**: A pure Rust MML (Music Macro Language) parser and chiptune player for retro game engines. Documentation is written in Japanese first; the grammar specification is also available in English.

MML テキストを解析してチップチューンを鳴らす pure Rust ライブラリ。誤りを行・列・修正候補つきの診断で返し、`Player::render` はメモリ確保・ロック・I/O なしで動く。同じ入力なら必ず同じ音になる。コア自体はオーディオデバイスを開かない。出力・拡張音源は機能で足す。

| 機能 | 中身 |
| --- | --- |
| `cpal` | 複数の曲を混ぜるミキサー（`mixer`）と、cpal でのオーディオデバイスへの出力（Rust 1.85 以上） |
| `mixer` | ミキサーだけ（独自の出力につなぐとき） |
| `kira` | kira のサウンドとして鳴らすアダプタ（Rust 1.86 以上） |
| `va` | 拡張音源 `va`（バーチャルアナログのシンセ音源） |
| `sfx`・`sfx-hd` | 効果音音源（レトロ系・現代系） |
| `serde`・`fluent` | 診断などの JSON、使う側の画面の文言（Fluent） |

```toml
[dependencies]
pikopiko = { version = "0.3", features = ["cpal"] }
```

```rust
use std::sync::Arc;

let song = pikopiko::compile("A t150 @1 o5 l8 cdefgab>c").expect("MML の誤り");
let mut player = pikopiko::Player::new(Arc::new(song), 48_000);
let mut buffer = [[0.0f32; 2]; 512];
player.render(&mut buffer); // オーディオコールバックの中で
```

## ドキュメント

- [取扱説明書](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/README.md)
- [MML 文法仕様](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md)
- [MML Grammar Specification (English)](https://github.com/lovelygenerator/pikopiko/blob/main/docs/en/spec.md)
- [イベント列バイナリの形式](https://github.com/lovelygenerator/pikopiko/blob/main/docs/binary-format.md)
- [Event-sequence binary format (English)](https://github.com/lovelygenerator/pikopiko/blob/main/docs/en/binary-format.md)
- [API リファレンス（docs.rs）](https://docs.rs/pikopiko)
- [リポジトリ](https://github.com/lovelygenerator/pikopiko)

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（`LICENSE-MIT`、`LICENSE-APACHE`）。
