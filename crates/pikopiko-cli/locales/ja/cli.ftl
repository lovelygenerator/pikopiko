# コマンドラインツール（pikopiko）の文言。キーはどの言語も同じにする（ビルドのたびに ftl-check が確かめる）。
# 使い方と使い方の誤りは lingokit を通して clap が出す：コマンドは `cli-<コマンド>-about`、
# 引数は `cli-<コマンド>-arg-<id>` か `cli-arg-<id>`、clap の誤りは `cli-error-<種類>`。

## 使い方

cli-about = MMLを解析してチップチューンを鳴らす
cli-check-about = 文法を検査して診断を出す
cli-info-about = トラック数、演奏時間、音域などを出す
cli-render-about =
    WAV（16bit ステレオ、既定 44100Hz）に書き出す。
    --loops でループ点へ N 回戻った分まで書き出す
cli-build-about =
    イベント列バイナリ（no_std のランタイム用）に変換し、大きさの内訳を出す。
    --max-size を超えたら、書き出したうえで終了コード 1
cli-spec-about = MML文法仕様を出す（生成AIに渡す用）
cli-synths-about = 使える音源と、その音色・パラメータ・オプション
cli-library-about = 組み込みの音色集（#include "@va/bass"）の音色を一覧にする
cli-library-arg-library = この音色集だけ（@va、@va/bass）
cli-dx7-about =
    Yamaha DX7 のパッチ（SysEx）を va の @15 の音色（MML のマクロの行）に変える。
    変換は近似なので、音量は `pikopiko tone` で測って %gain を直す
cli-dx7-arg-file = DX7 のファイル（32 ボイスのバンク .syx・1 ボイスのダンプ・詰めた 1 ボイス。標準入力は使えない）
cli-dx7-arg-voice = このボイスだけ（1 から数える。バンクは 32 個）
cli-dx7-arg-list = ボイスの名前を並べるだけ
cli-dx7-arg-name = 変換した音色のマクロ名（--voice か、ボイスが 1 つのファイルのときだけ）
cli-dx7-list-line = { $n }: { $name }（アルゴリズム { $algorithm }）
cli-err-dx7-voice = --voice は 1 から { $max } の整数
cli-err-dx7-name-needs-voice = --name は --voice（かボイスが 1 つのファイル）と一緒に使う
cli-err-dx7-no-va = このビルドには va 音源がないので、DX7 のパッチは変換できない
cli-tone-about =
    1 つの音色を種類ごとの試聴フレーズで鳴らして測る（音量・立ち上がり・余韻・帯域など）。
    目安から外れた項目と、目安の音量にそろえる %gain の倍率を出す
cli-play-about =
    その場で鳴らす。--track はそのトラックだけ、--from は開始位置、
    --buffer は出力のバッファの大きさ（小さいほど遅れが小さい）

cli-arg-lang = 表示の言語（en / ja）。PIKOPIKO_LANG より優先
cli-arg-file = MML のファイル（- なら標準入力）
cli-arg-dialect =
    既定の方言（pikopiko / classic / classic-reversed）。
    曲の先頭の #dialect が優先される
cli-arg-json = JSON で出す
cli-arg-output = 書き出すファイル
cli-render-arg-rate = サンプルレート（8000〜192000、既定 44100）
cli-render-arg-loops = ループ点へ N 回戻った分まで書き出す（1〜1000）
cli-render-arg-eq = 書き出す前にかける出力の EQ（famicom、small-speaker、subsonic、lowcut:150、peak:2500:-4 など。, でつなぐ）
cli-build-arg-max_size = 大きさの上限（バイト。例: 4096、16k なら 16384）
cli-play-arg-track = このトラックだけ鳴らす
cli-play-arg-from = 開始位置（90、1:30、1:30.5 など）
cli-play-arg-looping = ずっと繰り返す（Ctrl-C で止める）
cli-play-arg-loops = N 回繰り返す（1〜1000）
cli-play-arg-buffer = 出力のバッファの大きさ（フレーム数、16〜16384）

cli-tone-arg-category = 音色の種類（lead、pluck、pad、chord、bell、keys、vocal、strings、guitar、bass、kick、snare、hat、crash、tom、fx、perc、brass）
cli-tone-arg-file = 音色を書いたファイル（最後の行が @n %… か $名前 = … のマクロの行、その前に @env などの定義や #include を置ける。音色集の音色は $名前 だけでよい。- なら標準入力）
cli-tone-arg-synth = 鳴らす音源（既定 va）
cli-tone-arg-output = 測るために鳴らした音も WAV に書き出す（名前が .mp3 で終われば MP3）
cli-tone-arg-alias = 折り返し雑音も測る（試聴を 4 倍のレートでも鳴らすので時間がかかる）
cli-tone-arg-reference = 比べる参照音（WAV。16・24 bit の PCM か 32 bit の浮動小数点）。音色のファイルを渡さなければ、参照音だけを測る
cli-tone-arg-ref_from = 参照音の使う部分の始め（ファイルの頭からの秒。既定は頭）
cli-tone-arg-ref_to = 参照音の使う部分の終わり（ファイルの頭からの秒。既定は終わり）
cli-tone-arg-ref_release = 参照音で音を離した位置（ファイルの頭からの秒。既定は使う部分の終わり）
cli-tone-arg-ref_note = 参照音の基音の音名（c5、f+4、b-3。o4 の a = 440Hz）。なければ harm を比べない
cli-after-help =
    <FILE> に - を指定すると標準入力から読む。
    言語: --lang、PIKOPIKO_LANG（en / ja）、LC_ALL、LC_MESSAGES、LANG、なければ OS の設定。
    終了コード: 0 成功 / 1 MMLにエラーがある / 2 使い方や入出力の誤り

## 使い方の誤りと入出力のエラー

cli-err-unknown-dialect = 方言 { $name } はない（{ $names }）
cli-err-bad-time = --from の時刻 { $value } が読めない（例: 90、1:30、1:30.5）
cli-err-loops-range = --loops は 1〜1000 の整数
cli-err-bad-size = --max-size の { $value } が読めない（例: 4096、16k）
cli-err-buffer-range = --buffer は 16〜16384 の整数（フレーム数）
cli-err-rate-range = --rate は 8000〜192000 の整数
cli-err-eq-item = --eq の「{ $item }」が読めない（名前: { $names }。バンド: lowcut1:HZ、highcut1:HZ、lowcut:HZ[:Q]、highcut:HZ[:Q]、lowshelf:HZ:DB、highshelf:HZ:DB、peak:HZ:DB[:Q]）
cli-err-eq-too-many = --eq のバンドは { $max } 個まで
cli-err-unknown-library = 音色集 { $name } はない（{ $names }）
cli-err-read-stdin = 標準入力を読めない: { $error }
cli-err-read-file = { $path } を読めない: { $error }
cli-err-write-file = { $path } に書けない: { $error }
cli-err-no-track = トラック { $name } はない（{ $names }）
cli-err-from-too-late = --from { $secs } 秒は曲の長さ（{ $length } 秒）を超えている
cli-err-no-audio = この pikopiko は audio 機能なしでビルドされているので play を使えない
cli-err-audio = 音声出力のエラー: { $error }
cli-err-encode = イベント列バイナリに変換できない: { $error }
cli-err-json = JSON を書き出せない
cli-err-mp3-unavailable = { $path } に書けない: MP3 に対応していない組み立て（mp3 機能がない）
cli-err-mp3-failed = { $path } に書けない: MP3 のエンコーダが受け付けなかった
cli-err-unknown-category = 音色の種類 { $name } はない（{ $names }）

## check

cli-diag-suggestion = 修正候補
cli-check-ok = ok: エラーなし（警告 { $warnings } 件）
cli-check-failed = エラー { $errors } 件、警告 { $warnings } 件

## info

cli-info-title = 曲名
cli-info-composer = 作曲者
cli-info-artist = アーティスト
cli-info-copyright = 著作権
cli-info-comment = コメント
cli-info-duration = 演奏時間: { $secs } 秒（{ $ticks } tick, ppq { $ppq }）
cli-info-tempo = テンポ: { $tempos }
cli-info-key = 調（推定）: { $name }（確からしさ { $confidence }）
cli-info-synth = 音源: { $synth }
cli-info-tracks = トラック: { $count }
cli-info-notes = 音数
cli-info-range = 音域
cli-info-range-value = { $low }〜{ $high }
cli-info-tones = 音色
cli-info-envelopes = エンベロープ

## synths

cli-synths-aliases = 別名: { $aliases }
cli-synths-summary = トラック: { $tracks } 本まで / 同時発音数（1 トラックの和音の音の数）: { $polyphony } / 既定の音色: @{ $tone }
cli-synths-scope-track = トラック
cli-synths-scope-synth = 音源全体
cli-synths-param = %{ $name }={ $min }〜{ $max }（既定 { $default }、{ $scope }）: { $description }
cli-synths-option = #synth { $synth } { $name }=<{ $values }>（既定 { $default }）: { $description }
cli-synths-presets = プリセット（下の行を曲の先頭に書き、トラックで $名前 と呼ぶ）:
cli-synths-knobs = 大まかなつまみ（段は -5〜+5。下の行は 1 段あたりの変化量。MCP の edit_timbre で使える）:

## render、build、play

cli-render-done = { $path } に書き出した（{ $secs } 秒、{ $rate } Hz）
cli-build-done = { $path } に書き出した：{ $total } バイト（ヘッダー { $header }{ $envelopes }、トラック { $tracks }。後方参照なしなら { $uncompressed } バイト）
cli-build-envelopes = （うちエンベロープ表 { $bytes }）
cli-build-over = 大きさが予算を超えた：{ $total } バイト（予算 { $max } バイト、{ $over } バイト超過）
cli-play-status = 再生中: { $secs } 秒、{ $rate } Hz、音源 { $synth }{ $mode }{ $buffer }
cli-play-loops = 、ループ { $count } 回
cli-play-loop-forever = 、ループ（Ctrl-C で止める）
cli-play-buffer = 、バッファ { $frames } フレーム

## tone

cli-tone-header = 音色の測定（種類 { $category }、音源 { $synth }）
cli-tone-ok = 目安の中に収まっている
cli-tone-out = 目安から外れた: { $metric } = { $value }（目安 { $range }）
cli-tone-gain = 目安の音量まで { $db } dB（%gain={ $gain }。今の %gain に { $factor } を掛けた値）
cli-tone-gain-none = この音源には %gain がない（音量は曲の v で決める）。音量・最大値・帯域の割合は目安と比べていない
cli-tone-layer-gain = 層 { $layer }：%gain={ $gain }（層の %gain に同じ倍率を掛けた値）
cli-tone-similar = 近い音色: { $name }（距離 { $distance }）
cli-tone-too-close = 似すぎ: { $name }（距離 { $distance }。別の音色にするなら、もっと離す）
cli-tone-wrote = 試聴の音を { $path } に書き出した
cli-tone-reference-header = 参照音: { $path }
cli-tone-col-ours = こちら
cli-tone-col-reference = 参照
cli-tone-col-diff = 差
cli-tone-distance = 参照音との距離: { $distance }（音量の差 { $gain } dB。これは %gain で直す）
cli-tone-top-diffs = 違いの大きい項目（差、大きさ。1 ほどではっきり違う）:
cli-tone-bands-diff = 帯域ごとの差（dB、こちら − 参照。- はこちらが足りない）:
cli-err-tone-nothing = 音色のファイルか --ref（または両方）を渡す
cli-err-ref-seconds = 参照音の時刻 { $value } を読めない（秒。例 1.5、0:01.5）
cli-err-ref-not-wav = { $path } は WAV ではない（先に WAV に変換する）
cli-err-ref-truncated = { $path } は途中で切れている（塊がファイルの終わりを越えている）
cli-err-ref-unsupported = { $path } は読めない WAV の符号化（形式 { $format }、{ $bits } bit。16・24 bit の PCM か 32 bit の浮動小数点にする）
cli-err-ref-note = 音名 { $note } を読めない（例 c5、f+4、b-3）
cli-err-ref-range = 参照音の使う部分が空か、ファイルの外（--ref-from・--ref-to・--ref-release を確かめる）
cli-render-arg-fade = 最後の SECS 秒をコサイン形の曲線でフェードアウトする（0.1〜60）
cli-render-arg-lufs = 書き出す音全体のゲインを、統合ラウドネスの目標（LUFS、-40〜-5）に合わせる。リミッターではなくゲインだけ：最大値を -1 dBFS までに止めるので、最大値の高い曲は目標まで上がらないことがある
cli-err-lufs-range = --lufs は -40〜-5 の数
cli-render-lufs-done = ラウドネス { $measured } LUFS → { $target } LUFS（ゲイン { $gain } dB）
cli-render-lufs-limited = 最大値が -1 dBFS を超えるので、目標までは上げなかった（もっと大きくするなら、曲でリミッターを使う）
cli-render-lufs-silent = 測るものがない（無音）ので --lufs は飛ばした
cli-render-arg-stems = トラックごとの WAV も DIR に書く（<名前>_<トラック>.wav。曲全体と同じマスターの処理を通すので、ステムを足しても曲全体にはならない）
cli-err-fade-range = --fade は 0.1〜60 の秒数
cli-render-stem-done = トラック { $track } を { $path } に書き出した
cli-play-arg-watch = ファイル（と #include したファイル）が変わったら読み込み直し、位置を保って鳴らし続ける（Ctrl-C で止める）
cli-play-arg-watch_interval = --watch でファイルを見る間隔（ミリ秒、50〜5000、既定 250）
cli-err-watch-interval-range = --watch-interval は 50〜5000 の整数（ミリ秒）
cli-err-watch-stdin = --watch はファイルが要る（標準入力は見張れない）
cli-watch-start = { $count } 個のファイルを見張っている（{ $secs } 秒）。保存すると読み込み直す
cli-watch-reloaded = 読み込み直した（{ $secs } 秒）
cli-watch-kept = 前の版を鳴らし続ける
cli-fmt-about = 空白を整えて長い行を折り返す（曲の音は変わらない）
cli-fmt-arg-write = 表示せずにファイルを上書きする
cli-fmt-arg-check = 整形が要るなら終了コード 1（何も出さない）
cli-fmt-arg-width = この文字数を超えるトラック行を折り返す（0 は折り返さない、既定 100）
cli-err-fmt-width-range = --width は 0〜1000 の整数
cli-err-fmt-stdin-write = --write はファイルが要る（標準入力は上書きできない）
cli-fmt-needed = { $path } は整形が必要
cli-fmt-written = { $path } を整形した
cli-fmt-unchanged = { $path } は整形済み
cli-build-arg-inline = バイナリを文字列でも出す：hex・base64・rust（`pub static SONG: [u8; N]`）
cli-err-bad-inline = --inline は { $names } のどれか（`{ $value }` は使えない）
cli-fmt-arg-normalize = 省略記法 mp / ep / en（解除は mpof / epof / enof）を @ の形（@vib・@detune・@arp）に書き換える
cli-render-arg-report = 書き出した曲の区間ごとの音量・帯域・広がりの数値を出す（区間は @mark から、なければ 8 小節ごと）と、トラックが複数あるときはトラックごとの表を出す
cli-render-arg-json = --report と一緒に使うと JSON で出す
cli-render-report-header = 区間          小節    開始    音量dB    最大dB   低域  高域    広がり
cli-render-report-total = 全体
cli-render-report-tracks-header = トラック        RMS dB   音量dB    最大dB   低域  高域    広がり
cli-render-report-loud-jump = 区間 { $section }：前の区間より { $value } dB 変わる（6 dB 以上の差）
cli-render-report-near-clipping = 区間 { $section }：最大値が { $value } dB で、割れる手前
cli-render-report-low-heavy = 区間 { $section }：低域（250Hz 未満）の力が { $value } と偏っている
cli-render-arg-vgm_gzip = .vgm の出力を gzip で圧縮する（.vgz の名前なら指定しなくても圧縮する）
cli-render-vgm-done = VGM { $path } に書き出した（{ $bytes } バイト）
cli-err-vgm = VGM にできない：{ $error }
cli-err-vgm-disabled = このビルドには VGM の出力がない（`vgm` 機能をつけてビルドする）
cli-arg-tones = 自作の音色集のフォルダー（#include "@名前/種類" で読む。複数可。環境変数 PIKOPIKO_TONES でも指定できる）
cli-err-tones-read = 音色集のファイル { $path } を読めない：{ $error }
cli-err-tones-toml = { $path } が TOML として読めない
cli-err-tones-field = { $path }：項目 `{ $field }` がない、または形が違う
cli-err-tones-name = { $path }：`{ $name }` は名前に使えない（英小文字・数字・`_` だけ）
cli-warn-tones-clash = 警告：音色集 `{ $name }` は組み込みの音色集と同じ名前なので、組み込みのほうが読まれる（名前を変えてください）
cli-library-user-header = 自作の音色集：
cli-library-arg-check = 自作の音色集のフォルダーを検査する（名前・誤り・説明・目安・似すぎ）
cli-check-level-error = 誤り
cli-check-level-warning = 警告
cli-check-clash = 組み込みの音色集と同じ名前なので、組み込みのほうが読まれる（名前を変えてください）
cli-check-no-description = 今の言語の説明がない（pikopiko-tones.toml に足してください）
cli-check-no-synth = 対象の音源 `{ $synth }` がない（音源：{ $names }）
cli-check-unknown-kind = この種類には試聴フレーズがなく、音色を測れない（種類：{ $names }）
cli-check-dup-tone = この音色集の中で音色の名前が重なっている
cli-check-compile = 解析できない：{ $error }
cli-check-gain = 音量が目安から { $db } dB ずれている（%gain を { $gain } にする）
cli-check-too-close = 既存の音色 `{ $name }` に近すぎる（距離 { $distance }）。もっと変えるか、入れない
cli-check-summary = 音色 { $tones } 個を検査：誤り { $errors } 件、警告 { $warnings } 件
cli-arg-synth_def = 派生音源の定義ファイル（TOML。複数可。環境変数 PIKOPIKO_SYNTHS でも指定できる）。組み込みの音源のチャンネル数・音色・パラメータの範囲を絞り、新しい名前で使えるようにする
cli-err-synthdef-read = 音源の定義ファイル { $path } を読めない：{ $error }
cli-err-synthdef-toml = { $path } が TOML として読めない
cli-err-synthdef-field = { $path }：項目 `{ $field }` がない、または形が違う
cli-err-synthdef-bad-name = { $path }：`{ $name }` は音源の名前に使えない（英小文字で始め、英小文字・数字・`-`・`_` だけ）
cli-err-synthdef-name-taken = { $path }：音源の名前 `{ $name }` はすでに使われている
cli-err-synthdef-unknown-base = { $path }：`{ $name }` の土台の音源 `{ $base }` がない（土台にできるのは組み込みの音源だけ）
cli-err-synthdef-bad-channels = { $path }：`{ $name }` のチャンネル数 { $value } は範囲の外（1〜{ $max }）
cli-err-synthdef-unknown-tone = { $path }：`{ $name }` の音色 { $tone } は土台の音源にない
cli-err-synthdef-unknown-param = { $path }：`{ $name }` のパラメータ `{ $param }` は土台の音源にない
cli-err-synthdef-bad-param-range = { $path }：`{ $name }` の `{ $param }` の範囲が土台の範囲の外（または min <= default <= max でない）
cli-err-synthdef-too-late = { $path }：音源の一覧を使いはじめたあとなので `{ $name }` を登録できない
