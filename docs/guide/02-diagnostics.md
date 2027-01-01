# MML の検査と診断

## エラーをまとめて受け取る

```rust
match pikopiko::compile("A c# v99\ncdef") {
    Ok(song) => { /* 再生できる */ }
    Err(diags) => {
        for d in &diags {
            // 例: error[E0104] 1:4: Write sharps with `+` (`#` is not allowed) (suggestion: +)
            eprintln!("{d}");
        }
    }
}
```

`compile()` は1つ目のエラーで止まらず、**すべての**誤りを返す。

`Display`（`{d}`・`to_string()`）と `message()` は、言語を指定しないときの言語（英語）の文になる。エラーの型の `Display` も同じ。画面に出すときは表示の言語を渡して作る（診断の文は `d.message_in("ja")`、`error[E0104] 1:4: …` の形は `d.in_lang("ja")`、エラーの型は `pikopiko::text::InLang(&e, "ja")`）。

## 警告も受け取る

`compile()` は成功したときに警告を捨てる。警告（使っていないマクロなど）も見たいときは `compile_with_diagnostics()` を使う。

```rust
let (song, diags) = pikopiko::compile_with_diagnostics(src);
// song: エラーがなければ Some
// diags: エラーと警告のすべて（行・列の順）
```

## `Diagnostic` の中身

| フィールド | 内容 |
| --- | --- |
| `code` | `"E0301"` などのコード。意味は変わらないので、ツールはこれで分岐してよい |
| `severity` | `Severity::Error` か `Severity::Warning` |
| `span` | 位置。`line` と `col` は1始まり、`col` と `len` は**文字**単位（バイトではない） |
| `suggestion` | 修正候補の文字列（ないこともある）。`span` の範囲をこの文字列に置き換えると直ることが多い。MML の書き方なので言語によらない |
| `key`・`args` | 説明の種類（`"E0301-value"` など）と、説明に入る値。言語によらない |
| `call` | 引数つきマクロの本文の誤りのとき、そのマクロを呼んだ所（`name`・`span`・読み込んだものの中なら `file`）。同じことは説明の文の最後にも入る |

説明の文はフィールドではなく、出すときに言語を選んで作る：`message_in(lang)`（`"ja"` など）。`message()` は言語を指定しないときの言語（英語）。`serde` 機能の JSON の `message` も同じで、`d.in_lang("ja")` を書くと日本語、`Diagnostic` をそのまま書くと英語になる（報告 `pikopiko::report::CheckReport` は `in_lang(lang)` で選ぶ）。

自分のプログラム（エディタなど）の画面の文言も多言語にするときは、`fluent` 機能（既定では入らない）の `pikopiko::lang::I18n` を使える。画面の文言を [Fluent](https://projectfluent.org/) の `.ftl` で書いて `I18n::new(lang, resources)` に渡すと、同じ口で診断（`i18n.diagnostic(d)`）・エラー（`i18n.error(&e)`）・音源の説明（`i18n.synth_text(spec, key)`）・入出力のエラー（`i18n.io_error(&e)`）も、その言語の文にできる。`.ftl` に本体と同じキー（`diag-E0301-value` など）を書くと、本体の文の代わりにそちらが出る（言い回しを変えたいときや、本体にない言語を足すとき）。言語の決め方は `pikopiko::lang::pick`（環境変数と OS の言語設定）と `resolve`。

コードの一覧は [spec.md の5章](../spec.md#5-診断コード)。

## ASTだけが欲しいとき

エディタの構文表示などには `parse()` を使う。エラーがあっても、読めたところまでの `Ast` を返す。

```rust
let (ast, diags) = pikopiko::parse(src);
for track in &ast.tracks {
    println!("トラック {}: {} 要素", track.name, track.nodes.len());
}
```

`parse()` は構文だけを見る。未定義マクロや音域外などの検査は `compile()` で行われる。

## 曲の概要を調べる

```rust
let info = pikopiko::describe(&song);
println!("{:.1} 秒、{} トラック", info.duration_secs, info.tracks.len());
for t in &info.tracks {
    println!("{}: 音数 {} 音域 {:?}〜{:?} 音色 {:?}",
        t.name, t.note_count, t.lowest_note, t.highest_note, t.tones);
}
```

| フィールド | 内容 |
| --- | --- |
| `duration_secs` | 演奏時間（テンポ変化込み、テンポ倍率 1.0） |
| `length_ticks` / `ppq` | 長さ（tick）と4分音符のtick数 |
| `tempos` | 使ったテンポ（BPM、現れた順）。小数のテンポ（`t128.5`）は小数で出る。加速・減速（`t140,2`）は途中の段を並べず、最後の段（着いた先）だけ |
| `tracks[].note_count` | 音の数（`&` や `^` でつないだ音は1つ） |
| `tracks[].lowest_note` / `highest_note` | `"o4c"` 形式の音名（`lowest_key` / `highest_key` は MIDI 番号） |
| `tracks[].tones` | 実際に音を鳴らした音色 |
| `tracks[].envelopes` | 音に使った音量エンベロープの名前（使った順） |
| `synth` | 使う音源の名前 |
| `meta` | 曲の情報（`#title` など、[曲の情報](04-mml.md#曲の情報)）。`Song::meta` と同じ。JSON では、1 つも書いていなければキーを出さない |
| `key` | 推定した調（`name`：`"A minor"` など、`tonic`：`"a"` など MML の音名、`mode`：`major` / `minor`、`confidence`：確からしさ -1〜1）。音の高さを持つ音がなければ `None` |

`describe` は内蔵の音源の説明を使う。拡張音源の曲は `pikopiko::describe_with(&song, synths)` で音源の一覧を渡すと、ドラム・ノイズの音色の音を調の推定から除ける（CLI と MCP はそうしている）。
