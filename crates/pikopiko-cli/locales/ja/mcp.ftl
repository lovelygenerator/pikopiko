# MCP サーバー（pikopiko-mcp）の文言。キーはどの言語も同じにする（ビルドのたびに ftl-check が確かめる）。
# コマンドライン（使い方と標準エラー出力のメッセージ）の文言と、AI が読むツールのエラーの文。
# 使い方の誤りは lingokit を通して clap が出す（cli.ftl の `cli-error-<種類>`）。
# ツールの説明と使い方の案内は pikopiko のコア（locales/tools-*.ftl）にある。

## 使い方

mcp-about = pikopiko の MCP サーバー（標準入出力）
mcp-arg-out-dir =
    render_mml が WAV を書くフォルダ（既定: 一時フォルダの pikopiko-mcp）。
    ここ以外には書かない
mcp-arg-max-seconds = render_mml で書き出す長さの上限（秒、既定 120）
mcp-after-help =
    言語: --lang、PIKOPIKO_LANG（en / ja）、LC_ALL、LC_MESSAGES、LANG、なければ OS の設定。
    AI が読むツールの説明と使い方の案内は英語。
    PIKOPIKO_MCP_LOCALIZE_SCHEMA=true にすると表示の言語にする。
mcp-config-example = MCP クライアントの設定例（claude_desktop_config.json など）:

## コマンドラインの誤り

mcp-err-bad-seconds = --max-seconds の値 `{ $value }` は正の数にする
mcp-err-serve = サーバーのエラー: { $error }

## ツールのエラーと注記（AI が読む。`error`・`hex_omitted`・`audio_omitted` の欄）

mcp-tool-unknown-dialect = 方言 `{ $name }` はない（使える方言: { $names }）
mcp-tool-too-large = MML が大きすぎる（includes を含めて { $total } バイト。{ $max } バイトまで）
mcp-tool-failed = MML にエラーが { $errors } 件あるので{ $what }できない。diagnostics の suggestion を参考に直して、check_mml で確かめてからやり直す
mcp-tool-what-describe = 曲の概要を調べることが
mcp-tool-what-build = バイナリに変換することが
mcp-tool-what-render = WAV に書き出すことが
mcp-tool-encode-failed = バイナリに変換できない: { $error }
mcp-tool-hex-omitted = { $bytes } バイトは大きすぎて文字列では返せない（{ $max } バイトまで。`--max-inline` で上げるか、`pikopiko build -o` でファイルに書く）
mcp-tool-bad-sample-rate = sample_rate { $value } は範囲外（{ $min }〜{ $max }）
mcp-tool-bad-loops = loops { $value } は範囲外（0〜{ $max }）
mcp-tool-bad-fade = fade { $value } は範囲外（{ $min }〜{ $max } 秒）
mcp-tool-bad-lufs = lufs { $value } は範囲外（{ $min }〜{ $max } LUFS）
mcp-tool-bad-eq = eq の「{ $item }」が読めない（名前: { $names }。バンド: lowcut1:HZ、highcut1:HZ、lowcut:HZ[:Q]、highcut:HZ[:Q]、lowshelf:HZ:DB、highshelf:HZ:DB、peak:HZ:DB[:Q]。, でつなぐ）
mcp-tool-eq-too-many = eq のバンドは { $max } 個まで
mcp-tool-bad-name = name は英数字・`_`・`-` だけの 1〜64 文字（拡張子は付けない）にする
mcp-tool-ref-no-dir = reference には参照音のフォルダーが要る：サーバーを --ref-dir（か PIKOPIKO_MCP_REF_DIR）を付けて起動する
mcp-tool-ref-bad-name = reference は参照音のフォルダーの直下のファイル名だけにする（フォルダー・`..`・絶対パスは使えない）: { $name }
mcp-tool-ref-read = 参照音 { $name } を読めない: { $error }
mcp-tool-ref-not-wav = 参照音 { $name } は WAV ではない（先に WAV に変換する）
mcp-tool-ref-truncated = 参照音 { $name } は途中で切れている（塊がファイルの終わりを越えている）
mcp-tool-ref-unsupported = 参照音 { $name } は読めない WAV の符号化（形式 { $format }、{ $bits } bit。16・24 bit の PCM か 32 bit の浮動小数点にする）
mcp-tool-ref-note = 音名 { $note } を読めない（例 c5、f+4、b-3）
mcp-tool-ref-range = 参照音の使う部分が空か、ファイルの外（reference_from・reference_to・reference_release を確かめる）
mcp-tool-too-long = 書き出す長さが { $secs } 秒になり、上限の { $max } 秒を超える。曲を短くするか、loops を減らす
mcp-tool-write-failed = { $path } に書けない: { $error }
mcp-tool-audio-omitted = WAV が { $bytes } バイトで、埋め込める { $max } バイトを超える。path のファイルを使う
mcp-tool-stems-vgm = stems は format の vgm・vgz と一緒に使えない（VGM はレジスタの書き込みの記録で、音を作らない）。format は wav にする
mcp-tool-stems-too-long = ステムを書くと曲を { $renders } 回（曲全体と { $tracks } トラック）、合わせて { $secs } 秒書き出すことになり、上限の { $max } 秒を超える。曲を短くするか、loops を減らすか、stems を外す
mcp-tool-tracks-omitted = トラックごとの数値は省いた：測るには曲を { $renders } 回、合わせて { $secs } 秒書き出すことになり、上限の { $max } 秒を超える
mcp-tool-render-aborted = 書き出しが異常終了した
mcp-tool-what-edit-timbre = 音色を直すことが
mcp-tool-what-measure-tone = 音色を測ることが
mcp-tool-what-format = 整形することが
mcp-tool-bad-width = width { $value } は範囲の外です（0〜{ $max }）
mcp-tool-what-transpose = 移調することが
mcp-tool-bad-semitones = semitones { $value } は範囲の外です（-48〜48）
mcp-tool-no-track = トラック { $name } はありません（トラック：{ $names }）
mcp-tool-unknown-format = 音のファイルの形式 { $name } はない（wav, mp3）
mcp-tool-bad-track = { $value } はトラックにできない（英字 1 文字、A〜Z）
mcp-tool-bad-octave = { $value } はオクターブのずらしにできない（-4〜4 の整数）
mcp-tool-mp3-unavailable = { $path } に書けない: MP3 に対応せずに組み立てたサーバー（mp3 機能がない）。format は wav にする
mcp-tool-unknown-render-format = 書き出しの形式 { $name } はない（wav, vgm, vgz）
mcp-tool-vgm-failed = VGM にできない: { $error }
mcp-tool-vgm-unavailable = VGM に書けない: VGM に対応せずに組み立てたサーバー（vgm 機能がない）。format は wav にする
mcp-tool-mp3-failed = { $path } に書けない: MP3 のエンコーダが受け付けなかった
mcp-tool-unknown-category = 音色の種類 { $name } はない（{ $names }）
mcp-tool-unknown-synth = 音源 { $name } はない（{ $names }）
mcp-tool-unknown-library = 音色集 { $name } はない（{ $names }）
mcp-tool-unknown-instrument = 楽器 { $name } の音色はない（{ $names }）
mcp-tool-unknown-target = 直す場所 `{ $name }` はない（直せる場所: { $names }）。トラックは `A`、マクロは `$名前` と書く
mcp-tool-unknown-preset = 音源 { $synth } にプリセット `{ $name }` はない（使える名前: { $names }）
mcp-tool-unknown-knob = 音源 { $synth } につまみ `{ $name }` はない（使える名前: { $names }）
mcp-tool-bad-knob-steps = つまみ { $name } の段 { $value } は範囲外（-{ $max }〜{ $max }）
mcp-tool-unknown-param = 音源 { $synth } にパラメータ `{ $name }` はない（使える名前: { $names }）
mcp-tool-edit-timbre-invalid = 書き換えた結果が誤りになるので、音色を直せない。diagnostics を見て値を範囲に収める

## resources と prompts
mcp-resource-spec = MML の文法仕様（ツール get_spec と同じ）
mcp-resource-synths = すべての音源の説明：音色・パラメータ・オプション・プリセット（list_synths と同じ）
mcp-resource-synth = 音源 { $name } の説明（list_synths の only 指定と同じ）
mcp-resource-tone = 音色集のファイル { $file }（get_tones と同じ）。曲では #include で読む
mcp-resource-not-found = resource { $uri } はない
mcp-prompt-compose = 曲を順に作る手順：仕様を読み、MML を書き、検査して直し、数値で確かめる
mcp-prompt-fix_diagnostics = check_mml の診断を読んで、MML の誤りと警告を直す
mcp-prompt-design_timbre = 音色を 1 つ作る手順：書いて、measure_tone で測り、目安に合わせて直す
mcp-prompt-arg-genre = 曲のジャンルや雰囲気（例：ハイテック・フルオン）
mcp-prompt-arg-tempo = テンポ（BPM、省略できる）
mcp-prompt-arg-length = 長さ（例：32 小節、省略できる）
mcp-prompt-arg-mml = 直したい MML
mcp-prompt-arg-sound = 作りたい音をことばで（例：柔らかく暖かいパッド）
mcp-prompt-arg-synth = 音源の名前（省略できる。既定は va）
mcp-prompt-missing-arg = prompt { $prompt } には引数 { $arg } が要る
mcp-prompt-unknown = prompt { $name } はない（名前：{ $names }）
mcp-prompt-body-compose =
    pikopiko で「{ $genre }」の曲を作ってください。テンポ：{ $tempo }。長さ：{ $length }（空の項目は自分で決める）。
    1. get_spec（または resource の pikopiko://spec）で文法を、list_synths で音源を読む。音色は全部を手で書かず、プリセットと音色集（get_tones、#include）を使う。
    2. 先に計画（構成・小節数・調・コード進行）を書いてから MML を書く。
    3. 音符と一緒に強弱（v）も書く：旋律は 2〜4 小節で 1 つの山、ハイハットは 3 段、スネアの前後に弱い音。4・8 小節ごとに 1〜2 トラックを変える。@mark で場面を分け、いちばん大きい場面の手前は音数を減らす。
    4. check_mml で検査し、誤りをすべて直す。警告も読む。ok が true になるまで繰り返す。
    5. describe_mml で、長さ・音数・音域を計画と比べる。
    6. render_mml の stats を読む：無音でも割れてもいけない。音色は edit_timbre で直す。
    7. render.sections.mix の hints を読み、強弱 → 刻み → 場面の音量差 → 広がり → 最大値の順に 1 つずつ直して、書き出し直す（くわしくは resource の pikopiko://guide/finishing）。わざとそうした所は残してよい。良くなったかは人に前後を聴いてもらう。
mcp-prompt-body-fix_diagnostics =
    この MML を、check_mml で誤りが出ないように直してください。check_mml を呼び、診断（コード・位置・suggestion）を 1 つずつ読み、必要なところだけ直して、ok が true になるまで呼び直す。そのあと警告も読む。曲の内容は変えない。

    { $mml }
mcp-prompt-body-design_timbre =
    音源「{ $synth }」で、次の音色を作ってください：{ $sound }。
    1. list_synths で音源を読み、音色集（get_tones）に近い音色がないか探す。
    2. 音色を書き、edit_timbre（つまみ）で整え、その種類で measure_tone を実行する。
    3. 測った値を目安の範囲と比べ、外れた項目を直して繰り返す。最後に提案された %gain を入れる。
mcp-arg-max-inline = build_mml が文字列で返すバイナリの大きさの上限（バイト、32k = 32768、既定 32k）
mcp-err-bad-inline = --max-inline の値 `{ $value }` は正の大きさにする（例：65536、64k）
mcp-tool-bad-inline = inline の書き方 `{ $value }` は使えない（名前：{ $names }）
mcp-resource-guide-mml = 取扱説明書：MML の書き方
mcp-resource-guide-ai = 取扱説明書：生成AIと pikopiko-mcp の使い方
mcp-resource-guide-finishing = 取扱説明書：曲を仕上げる（強弱・刻み・場面の音量差・広がり・最大値）
mcp-arg-tones = 自作の音色集のフォルダー（複数可。環境変数 PIKOPIKO_TONES でも指定できる）。#include "@名前/種類" で読む
mcp-arg-ref_dir = measure_tone が比べる参照音（WAV）のフォルダー（環境変数 PIKOPIKO_MCP_REF_DIR でも指定できる）。この直下のファイルだけを読む
mcp-arg-sample_dir = #sample・#wavetable の録音（WAV）を読むフォルダー（環境変数 PIKOPIKO_MCP_SAMPLE_DIR でも指定できる）。曲に書いたパスはこのフォルダーからの相対で、外のファイルは読まない
mcp-err-tones-read = 音色集のファイル { $path } を読めない：{ $error }
mcp-err-tones-toml = { $path } が TOML として読めない
mcp-err-tones-field = { $path }：項目 `{ $field }` がない、または形が違う
mcp-err-tones-name = { $path }：`{ $name }` は名前に使えない（英小文字・数字・`_` だけ）
mcp-warn-tones-clash = 警告：音色集 `{ $name }` は組み込みの音色集と同じ名前なので、組み込みのほうが読まれる（名前を変えてください）
mcp-arg-synth_def = 派生音源の定義ファイル（TOML。複数可。環境変数 PIKOPIKO_SYNTHS でも指定できる）。組み込みの音源のチャンネル数・音色・パラメータの範囲を絞り、新しい名前で使えるようにする
mcp-err-synthdef-read = 音源の定義ファイル { $path } を読めない：{ $error }
mcp-err-synthdef-toml = { $path } が TOML として読めない
mcp-err-synthdef-field = { $path }：項目 `{ $field }` がない、または形が違う
mcp-err-synthdef-derive = { $path }（`{ $name }`）：{ $error }
mcp-arg-http = 標準入出力のかわりに、このアドレス（例 127.0.0.1:8080）で Streamable HTTP で受ける。mcp-http 機能が要る。ファイルは書かず、音は結果に埋めて返す
mcp-arg-token = HTTP のクライアントが送る Bearer トークン（環境変数 PIKOPIKO_MCP_TOKEN でも指定できる）。ループバックでないアドレスでは必須
mcp-arg-allow_host = HTTP サーバーが Host ヘッダーで受ける名前（複数可。localhost の外へ出すときに要る。例 example.com:8080）
mcp-arg-max_concurrency = HTTP サーバーが同時に処理する数（既定 4）。超えた要求は 503
mcp-err-http-unavailable = このビルドは HTTP に対応していない（mcp-http 機能をつけて組み立ててください）
mcp-err-bad-http-addr = --http のアドレス { $value } を読めない（例 127.0.0.1:8080）
mcp-err-http-token-required = { $addr } で --http を使うにはトークンが要る（--token か PIKOPIKO_MCP_TOKEN）。トークンなしで開けるのは 127.0.0.1 などのループバックだけ
mcp-err-http-empty-token = トークンが空
mcp-err-bad-concurrency = --max-concurrency の値 { $value } を読めない（1 以上の整数）
mcp-http-listening = http://{ $addr }/ で待ち受けている（Streamable HTTP。Ctrl-C で止める）
mcp-tool-audio-too-big = 結果が { $bytes } バイトで、このサーバーが返せる { $max } バイトを超える。曲を短くする（か sample_rate を下げる）
