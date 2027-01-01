# 生成AIと組み合わせる

pikopiko は、生成AIが「MMLを書く → 検査する → 直す」を自分で回せるように作っている。MCP（Model Context Protocol）に対応したクライアント（Claude Desktop など）からは、MCP サーバー `pikopiko-mcp`（[MCP サーバー（pikopiko-mcp）](#mcp-サーバーpikopiko-mcp)）を使うのが一番早い。MCP を使えない環境でも、CLI の `--json`（[MCP を使わないとき](#mcp-を使わないとき)）で同じことができる。

## MCP サーバー（pikopiko-mcp）

```sh
cargo install pikopiko-cli   # Rust 1.89 以上。CLI と同じクレートに入っている
```

MCP クライアントの設定に、実行ファイルを登録する（`claude_desktop_config.json` の例）。

```json
{
  "mcpServers": {
    "pikopiko": {
      "command": "pikopiko-mcp",
      "args": ["--out-dir", "/path/to/out"]
    }
  }
}
```

| オプション | 内容 |
| --- | --- |
| `--out-dir <DIR>` | `render_mml` が WAV を書くフォルダ（既定: 一時フォルダの `pikopiko-mcp`）。ここ以外には書かない |
| `--max-seconds <SEC>` | `render_mml` で書き出す長さの上限（秒、既定 120） |
| `--max-inline <BYTES>` | `build_mml` が文字列で返すバイナリの大きさの上限（`32k` のように書ける。既定 32 KiB） |
| `--tones <DIR>` | 自作の音色集のフォルダー（複数可。`PIKOPIKO_TONES`）。`#include "@名前/種類"` で読める（[自作の音色集](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#自作の音色集tones)）。組み込みと同じ名前の音色集は組み込みが優先され、起動のときに標準エラー出力へ警告が出る |
| `--ref-dir <DIR>` | `measure_tone` の `reference` で比べる参照音（WAV）のフォルダー（`PIKOPIKO_MCP_REF_DIR`）。この直下のファイル名だけを読む（フォルダー・`..`・絶対パスは拒否）。指定がなければ `reference` はエラー |
| `--sample-dir <DIR>` | `#sample`・`#wavetable` の録音（WAV）を読むフォルダー（`PIKOPIKO_MCP_SAMPLE_DIR`）。曲に書いたパスはこのフォルダーからの相対で、中のサブフォルダーまで読める（`..`・絶対パス・外へ出るリンクは拒否）。指定がなければ自分の録音は読めず E0601（組み込みの `@pcm/…` は読める） |
| `--synth-def <FILE>` | 派生音源の定義ファイル（複数可。`PIKOPIKO_SYNTHS`）。`list_synths` と解析に新しい音源の名前が出る（[定義ファイルの音源](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#定義ファイルの音源synth-def)） |
| `--lang <LANG>` | 使い方・メッセージ・ツールの結果とエラーの言語（`en`・`ja`）。`PIKOPIKO_LANG` より優先。対応しない言語は誤り |

通信は標準入出力（stdio）だけ。標準出力はプロトコル専用で、メッセージは標準エラー出力に出る。標準入力を閉じると終了する。

使い方（`--help`）と標準エラー出力のメッセージは、CLI と同じく英語と日本語（`--lang`、`PIKOPIKO_LANG`、`LC_ALL`・`LC_MESSAGES`・`LANG`、なければ OS の言語設定。[CLI](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/09-cli.md)）。AI が読む文のうち、ツールの結果（`get_spec` の文法仕様、診断の `message`（`check_mml` など）、`list_synths` の音源・パラメータの説明）とツールのエラーの文も同じ言語の設定で英語か日本語になる。英語にしたいときは、クライアントの設定でサーバーの引数に `--lang` を足すか（`"args": ["--lang", "en"]`）、環境変数を渡す（`"env": { "PIKOPIKO_LANG": "en" }`）。

ツールと引数の説明・使い方の案内（instructions）は、既定では表示の言語によらず英語（どのクライアントからも同じツールの定義に見え、AI は英語の説明で一番よく動くため）。表示の言語にしたいときは、環境変数 `PIKOPIKO_MCP_LOCALIZE_SCHEMA` を `true` にする（`"env": { "PIKOPIKO_LANG": "ja", "PIKOPIKO_MCP_LOCALIZE_SCHEMA": "true" }`。`1`・`yes`・`on` も可）。

## ツール

11 個のツールがある。`mml` には MML を**文字列で**渡す（ファイルのパスは受け取らない）。`dialect` は省略すると標準の `pikopiko`（[方言（解析モード）](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/04-mml.md#方言解析モード)）。

| ツール | 引数 | 結果 |
| --- | --- | --- |
| `get_spec` | なし | 文法仕様の全文（日本語なら `pikopiko::SPEC`、英語なら `pikopiko::SPEC_EN`）。MML を書く前に1回読ませる |
| `list_synths` | `only?` | （`--tones` があれば `user_library`：自作の音色集の音色）使える音源と、その音色・パラメータ・オプション・プリセット・大まかなつまみ（`knobs`）・音色集の音色（`library`：名前・種類・読み込む `file`・楽器 `instrument`・説明）（`pikopiko synths --json` と同じ形。ただし音色集にもあるプリセットは `presets` から省く。中身は `get_tones` で読む）。`only` に音源の名前か別名（`va`・`ay` など）を渡すとその音源だけを返す（全部の一覧は大きいので、使う音源が決まっていれば絞る） |
| `check_mml` | `mml`、`dialect?` | `ok`、`errors`、`warnings`、`diagnostics`（`pikopiko check --json` と同じ） |
| `describe_mml` | `mml`、`dialect?` | 上の項目 + `info`（演奏時間、テンポ、推定した調 `key`、トラックごとの音数・音域・音色・エンベロープ、拍ごとに推定した和音 `chords`（`tick`・`secs`・`beats`・`name`。同じ和音が続く拍はまとめる）、1 小節ごとの盛り上がり `energy`（`step_ticks`・`values` 0〜100）。`pikopiko info --json` と同じ） |
| `build_mml` | `mml`、`dialect?`、`inline?`、`include_hex?` | 上の項目 + `binary`（形式の版、大きさの内訳。`inline`（`hex`・`base64`・`rust`）で文字列も：`inline.text` に入る。`rust` は `pub static SONG: [u8; N]` でゲームのソースに貼れる。32 KiB を超えると返さず `inline_omitted` に理由を書く。`include_hex: true` は `inline: "hex"` と同じ（`hex` の欄も残す）） |
| `render_mml` | `mml`、`dialect?`、`sample_rate?`、`loops?`、`name?`、`include_audio?`、`eq?`、`fade?`、`lufs?`、`format?`、`stems?` | 上の項目 + `render`（書き出した `path`、長さ、波形の `stats`、区間とトラックごとの数値 `sections`、渡したときは `eq`・`fade`・`lufs`・`stems`）。`format` に `vgm`・`vgz` を渡すと VGM を書く（`ay-3-8912`・`ym2149` の曲だけ。`stats` はなく `format` を返す） |
| `edit_timbre` | `mml`、`dialect?`、`target?`、`preset?`、`knobs?`、`params?` | `target` なし：上の項目 + `synth`・`timbres`（直せる場所と今の音色）。`target` あり：書き換えた検査の結果 + `mml`（新しい全文）・`timbre`（直した場所の今の音色） |
| `format_mml` | `mml`、`dialect?`、`includes?`、`width?`、`normalize?` | 上の項目 + `mml`（整形後の全文）・`changed`（入力と違うか）。空白と折り返しだけで曲の中身は変わらない（展開後の曲が前後で同じになることを確かめる。`pikopiko fmt` と同じ）。`normalize` で省略記法を `@vib` `@detune` `@arp` の形に。誤りのある曲は診断つきの `isError: true`、`width` が 0〜1000 の外も `isError: true` |
| `transpose_mml` | `mml`、`semitones`、`tracks?`、`dialect?`、`includes?` | 上の項目 + `mml`（移調後の全文）・`notes`（書き換えた音符の数）・`changed`・`skipped_macro_refs`（移調していないマクロの呼び出しの `line`・`col`）。`tracks` がなければ全トラックとマクロの定義を、あればそのトラックだけを移調する（マクロの定義は変えない）。`pikopiko transpose` と同じ。`semitones` が -48〜48 の外、曲にないトラック名、音域の外に出る音、誤りのある曲は `isError: true` |
| `get_tones` | `file`、`instrument?` | `file`（`@va/bass` など）、`kind`（まとめて読むファイルは `null`）、`text`（ファイルの本文。コメントの行は表示の言語）、`tones`（`#include` すると `$名前` で呼べる音色：`name`・`kind`・`file`・`instrument`・`body`（中身 `@n %…`）・`description`。まとめて読むファイルは中の全部）。`instrument`（`piano` など）を渡すと、その楽器の音色だけを `text` なしで返す |
| `measure_tone` | `category`、`timbre`、`synth?`、`name?`、`format?`、`alias?`、`reference?`、`reference_from?`、`reference_to?`、`reference_release?`、`reference_note?` | `tone`（`metrics`：波形の力 `loud_db`・聞こえる大きさ `lufs`（目安と `%gain` はこれで決める）・最大値 `peak_db`・立ち上がり `attack_ms`・伸び `sustain`・余韻 `tail_s`・帯域 `low`・`high`・`bands`・倍音 `harm`・`mono_loss_db`・`width`・時間の動き `motion`・`flux`・`amp_mod`・クリック `click_db`（`alias` が `true` なら折り返し `alias_db`・`rate_diff` も）、`deviations`：目安から外れた項目、`gain`：目安の音量にそろえる `%gain` の値（そのまま書き込む）、`gain_db`・`gain_factor`：目安の音量までの差と倍率（`%gain` のない音源では 3 つとも出さず、音量・最大値・帯域の割合は比べない）、`similar`：同じ種類の音色集の音色とプリセットのうち近い 3 つ（`name`・`distance`・`too_close`）、`mml`：測るために鳴らした曲）+ 試聴のファイルの `path`（`format` が `mp3` なら MP3、既定は WAV。`pikopiko tone --json` と同じ `tone`）。`reference` に参照音のファイル名（`--ref-dir` の直下）を渡すと、`reference`（参照音の数値）と `comparison`（`distance`・音量の差 `gain_db`・帯域ごとの差 `bands_db`・項目ごとの差 `diffs`）も返す（[音色を数値で測る](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#音色を数値で測る)） |

- 結果は `structuredContent` と、同じ内容の JSON テキストの両方で返る（構造化出力に対応していないクライアント向け）。
- **`check_mml` は MML にエラーがあっても失敗（`isError`）にしない**。診断が答えなので、`ok: false` と `diagnostics` を読んで直す。
- `check_mml` に `peak: true` を渡すと、曲を書き出して、音割れしている（しそうな）区間も警告にする（W0124。区間の最大値が -0.3dB を超えたら。書き出すので遅くなる）。音源を組み合わせた曲や、音量 `v` を上げた曲で確かめる。
- `describe_mml`、`build_mml`、`render_mml` は、MML にエラーがあると `isError: true` で診断を返す（「直して `check_mml` からやり直す」という案内つき）。
- 引数の誤り（知らない方言、範囲外の値、不正なファイル名）も `isError: true` の結果で返るので、AI が読んで直せる。
- `check_mml` `describe_mml` `build_mml` `render_mml` は、任意の引数 `includes`（名前 → MML の本文のオブジェクト）を受け取る。MML の `#include "名前"` はここから引く（サーバーはファイルを読まない。22.4）。渡していない名前は E0601。読み込んだものの中の診断には `file` が付く。大きさの上限（256 KiB）は `includes` を含めて数える。
- `render_mml` の `stats` は、耳で確かめられないAIのための数値：`peak`（最大振幅）、`rms`、`clipped_frames`（±1.0 に張り付いたフレーム数）、`silent`、`silent_head_secs`、`silent_tail_secs`（先頭と末尾の無音の長さ）。`render` の `sections` は曲を `@mark`（なければ 8 小節）ごとの区間に分け、区間ごとの `loud_db`（音量。400ms の窓の力の最大で、LUFS に近い値）・`peak_db`・`low` / `high`（250Hz 未満・5kHz 超の力の割合）・`width`（広がり）と、全体の `total`、区間どうしの音量差の最大 `max_loud_jump_db`、注意 `notes`（`loud_jump`＝6dB 以上の差、`near_clipping`＝最大値が -0.3dB 超、`low_heavy`＝低域が 85% 超）を返す。イントロが小さすぎる・ビートが入ると急に大きい、を耳なしで見つけるのに使う。曲全体の仕上がりは `sections.mix` に入る：`lufs`・`true_peak_db`・`side_db`（左右の広がり）・`contrast_db`（区間どうしの音量差）・`lingering`（途切れずに鳴り続けた細い音の `hz`・`start_secs`・`secs`）・`playing`（トラックごとの `notes`・`velocities`・`humanized`・`repeated_bars`）と、聴いて確かめる所 `hints`（`kind`・`target`・`value`。種類と直し方は[曲を仕上げる](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/13-finishing.md)）。CLI の `render --report --json` の `mix` と同じ形・同じ値。
- `edit_timbre` は曲の音色を直す（書き換えた MML を返すだけで、ファイルには書かない）。直す場所 `target` はトラック名（`A`）か音色だけのマクロ（`$名前`）。`preset`（同じ音源のプリセットに差し替え）→ `knobs`（つまみの名前 → 段 -5〜+5。今の音色からの相対。つまみは `list_synths` の `knobs`）→ `params`（パラメータの名前 → 値。同じ名前ならつまみより後で勝つ）の順に書き換える。トラックに書いた値は呼んでいるマクロの値を上書きし、マクロを直すとそれを使う全部のトラックが変わる。知らない場所・プリセット・つまみ・パラメータは、使える名前を添えた `isError: true`。結果が範囲の外になるときは診断つきの `isError: true`。書き換えの規則は [音色を手で直す口](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/05-synths.md#音色を手で直す口つまみと書き換え)。
- `get_tones` は組み込みの音色集の中身を読む（`list_synths` の `library` は名前・種類・説明だけで中身を載せないため。AI が新しい音色を作るとき、同じ種類の音色の `body` を手本にする）。知らない名前は、ある音色集の名前を添えた `isError: true`。1 つの楽器の音色を比べるときは `file: "@va/all"` と `instrument` を渡す。
- `measure_tone` は 1 つの音色を、種類（`category`）ごとに決めた試聴フレーズで鳴らして数値で測る（AI が音色を作ったときの確かめ用。`similar` の `too_close` が `true` なら既存の音色とほとんど同じ。測り方と目安は [音色を数値で測る](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#音色を数値で測る)）。試聴の音は `render_mml` と同じフォルダに書く（`format` が `mp3` なら MP3。知らない形式は `isError: true`）。`timbre` は複数の行でもよく、最後の行が音色で、その前に音色が使う定義（`@env` など）や `#include` の行を置ける。音色集の音色は `$kawaii_pluck` のように名前だけで測れる（サーバーが読み込みの行を足す。手本の数値を見るときに。YM2149 では AY の音色集 `@ay/…` から探す）。知らない種類は、使える種類を添えた `isError: true`。音色の誤りは診断つきの `isError: true`（位置は `tone.mml` の試聴の曲の中）。
- `render_mml` の `eq` は、書き出す前にかける出力の EQ（書き方は CLI の `render --eq` と同じ。[CLI](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/09-cli.md)）。ゲームが鳴らすときにかける補正（[出力の EQ](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/03-playback.md#出力の-eq)）の後の音を `stats` で確かめるため。`stats` は EQ の後で測る。渡したときだけファイル名の元にも入るので、補正なしの書き出しと別のファイルになる。読めない値は `isError: true`。
- `render_mml` の `fade`（秒、0.1〜60）と `lufs`（目標の統合ラウドネス、-40〜-5）は、CLI の `render --fade`・`--lufs` と同じ仕上げ（[CLI](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/09-cli.md)）。かける順は EQ → フェード → ラウドネスで、`stats` はその後で測る。`lufs` を渡すと、`render` の `lufs` に目標 `target`・測った値 `measured`（無音で測れなければ `null`）・掛けた倍率 `gain_db`・最大値の上限（-1 dBFS）で止めたか `limited` を返す。どちらも渡したときだけファイル名の元に入る。範囲の外は `isError: true`。
- `render_mml` の `sections.tracks` は、トラックごとにそのトラックだけを鳴らして測った数値（`name`・`rms_db`（曲全体を通した実効値）・`metrics`（`loud_db`・`peak_db`・`low`・`high`・`width`・`mono_loss_db`））。CLI の `render --report --json` の `tracks` と同じ形・同じ値で、トラックどうしの釣り合い（`%gain` を直す手がかり）を見るのに使う。トラックの数だけ曲を書き出し直すので、曲の長さ × (トラック数 + 1) が長さの上限（`--max-seconds`）を超えるときは省き、理由を `render.tracks_omitted` に入れる（曲全体の書き出しは今までどおり返る）。
- `render_mml` の `stems` を `true` にすると、トラックごとの WAV（ステム）も書く。CLI の `render --stems` と同じ作り方（そのトラックだけを鳴らし、曲全体と同じマスターの処理・EQ・フェード・`lufs` の倍率を通す。足しても曲全体とぴったりは一致しない）と同じ名前の付け方で、曲全体と同じフォルダーに `<name>_<トラック名>.wav`（`name` を省いたときは入力から決まる名前）として書く。パスは受け取らない。イベントのないトラックは書かない。`render.stems` に、トラックの順に `track`・`path`・`bytes`・`frames`・`stats`・`level`（`sections.tracks` と同じ数値）を返す。`stems` はファイル名の元に入らないので、曲全体のファイルは `stems` なしのときと同じ名前になる。曲の長さ × (トラック数 + 1) が長さの上限を超えるとき、`format` が `vgm`・`vgz` のときは `isError: true`。
- `render_mml` の `include_audio` を `true` にすると、WAV を `audio/wav` の音声コンテンツとして返事にも入れる（1 MiB まで）。`stems` があれば曲全体の後にステムをトラックの順に入れ、1 MiB は合わせて数える（超えればどれも入れず、`audio_omitted` に理由）。既定は入れない。

## resources と prompts

ツールのほかに、`resources`（読むだけの本文）と `prompts`（手順のテンプレート）も出す。クライアントが先読みできるので、ツールを呼ばずに仕様や音色集を読ませられる。中身はツールと同じ関数・同じ言語で作る（`resources` を使えないクライアントは、同じ内容をツールで読める）。

| resource（URI） | 内容 |
| --- | --- |
| `pikopiko://spec` | 文法仕様（`get_spec` と同じ） |
| `pikopiko://synths`・`pikopiko://synths/<名前>` | 音源の説明（JSON。`list_synths` と同じ） |
| `pikopiko://tones/<音源>/<名前>` | 音色集のファイルの本文（`get_tones` の `text` と同じ。例：`pikopiko://tones/va/bass`） |
| `pikopiko://guide/mml`・`pikopiko://guide/ai`・`pikopiko://guide/finishing` | 取扱説明書の「MML の書き方」「生成AIと組み合わせる」「曲を仕上げる」（日本語。この文書の写し） |

| prompt | 引数 | 手順 |
| --- | --- | --- |
| `compose` | `genre`、`tempo?`、`length?` | 仕様を読む → 計画 → MML → `check_mml` → `describe_mml` → `render_mml` → 気づきを読んで仕上げる |
| `fix_diagnostics` | `mml` | `check_mml` の診断を 1 つずつ読んで直す |
| `design_timbre` | `sound`、`synth?` | 音色を書く → `edit_timbre` → `measure_tone` → 目安に合わせる |

## 検査 → 修正の往復

AI（またはその操作を代行するスクリプト）は、次の順で呼ぶ。実際のやり取りの例：

1. `get_spec` で文法を読む。音源を使うなら `list_synths` も。音源にプリセット（`presets`）があれば、使う分の `macro` の行（`$名前 = ...`。`defs` があれば、その定義の行を先に）を曲の先頭に書き、トラックで `$名前` と呼ぶ（[プリセット](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#プリセット)）。音色集（`library`）の音色は、`file`（`@va/bass` など）を `#include` で読めば `$名前` で呼べる（中身を書き写さないので曲が短い。[音色集](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/06-va.md#音色集include-va)）。
2. `check_mml` に `A t120 c#4 d e f` を渡す。結果は `ok: false`、診断 `E0104`（シャープは `+` で書く）、位置（1行目9列）、`suggestion: "+"`。
3. 直した MML で `check_mml` を呼び直す。`ok: true` になるまで繰り返す。警告（`warnings`）も読む。
4. `describe_mml` で、演奏時間・音数・音域が狙いどおりか数値で確かめる。
5. `render_mml` で WAV に書き出し、`stats` で鳴っているか（`silent` が `false`、`clipped_frames` が 0 に近い）を確かめる。音色が狙いと違えば `edit_timbre` で直す（「明るく」「柔らかく」などは `knobs`）。マイコン・Wasm 向けなら `build_mml` で大きさを確かめる（[マイコン・Wasm で鳴らす（イベント列バイナリ）](https://github.com/lovelygenerator/pikopiko/blob/main/docs/guide/08-embedded.md)）。

同じ MML・方言・サンプルレート・ループ回数からは必ず同じ音（同じファイル）になるので、書き出した WAV を比べる回帰テストにも使える。

## MCP を使わないとき

CLI の `--json` で同じ手順を踏める。

1. AIに文法を渡す: `pikopiko::SPEC`（英語なら `pikopiko::SPEC_EN`。または `pikopiko spec` の出力）をそのままプロンプトに入れる。音源を指定して作らせるなら、`pikopiko synths --json` の出力も渡すとパラメータを間違えにくい。
2. AIが書いたMMLを `compile_with_diagnostics()`（または `pikopiko check --json`）で検査する。
3. 診断をJSONのままAIに返す。`code`、位置、`suggestion` があるので、AIはどこをどう直せばよいか分かる。
4. 通ったら `describe()`（または `pikopiko info --json`）で、音域や長さが狙いどおりか数値で確かめさせる。
5. 同じMMLからは必ず同じ音が出るので、書き出したWAVを比べる回帰テストもできる。

MCP のツールと CLI は、診断・音源・曲の概要・バイナリの大きさの JSON の形を共有している（`pikopiko::report`、`serde` 機能）。

## リモート MCP（HTTP）

Web 版・モバイル版の AI など、手元のアプリではないクライアントから使うときは、HTTP（Streamable HTTP）で受けるサーバーとして自分で動かす。既定のビルドには入らないので、機能 `mcp-http` を付けて組み立てる。

```sh
cargo install pikopiko-cli --features mcp-http
pikopiko-mcp --http 127.0.0.1:8080                        # 自分のマシンだけ（トークンなしでもよい）
pikopiko-mcp --http 0.0.0.0:8080 --token <トークン> --allow-host example.com:8080
```

| オプション | 内容 |
| --- | --- |
| `--http <アドレス:ポート>` | 標準入出力のかわりに HTTP（`/mcp`）で受ける。ツール・resources・prompts は同じ |
| `--token <トークン>`（`PIKOPIKO_MCP_TOKEN`） | クライアントが `Authorization: Bearer <トークン>` で送る固定のトークン。ループバック（`127.0.0.1`・`::1`）以外のアドレスでは必須で、なければ起動しない |
| `--allow-host <名前>` | `Host` ヘッダーで受ける名前（複数可。`example.com:8080`）。既定は `localhost`・`127.0.0.1`・`::1` だけ。外へ出すときに足す（DNS リバインディングの対策） |
| `--max-concurrency <N>` | 同時に処理する数（既定 4）。超えた要求は `503`（`Retry-After: 1`） |
| `--max-seconds <SEC>` | `render_mml` の長さの上限（標準入出力のときと同じ） |

- **ファイルを書かない**：`--out-dir` は使わない。`render_mml` の音（WAV）は結果の `audio`（Base64）に埋めて返り、`path` はない。埋め込める上限（1 MiB、約 6 秒）を超える曲はツールのエラー（曲を短くするか `sample_rate` を下げる）。`format` が `vgm`・`vgz` のときは `render.base64` に入る。`stems` はファイルを書かず、`render.stems` にトラックごとの数値（`path` なし）だけを返す（ステムの音は埋めない）。
- **状態を持たない**：セッションを作らず、1 回の呼び出しが 1 回の POST で終わる。
- **TLS は持たない**：外へ出すときは、リバースプロキシ（TLS を終わらせる）の後ろに置く。トークンは平文の HTTP では盗まれるので、インターネットへ直接出さない。
- OAuth には対応していない。OAuth を求めるクライアント（Web 版の AI の外部サービス連携など）からはつながらないことがある（固定のトークンを送れるクライアントだけ）。

## 安全のための約束と上限

サーバーは、AI の指示で勝手にファイルを読んだり、メモリを使い切ったりしないようにしてある。

- **ファイルは読まない**。MML は文字列で受け取る。
- **書き込みは `--out-dir` の中の `<name>.wav` だけ**。`name` は英数字・`_`・`-` の 1〜64 文字（`../` などは断る）。省略すると入力のハッシュで決まる名前になり、同じ入力は同じファイルに書くので、ファイルが増え続けない。
- **大きさの上限**: MML は 256 KiB まで。`sample_rate` は 8000〜48000（既定 44100）、`loops` は 0〜8。書き出す長さ（ループ分を含む）は既定で 120 秒まで。上限を超える曲は、展開や描画の前に断る。
- 書き出しは専用のスレッドで行い、ほかのリクエストを止めない。ネットワークにはつながない。
- `play`（サーバーのマシンで鳴らす）は提供しない。
