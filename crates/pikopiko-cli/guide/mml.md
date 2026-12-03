# MML の表現（エンベロープ・エフェクト・指令・ショット・方言）

## 音量エンベロープ

音の鳴っている間に音量を変えられる。行頭の `@env 名前 = …` で定義し、トラックで `@env 名前` と書いて選ぶ（`~名前` の形は書けない。E0222）。どの音源でも使える。文法の詳細は [spec.md 3.7](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md#37-音量エンベロープ)。

```text
@env pluck = 15 12 9 6 3 0               ; 1フレーム（1/60 秒）ずつ下がって消える
@env pad   = 4 8 12 15 * 13 14           ; * から後ろを、音を離すまで繰り返す
@env soft  = 8 15 * 12 / 9:3 6:3 3:3     ; / から後ろは、音を離した後の余韻（値:フレーム数）
A t140 @env pluck v12 o5 l8 c d e f g4 r4
B @env soft o3 q6 l2 c e
```

| 書き方 | 意味 |
| --- | --- |
| `値` / `値:フレーム数` | 0〜15 の値を1フレーム / 指定フレーム数（1〜255）保つ |
| `*` | ここから `/`（なければ行末）までを、音を鳴らしている間くり返す |
| `/` | ここから後ろは、音を離した後の余韻。終わったら音が止まる |

- 鳴る音量は `v × 値 ÷ 15`。同じエンベロープを `v` で大小させて使い回せる。値 15 は `v` のまま。
- 時間はテンポによらず 1/60 秒単位（曲が `#frame 50` なら 1/50 秒、[フレームの長さ（50Hz の曲）](#フレームの長さ50hz-の曲)）。テンポ倍率（`Command::SetTempoScale`）を変えても形は変わらない。
- `@env 名前` はそのトラックの次の音から効く。外すには `@env flat = 15` のような平らなエンベロープを選ぶ。
- `&` でつないだ音では始め直さない。余韻の途中で次の音が来たら余韻は打ち切られる。
- 余韻は `q`（ゲート）で音を離した後と、休符の頭で聞こえる。`q8`（既定）で休符なしに音が続くと、余韻は次の音ですぐ打ち切られる。
- 曲の終わりでは余韻も止まる。効果音で余韻を聞かせたいときは、最後に休符を置く。
- AY / YM で `%env=1` にしたトラックは、ハードウェアエンベロープが優先される。

### 独自の音源で対応する

エンベロープは `Player`（と `Sequencer`）が段を進め、音量が変わるたびに `Synth::set_volume(ch, vel)`（`basic` 相当の `Voice` なら `Voice::set_volume(vel)`）を呼ぶ。独自の `Synth` や `Voice` では、鳴っている音の音量だけを変え、位相や高さはそのままにする（[トラックごとの音源（Voice）を差し替える](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/05-synths.md#トラックごとの音源voiceを差し替える)、[独自の音源を足す](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/05-synths.md#独自の音源synthを足す)）。余韻が終わったときは `note_off` が呼ばれる。

### よくある形

| 用途 | 例 |
| --- | --- |
| はじく音（ピアノ、ギター風） | `@env pluck = 15 13 11 9 8 7 6 5 4 3 2 1 0` |
| 打楽器（ノイズと組み合わせる） | `@env hat = 15 8 4 2 0` |
| ゆっくり立ち上がる伴奏 | `@env pad = 2 4 6 8 10 12 14 15` |
| トレモロ | `@env trem = 15:3 * 9:3 15:3` |
| 余韻のあるリード | `@env lead = 15 14 * 13 / 9:4 5:4 2:4` |

## 音程エフェクト（ビブラート・デチューン・アルペジオ・ポルタメント）

音程を揺らす・ずらす・滑らせる効果。文法の正本は [spec.md](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md) の 3.8 と 3.9。

```mml
@vib wobble = 12 55 30                 ; 12フレーム後から、5.5Hz、30セント
@detune wide = 0 -20 * 20 -20          ; セント値の並び
@arp maj = * 0:2 4:2 7:2               ; 半音値の並び（アルペジオ）
A @vib wobble @detune wide t120 o4 l8 c d e f
B {c g}2 {g >c}2                       ; ポルタメント
C @arp maj o4 c2 f2                    ; 1 音で和音に聞かせる
```

- **ビブラート** `@vib 名前 = 遅れ 速さ 深さ`：行頭で定義し、トラックの中で `@vib 名前` と選ぶ（外すのは `@vib off`）。次に鳴らす音から効く。省略記法 `mp 名前` / `mpof`。
- **デチューン** `@detune 名前 = セント値 …`：`@env` と同じ書き方（`値:フレーム数`、`*` の繰り返し、`/` の余韻）で、音程のずれを時間で変える。省略記法 `ep 名前` / `epof`。
- **アルペジオ** `@arp 名前 = 半音値 …`：`@env` と同じ書き方で、音の高さを半音単位で時間で動かす（-48〜48）。1 段の長さは `値:フレーム数` で決める（`* 0:2 4:2 7:2` なら 2 フレームずつド・ミ・ソを繰り返す）。単音の音源で和音らしく聞かせる定番の表現で、`12 7 3 0` のようにドラムの音程の落ち方にも使える。ppmck の `@EN` に当たり、省略記法 `en 名前` / `enof`。
- **音色のエンベロープ** `@duty 名前 = 値 …`：`@env` と同じ書き方で、音色番号（0〜15）をフレームごとに切り替える。パルス波のデューティ比を音色番号で選ぶ音源で、音ごとにパルス幅を動かして音色を変えるファミコンの定番の表現（`@duty p = 0:2 * 1:2 2:2`）。トラックでは `@duty p` と選び、`@duty off` で解除して最後に書いた音色（`@番号`）へ戻る。`pikopiko build` のバイナリにも入る（`Player` と同じ音で鳴る）。
- **ポルタメント** `{c e}4`：2つの音符を `{ }` で囲み、後ろの音長が全体の長さ。定義は要らない。鳴っている間に1つ目の音から2つ目の音へ直線的に滑り、着いたら保つ。間に `>` `<` を書けば、オクターブをまたげる（`{c >c}2`）。
- **和音** `'c e g'4`（spec.md 3.10）：音符を単引用符で囲み、後ろの音長が全体の長さ。中の `>` `<` は和音の後に残らない（ポルタメントとの違い）。同時発音数が 2 以上の音源だけで使える（内蔵音源は使えない）。ビブラート・デチューン・アルペジオは和音の全部の音に効く。
- ビブラート・デチューン・ポルタメント・アルペジオの 4つは足し合わさる。どれを使う曲も `Player`、`pikopiko build` のバイナリ、マイコン側の `Sequencer` で同じ音になる。
- 音程は 1 フレームごとに変わる。内蔵音源では段になり（昔の音楽ドライバーと同じ）、拡張音源 `va` は小さな変化を直線でつないでなめらかにする（[拡張音源 va](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#書き方)）。
- 制限：ポルタメントの時間はテンポ（どのトラックの `t` も含む）から展開のときに決まるので、再生中の `Command::SetTempoScale` には追従しない。`{ }` の直後に `&` は使えない。AY / YM は周期レジスタが整数なので、高音域では音程の刻みが粗い。AY / YM のノイズのみ（`@1`）には音の高さがないので、どれも効かない。`%env=1` でエンベロープを 20 Hz 以上で繰り返すバズ音（`%env_shape` が 8・10・12・14）も、音の高さはエンベロープで決まるので、ほとんど効かない（どちらも警告 W0106。spec.md 3.8）。
- 独自の `Synth` を作るときは、`Synth::set_pitch(ch, cents_q8)`（セント × 256 のずれ）を実装する。独自の `Voice`（[トラックごとの音源（Voice）を差し替える](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/05-synths.md#トラックごとの音源voiceを差し替える)）は `Voice::set_pitch` を実装して `supports_pitch()` で `true` を返す。実装していない音源で音程エフェクトを使う曲を `Player::with_voices()` に渡すと、警告 W0109 が返る（黙って効かなくなることはない）。

## 曲の情報・フレームの長さ・細かいゲート・定義の共有

### 曲の情報

曲名などは指令で書く（spec.md 6.1）。音には影響しない。

```text
#title Stage 1
#composer 名前
#copyright (c) 2026 名前
#comment 1 面の曲。
#comment ループ点から繰り返す。
A t150 l8 o4 c d e f * g a b >c
```

- 5 つ（`#title` `#composer` `#copyright` `#artist` `#comment`）。値は行末まで。`#comment` だけは何行でも書け、改行でつながる。
- ライブラリでは `song.meta`（`SongMeta`、それぞれ `Option<String>`）。`describe` の `meta`、CLI の `info`（`--json` では `meta`）、MCP の `describe_mml` にも出る。
- WAV に書き出すと `LIST`／`INFO` の区画に入る（曲名は `INAM`、アーティスト（なければ作曲者）は `IART`、著作権は `ICOP`、コメントは `ICMT`）。ライブラリでは `pikopiko::export::wav::encode_pcm16_with_meta(&samples, rate, &song.meta)`。
- イベント列バイナリ（[マイコン・Wasm で鳴らす（イベント列バイナリ）](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/08-embedded.md)）には入らない。ゲームで曲名を出すときは `Song` か MML から取る。

### フレームの長さ（50Hz の曲）

音量エンベロープ・ビブラートの遅れ・デチューン・アルペジオ・ポルタメントは、1 フレーム（既定 1/60 秒）ずつ進む。50Hz の機種（ZX Spectrum や PAL の機種）向けに書かれた曲は、先頭に `#frame 50` と書くと、その機種と同じ速さになる（spec.md 6.2）。

```text
#frame 50
#synth ay
@env pluck = 15 12 9 6 3 0
A t125 @env pluck l8 o4 c e g >c
```

- 値は 50 か 60。ビブラートの速さ（Hz）、テンポ、音長は変わらない。
- `Song::frame_hz` で分かる。ランタイム層では `EnvChannel::with_frame_hz` / `PitchChannel::with_frame_hz` で作る（`Player` と `Sequencer` は曲の値で作る）。
- イベント列バイナリのヘッダーの flags のビット 1 が立つ（`Sequencer::header().frame_hz`）。`#frame 60` の曲は `#frame` を書かない曲と同じバイト列。

### ゲートの切り詰め（`q%n`）

`q` は音長の割合（q/8）で音を短くする。音長によらず同じ時間だけ早く離したいときは `q%n` を使う（spec.md 3.14）。

```text
A t140 l8 q%30 c d e f g4 r4    ; どの音も終わりを 30 tick（64 分音符）早く離す
B q6 q%15 o3 c2 g2              ; まず q6 で縮め、そこから 15 tick 引く
```

- 単位は tick の音長（`c%120`）と同じで、全音符 = 1920。0〜1920。
- `q` と `q%n` は別々に覚えていて、両方効く。短くなりすぎるときは 1 tick 鳴らす。
- PMD・MUCOM88 などの「clock で切る `q`」に当たる。それらの曲を移すときは、clock を全音符 = 1920 の tick に直して `q%n` に書く。
- 展開のときに音を離す時刻が決まるだけなので、イベント列バイナリの形式は変わらない。

### 定義の共有（`#include`）

何曲も同じ音色やフレーズを使うときは、定義だけのファイルを作って `#include` で読み込む（spec.md 6.3）。

```text
; common.mml（定義だけを書く）
@env pluck = 15 12 9 6 3 0
$kick = @0 o2 c16

; stage1.mml
#include "common.mml"
A @env pluck l8 o4 c e g >c
B [$kick r8.]4
```

- CLI（`pikopiko check stage1.mml` など）は、曲のファイルのあるフォルダーから読む。標準入力・まだ保存していない曲は、今いるフォルダーから。読み込んだファイルの中の誤りは `common.mml:3:5` のように、そのファイルの位置で出る。
- MCP では、ファイルを読まない代わりに `includes` 引数で本文を渡す（[ツール](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/10-ai.md#ツール)）。
- ライブラリでは、読み込みの口を `CompileOptions` に渡す。

```rust
use pikopiko::compiler::include::{Files, Source, Sources};
use pikopiko::{compile_with, CompileOptions};

// ファイルから（曲のファイルのあるフォルダーを基準に）
let files = Files::beside("music/stage1.mml");
let opts = CompileOptions { include: Some(&files), ..Default::default() };

// ファイルを読まずに、名前と本文の組から
let lib = Sources::new([("common.mml", "$riff = c d e")]);
let opts = CompileOptions { include: Some(&lib), ..Default::default() };
let (song, diags) = compile_with("#include \"common.mml\"\nA $riff", &opts);

// ゲームが定義の文字列を持っているなら、前置きとして渡す（本文の前に読み込んだのと同じ）
let prelude = [Source { name: "common", text: "$riff = c d e" }];
let opts = CompileOptions { prelude: &prelude, ..Default::default() };
let (song, diags) = compile_with("A $riff", &opts);
```

- `#include "@va/bass"` のように `@` で始まる名前は、ファイルではなく音源の組み込みの音色集を読む（読み込みの口は要らない。[音色集](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#音色集include-va)）。
- 独自の読み込み（ゲームのアセット、ZIP の中など）は `pikopiko::compiler::include::Include` を実装する。`load(パス, 読み込む側の名前)` が、名前（2 回読み込んだか・循環の判定に使う）と本文を返す。
- 読み込んだ定義を使っていなくても警告は出ない。読み込まれる側に書けるのは定義と `#include` だけ。
- `Diagnostic::file` に読み込んだものの名前が入り、位置（`Span::source` が 1 以上）はそのテキストの中の行・列。曲の本文の位置は `Span::source` が 0（`Span::is_main`）。読み込んだマクロから生まれた音の位置も、読み込んだものの中を指す。

## ショット（ワンショットの層）

名前を付けた短い音（ショット）を定義しておき、どのトラックからでも `!名前` で重ねて鳴らせる。キックやスネアに厚みを足す、ライザーや決めの音を置く、サイドチェインの起点にする、といった使い方をする。曲の音源とは別の音源で作ってよい（チップチューンの曲に、拡張音源 `va` で作ったキックを重ねるなど）。文法の正本は [spec.md 3.16](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md#316-ショット)。

```text
#synth va
@shot kick duck = va @11 %decay=40 o1 g8          ; 808 のキック。鳴らすたびに va を沈める
@shot snap = sfx-hd @0 o4 c16                       ; sfx-hd のパッチ
@shot riser = va @4 %ftype=2 %cutoff=10 %cutoff=127,1 o4 c1   ; 1 小節で開くノイズ
A t150 @1 %duck=80 o4 l4 ['c e g'1]4
B o2 [r4 !kick r4 !kick,10 r4 r4 !snap]2 !riser
```

- 右辺は「音源の名前」と「その音源の 1 トラック分の MML」。今の文法（和音・`%名前=値,音長`・`@env`・マクロ）がそのまま使える。音源ごとの音色とパラメータは [音源](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/05-synths.md)・[拡張音源 va](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md)・[効果音音源](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/07-sfx.md)。
- `!名前` は時間を進めない。同じ位置の音符と同時に鳴る。`!名前,音量` で音量（0〜15）、省略するとトラックの `v`。
- 曲の音源が `va` のときは、ショットを `va` の全体の仕上げ（重低音・歪み・リミッター）の前に混ぜる。全体の音量（`%master`）とリバーブなどは通らない。上限まで鳴っている曲に重ねても割れない。ほかの音源では、音源の出力に足す。
- `duck` を付けたショットは、鳴らすたびに曲の音源へ知らせる。`va` は `%duck` を付けたトラックを、キックの音色と同じに沈める（ポンピング）。
- 中身は `Player` を作るとき（出力のサンプルレートが決まるとき）に一度だけ音にしておくので、鳴らす間は混ぜるだけで軽く、メモリも確保しない。中身の音源は pikopiko の音源（`synth::ALL`）から選ぶ。拡張音源を使うときは、その機能（`va`・`sfx-hd` など）を入れてコンパイルする（`pikopiko::synth::compile`、または `CompileOptions::synths` に `synth::ALL`）。
- 高さとパンは中身のまま。曲の音源のエフェクト（`va` のリバーブなど）は通らないので、響きが要るときは中身の側に付ける。トラックのミュート・ソロ、全体の音量、一時停止に従う。シーク・停止で止まり、ループでは止まらない。
- 同時に鳴るのは曲全体で 8 つまで（超えると一番古いものを 2ms で消す）。1 つの中身は 10 秒まで。
- 曲の長さは今までどおり音符で決まり、終わった後も鳴っているショットは最後まで鳴らす（事前レンダリングの長さにも入る）。
- イベント列バイナリにはできない（`EncodeError::Shot`）。`pikopiko info`・MCP の `describe_mml` にはショットの一覧（名前・音源・長さ・`duck`・鳴らす回数）が出る。

## 小節の確認（`@bar`）

MML は 1 拍の数え違いがあっても誤りにならず、そのトラックだけがずれたまま鳴る。長い曲を手で書くときや AI に書かせるときは、小節の頭に `@bar` を書いておくと、`check` がずれを見つけて、どれだけ短い・長いかを教えてくれる。音には影響しない。文法の正本は [spec.md 3.15](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md#315-マーカーと小節の確認)。

```text
$hook = o5 l16 [d d a d > c < d a d]2 @bar      ; フレーズの最後に @bar（1 小節のはず）
A t150 @mark intro [r1]8 @bar 9 @mark attack [$hook]16 @bar 25
B @mark intro l1 [d]8 @bar 9 @mark attack [c]16 @bar 25
```

- `@bar 9` は「ここが 9 小節目の頭」、`@bar` は「ここがどこかの小節の頭」。小節は曲の頭から 1 で数え、長さは `#meter`（既定 4/4）で決まる。
- ずれていれば警告 W0113。今の位置（何小節目の何拍目）と、手前が何の長さだけ短い・長いかを休符の書き方で示す（例：「`@bar 2` が 2 小節目の頭より `r4` の長さだけ前にある（今は 1 小節目 4 拍目）。手前のどこかが `r4` の長さだけ短い」）。
- 1 か所ずれると後の区間の頭もずれ続けるが、知らせるのはトラックごとに最初の 1 つだけ（それを直せば後のものも消える）。
- ループ `[ ]` とマクロの中にも書ける。メッセージにはトラックの名前が入る（マクロの中の `@bar` は、使ったトラックごとに知らせる）。フレーズのマクロの最後に `@bar` を書くと、フレーズの長さの数え違いが、そのフレーズを使ったところで分かる。何度も通る場所では番号なしの `@bar` を使う（番号つきは 1 か所でしか合わない）。
- 区間の頭をトラックどうしでそろえたいときは、同じ名前の `@mark` を各トラックの同じ位置に書く。位置がずれていれば E0418 になり、どのトラックがどれだけずれているかが出る（ゲームから移動に使うマーカーにもなる）。

## スウィング（`#swing`・`@swing`）

8 分音符や 16 分音符を 3 連符で手書きしなくても、1 行で拍の裏を後ろへずらして跳ねさせられる。lofi・ジャズ・シャッフルのような跳ねるノリに使う。文法の正本は [spec.md 3.17](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md#317-スウィング)。

```mml
#swing 8 62
A t90 l8 o4 c e g e c e g e
B t90 @swing off l8 o3 c4 g4 c4 g4
```

- `#swing 8 62`：曲全体に、8 分音符を 2 つ 1 組にして前の音が組の 62% を占めるようにずらす（50 は変えない、66 付近が 3 連符の 2:1、58〜62 が控えめな跳ね）。16 分音符なら `#swing 16 58` のように粒度を 16 にする。
- トラックの中の `@swing off` でそのトラックだけまっすぐに戻し、`@swing 8 58` で別の割合に変えられる。ハイハットだけ跳ねさせる・ベースだけまっすぐにする、といった使い分けに使う。
- 拍・小節・`@bar`・曲の長さは変わらない。3 連符で手書きした音には重ねてかけない（二重に跳ねる）。

## ロール（`音長:分割,目標`）

ティンパニやスネアのロール、弦のトレモロ、チップチューンの連打を、短い音符を並べずに 1 つの音符で書ける。文法の正本は [spec.md 3.19](https://github.com/lovelygenerator/pikopiko/blob/main/docs/spec.md#319-ロール)。

```mml
A t120 o2 v5 e1:32,14 e4 r2.
B t120 o4 v10 c2:16 r2
```

- `e1:32`：全音符の長さを 32 分音符で打ち続ける（`e32` を 32 個並べたのと同じ）。和音も `'d a'1:32` で同じように打てる。
- `,14` を付けると、今の `v` から 14 へ打つたびに音量を上げる（クレッシェンド）。小さい値ならディミヌエンド。ロールの後の `v` は目標の値になる。
- 音長を分割で割り切れないと E0233（`c4:6` など）。翻訳のときに音符へ展開するので、どの音源でも鳴り、バイナリにもそのまま入る。
- `va` では、`%expr=30 %expr=100,1 e1:32` のように表情の変化と組み合わせると、`v` の 16 段より滑らかに強弱を付けられる。

## 方言（解析モード）

既定の方言 `pikopiko` は厳密で、書き方が1つに決まっている（大文字のコマンド、`#` のシャープ、`c 4` のような空白はエラー）。ほかのツール向けに書かれたゆるいMMLを読むときは、方言を切り替える。

| 方言 | 内容 |
| --- | --- |
| `pikopiko` | 既定。厳密 |
| `classic` | 大文字のコマンド、`#` のシャープ、コマンドと数値の間の空白、ループ回数の省略（2回）を許す。曲の情報（`#TITLE` など）は大文字でも読み、知らない指令（`#PROGRAMER` など）は警告にして読み飛ばす |
| `classic-reversed` | `classic` の `>` と `<` を逆にしたもの（`<` でオクターブが上がる） |

どちらの方言でも、行頭の大文字の並び + 空白はトラック名になる。

### 曲の中で指定する

```text
#dialect classic
A T150 O4 L8 C# D E [F G]
```

### ライブラリから指定する

```rust
use pikopiko::{compile_with, CompileOptions, Dialect};

let opts = CompileOptions { dialect: Dialect::CLASSIC, ..CompileOptions::default() };
let (song, diags) = compile_with(src, &opts);
```

曲の中に `#dialect` があれば、そちらが優先される。

### 独自の方言を作る

`Dialect` のフィールドを組み合わせる。

```rust
let mine = pikopiko::Dialect {
    name: "mine",
    hash_sharp: true,           // # だけ許す
    ..pikopiko::Dialect::PIKOPIKO
};
```

| フィールド | 内容 |
| --- | --- |
| `case_insensitive` | 大文字のコマンドを小文字と同じに扱う |
| `hash_sharp` | `#` をシャープとして受け付ける |
| `spaced_args` | コマンドと数値の間の空白を許す |
| `octave_reversed` | `>` と `<` の向きを入れ替える |
| `default_loop_count` | `[ ]` の回数を省いたときの回数（`None` なら省略はエラー） |

独自の方言は API からだけ使える（`#dialect` で選べるのは内蔵の方言）。
