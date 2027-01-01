# エディタで書く（言語サーバーと言語サービス）

MML を書くエディタに、色付け・診断・補完・ホバー・定義へ移動・整形・「ソースの位置と再生位置（tick）の対応」を付ける方法は 2 つある。

- 外のエディタ（VS Code・Zed・Neovim など）では、言語サーバー `pikopiko-lsp` をつなぐ。
- 自分で作るエディタなどの使う側では、本体の言語サービスの層 `pikopiko::language` を同じプロセスの中で直接呼ぶ（言語サーバーと通信しないので遅れがなく、テストもしやすい）。

どちらも中身は同じ（言語サーバーは言語サービスの層を LSP の形に変えて送るだけ）なので、色分けや説明はどこで見ても同じになる。

## 言語サーバー `pikopiko-lsp`

`cargo install pikopiko-cli` で `pikopiko`・`pikopiko-mcp` と一緒に入る（`pikopiko-cli` の `lsp` 機能、既定で入る）。標準入出力で話す。

```text
pikopiko-lsp [--stdio] [--lang <言語>] [--tones <フォルダー>]... [--synth-def <ファイル>]...
```

- `--stdio` は書いても書かなくても同じ（エディタの設定に合わせて書いてよい）。
- `--lang` は診断・ホバーの文の言語（`en`・`ja`）。なければ `PIKOPIKO_LANG`・`LC_ALL`・`LC_MESSAGES`・`LANG`、エディタの言語（初期化の `locale`）、OS の設定の順で決める。
- `--tones` は自作の音色集のフォルダー（複数可、環境変数 `PIKOPIKO_TONES`）。`#include "@名前/種類"` の診断・補完に効く（[自作の音色集](06-va.md#自作の音色集)）。`--synth-def` は派生音源の定義ファイル（複数可、環境変数 `PIKOPIKO_SYNTHS`）。起動時に読めなければ、文を出して終了コード 2 で終わる。音色集は動いている間もファイルの変化を見て（更新時刻と大きさ。入力や要求のときに確かめる）、変わったら読み直して開いている文書の診断を出し直す。書きかけで読めないあいだは前の音色集のままで、標準エラー出力に知らせる。`--synth-def` は起動時に 1 回だけ読むので、変えたらエディタから言語サーバーを再起動する。
- 終了コード：0 = 正常終了、2 = 使い方の誤り、1 = 実行中のエラー。

受け持つこと：

| LSP | 中身 |
| --- | --- |
| 診断（`textDocument/publishDiagnostics`） | 開いた・変えたときの検査の結果。`#include` で読み込んだファイルの中の診断は、文書の頭にファイルの位置を添えて出す |
| セマンティックトークン（`textDocument/semanticTokens/full`） | 色付け（下の表） |
| 補完（`textDocument/completion`） | `@` のコマンド、定義済みの名前、`#include` の音色集とファイル、`!` のショット、`%` のパラメータ（`%mix.` の後と `#bus`・`#out` の行ではミキサーの値）、`%bus=` の後のバス・出口の名前など |
| ホバー（`textDocument/hover`） | コマンド・パラメータ（`%mix.名前` と `#bus`・`#out` の行の値はミキサーの値）・マクロ・音色・指令（`#bus`・`#out` も）の説明と値の範囲、定義の場所、音符なら鳴る位置 |
| 定義へ移動（`textDocument/definition`） | `$マクロ`・`@env` などの名前・省略記法・`!ショット`・`@mark`・`%bus=名前`（`#bus`・`#out` の行）の定義。`#include "…"` の行では読み込む先のファイル |
| 整形（`textDocument/formatting`） | `pikopiko fmt` と同じ整形（幅 100 文字、鳴る音は変えない）。本文全体を置き換える 1 つの編集を返す。整っていれば空、エラーがある間は整形しない（`null`） |
| `pikopiko/notesAt`（独自） | 引数 `{ textDocument, position }`。その位置の音が鳴る `[{ track, trackName, tick, end, range }]`（マクロやループの中の音は鳴るたびに 1 つずつ） |
| `pikopiko/soundingAt`（独自） | 引数 `{ textDocument, tick }`。その tick に鳴っている音と、それを生んだ本文の範囲 `range` |

- 文書は全文で同期する（変わるたびに全体を検査し直す）。`#include` はその文書のファイルのあるフォルダーから読む（保存していない文書では読めない）。
- tick は 4 分音符 = `pikopiko::PPQ`（10080）の単位。誤りがある間は `pikopiko/notesAt`・`pikopiko/soundingAt` は空を返す。
- 列の数え方は、エディタが UTF-8 に対応していれば UTF-8、なければ UTF-16（LSP の既定）。

### 色付けの種類

| 種類 | 対象 | 標準の種類 | 独自の種類 |
| --- | --- | --- | --- |
| コメント | `;` から行末 | `comment` | — |
| 指令 | `#dialect` `#synth` などの指令の名前 | `keyword` | — |
| トラック | 行頭の大文字のトラック名 | `namespace` | — |
| 音符 | 音符（臨時記号・音長・付点まで） | `string` | `note` |
| 休符 | 休符（音長・付点まで） | `string` | `rest` |
| コマンド | `o` `l` `t` `v` `q` `k` `@`（値まで）、`<` `>`、ポルタメントの `{` `}`・和音の `'`、`@bar`・`@swing` など | `function` | — |
| パラメータ | `%名前=値` と、指令の `キー=値` | `property` | — |
| マクロ | `$名前`、引数つきマクロの仮引数（定義の `(x, y)` の中と、本文の `$x` `${x}`） | `macro` | — |
| エンベロープ | `@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@mark` とその名前、省略記法 `mp` `ep` `en` | `type` | `envelope` |
| ループ | `[` `]n` `]:n` `]:+n` `\|` `*` | `operator` | `loop` |
| タイ | `^` `&` | `operator` | `tie` |
| 数 | エンベロープの値・tick の音長など、ほかの数字 | `number` | — |
| ショット | `!名前`（`,音量` まで）と、行頭の定義 `@shot 名前` | `event` | `shot` |

独自の種類は、エディタが初期化で知らせた種類（`tokenTypes`）にあるときだけ使い、なければ標準の種類で送る（独自の種類を知らないエディタでも色が付く）。

### エディタの設定の例

拡張子 `.mml` の文書を、実行ファイル `pikopiko-lsp` につなぐ。

Neovim（`vim.lsp.config`）：

```lua
vim.filetype.add({ extension = { mml = "mml" } })
vim.lsp.config("pikopiko", { cmd = { "pikopiko-lsp" }, filetypes = { "mml" } })
vim.lsp.enable("pikopiko")
```

Helix（`languages.toml`）：

```toml
[language-server.pikopiko]
command = "pikopiko-lsp"

[[language]]
name = "mml"
scope = "source.mml"
file-types = ["mml"]
comment-token = ";"
language-servers = ["pikopiko"]
```

VS Code・Zed は、言語サーバーをつなぐ拡張機能（汎用の LSP クライアントの拡張機能など）で `pikopiko-lsp` を起動する。

## 言語サービスの層 `pikopiko::language`

本体 `pikopiko` に入っている（機能は要らない）。`Analysis::new` がソース 1 つから字句・診断・定義・曲・音の時刻をまとめて作り、ソースの版（使う側の変更の番号）と一緒に持つ。編集のたびに作り直して持ち回る。

```rust
use pikopiko::language::{Analysis, HoverContext};
use pikopiko::CompileOptions;

let src = "$riff = c d\nA o4 $riff e4";
let opts = CompileOptions::default();
let a = Analysis::new(src, 1, &opts);

// 色付け（バイト範囲と、行・列・長さ（文字単位）の Span）
for t in a.tokens() {
    let _ = (t.kind, &src[t.bytes.clone()], t.span);
}

// 診断
assert!(a.diagnostics().is_empty());

// 補完（カーソルはバイト位置。置き換える範囲もバイトと文字の両方）
let c = a.complete(src.len(), &opts, false);
let _ = (c.replace, c.replace_chars, c.items);

// ホバー（文の上書きは、画面の .ftl を引く関数を渡す）
let over = |_: &str| None;
let ctx = HoverContext::new("ja", pikopiko::synth::BUILTIN, &over);
let h = a.hover(src.find("o4").unwrap(), &ctx).unwrap();
assert!(h.markdown.contains("オクターブ"));

// 定義へ移動
let def = a.definition(src.rfind("$riff").unwrap()).unwrap();
assert_eq!(def.location().unwrap().span.line, 1);

// 位置 → いつ鳴るか、tick → どこが鳴っているか
let e = &a.notes_at(src.find("e4").unwrap())[0];
let _ = (e.track_name.as_str(), e.tick, e.end);
let _ = a.sounding_at(e.tick);
```

- 位置は `Location`：本体の `Span`（行・列は 1 始まりで文字単位、`source` が 1 以上なら `#include` で読み込んだもの）と、本文のバイト範囲。読み込んだものの名前は `Analysis::source_name`。
- バイト位置・行・列・文字の位置の換算は `LineIndex`、`char_to_byte`・`byte_to_char`。
- ホバーの文は表示の言語で作る。画面の `.ftl` に同じキー（`hover-…`、音源の説明は `synth-…`）を書けば上書きできる：`HoverContext::text` に `pikopiko::lang::I18n::override_text` を呼ぶ関数を渡す。
- 色付けの字句解析は行ごとに閉じていて、書きかけで文法が壊れていても止まらない。種類は今後も列挙の末尾に足す。

### 音符 1 つを書き換える（ピアノロール）

ピアノロールなどで音符を置く・消す・伸ばす・上下に動かすときは、`pikopiko::composer::edit` の口で、書いたテキストのその音符（か休符）の部分だけを書き換える。トラックの行を丸ごと書き直さないので、繰り返し・マクロ・タイ・音符の間の音量や音色の指定はそのまま残る。どれも「新しいテキストを返す」形で、エディタは 1 回の書き換えとして入れる（元に戻せる）。

```rust
use pikopiko::composer::edit::{
    delete_note, insert_note, notes, set_note_length, set_note_pitch, NoteEditError,
};
use pikopiko::{CompileOptions, PPQ};

let src = "A o4 l8 c d4 r2 [e f]2";
let opts = CompileOptions::default();
let list = notes(src, &opts);                 // トラック・tick・長さ・高さ・位置・書き換えられるか
let d = &list[1];
assert_eq!((d.tick, d.key, d.editable), (PPQ as u64 / 2, 62, true));

// 伸ばす：後ろの休符を縮める（後ろはずらさない）
assert_eq!(set_note_length(src, d.span, PPQ as u64 * 2, &opts).unwrap(), "A o4 l8 c d2 r4 [e f]2");
// 高さだけを変える：長さと時刻はそのまま。オクターブをまたぐときは後ろで戻す
assert_eq!(set_note_pitch(src, d.span, 74, &opts).unwrap(), "A o4 l8 c >d4< r2 [e f]2");
// 消す：同じ長さの休符にする
assert_eq!(delete_note(src, d.span, &opts).unwrap(), "A o4 l8 c r4 r2 [e f]2");
// 置く：その時刻を含む休符を割る。オクターブは前後で変わらないよう戻す
assert_eq!(
    insert_note(src, "A", PPQ as u64 * 3 / 2, 72, PPQ as u64 / 2, &opts).unwrap(),
    "A o4 l8 c d4 >c8< r4. [e f]2"
);
// 繰り返しの中の音符は断る（1 か所を直すと全部の回に効くため）
assert_eq!(delete_note(src, list[2].span, &opts), Err(NoteEditError::InLoop));
```

- 時刻と長さは内部の tick（`PPQ` の単位）、高さは MIDI と同じ番号（60 = o4 の c）、位置は `Span`（`notes` の `span`、言語サービスの `NoteTime::span` と同じ）。
- **後ろをずらさない**：消した音符は同じ長さの休符にし、伸ばすときは直後の休符から取り、縮めるときは後ろに休符を足す。足りる休符がなければ `NoteEditError::NoRest`。書き換えた後に翻訳し直し、ほかの音符の時刻と高さが変わらないことを確かめる（変わるなら `Unresolved`）。
- **断るもの**（`NoteEditError`）：繰り返し（`InLoop`）・マクロ（`InMacro`）・読み込んだファイル（`Included`）の中の音符、和音・ポルタメント・ロールの一部（`Grouped`）、`&` でつないだ・`^` で伸ばした音符の長さと、`&` でつないだ音符の高さ（`Tied`）。展開して全体を書き直すかは使う側が選ぶ。理由の文は日英（`pikopiko::text::InLang`）。
- 長さは `4`・`8.` などの音長で書けるならそれで、書けなければ表記上の tick（`%120`）で書く。
- 一覧は `serde` 機能で JSON にできる。JavaScript からは `pikopiko-wasm` の `notes(src, options)`・`editNote(src, op, options)`（`op` は JSON）。

### LSP の型で受け取る部品とつなぐ

`lsp-types` の型で受け取るエディタの部品などは、`pikopiko-cli` の変換の口 `pikopiko_cli::lsp::convert` を使える（`pikopiko-cli` を `default-features = false, features = ["lsp"]` で入れれば、コマンドライン・MCP・音の出力の部品は入らない）。

- 位置・範囲：`convert::position`・`convert::byte`・`convert::range`・`convert::span_range`（列の単位は `Encoding::Utf16` か `Utf8`）
- 色付け：`convert::TokenLegend`（凡例）と `convert::semantic_tokens`
- 診断の重さ・補完の種類：`convert::severity`・`convert::completion_kind`

使う `lsp-types` の版は `pikopiko_cli::lsp::lsp_types` として出し直している（今は 0.97）。版の違う `lsp-types` を使う部品では、言語サービスの層の型から自分で変換する。
