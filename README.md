# pikopiko（ピコピコ）

[![crates.io](https://img.shields.io/crates/v/pikopiko.svg)](https://crates.io/crates/pikopiko)
[![docs.rs](https://img.shields.io/docsrs/pikopiko)](https://docs.rs/pikopiko)
[![CI](https://github.com/lovelygenerator/pikopiko/actions/workflows/ci.yml/badge.svg)](https://github.com/lovelygenerator/pikopiko/actions/workflows/ci.yml)
[![License](https://img.shields.io/crates/l/pikopiko.svg)](#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.85%2B-orange.svg)](https://www.rust-lang.org)
[![GitHub release](https://img.shields.io/github/v/release/lovelygenerator/pikopiko)](https://github.com/lovelygenerator/pikopiko/releases)

> **English**: pikopiko is a pure Rust synth library that reads MML (Music Macro Language) and plays it inside games, with built-in chiptune sound sources and extension synths for games beyond the retro style, plus a CLI and an MCP server for AI agents. The documentation is written in Japanese first. The grammar specification is available in English at [`docs/en/spec.md`](docs/en/spec.md) (also `pikopiko::SPEC_EN`), the user guide at [`docs/en/guide/`](docs/en/guide/README.md), the event-sequence binary format at [`docs/en/binary-format.md`](docs/en/binary-format.md), and the CLI, the MCP server, diagnostics and synth descriptions are shown in English with `--lang en` or `PIKOPIKO_LANG=en` (or when your OS language is not Japanese).

MMLテキストを読み込んで、ゲームの中で鳴らす pure Rust のシンセライブラリ。チップチューンの内蔵音源に加えて、レトロゲーム以外にも使える拡張音源（シンセ・FM・PCM・合成音声など）を持つ。ゲームへの組み込み、CLI、生成AIから同じコアを使うことを目指している。

```rust
use std::sync::Arc;

let song = pikopiko::compile("A t150 @1 o5 l8 cdefgab>c\nB @3 o3 l2 c g")?;
let mut player = pikopiko::Player::new(Arc::new(song), 48_000);
player.render(&mut buffer); // オーディオコールバックの中で
```

```sh
pikopiko check song.mml --json        # 診断（位置と修正候補つき）
pikopiko render song.mml -o song.wav  # WAV に書き出し
pikopiko play song.mml --loop         # その場で鳴らす
pikopiko build song.mml -o song.bin   # マイコン・Wasm 用のバイナリに変換
pikopiko spec                         # 文法仕様（AIに渡す用）
```

## 導入

```toml
[dependencies]
pikopiko = "0.4"
```

```sh
cargo install pikopiko-cli   # CLI の pikopiko、MCP サーバーの pikopiko-mcp、言語サーバーの pikopiko-lsp
```

## 特長

- 誤りを行・列・修正候補つきで一度に全部返す。コードは `E0301` などで固定
- `render()` はメモリ確保・ロック・I/Oなし。時間は整数で進めるので長い曲でもずれない
- 同じ入力なら必ず同じ音（決定的）
- 矩形波 3種、三角波、ノイズの標準音源に加え、AY-3-8912 / YM2149 と圧電ブザー（`buzzer`、DAC のないマイコン向け）を内蔵。機能で SN76489・ファミコン（2A03）・コナミ SCC・ゲームボーイ・4 オペレーター FM 音源（`fm4`）・8 ビットの PCM 音源（`pcm`）も足せる。`#synth` で切り替え、独自音源も追加できる
- シンセ音源 `va`（トランス・future bass などのシンセ音楽向け）と効果音音源 `sfx`・`sfx-hd`。組み込みの音色集を `#include "@va/bass"` のように読める
- ゲーム向けのミキサー：BGM と効果音のクリップをバスに分けて 1 本の出力で鳴らし、小節の頭で曲を切り替え、重い曲は先読みする
- `#dialect classic` などの解析モードで、ゆるい書き方のMMLも読める
- PC で MML を小さなバイナリ（1音1バイト程度）に変換し、マイコンや Wasm の上で `no_std`・ヒープなしで鳴らせる（`pikopiko-runtime`）
- コアは依存なし（`serde` 機能は任意）
- エディタ向けの言語サーバー `pikopiko-lsp`（診断・補完・ホバー・定義へ移動）
- JavaScript（WebAssembly）から翻訳と再生を使う `pikopiko-wasm`
- 音を見せるための計算（スペクトラム・メーター・ラウドネス・拍の位置）を `pikopiko-visualizer` で別に配る。描画は使う側

## クレート

| クレート | 内容 | 版 | API |
| --- | --- | --- | --- |
| [`pikopiko`](crates/pikopiko/README.md) | 本体（解析・展開・再生・バイナリへの変換） | [![crates.io](https://img.shields.io/crates/v/pikopiko.svg)](https://crates.io/crates/pikopiko) | [![docs.rs](https://img.shields.io/docsrs/pikopiko)](https://docs.rs/pikopiko) |
| [`pikopiko-runtime`](crates/pikopiko-runtime/README.md) | `no_std`・ヒープなしのランタイム（マイコン・Wasm） | [![crates.io](https://img.shields.io/crates/v/pikopiko-runtime.svg)](https://crates.io/crates/pikopiko-runtime) | [![docs.rs](https://img.shields.io/docsrs/pikopiko-runtime)](https://docs.rs/pikopiko-runtime) |
| [`pikopiko-cli`](crates/pikopiko-cli/README.md) | CLI `pikopiko`・MCP サーバー `pikopiko-mcp`・言語サーバー `pikopiko-lsp` | [![crates.io](https://img.shields.io/crates/v/pikopiko-cli.svg)](https://crates.io/crates/pikopiko-cli) | [![docs.rs](https://img.shields.io/docsrs/pikopiko-cli)](https://docs.rs/pikopiko-cli) |
| [`pikopiko-visualizer`](crates/pikopiko-visualizer/README.md) | 音を見せるための計算（描画は使う側） | [![crates.io](https://img.shields.io/crates/v/pikopiko-visualizer.svg)](https://crates.io/crates/pikopiko-visualizer) | [![docs.rs](https://img.shields.io/docsrs/pikopiko-visualizer)](https://docs.rs/pikopiko-visualizer) |
| [`pikopiko-wasm`](crates/pikopiko-wasm/README.md) | JavaScript（WebAssembly）から使う層 | [![crates.io](https://img.shields.io/crates/v/pikopiko-wasm.svg)](https://crates.io/crates/pikopiko-wasm) | [![docs.rs](https://img.shields.io/docsrs/pikopiko-wasm)](https://docs.rs/pikopiko-wasm) |
| [`pikopiko-textgen`](crates/pikopiko-textgen/README.md) | ビルドのときに使う部品（直接は使わない） | [![crates.io](https://img.shields.io/crates/v/pikopiko-textgen.svg)](https://crates.io/crates/pikopiko-textgen) | [![docs.rs](https://img.shields.io/docsrs/pikopiko-textgen)](https://docs.rs/pikopiko-textgen) |

CLI・MCP サーバー・言語サーバーの実行ファイル（Windows・Linux・macOS）は [Releases](https://github.com/lovelygenerator/pikopiko/releases) にもある。

## ドキュメント

- [取扱説明書](docs/guide/README.md) — ライブラリ・CLI・MCP サーバーの使い方（目的別のページ）
- [MML文法仕様](docs/spec.md) — 文法の正本
- [User Guide (English)](docs/en/guide/README.md) — 取扱説明書の英語版（食い違ったら日本語版が正しい）
- [MML Grammar Specification (English)](docs/en/spec.md) — 文法仕様の英語版（食い違ったら日本語版が正しい）
- [Event-sequence binary format (English)](docs/en/binary-format.md) — イベント列バイナリの形式の英語版（食い違ったら日本語版が正しい）
- [イベント列バイナリの形式](docs/binary-format.md) — ランタイムで再生する形式
- [pikopiko-visualizer](crates/pikopiko-visualizer/README.md) — ビジュアライザーの計算
- [pikopiko-wasm](crates/pikopiko-wasm/README.md) — JavaScript（WebAssembly）から使う層
- [変更履歴](CHANGELOG.md)

## 状況

最新は 0.4 系。0.x のうちは文法と API が変わることがある。

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（[LICENSE-MIT](LICENSE-MIT)、[LICENSE-APACHE](LICENSE-APACHE)）。
