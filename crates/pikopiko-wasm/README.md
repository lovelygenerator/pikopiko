# pikopiko-wasm

[![crates.io](https://img.shields.io/crates/v/pikopiko-wasm.svg)](https://crates.io/crates/pikopiko-wasm)
[![docs.rs](https://img.shields.io/docsrs/pikopiko-wasm)](https://docs.rs/pikopiko-wasm)
[![License](https://img.shields.io/crates/l/pikopiko-wasm.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.85%2B-orange.svg)](https://www.rust-lang.org)

pikopiko の MML を JavaScript（WebAssembly）から使うための `wasm-bindgen` の層。MML の翻訳（診断つき）と、
AudioWorklet で鳴らすための 128 フレームずつの描き出しを JS に出す。

```js
import init, { compile } from "./pkg/pikopiko_wasm.js";
await init();
const out = compile("A t120 o4 l4 c d e f", '{"lang":"ja"}');
const report = JSON.parse(out.diagnostics);   // CLI の `check --json` と同じ形
if (out.ok) {
  const player = out.takeSong().createPlayer(sampleRate);
  player.render(left, right);                  // Float32Array を埋める
  player.command("seek", 0, 0);
}
```

- `compile(src, options)`：`options` は JSON（`dialect`・`lang`・`includes`（名前 → 本文）。すべて省ける）。
- `notes(src, options)`・`editNote(src, op, options)`：ピアノロール向けの音符の一覧（JSON）と、音符 1 つの書き換え（新しいテキストを返す。後ろをずらさない）。`op` は `{"op":"length","span":…,"ticks":…}`・`{"op":"delete","span":…}`・`{"op":"pitch","span":…,"key":64}`（高さだけ）・`{"op":"insert","track":"A","tick":…,"key":60,"ticks":…}`。書き換えられない音符（繰り返し・マクロの中など）は理由の文の例外。
- `tokens(src)`・`timbres(src, options)`・`setTimbreParams(src, target, changes, options)`：色付けの字句（JSON）、音色の置き場所と今の音色（JSON）、置き場所（`{"track":"A"}`・`{"macro":"jump"}`）の `%名前=値` の書き換え（`changes` は `{"freq":70}`。本文の他の行とマクロはそのまま）。
- `Song`：`createPlayer(sampleRate)`・`info()`・`encodeBinary(lang)`。
- `Player`：`render(left, right)`・`command(name, a, b)`・`notify(names)`・`pollNotice()`・`position`・`isFinished`。
- `sequencer(bytes, sampleRate, synth, lang)`：翻訳を持ち込まず、イベント列バイナリ（`encodeBinary`・CLI の `build`）だけを鳴らす再生役 `Sequencer`。
  `synth` は音源の名前（空ならバイナリのヘッダーの番号で選ぶ）。`render`・`command`・`notify`・`pollNotice`・`position`・`isFinished` は `Player` と同じ（効果音の割り込みはない）。トラックは 26 まで。
- 組み立て：`wasm-pack build crates/pikopiko-wasm --target web`（`wasm32-unknown-unknown` が要る）。
  音源は機能で選ぶ（既定は内蔵の `basic`・`ay`・`buzzer`、`va`・`sfx`・`sfx-hd` と各チップ）。使わない音源は
  `--no-default-features --features fm4,sfx` のように外せる（`#synth` のない曲は、`basic` がなければ一覧の先頭の音源で鳴る）。
- `js/pikopiko-worklet.js`：AudioWorklet の中で翻訳して鳴らす例（Chrome・Firefox・Safari の WebKit で音が出ることを確かめた）。
  worklet では動的な `import()`・`fetch`・`TextDecoder` が使えないので、glue は静的に `import` し、その前に
  `js/pikopiko-text-shim.js`（`TextDecoder`・`TextEncoder` の小さな代わり）を読む。
  自分の wasm にミキサーを組み込んで worklet へ音を渡す形は、取扱説明書の「自分の wasm から AudioWorklet で鳴らす」。

`wasm-bindgen` が作るコードのため、このクレートだけ `unsafe` の検査を外している（自分では書かない）。
中身の判断は `src/core.rs` にあり、ホストの `cargo test` で試験できる。
