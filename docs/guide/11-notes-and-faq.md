# 注意点とよくある質問

## 注意点と制限

- **文法はまだ 0.x**。1.0 までは互換性のない変更がありうる。変更は [CHANGELOG.md](../../CHANGELOG.md) に記録する。
- エフェクトは音量エンベロープ（[音量エンベロープ](04-mml.md#音量エンベロープ)）と、ビブラート・デチューン・アルペジオ・ポルタメント（[音程エフェクト（ビブラート・デチューン・アルペジオ・ポルタメント）](04-mml.md#音程エフェクトビブラートデチューンアルペジオポルタメント)）が使える。移調 `k` と相対音量 `v+` `v-` は spec.md 3.11。AY / YM では高音域ほど音程の刻みが粗い。
- `pikopiko play` と `Output` は既定のデバイスを使う。バッファの大きさは選べる（[スマートフォン・Bevy で使う](03-playback.md#スマートフォンbevy-で使う)）が、デバイスとサンプルレートはまだ選べない。
- **内蔵音源の各トラックは単音**。和音は複数のトラックで書く。1 トラックで和音 `'c e g'4` を書けるのは、同時発音数（`polyphony`）が 2 以上の音源だけ（spec.md 3.10。拡張音源 `va` は 8 音）。
- **方言は書き方のゆるさだけを切り替える**。MCK やサクラなど既存方言の完全な読み込みはできない（独自の構文はエラーになる）。
- AY-3-8912 / YM2149 の音量表は実測値に基づく近似。
- テンポは曲全体で1つ。どのトラックの `t` も全体に効く。
- 展開後のイベント数は 100 万個まで（超えると E0404）。
- 音を切り替える瞬間や、音量エンベロープの段が大きく変わる瞬間に、小さなプチノイズが出ることがある（音量を段で切り替えるため。実機と同じ）。

## Rust の API の決まり

ライブラリとして使うときの、型の作り方と読み方の決まり。音源や記法を足しても使う側のコードが壊れないよう、公開している型の多くは項目や種類を後から足せる形（Rust の `#[non_exhaustive]`）にしてある。そのため、クレートの外では次のように書く。

- **設定の型は `Default::default()` から `with_項目(値)` でつなぐ**。構造体リテラル（`CompileOptions { … }`）や `..Default::default()` は使えない。対象は `CompileOptions`・`PlayOptions`・`ClipOptions`・`SwitchOptions`・`OutputOptions`・`FormatOptions`・`CompleteOptions`・`Dialect`・`VoiceParams`・`Character`・`PikoSoundSettings`、ビジュアライザーの `Config` などで、項目と同じ名前の `with_…` がある。作った後に項目を直接書き換えてもよい（`let mut o = CompileOptions::default(); o.include = Some(&files);`）。

  ```rust
  let opts = CompileOptions::default()
      .with_synths(pikopiko::synth::ALL)
      .with_include(Some(&files));
  ```

- **チップの音源の設定は `new()`（または `AyConfig::ay()`・`ym()`）から `with_…` でつなぐ**。`const fn` なので、マイコンの `const`・`static` に書ける（`BuzzerConfig::new().with_slot_ms(20)`、`Fm4Config::new().with_clock_hz(4_000_000)`）。
- **既定の値のない型は `new` で作る**：`SampleAsset::new`・`HoverContext::new`・`UserLibrary::new`・`UserKind::new`・`Catalog::new`・`HttpOptions::new` など。
- **独自の音源の説明は `SynthSpec::new(名前, トラック数, create)` から `with_…` でつなぐ**（[独自の音源（Synth）を足す](05-synths.md#独自の音源synthを足す)）。音色・パラメータなどの部品も `ToneInfo::new`・`ParamInfo::new`・`SynthPreset::new`・`Knob::new`・`ToneFile::new` で作る。どれも `const fn`。既存の音源を土台にするときは `pikopiko::synth::BASIC.with_name("mine")` のようにつなぐ。
- **列挙型を `match` するときは `_` の腕を書く**。`EventKind`・`Notice`・`Command`・`SeqNotice`・`TokenKind`・構文木の `Node`、誤りの型（`DecodeError`・`MixerError` など）は、後の版で種類が増えることがある。
- **結果・報告の型は読むだけ**（`SongInfo`・`CheckReport`・`Diagnostic`・`SongMeta`・ビジュアライザーの `Frame` など）。テストで比べるときは、構造体リテラルを作らずに項目ごとに比べる。ビジュアライザーの結果の型は、描画を試すために `Default::default().with_…` で作れる。
- **誤りの文は表示の言語で出せる**：誤りの型はどれも `pikopiko::text::Localized` を持ち、`InLang(&e, "ja")` で日本語、`Display` で英語の文になる。

## 0.2 からの移行

0.3 で書き方が変わったところ。

| 0.2 の書き方 | 0.3 の書き方 |
| --- | --- |
| `CompileOptions { synths: &s, ..Default::default() }` | `CompileOptions::default().with_synths(&s)`（ほかの設定の型も同じ） |
| `Dialect { name: "mine", ..Dialect::PIKOPIKO }` | `Dialect::PIKOPIKO.with_name("mine")` |
| `SynthSpec { name: "mine", max_tracks: 4, create, … }` | `SynthSpec::new("mine", 4, create).with_…` |
| `SynthSpec { name: "poly", polyphony: 8, ..BASIC }` | `BASIC.with_name("poly").with_polyphony(8)` |
| `ToneInfo { id: 0 }`・`ParamInfo { name, min, max, default, scope }` | `ToneInfo::new(0)`・`ParamInfo::new(name, min, max, default)`（音源全体に効くなら `.with_scope(Scope::Synth)`） |
| `Catalog { lang: "en", entries: &[…] }` | `Catalog::new("en", &[…])`（キーの順に並べる。順でないとコンパイルで止まる） |
| `AyConfig { variant, clock_hz, pan }`・`BuzzerConfig { slot_ms: 20 }` | `AyConfig::ay().with_clock_hz(…).with_pan(…)`・`BuzzerConfig::new().with_slot_ms(20)` |
| `HoverContext { lang, synths, text }` | `HoverContext::new(lang, synths, text)` |
| `HttpOptions { addr, token, allowed_hosts, max_concurrency }` | `HttpOptions::new(addr, max_concurrency).with_token(token).with_allowed_hosts(hosts)` |
| `song.synth` | `song.primary_synth()`（曲が音源を組み合わせるときは `song.synths`・`song.track_synths`） |
| `match` で全部の種類を書く | 最後に `_ => …` を足す |

ほかの変更は [CHANGELOG.md](../../CHANGELOG.md) の 0.3.0 の節（「Breaking」の項目）。

## よくある質問

**Q. 大文字で `C D E` と書いたらエラーになった。**
A. コマンドは小文字だけ。大文字は行頭のトラック名に使う。

**Q. `c 4` がエラーになる。**
A. 音長などの数値は空白なしでくっつける（`c4`）。

**Q. `#` でシャープを書きたい。**
A. `+` を使う。書き方を1つにするため `#` は使えない。

**Q. `^` と `&` の違いは？**
A. `c4^8` は長さを足す（高さは書かない）。`c4&e4` は次の音符とつなぐ（違う高さならレガート）。

**Q. render() を呼ぶたびに何フレーム進む？**
A. 渡したバッファの長さ分。`Player` が内部の時間を進めるので、呼び出し側はバッファを渡すだけでよい。

**Q. ゲームのフレームレートが落ちると音がずれる？**
A. ずれない。時間はサンプル数だけで進む。
