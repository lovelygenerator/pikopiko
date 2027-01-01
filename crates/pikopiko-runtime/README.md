# pikopiko-runtime

[![crates.io](https://img.shields.io/crates/v/pikopiko-runtime.svg)](https://crates.io/crates/pikopiko-runtime)
[![docs.rs](https://img.shields.io/docsrs/pikopiko-runtime)](https://docs.rs/pikopiko-runtime)
[![License](https://img.shields.io/crates/l/pikopiko-runtime.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.85%2B-orange.svg)](https://www.rust-lang.org)

> **English**: A `no_std`, heap-free runtime for pikopiko: the synth trait, a player for compiled event streams a rack that combines several synths, and built-in synths (AY-3-8912 / YM2149, buzzer, SN76489, 2A03, SCC, Game Boy, 4-op FM, 8-bit PCM, sfx), for microcontrollers and Wasm.

pikopiko のランタイム層。`#![no_std]` でヒープも使わない。PC で [`pikopiko`](https://crates.io/crates/pikopiko) が変換したイベント列バイナリを、マイコンや Wasm の上で鳴らす部品（`Synth` トレイト、`binary::Sequencer`、効果音の割り込み `interrupt::Interrupt`、複数の音源を 1 曲で組み合わせる `rack::Rack`、音量エンベロープ、音程エフェクト）と、マイコンでも動く音源を持つ。PC の `pikopiko` の再生も同じ部品の上で動く。

| 機能 | 中身 |
| --- | --- |
| `ay`（既定） | `synth::ay`：AY-3-8912 / YM2149 |
| `buzzer`（既定） | `synth::buzzer`：圧電ブザー（PWM で鳴らす周波数とデューティ比を出す） |
| `sn76489` | `synth::sn76489`：TI SN76489（SMS・メガドライブ・ゲームギアなどの PSG） |
| `apu2a03` | `synth::apu2a03`：ファミコンの 2A03（パルス 2・三角波・ノイズ） |
| `scc` | `synth::scc`：コナミ SCC（32 バイトの波形メモリ 5 チャンネル） |
| `dmg` | `synth::dmg`：ゲームボーイ（パルス 2・波形メモリ・ノイズ） |
| `fm4` | `synth::fm4`：16 ビット機向けの 4 オペレーター FM 音源（架空のチップ、整数だけ） |
| `pcm` | `synth::pcm`：録音を鳴らす 8 ビットの PCM 音源（4 チャンネル、ADPCM も読める） |
| `sfx` | `synth::sfx`：効果音音源 `sfx` の合成エンジン（整数だけ）と、イベント列バイナリを鳴らす音源 `SfxSynth`（1 トラックあたり約 4.6KB） |
| `alloc` | `Vec`・`String` を返す便利な関数 |
| `libm` | `kit::m`（決定的な数学関数）、`kit::dsp::Svf`（状態変数フィルター）、`output`（出力の EQ：実機の出力回路の再現・機器ごとの帯域の補正） |

```toml
[dependencies]
pikopiko-runtime = "0.4"
```

## ドキュメント

- [取扱説明書 マイコン・Wasm で鳴らす](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/08-embedded.md)
- [イベント列バイナリの形式](https://github.com/lovelygenerator/pikopiko/blob/main/docs/binary-format.md)
- [Event-sequence binary format (English)](https://github.com/lovelygenerator/pikopiko/blob/main/docs/en/binary-format.md)
- [API リファレンス（docs.rs）](https://docs.rs/pikopiko-runtime)
- [リポジトリ](https://github.com/lovelygenerator/pikopiko)

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（`LICENSE-MIT`、`LICENSE-APACHE`）。
