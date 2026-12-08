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
lsp-err-synthdef-derive = { $path }（`{ $name }`）：{ $error }
lsp-warn-tones-clash = 警告：音色集 `{ $name }` は組み込みの音色集と同じ名前なので、組み込みのほうが読まれる（名前を変えてください）
lsp-err-missing-value = オプション `{ $option }` には値が要る（--help を参照）
lsp-warn-tones-reload = 警告: 音色集を読み直せませんでした（{ $path }）。読める状態になるまで前の音色集のままにします
