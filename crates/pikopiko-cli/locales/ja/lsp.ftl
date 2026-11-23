# 言語サーバー（pikopiko-lsp）の文言。キーはどの言語も同じにする（ビルドのたびに ftl-check が確かめる）。
# コマンドライン（使い方と標準エラー出力のメッセージ）の文言。診断・ホバーの文は pikopiko のコアにある。

lsp-help =
    pikopiko の言語サーバー（LSP、標準入出力）

    使い方: pikopiko-lsp [--stdio] [--lang <言語>] [--tones <フォルダー>]... [--synth-def <ファイル>]...

      --stdio        標準入出力で話す（既定。エディタの設定に合わせて書いてもよい）
      --lang <言語>  診断・ホバーの言語（en / ja）
      --tones <フォルダー>  自作の音色集のフォルダー。#include "@名前/種類" で読む（複数可。PIKOPIKO_TONES）
      --synth-def <ファイル>  派生音源の定義ファイル（TOML、複数可。PIKOPIKO_SYNTHS）
      -h, --help     この使い方を表示する
      -V, --version  版を表示する

    言語: --lang、PIKOPIKO_LANG（en / ja）、LC_ALL、LC_MESSAGES、LANG、エディタの言語、なければ OS の設定。
lsp-err-unknown-arg = 知らない引数 `{ $arg }`（--help で使い方を表示）
lsp-err-bad-lang = --lang の値 `{ $value }` は使えない（使える言語: { $langs }）
lsp-err-serve = サーバーのエラー: { $error }
lsp-err-tones-read = 音色集のファイル { $path } を読めない：{ $error }
lsp-err-tones-toml = { $path } が TOML として読めない
lsp-err-tones-field = { $path }：項目 `{ $field }` がない、または形が違う
lsp-err-tones-name = { $path }：`{ $name }` は名前に使えない（英小文字・数字・`_` だけ）
lsp-err-synthdef-read = 音源の定義ファイル { $path } を読めない：{ $error }
lsp-err-synthdef-toml = { $path } が TOML として読めない
lsp-err-synthdef-field = { $path }：項目 `{ $field }` がない、または形が違う
lsp-err-synthdef-bad-name = { $path }：`{ $name }` は音源の名前に使えない（英小文字で始め、英小文字・数字・`-`・`_` だけ）
lsp-err-synthdef-name-taken = { $path }：音源の名前 `{ $name }` はすでに使われている
lsp-err-synthdef-unknown-base = { $path }：`{ $name }` の土台の音源 `{ $base }` がない（土台にできるのは組み込みの音源だけ）
lsp-err-synthdef-bad-channels = { $path }：`{ $name }` のチャンネル数 { $value } は範囲の外（1〜{ $max }）
lsp-err-synthdef-unknown-tone = { $path }：`{ $name }` の音色 { $tone } は土台の音源にない
lsp-err-synthdef-unknown-param = { $path }：`{ $name }` のパラメータ `{ $param }` は土台の音源にない
lsp-err-synthdef-bad-param-range = { $path }：`{ $name }` の `{ $param }` の範囲が土台の範囲の外（または min <= default <= max でない）
lsp-err-synthdef-too-late = { $path }：音源の一覧を使いはじめたあとなので `{ $name }` を登録できない
lsp-warn-tones-clash = 警告：音色集 `{ $name }` は組み込みの音色集と同じ名前なので、組み込みのほうが読まれる（名前を変えてください）
lsp-err-missing-value = オプション `{ $option }` には値が要る（--help を参照）
lsp-warn-tones-reload = 警告: 音色集を読み直せませんでした（{ $path }）。読める状態になるまで前の音色集のままにします
