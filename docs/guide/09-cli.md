# CLI

```sh
cargo install pikopiko-cli   # Rust 1.89 以上。pikopiko と pikopiko-mcp が入る
```

| コマンド | 内容 |
| --- | --- |
| `pikopiko check song.mml [--json] [--peak]` | 文法を検査する。`--peak` では曲を書き出し、音割れしている（しそうな）区間も警告する（W0124。区間の最大値が -0.3dB を超えたら。書き出す分だけ時間がかかる） |
| `pikopiko info song.mml [--json]` | 演奏時間、推定した調、トラックごとの音数・音域・音色。`--json` では、拍ごとに推定した和音 `chords` と 1 小節ごとの盛り上がり `energy`（0〜100）も出す |
| `pikopiko render song.mml -o out.wav [--rate 44100] [--loops N] [--eq EQ]` | 16bit ステレオ WAV に書き出す。`--loops` でループ点へ N 回戻った分まで、`--eq` で書き出す前に出力の EQ をかける（下の表）。`--fade SECS`（0.1〜60）で終わりをフェードアウト、`--lufs LUFS`（-40〜-5）で書き出す音の統合ラウドネス（BS.1770、ゲートつき）を測って目標に合わせるゲインをかける（曲ごとの音量をそろえる。リミッターではないので、最大値が -1 dBFS を超えるときは目標まで上げずに知らせる。ステムにも同じゲイン）、`--stems DIR` でトラックごとの WAV（`曲名_トラック.wav`）も書く。ステムもマスターのエフェクトを通すので、足し合わせても全体とは一致しない（MCP の `render_mml` の `stems` も同じ作り方・同じ名前の付け方。[生成AIと組み合わせる](10-ai.md)）。`--report` で曲を区間（`@mark` ごと、なければ 8 小節ごと）に分けた音量（`Loud dB`）・最大値・低域と高域の割合・広がりの表と、区間どうしの音量差などの注意を出す（`--json` で JSON）。書き出した音（EQ・フェード・`--lufs` の後）を測る。トラックが複数あるときは、トラックごとにそのトラックだけを鳴らして測った表（`RMS dB`・音量・最大値・帯域・広がり。`--stems` と同じ鳴らし方）も出し、トラック間の釣り合い（`%gain` を直す手がかり）を見られる（JSON は `tracks`。`%gain` は書き換えない）。最後に、曲全体の仕上がり（ラウドネス・最大値・広がり・区間どうしの音量差）と、強弱が全部同じトラック・鳴り続ける細い音などの聴いて確かめる所を出す（JSON は `mix`。[曲を仕上げる](13-finishing.md)）。バスへ送ったトラックのステムは送り先のエフェクトも通した音、バスのステムは送ってくるトラックをまとめた音。`-o` の名前が `.vgm`・`.vgz` なら WAV ではなく VGM（[VGM](#vgm)）に書く |
| `pikopiko fmt song.mml [--write] [--check] [--width N] [--normalize]` | 空白と空行を整え、`--normalize` で省略記法 `mp`・`ep`・`en`（と解除）を `@vib`・`@detune`・`@arp` の形にそろえ、長いトラック行（既定 100 文字）を折り返す。曲の音は変わらない（整形後の曲が同じか確かめる）。既定は標準出力、`--write` で上書き、`--check` は整形が要れば終了コード 1。誤りのある曲は整形しない |
| `pikopiko transpose song.mml --by N [--tracks A,B] [--write]` | 音符を `N` 半音（-48〜48、負は下げる）移調する。音名は `+` の形で書き直し、オクターブをまたぐ音は `>` `<` で囲む（音長は変えない）。`--tracks` がなければ全トラックとマクロの定義を、あればそのトラックだけを移調し（マクロの定義は変えず、トラックの中のマクロの呼び出しは位置を警告する）、曲にないトラック名は誤り。既定は標準出力に出し、`--write` でファイルを上書きする。音域の外に出る音があれば移調しない |
| `pikopiko play song.mml --watch [--watch-interval MS]` | `play` の続き：ファイルと `#include`・`#sample` したファイルを見張り（既定 250ms）、保存すると読み込み直して位置を保って鳴らし直す。誤りがあれば診断を出して前の版を鳴らし続ける。標準入力では使えない（Ctrl-C で止める） |
| `pikopiko spec` | 文法仕様（spec.md）を出す |
| `pikopiko synths [--json]` | 使える音源と、その音色・パラメータ・オプション・プリセット・大まかなつまみ・音色集の音色 |
| `pikopiko library [@va/bass] [--instrument piano] [--json]` | 組み込みの音色集の音色を、読み込みの行（`#include "@va/bass"`）と一緒に出す。`@va` や `@va/bass` で絞る。`--instrument` で 1 つの楽器のバリエーションだけを出す（[音色集](06-va.md#音色集include-va)） |
| `library --check <フォルダー>` | 自作の音色集のフォルダーを検査する（名前の重なり・解析の誤り・説明・目安・似すぎ。誤りがあれば終了コード 1）（[自作の音色集](06-va.md#自作の音色集tones)） |
| `--tones <フォルダー>`（`check` `render` `play` `library` などの共通。複数可。環境変数 `PIKOPIKO_TONES`） | 自作の音色集のフォルダーを足し、`#include "@名前/種類"` で読めるようにする（[自作の音色集](06-va.md#自作の音色集tones)） |
| `--synth-def <ファイル>`（どのサブコマンドにも付けられる。複数可。環境変数 `PIKOPIKO_SYNTHS`） | 定義ファイル（TOML）の派生音源を足し、`#synth 名前` で使えるようにする。土台の音源のチャンネル数・音色・パラメータの範囲を絞った型紙で、音は土台と同じ（[定義ファイルの音源](06-va.md#定義ファイルの音源synth-def)） |
| `pikopiko dx7 パッチ.syx [--list] [--voice N] [--name 名前]` | Yamaha DX7 のパッチ（SysEx）を `va` の `@15` の音色（マクロの行）にする。近似の取り込みで、音量は `tone` で測って直す（[6 va](06-va.md)） |
| `pikopiko tone pad timbre.txt [--synth va] [-o out.wav] [--alias] [--track D] [--octave 1] [--ref ref.wav] [--json]` | 1 つの音色を種類ごとの試聴フレーズで鳴らして測り、目安から外れた項目と、目安の音量にそろえる `%gain` の値を出す（`%gain` のない音源では出さない）。時間の動き・クリックも出し、`--alias` で折り返し雑音も測る。`--track` で鳴らすトラック（既定は A。チップの音源のノイズは D）、`--octave` で試聴フレーズの高さ（-4〜4）を選べる（音色集の音色を名前だけで測るときは、その音色のトラックと高さ）。`--ref` で参照音（WAV）と比べる（`--ref-from`・`--ref-to`・`--ref-release`・`--ref-note`）。ファイルには音色の前に定義の行を置け、音色集の音色は `$名前` だけでよい。`-o` で測るために鳴らした音も書き出す（`.mp3` なら MP3。[音色を数値で測る](06-va.md#音色を数値で測る)） |
| `pikopiko build song.mml -o song.bin [--json] [--max-size 4k] [--inline hex\|base64\|rust]` | イベント列バイナリに変換し、大きさの内訳を出す。`--max-size` を超えたら終了コード 1。`--inline` でバイナリを文字列でも標準出力に出す（`rust` は `pub static SONG: [u8; N]`。`--json` では `inline` の欄に入る）（[マイコン・Wasm で鳴らす（イベント列バイナリ）](08-embedded.md)） |
| `pikopiko play song.mml [--track A] [--from 1:30] [--loop \| --loops N] [--buffer 256] [--device NAME] [--rate HZ]` | 既定のデバイス（`--device` でほかのデバイス。名前・識別子・名前の一部で選ぶ）で鳴らす。`--track` はそのトラックだけ、`--from` は開始位置（`90`、`1:30`、`1:30.5`）、`--loop` は Ctrl-C までループ、`--buffer` は出力のバッファの大きさ（フレーム数、[スマートフォン・Bevy で使う](03-playback.md#スマートフォンbevy-で使う)）、`--rate` は鳴らすサンプルレート（8000〜192000。既定はデバイスのレート） |
| `pikopiko play --list-devices` | 出力デバイスの一覧（既定のデバイスに `*`、既定のレートとチャンネル数、識別子）。曲は読まない |

`--eq` は、ゲームの再生側でかける出力の EQ（[出力の EQ](03-playback.md#出力の-eq)）と同じ補正を、書き出す前の音にかける。曲は変えずに、機器に合わせた補正の後の鳴り方を確かめるため。項目を `,` でつなぎ、書いた順にかける（合わせて 6 バンドまで）。

| 項目 | 意味 |
| --- | --- |
| `famicom` / `small-speaker` / `subsonic` | 用意した補正（ファミコンの出力回路 / 小さいスピーカーで鳴らない 150Hz より下を削る / 30Hz より下を削る） |
| `flat` | 補正なし（これ 1 つだけで使う） |
| `lowcut1:HZ` / `highcut1:HZ` | 1 次のハイパス・ローパス（1 オクターブで 6dB） |
| `lowcut:HZ[:Q]` / `highcut:HZ[:Q]` | 2 次のハイパス・ローパス（12dB。Q の既定 0.707） |
| `lowshelf:HZ:DB` / `highshelf:HZ:DB` | 低域・高域をまとめて増減 |
| `peak:HZ:DB[:Q]` | `HZ` を中心に山か谷（Q の既定 1） |

### VGM

`pikopiko render song.mml -o song.vgm` は、`ay-3-8912`・`ym2149` の曲を VGM（チップのレジスタの書き込みと待ち時間の記録）にする。実機に近いエミュレーターやプレイヤーで聴くとき、ほかのツールへ渡すときに使う。

- 曲のループ点（`*`）は VGM のループになる。曲の情報（`#title`・`#composer`・`#artist`・`#comment`）は GD3 タグに入る（`#copyright` は注釈に足す）。
- `.vgz` の名前（または `--vgm-gzip`）なら gzip で圧縮する。
- ステレオの振り分け（`pan`）と曲の音量は入らない（レジスタではないため）。`basic`・`buzzer`・`va` など、レジスタを持たない音源の曲はエラー。効果音の割り込みは入らない。
- MCP の `render_mml` も、引数 `format` に `vgm`・`vgz` を渡すと同じ VGM を書く（サーバーのフォルダーに書き、`render` に `path`・`bytes`・`format`・`duration_secs` を返す。音は作らないので `stats`・`sections` はなく、`sample_rate`・`loops`・`eq`・`fade`・`lufs`・`include_audio` は使わない。`stems` とは一緒に使えない）。
- ライブラリでは `pikopiko::export::vgm::encode_vgm`（`vgm` 機能）。CLI の既定のビルドには入っている。

例：`pikopiko render song.mml -o phone.wav --eq small-speaker`、`--eq subsonic,highshelf:8000:-3`。範囲の外の数はライブラリと同じく範囲に収める。読めない項目やバンドが多すぎるときは終了コード 2。

- ファイル名に `-` を指定すると標準入力から読む。
- 拡張音源 `va`（[拡張音源 va（バーチャルアナログ）](06-va.md)）と効果音音源 `sfx`（[効果音音源 sfx（レトロ系）](07-sfx.md#効果音音源-sfxレトロ系)）・`sfx-hd`（[効果音音源 sfx-hd（現代系）](07-sfx.md#効果音音源-sfx-hd現代系)）は、既定のビルドで使える（それぞれ `va`・`sfx`・`sfx-hd` 機能。既定で入る）。試聴の音の MP3（`tone -o x.mp3`・MCP の `measure_tone` の `format`）は `mp3` 機能（既定で入る）。外したいときは `--no-default-features --features audio` に要るものだけを足す（例：`--features audio,sfx`）。
- `--dialect <名前>` で既定の方言を指定できる（`check`、`info`、`render`、`build`、`play`）。曲の中の `#dialect` が優先される。
- オプションは、上の表でそのコマンドに書いたものだけを使える（ほかのコマンドのオプションを付けると使い方の誤り）。`render` と `build` の `-o`（`--output`）は必須。
- `pikopiko --help` で全体の、`pikopiko <コマンド> --help`（または `pikopiko help <コマンド>`）でそのコマンドの使い方を表示の言語で出す。`--version`（`-V`）で版を出す。
- `--lang <言語>`（`en`・`ja`）で表示の言語を選べる。どのコマンドでも、引数のどこに書いてもよい（`--lang=en` の形も可）。
- 曲の `#include "…"` は、曲のファイルのあるフォルダーから読む（標準入力 `-` なら今いるフォルダーから。22.4）。
- 終了コード: 0 = 成功、1 = MMLにエラーがある、2 = 使い方や入出力の誤り。
- **表示の言語**：英語と日本語。オプション `--lang`、環境変数 `PIKOPIKO_LANG`（`ja`、`en`、`ja-JP` など）、環境変数 `LC_ALL`・`LC_MESSAGES`・`LANG`（`ja_JP.UTF-8` など）、OS の言語設定の順で決め、対応する言語がなければ英語になる。ただし `--lang` に対応しない言語を書いたときは使い方の誤り（終了コード 2）になる。使い方（`--help`）と使い方の誤り（知らないオプション、必須の引数が無いなど）の文も表示の言語で出る（使い方の行の `[OPTIONS]` などの記号は英語のまま）。診断のメッセージは、具体的な値（範囲外の値、範囲、名前など）を含めてその言語で出し、修正候補も出す。`spec` の出力も言語に合わせる（日本語なら `docs/spec.md`、ほかの言語では英語版 `docs/en/spec.md`）。`synths` の音源・音色・パラメータ・プリセットの説明も言語に合わせる。`--json` の出力も、`message` と音源の説明は表示の言語の文になる（JSON のキーの名前と順序、修正候補は言語によらない。診断には、言語によらない `key`（メッセージの種類）と `args`（メッセージに入る値）も入るので、プログラムで扱うときはこちらを使う）。

`check` の表示例:

```text
error[E0104]: シャープは `+` で書く（`#` は使えない）
  --> song.mml:1:15
   | A t140 @1 l8 c#de
   |               ^
   = 修正候補: +
```

英語の表示（`--lang en` か `PIKOPIKO_LANG=en`）:

```text
error[E0104]: Write sharps with `+` (`#` is not allowed)
  --> song.mml:1:15
   | A t140 @1 l8 c#de
   |               ^
   = suggestion: +

1 error, 0 warnings
```

`check --json` の出力例:

```json
{
  "ok": false,
  "errors": 1,
  "warnings": 0,
  "diagnostics": [
    {
      "code": "E0104",
      "severity": "error",
      "span": { "line": 1, "col": 15, "len": 1 },
      "message": "シャープは `+` で書く（`#` は使えない）",
      "suggestion": "+",
      "key": "E0104-sharp"
    }
  ]
}
```

`key` はメッセージの種類（コードの後ろに種類を足した名前。例：`E0301-value`）、`args` はメッセージに入る値（値がないときは省く）。どちらも言語によらないので、別の言語でメッセージを組み立てるときに使える。例えば `A v99` の診断は次のようになる。

```json
{
  "code": "E0301",
  "severity": "error",
  "span": { "line": 1, "col": 3, "len": 3 },
  "message": "`v` の値 99 は範囲外（0〜15）",
  "suggestion": "v15",
  "key": "E0301-value",
  "args": { "cmd": "v", "value": 99, "min": 0, "max": 15 }
}
```

英語では `Value 99 of `v` is out of range (0–15)` になる。引数つきマクロの本文の診断には `call`（呼んだマクロの `name` と `span`）も付く。`args` の値は文字列か整数のほか、言葉を表す `{ "term": "term-volume", "text": "音量" }` の形がある（`term` は翻訳のキー、`text` は日本語）。
