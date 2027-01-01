# はじめに

## pikopiko でできること

- MMLテキストを解析し、誤りを行・列・修正候補つきで**一度に全部**返す。
- オーディオコールバックから安全に呼べる `render()`（メモリ確保・ロック・I/Oなし）。
- 同じ入力なら必ず同じ音（決定的な出力）。
- 停止、一時停止、シーク、テンポ倍率、ループ、トラックのミュートとソロ、範囲再生。効果音の割り込みとマーカー。
- 曲全体をサンプル配列に書き出す事前レンダリング。
- 内蔵音源：標準の `basic`（矩形波 3 種・三角波・ノイズ）、AY-3-8912 / YM2149、圧電ブザー `buzzer`。機能で足す音源：TI SN76489 `sn76489`、ファミコン `2a03`、コナミ SCC `scc`、ゲームボーイ `dmg`、シンセ音源 `va`、効果音音源 `sfx`・`sfx-hd`。独自の音源も足せる（[音源](05-synths.md)）。
- 方言（解析モード）の切り替えで、ゆるい書き方のMMLも読める。
- PC で MML を小さなバイナリに変換し、マイコンや Wasm の上で `no_std`・ヒープなしで鳴らせる（[マイコン・Wasm で鳴らす](08-embedded.md)）。
- コマンドラインの道具 `pikopiko`（[CLI](09-cli.md)）と、生成AIが MML を検査・修正・書き出しできる MCP サーバー `pikopiko-mcp`（[生成AIと組み合わせる](10-ai.md)）。
- エディタ向けの言語サーバー `pikopiko-lsp` と、自分で作るエディタから直接呼べる言語サービスの層 `pikopiko::language`（[エディタで書く](12-editors.md)）。

コアはオーディオデバイスを開かない。音を外へ出す部分は、同じクレートの機能 `output`（ミキサーと出力、[ミキサーで鳴らす（output 機能）](03-playback.md#ミキサーで鳴らすoutput-機能)）か、kira 用の `kira`（[kira で鳴らす（kira 機能）](03-playback.md#kira-で鳴らすkira-機能)）が受け持つ。

## 導入

crates.io から使う。

```toml
[dependencies]
pikopiko = "0.4"
# 機能を足すとき（例：ミキサーと cpal での出力、効果音音源 sfx）
# pikopiko = { version = "0.4", features = ["output", "sfx"] }
```

クレートは 6 つある。

| クレート | 内容 |
| --- | --- |
| `pikopiko` | 本体。MML の解析・展開、PC での再生 `Player`、イベント列バイナリへの変換。出力と拡張音源は機能で足す |
| `pikopiko-runtime` | `no_std`・ヒープなしのランタイム。マイコン・Wasm でイベント列バイナリを鳴らす（[マイコン・Wasm で鳴らす](08-embedded.md)）。`pikopiko` も中で使う |
| `pikopiko-cli` | 実行ファイル `pikopiko`（[CLI](09-cli.md)）、`pikopiko-mcp`（[生成AIと組み合わせる](10-ai.md)）、言語サーバー `pikopiko-lsp`（[エディタで書く](12-editors.md)） |
| `pikopiko-visualizer` | 音を見せるための計算（スペクトラム・低音の脈動・メーター・ラウドネス・拍の位置・オシロスコープの頭出し）。描画は持たず、エディタやゲームが自分の見た目で描く（[pikopiko-visualizer の README](../../crates/pikopiko-visualizer/README.md)） |
| `pikopiko-wasm` | JavaScript（WebAssembly）から MML の翻訳（診断つき）と AudioWorklet 向けの描き出しを使う層（[pikopiko-wasm の README](../../crates/pikopiko-wasm/README.md)） |
| `pikopiko-textgen` | ビルドのときに使う部品（翻訳の文の表を作る）。直接使うことはない |

`pikopiko` の機能（既定では何も入らない）：

| 機能（feature） | 内容 | 必要な Rust |
| --- | --- | --- |
| （なし） | 解析・展開・`Player`・バイナリへの変換 | 1.85 |
| `basic`・`ay`・`buzzer`（既定で入る） | 内蔵音源 `basic`・AY-3-8912 / YM2149・圧電ブザー。使わなければ `default-features = false` で外せる。`#synth` のない曲は、一覧に `basic` があれば `basic`、なければ一覧の先頭の音源で鳴る（[音源](05-synths.md)） | 1.85 |
| `serde` | `Diagnostic`、`Ast`、`Song`、`SongInfo` などに `Serialize`（多くは `Deserialize` も）を付ける。JSON の報告 `pikopiko::report`・WAV の書き出し `pikopiko::export::wav` | 1.85 |
| `fluent` | 使う側（エディタなど）の画面の文言を Fluent で引く `lang::I18n`（[診断の文の言語](02-diagnostics.md#diagnostic-の中身)） | 1.85 |
| `mixer` | 複数の曲を混ぜるミキサー `pikopiko::mixer`（出力デバイスなしで鳴らすとき。独自の出力・Wasm・ゲームのループ。[再生](03-playback.md#出力デバイスなしで鳴らす独自の出力wasmゲームのループ)） | 1.85 |
| `output` | ミキサーと、cpal でのオーディオデバイスへの出力 `pikopiko::output`（前の名前 `cpal` も同じ。[ミキサーで鳴らす（output 機能）](03-playback.md#ミキサーで鳴らすoutput-機能)） | 1.85 |
| `kira` | kira のサウンドとして鳴らすアダプタ（[kira で鳴らす（kira 機能）](03-playback.md#kira-で鳴らすkira-機能)） | 1.86 |
| `va` | 拡張音源 `va`（[拡張音源 va](06-va.md)） | 1.85 |
| `sfx`・`sfx-hd` | 効果音音源（[効果音音源](07-sfx.md)） | 1.85 |
| `vgm` | VGM への書き出し `pikopiko::export::vgm`（AY-3-8912 / YM2149。`ay` 機能も入る） | 1.85 |
| `sn76489`・`apu2a03`・`scc`・`dmg` | 内蔵音源 SN76489・ファミコン（2A03）・コナミ SCC・ゲームボーイ（[音源](05-synths.md)） | 1.85 |

CLI・MCP サーバー・言語サーバーは `cargo install pikopiko-cli` で入る（Rust 1.89 以上。`pikopiko-cli` の機能は `cli`（実行ファイル `pikopiko`）・`mcp`・`lsp` と音源・出力で、どれも既定で入る。MCP サーバーを外して `--no-default-features --features audio,va,sfx,sfx-hd` にすれば 1.88 以上）。

## 最初の音を出す

```rust
use std::sync::Arc;

let mml = "
A t150 @1 o5 l8 e e r e r c e r g4 r4 < g4
B @3 o3 l8 d d r d r d d r g4 r4 < g4
";

let song = pikopiko::compile(mml).expect("MMLに誤りがある");
let mut player = pikopiko::Player::new(Arc::new(song), 48_000);

// オーディオコールバックの中で、出力バッファを渡して埋めてもらう
let mut buf = vec![[0.0f32; 2]; 512]; // [左, 右] のフレーム
player.render(&mut buf);
```

- `compile()` は「解析」と「展開」をまとめて行い、再生できる `Song` を返す。
- `Player::new()` のサンプルレートは、出力デバイスと同じ値にする。
- `render()` に渡したバッファは毎回すべて上書きされる。曲が終わった後や一時停止中は 0.0 で埋まる。
