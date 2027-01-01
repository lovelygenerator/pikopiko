# pikopiko-visualizer

[![crates.io](https://img.shields.io/crates/v/pikopiko-visualizer.svg)](https://crates.io/crates/pikopiko-visualizer)
[![docs.rs](https://img.shields.io/docsrs/pikopiko-visualizer)](https://docs.rs/pikopiko-visualizer)
[![License](https://img.shields.io/crates/l/pikopiko-visualizer.svg)](https://github.com/lovelygenerator/pikopiko#ライセンス)
[![MSRV](https://img.shields.io/badge/rustc-1.85%2B-orange.svg)](https://www.rust-lang.org)

> **English**: Audio visualizer math with no drawing and no UI dependencies: log-spaced spectrum bars, a bass pulse, level and loudness (LUFS) meters, the stereo field, beat and bar positions, and an oscilloscope trigger. You feed it a waveform and peaks, and draw the numbers it returns in your own style. With the `mixer` feature it can read the output of pikopiko's mixer directly.

オーディオビジュアライザーの**画面を持たない計算**。波形やピークを受け取り、描画する側がそのまま使える数値にする。図形・色・座標は持たないので、見た目は使うアプリが自由に決められる（円形、棒グラフ、ゲーム画面の演出など）。UI のライブラリにも依存しない。

| 部品 | 入力 | 出力 |
| --- | --- | --- |
| `dissonance`・`dissonance_levels`・`Tension` | 和音の構成音の音名の集合（または音名ごとの強さ） | 不協和度 0〜1（調は見ない）と、なめらかにした緊張度・解決の印 |
| `Energy` | 短期ラウドネス・音の急な変化・明るさ・低音の脈動 | 曲の盛り上がり 0〜1（数秒かけて上がり、もっとゆっくり下がる）。楽譜があるなら、先読みできる `pikopiko::composer::energy::energy_curve` も使える |
| `StereoSpectrum` | 左右の波形 | 左右別のバー `bars_left`・`bars_right` と、バーごとの左右の偏り `balance`（−1 左〜+1 右）。周波数ごとの定位を描く用 |
| `Analyzer` | 波形（`FFT_SIZE` サンプル、モノラル） | 周波数ごとのバー `Frame::bars` とピークの印 `Frame::peaks`、低音の脈動 `Frame::pulse`、低・中・高の帯域 `Frame::bands`、ビート `Frame::hits`・`Frame::onsets`（どれも 0〜1。`onsets` は叩いた瞬間だけ true）、音の明るさ `Frame::centroid`（スペクトルの重心）、音の急な変化 `Frame::flux`（スペクトルフラックス）、音名ごとの強さ `Frame::chroma`（12 個。0 = C） |
| `Meter` | 直近のピーク（左右） | 保持した値・クリップの印（`level_fraction` で dB の位置に） |
| `Stereo`・`measure_stereo`・`goniometer` | 左右の波形 | 位相の相関（−1〜+1）・左右の偏り・広がり、ゴニオメーター（リサージュ）の点 |
| `Loudness`・`rms_db` | 左右の波形（出た順に全部） | LUFS の瞬間（400ms）・短期（3 秒）・統合（ゲートつき、EBU R128）、RMS（dBFS） |
| `TrackBoard` | トラックごとの発音の状態（`TrackSample`） | 大きさ・音を鳴らした瞬間の光・音の高さ・前の音からの動き（`jump`）・和音の形（`chord_len`・`chord_pcs`）・音の終わりの印（`release`）・休みの長さ（`rest_secs`）（音を測った値ではなく、演奏の情報から読んだ値） |
| `BeatClock`・`BeatTracker` | 再生位置（tick）・1 拍の tick 数・1 小節の拍の数・マーカーの位置 | 小節・拍・拍と小節の中の位置・セクション（`BeatPosition`）と、拍・小節の頭・セクションの切り替わりの印（`BeatFrame`） |
| `Delay`・`FrameSnapshot` | 分析の結果と経過時間 | 出力デバイスの遅れの分だけ遅らせた値（映像を耳に合わせる） |
| `trigger_start` | 波形 | 止まって見える描き始めの位置（オシロスコープ） |

```toml
[dependencies]
pikopiko-visualizer = "0.4"
```

```rust
use pikopiko_visualizer::{Analyzer, Config, FFT_SIZE};

let mut analyzer = Analyzer::new(48_000, Config::default());

// 画面のフレームごとに：直近の波形と、前のフレームからの経過時間（秒）を渡す
let wave = vec![0.0f32; FFT_SIZE];
analyzer.update(&wave, 1.0 / 60.0);

let frame = analyzer.frame();
// frame.bars（低い音から順に 0〜1）と frame.pulse（低音で跳ねる 0〜1）を好きな形で描く。
// frame.peaks はバーの上に残る印、frame.onsets[0] はキックの瞬間だけ true（弾や光を 1 回だけ出す合図に）
assert_eq!(frame.bars.len(), Config::default().bars);
```

時間は呼び出し側が渡す（画面のフレームでも、固定間隔の書き出しでも使える）。FFT は自前の基数 2（実数の入力向けの形）で、外部のクレートは使わない。窓の長さは `Config::fft_size`（既定 2048、256〜8192）で変えられる。長いほど低音と音名が読みやすく、動きは遅れる。

バーには、高い音ほど小さく見えるのを補う持ち上げ（`Config::tilt_db_per_octave`、既定は 1kHz を基準に 1 オクターブごとに 3dB）がかかる。0 にすると持ち上げなし。

## 機能

- `mixer`（既定では入らない）：`pikopiko` の `MixerHandle`（`scope`・`scope_stereo`・`take_peak`・`read_since`・`track_activity`・`position`・`output_latency_secs`）を読んで `Analyzer`・`Meter`・`Stereo`・`Loudness`・`TrackBoard`・`BeatTracker`・`Delay` に渡す口 `pikopiko_visualizer::mixer`。本体のミキサーを使わないアプリは、波形とピークを自分で渡せる。

## ドキュメント

- [API リファレンス（docs.rs）](https://docs.rs/pikopiko-visualizer)
- [リポジトリ](https://github.com/lovelygenerator/pikopiko)

## ライセンス

MIT または Apache-2.0 のいずれかを選べる（`LICENSE-MIT`、`LICENSE-APACHE`）。
