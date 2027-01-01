# pikopiko 取扱説明書

対象: pikopiko 0.1 を使うゲーム開発者、ツール開発者。
MML の書き方そのものは [文法仕様（spec.md）](../spec.md) を参照。
英語版は [English edition](../en/guide/README.md)（一部のページだけ。日本語版が正本）。

目的ごとにページを分けている。初めてなら「はじめに」から。

| ページ | 内容 |
| --- | --- |
| [はじめに](01-getting-started.md) | できること、導入（クレートと機能、必要な Rust）、最初の音を出す |
| [MML の検査と診断](02-diagnostics.md) | エラーと警告の受け取り方、`Diagnostic` の中身と言語、AST、曲の概要 |
| [再生とゲームへの組み込み](03-playback.md) | `Player` の操作、事前レンダリング、ミキサー・cpal・kira・独自の出力、出力の EQ、スマートフォン・Bevy、効果音の割り込み・マーカー・通知 |
| [MML の表現](04-mml.md) | 音量エンベロープ、音程エフェクト、曲の情報・フレームの長さ・ゲート・`#include`、ショット（ワンショットの層）、小節の確認（`@bar`）、スウィング、ロール、方言 |
| [音源](05-synths.md) | 内蔵音源（`basic`・AY-3-8912 / YM2149・`buzzer`・`sn76489`・`2a03`・`scc`・`dmg`）、歌う音源 `voice`、独自の音源（`Synth`・`Voice`）の足し方 |
| [拡張音源 va](06-va.md) | バーチャルアナログのシンセ音源（`va` 機能） |
| [効果音音源](07-sfx.md) | レトロ系 `sfx`・現代系 `sfx-hd`（`sfx`・`sfx-hd` 機能） |
| [マイコン・Wasm で鳴らす](08-embedded.md) | イベント列バイナリへの変換と、`no_std` のランタイム `pikopiko-runtime` での再生・割り込み・出力の EQ・ブザー |
| [CLI](09-cli.md) | コマンド `pikopiko` |
| [生成AIと組み合わせる](10-ai.md) | MCP サーバー `pikopiko-mcp`、検査と修正の往復 |
| [注意点とよくある質問](11-notes-and-faq.md) | 制限、Rust の API の決まり、0.2 からの移行、FAQ |
| [曲を仕上げる](13-finishing.md) | 強弱・刻み・場面の音量差・広がり・最大値を、測って効く順に直す手順 |
| [エディタで書く](12-editors.md) | 言語サーバー `pikopiko-lsp`（色付け・診断・補完・ホバー・定義へ移動・位置と tick の対応）、言語サービスの層 `pikopiko::language` |

関連する文書：

- [MML 文法仕様](../spec.md)（[English](../en/spec.md)）
- [イベント列バイナリの形式](../binary-format.md)
- [ビジュアライザーの計算 pikopiko-visualizer](../../crates/pikopiko-visualizer/README.md)（スペクトラム・メーター・ラウドネス・拍の位置。描画は使う側）
- [変更履歴](../../CHANGELOG.md)
