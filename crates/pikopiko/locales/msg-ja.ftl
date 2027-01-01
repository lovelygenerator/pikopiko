# pikopiko の診断の文（キーは `diag-<コード>-<名前>`。`msg!` で作る文の型）と、文の中で使う言葉
# （`term-<名前>`）。build.rs（pikopiko-textgen）が表にして埋め込む。どの言語も同じキーと値の名前を持つ。

diag-E0101-char = 使えない文字 `{ $char }`
diag-E0101-comma = `,` は加速・減速（`t140,2`）の中だけで使う
diag-E0101-unknown-at-command = 使えない `@` コマンド `@{ $word }`（使えるのは `@env` `@vib` `@detune` `@arp`）
diag-E0102-uppercase = コマンドは小文字で書く（大文字は行頭のトラック名だけ）: `{ $char }`
diag-E0103-too-large = 数値が大きすぎる
diag-E0104-sharp = シャープは `+` で書く（`#` は使えない）
diag-E0201-no-track = 行頭にトラック名（`A`〜`Z`）がない
diag-E0202-after = `{ $cmd }` の直後に{ $what }が必要（空白は入れない）
diag-E0202-after-sign = `{ $cmd }` の符号の直後に{ $what }が必要（空白は入れない）
diag-E0202-gate-cut = `q%` の直後に切り詰める tick 数が必要（全音符 = 1920）
diag-E0202-length = `l` の直後に音長が必要（空白は入れない）
diag-E0202-param-ramp = `,` の直後に、値を変えていく長さ（音長）が必要（例 `%cutoff=100,2`。空白は入れない）
diag-E0202-tempo-decimal = テンポの小数点の直後に数字が必要（例 `t128.5`。空白は入れない）
diag-E0202-tempo-ramp = `,` の直後に、テンポを変えていく長さ（音長）が必要（例 `t140,2`。空白は入れない）
diag-E0203-missing = `]` の直後にループ回数が必要
diag-E0204-no-note = `^` の前に音符か休符がない
diag-E0205-outside = `|` はループ `[ ... ]` の中でだけ使える
diag-E0206-twice = 1つのループに `|` は1つまで
diag-E0207-unclosed = `[` が閉じていない
diag-E0208-unopened = 対応する `[` のない `]`
diag-E0209-macro-name-missing = `$` の後にマクロ名がない（英数字と `_` が使える）
diag-E0210-chord-to-note = 和音の後の `&` の次は和音にする（和音を伸ばすときは `^`）
diag-E0210-after-portamento = ポルタメント `{"{"} {"}"}` の後に `&` は使えない（`^` で伸ばす）
diag-E0210-no-note-after = `&` の後に音符がない
diag-E0210-no-note-after-tie = `&` の後に音符がない（`&` は音符と音符をつなぐ）
diag-E0210-no-note-before = `&` の前に音符がない（`&` は音符と音符をつなぐ）
diag-E0212-stray = `{ $cmd }` がどのコマンドにもついていない（コマンドとの間に空白は入れない）
diag-E0212-transpose-plus = 移調 `k` の正の値には `+` を付けない（`k3` と書く。`+` が要るのは相対音量 `v+2`）
diag-E0213-twice = 臨時記号は1つの音符に1つまで
diag-E0214-space = トラック名の後には空白が必要（コマンドは小文字で書く）
diag-E0215-unknown = 知らない指令 `#{ $name }`（使える指令: { $names }）
diag-E0215-renamed = 指令 `#{ $name }` は `#{ $new }` に変わった
diag-E0216-missing = `#dialect` の後に方言の名前が必要（{ $names }）
diag-E0216-unknown = 方言 `{ $name }` はない（使える方言: { $names }）
diag-E0217-sample-position = `#sample` はトラック行・マクロ行・定義の行より前に書く
diag-E0217-wavetable-position = `#wavetable` はトラック行・マクロ行・定義の行より前に書く
diag-E0217-include-position = `#include` はトラック行・マクロ行・定義の行より前に書く
diag-E0217-position = `#{ $name }` はトラック行とマクロ行より前に書く
diag-E0218-synth = `#synth` は1回だけ書ける
diag-E0218-dialect = `#dialect` は1回だけ書ける（{ $line }行目で指定済み）
diag-E0218-frame = `#frame` は1回だけ書ける（{ $line }行目で指定済み）
diag-E0218-meter = `#meter` は1回だけ書ける（{ $line }行目で指定済み）
diag-E0218-swing = `#swing` は 1 回だけ書ける（{ $line } 行目に書いてある）
diag-E0218-twice = `#{ $key }` は1回だけ書ける（{ $line }行目で指定済み）
diag-E0219-param-syntax = パラメータは `%名前=数値` と書く（空白なし、名前は小文字）
diag-E0219-word = 値に名前を書けるのは `%bus` だけ（`#bus` で定義したバス、`%bus=drums`）。`%{ $name }` は数で、`,音長` なしで書く
diag-E0220-env-name-missing = `@env` の後にエンベロープ名がない（英数字と `_` が使える）
diag-E0220-tilde-name-missing = `~` の後にエンベロープ名がない（英数字と `_` が使える）
diag-E0221-env-at-line-start = 行頭の `@env` はエンベロープの定義で、`@env 名前 = 値 …` と書く（トラックで使うときは `A @env 名前 c`）
diag-E0221-loop-after-release = `*`（繰り返し）は `/`（余韻）より前に書く
diag-E0221-loop-empty = `*` の後ろ（`/` か行末まで）に、繰り返す値が1つ以上必要
diag-E0221-loop-twice = 1つのエンベロープに `*` は1つまで
diag-E0221-no-hold-values = エンベロープには、音を鳴らしている間の値が1つ以上必要
diag-E0221-release-empty = `/` の後ろに、余韻の値が1つ以上必要
diag-E0221-release-twice = 1つのエンベロープに `/` は1つまで
diag-E0221-tilde-at-line-start = 行頭の `~` はエンベロープの定義で、`~名前 = 値 …` と書く（トラックで使うときは `A ~名前 c`）
diag-E0221-too-many = 1曲で使えるエンベロープは { $max } 個まで
diag-E0221-unreadable = `{ $word }` は読めない（段は `値` か `値:フレーム数`、ほかに `*` と `/` が書ける。区切りは空白）
diag-E0222-tilde-removed = `~名前` は廃止された。`@env 名前` と書く
diag-E0223-at-line-start = 行頭の `{ $cmd }` は定義で、`{ $cmd } 名前 = …` と書く（トラックで使うときは `A { $cmd } 名前 c`）
diag-E0223-loop-after-release = `*`（繰り返し）は `/`（余韻）より前に書く
diag-E0223-loop-empty = `*` の後ろ（`/` か行末まで）に、繰り返す値が1つ以上必要
diag-E0223-loop-twice = 1つの{ $label }に `*` は1つまで
diag-E0223-name-missing = `{ $cmd }` の後に名前がない（英数字と `_` が使える）
diag-E0223-no-hold-values = { $label }には、音を鳴らしている間の値が1つ以上必要
diag-E0223-release-empty = `/` の後ろに、余韻の値が1つ以上必要
diag-E0223-release-twice = 1つの{ $label }に `/` は1つまで
diag-E0223-too-many = 1曲で使える{ $what }は { $max } 個まで
diag-E0223-unreadable = `{ $word }` は読めない（段は `{ $value_name }` か `{ $value_name }:フレーム数`、ほかに `*` と `/` が書ける。区切りは空白）
diag-E0223-vib-count = ビブラートは `@vib 名前 = 遅れ 速さ 深さ` と、数値を3つ書く（遅れ＝フレーム、速さ＝0.1Hz、深さ＝セント）
diag-E0223-vib-not-number = `{ $word }` は読めない（{ $label }は数字で書く）
diag-E0223-wave-count = 波形は `@wave 名前 = v0 v1 … v31` と、数値をちょうど { $need } 個書く（{ $count } 個ある）
diag-E0223-fm-count = FM 音源の音色は `@fm 名前 = ALG FB / AR DR SR RR SL TL KS ML DT AM / …`（オペレーター 4 つ）。数はちょうど { $need } 個（{ $count } 個ある）
diag-E0223-wavetable-count = ウェーブテーブルは `@wavetable 名前 = 波形1 波形2 …` と、`@wave` の名前を { $min }〜{ $max } 個並べる（{ $count } 個ある）
diag-E0223-wavetable-not-name = `{ $word }` は `@wave` の名前として読めない（`@wavetable` には `@wave` の名前を並べる）
diag-E0223-wave-not-number = `{ $word }` は読めない（波形の値は -128〜127 の整数で書く）
diag-E0223-fm-not-number = `{ $word }` を読めない（FM 音源の音色の値は 0 以上の整数で書く。オペレーターの区切りに `/` を使える）
diag-E0224-reserved = `off` は解除のための予約名で、定義には使えない
diag-E0225-count = ポルタメントは音符 2 つで書く（{ $count } 個ある）。例: `{"{"}c e{"}"}4`
diag-E0225-count-tuplet = ポルタメント `{"{"} {"}"}` は音符 2 つで書く（{ $count } 個ある）。連符のつもりなら、`{"{"} {"}"}` ではなく音長で書く（この長さなら `{ $example }`）
diag-E0225-count-tuplet-any = ポルタメント `{"{"} {"}"}` は音符 2 つで書く（{ $count } 個ある）。連符のつもりなら、`{"{"} {"}"}` ではなく音長で書く（MCK・ppmck の `{"{"}ccc{"}"}4` は pikopiko では `c12 c12 c12`）
diag-E0225-length-inside = ポルタメントの中の音符に音長は付けられない（音長は `{"}"}` の後ろに書く）
diag-E0225-not-allowed = ポルタメントの中に `{ $cmd }` は書けない（音符と `>` `<` だけ）
diag-E0225-octave-position = ポルタメントの中の `>` `<` は 2 つの音符の間に書く（`{"{"}c >c{"}"}4`）
diag-E0225-unclosed = `{"{"}` が閉じていない（ポルタメントは `{"{"}c e{"}"}4` と書き、中に書けるのは音符と `>` `<` だけ）
diag-E0225-unopened = 対応する `{"{"}` のない `{"}"}`
diag-E0226-length-inside = 和音の中の音符に音長は付けられない（音長は閉じる `'` の後ろに書く）
diag-E0226-not-allowed = 和音の中に `{ $cmd }` は書けない（音符と `>` `<` だけ）
diag-E0226-too-few = 和音は 2 音以上で書く（{ $count } 音ある）。1 音なら音符で書く。例: `'c e g'4`
diag-E0226-too-many = 和音は { $max } 音まで（{ $count } 音ある）。トラックを分ける
diag-E0226-unclosed = `'` が閉じていない（和音は `'c e g'4` と書き、同じ行の `'` で閉じる）
diag-E0227-backtick = 和音は単引用符で囲む（`'c e g'4`）。バッククォートは使えない
diag-E0228-sample = `#sample` には、スロットと、`"` で囲んだパスが必要（元の高さは MIDI のノート番号 0〜127、ループ点は `loop=始まり,終わり`・`loop=始まり`・`loop=off` で、どちらも省略できる）。例: `#sample 0 "kick.wav" 60`
diag-E0228-swing = `#swing`・`@swing` の値は `粒度 割合`（粒度は 8 か 16、割合は前の音が組の長さの何 % を占めるか 50〜75。50 はずらさない）。例: `#swing 8 62`
diag-E0228-sample-slot = `#sample` のスロットは 0〜{ $max }
diag-E0228-sample-on = `#sample … on={ $track }` のトラック { $track } を受け持つ音源がない（範囲つきの `#synth` のどれかの範囲に入るトラックを書く）
diag-E0228-wavetable = `#wavetable` には、スロットと、`"` で囲んだパスが必要（後ろに `frame=1 周期の点の数`・`norm=0` を書ける）。例: `#wavetable 0 "growl.wav"`
diag-E0228-wavetable-slot = `#wavetable` のスロットは 0〜{ $max }
diag-E0228-wavetable-key = `#wavetable` の `{ $key }` は書けない（書けるのは `frame=1 周期の点の数`、`morph=1`・`2`・`4`・`8`、`extract=2〜256`、`norm=0`・`norm=1`）
diag-E0228-frame = `#frame` の値は 50 か 60（1 秒あたりのフレーム数）
diag-E0228-include-path = `#include` の後に、`"` で囲んだパスが必要
diag-E0228-meter = `#meter` の値は `拍の数/拍の音符`（拍の数 1〜32、拍の音符 1・2・4・8・16・32）
diag-E0228-value-missing = `#{ $key }` の後に値が必要（行末までが値になる）
diag-E0229-name-missing = `@mark` の後にマーカーの名前が必要（英小文字で始まり、英小文字・数字・`_` が使える）
diag-E0230-name-missing = `@shot` の後にショットの名前が必要（英小文字で始まり、英小文字・数字・`_` が使える）
diag-E0230-eq-missing = ショット `{ $name }` の定義に `=` がない（`@shot { $name } = 音源 MML`）
diag-E0230-synth-missing = ショット `{ $name }` の `=` の後に音源の名前が必要（`@shot { $name } = va @11 o1 g4`）
diag-E0230-trigger-name = `!` の後にショットの名前が必要（`!kick`）
diag-E0230-in-shot = ショットの中身の中ではショット `!{ $name }` を鳴らせない
diag-E0230-volume = ショットの音量 `!{ $name },{ $value }` は 0〜15
diag-E0231-number = `@bar` の後の小節の番号 `{ $value }` が正しくない（1 から数える。番号を書かなければ「どこかの小節の頭」）
diag-E0231-until-missing = `]:` の後に小節の番号か、`+` と小節の数が必要（`]:17` は 17 小節目の頭まで、`]:+8` はここから 8 小節分くり返す）
diag-E0231-until-zero = `]:` の後の小節の番号は 1 から数える
diag-E0231-for-zero = `]:+` の後の小節の数は 1 以上にする
diag-E0232-slot = `@layer` の後には層の番号（2 か 3）を空白をはさまずに書く（`@layer2 名前`・`@layer3 名前`）
diag-E0232-name-missing = `@layer{ $slot }` の後に層の名前（英小文字で始まる）か `off` が必要（`@layer{ $slot } body`）
diag-E0232-def-name = `@layer` の後に層の名前が必要（英小文字で始まり、英小文字・数字・`_` が使える。`@layer body = @13 %wt=2`）
diag-E0232-eq-missing = 層 `{ $name }` の定義に `=` がない（`@layer { $name } = 音色`）
diag-E0232-in-shot = ショットの中身では層を選べない
diag-E0233-no-note = ロールの `:` は音符か和音の音長の直後に書く（`e1:32`・`'d a'1:32`）
diag-E0233-division = ロールの `:` の後に打つ長さ（音長）が必要（`e1:32` は全音符を 32 分音符で打つ）
diag-E0233-target = ロールの強弱の目標 { $value } は範囲外（0〜15）
diag-E0233-target-missing = ロールの `,` の後に強弱の目標（0〜15）が必要（`e1:32,15`）
diag-E0233-not-divisible = ロールの音長（{ $length } tick）を打つ長さ（{ $div } tick）で割り切れない（tick は全音符 = 1920）
diag-E0233-longer = ロールの打つ長さ（{ $div } tick）が音長（{ $length } tick）より長い
diag-E0234-missing = `#bus` にはバスの名前が要る（`#bus drums %comp=60`）
diag-E0234-name = バスの名前 `{ $name }` は小文字で始め、小文字・数字・`_` だけで書く
diag-E0234-duplicate = バス `{ $name }` はもう定義した（{ $line } 行目）
diag-E0234-value = `#bus` の値は `%名前=値` と書く（`{ $word }` は読めない）
diag-E0234-out-missing = `#out` には出口の名前が要る（`#out drums %comp=60`）
diag-E0234-out-value = `#out` の値は `%名前=値` と書く（`{ $word }` は読めない）
diag-E0235-track = `#lyrics` の後ろには歌わせるトラックの名前（`A`〜`Z` の 1 文字）を書く（`{ $name }` は読めない）
diag-E0235-empty = `#lyrics` に歌詞がない（`#lyrics A かえるのうた`）
diag-E0235-syllable = 歌詞の `{ $text }` は歌えない（歌えない音：小さい ぁぃぅぇぉ を使う音（ふぁ・てぃ など）と ゔ。使える音：清音・濁音・半濁音、きゃ などの拗音、ん、っ、伸ばし `ー`。ローマ字も同じ音）
diag-E0235-extend = 伸ばし（`ー`・`-`）の前に音節がない
diag-E0235-sokuon = 促音（`っ`、ローマ字の子音の重なり）の前に音節がない
diag-E0236-no-note = 名前つきの装飾（`:cut`・`:tap`・`:roll`・`:cran`・`:slide`）は音符の音長の直後に書く（`d4:cut`）
diag-E0236-chord = 名前つきの装飾 `:{ $name }` は和音には付けられない（音符だけ）
diag-E0236-unknown = 装飾の名前 `:{ $name }` はない（`:cut`・`:tap`・`:roll`・`:cran`・`:slide` のどれか）
diag-E0236-unopened = 前打音を始める `(` がない
diag-E0236-unclosed = 前打音の `(` が同じ行で閉じていない
diag-E0236-not-allowed = 前打音 `( )` の中に `{ $cmd }` は書けない（音長のない音符と `>` `<` だけ）
diag-E0236-count = 前打音の音の数 { $count } は範囲外（1〜{ $max }）
diag-E0236-no-main = 前打音 `( )` の直後（空白なし）に本音符を書く（`(e)d4`）
diag-E0236-combined = 前打音を付けた音符にはロール `:` や名前つきの装飾を付けられない
diag-E0236-grace-length = `@grace` の後に前打音 1 つの長さ（音長）が必要（`@grace 64`・`@grace %20`）
diag-E0236-longer = 前打音の長さの合計（{ $grace } tick）が本音符の長さ（{ $length } tick）以上になる（tick は全音符 = 1920）
diag-E0236-split = 装飾のロールの音長（{ $length } tick）を { $parts } つに分けられない（tick は全音符 = 1920）
diag-E0236-no-params = `${ $name }` は仮引数のあるマクロではないので、`( )` を前打音として読んだ（前打音なら直後に空白なしで本音符を書く。引数を渡すなら `${ $name }(x) = …` と定義する）
diag-E0237-def-unclosed = 引数つきマクロ `${ $name }` の定義の `(` が閉じていない（`${ $name }(x, y) = …`）
diag-E0237-def-empty = 引数つきマクロ `${ $name }` の `( )` に仮引数がない（引数のないマクロは `${ $name } = …` と書く）
diag-E0237-def-name = 引数つきマクロ `${ $name }` の仮引数の名前 `{ $param }` が正しくない（英数字と `_`。`,` で区切る）
diag-E0237-def-twice = 引数つきマクロ `${ $name }` に同じ名前の仮引数 `{ $param }` が 2 つある
diag-E0237-def-too-many = 引数つきマクロ `${ $name }` の仮引数が多すぎる（{ $max } 個まで）
diag-E0237-body-unbalanced = 引数つきマクロ `${ $name }` の本文で、`[ ]`・`( )`・`{ "{" } { "}" }`・`' '` の対が合わないか、`|` がループの外にある
diag-E0237-not-a-param = `${ "{" }{ $name }{ "}" }` の `{ $name }` は仮引数ではない（`${ "{" }{ "}" }` は引数つきマクロの本文の仮引数にだけ使う。ふつうのマクロは `${ $name }`）
diag-E0237-brace = `${ "{" }` の後に仮引数の名前と `{ "}" }` が必要（`${ "{" }x{ "}" }4`）
diag-E0237-unclosed = マクロ `${ $name }` の引数の `(` が同じ行で閉じていない
diag-E0237-arg-empty = マクロ `${ $name }` の { $index } 番目の引数が空
diag-E0237-arg-unbalanced = マクロ `${ $name }` の { $index } 番目の引数で、`[ ]`・`( )`・`{ "{" } { "}" }`・`' '` の対が合わないか、`|` がループの外にある
diag-E0301-duty-value = 音色のエンベロープ（`@duty`）の値（音色番号）{ $value } は範囲外（0〜15）
diag-E0301-envelope-value = エンベロープの値 { $value } は範囲外（0〜15）
diag-E0301-frames = フレーム数 { $frames } は範囲外（1〜255）
diag-E0301-gate-cut = `q%` の値 { $value } は範囲外（0〜{ $whole }、全音符 = { $whole }）
diag-E0301-loop-count = ループ回数 { $value } は範囲外（1〜255）
diag-E0301-param = `%{ $name }` の値 { $value } は範囲外（{ $min }〜{ $max }）
diag-E0301-relative-volume = 音量の増減 { $value } は範囲外（1〜15）
diag-E0301-steps = { $label }の値 { $value } は範囲外（-{ $max }〜{ $max } { $unit }）
diag-E0301-tempo-decimals = テンポの小数は第 2 位まで（例 `t128.25`）
diag-E0301-tempo-range = テンポは 1〜999.99
diag-E0301-tick-too-large = tick で書く音長 { $value } が大きすぎる（{ $max } まで。全音符 = 1920）
diag-E0301-transpose = 移調 `k` の値 { $sign }{ $value } は範囲外（-24〜24 半音）
diag-E0301-value = `{ $cmd }` の値 { $value } は範囲外（{ $min }〜{ $max }）
diag-E0301-vib = ビブラートの{ $label } { $value } は範囲外（{ $min }〜{ $max }）
diag-E0301-wave = 波形の値 { $value } は範囲外（{ $min }〜{ $max }）
diag-E0301-fm = FM 音源の音色の値 { $field } = { $value } が範囲外（{ $min }〜{ $max }）
diag-E0302-default-dots = 既定音長 { $ticks } tick に付点{ $dots }個は細かすぎて表せない（全音符 = 1920）
diag-E0302-dots = { $value }分音符に付点{ $dots }個は細かすぎて表せない
diag-E0302-length = 音長 { $value } は使えない（{ $max } 以下で { $whole } の約数: 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64 など。7 連符は 28、9 連符は 36）
diag-E0302-tick-dot = tick で書いた音長（`%`）には付点を付けられない（tick 数で長さを書く）
diag-E0302-tick-missing = `%` の直後に tick 数が必要（例 `c%120` は 16分音符。空白は入れない）
diag-E0302-tick-zero = tick で書く音長は 1 以上（全音符 = 1920、4分音符 = 480）
diag-E0304-range = 音の高さが範囲外（MIDIノート番号 { $key }、0〜127 まで）
diag-E0305-range = オクターブが範囲外になる（{ $octave }、0〜9 まで）
diag-E0401-undefined = マクロ `${ $name }` は定義されていない
diag-E0402-recursive = マクロ `${ $name }` が自分自身を呼んでいる
diag-E0403-duplicate = マクロ `${ $name }` はすでに定義されている
diag-E0404-too-long = 展開後の曲が長すぎる（イベント { $events } 個、処理 { $steps } 歩まで）
diag-E0404-calls = 引数つきマクロの展開が大きすぎる（入れ子は { $depth } 段、当てはめた字句は 1 曲で { $tokens } 個まで）
diag-E0405-in-loop = ループ点 `*` はくり返し `[ ... ]` の中に書けない
diag-E0405-twice = ループ点 `*` は1つのトラックに1つまで（{ $line }行目にもある、またはマクロで2回以上展開された）
diag-E0406-mismatch = ループ点の位置がトラックごとに違う（{ $line }行目の `*` は tick { $first }、ここは tick { $here }。全音符 = 1920）
diag-E0407-undefined = エンベロープ `@env { $name }` は定義されていない（行頭に `@env { $name } = 15 12 9 …` と書いて定義する）
diag-E0408-duplicate = エンベロープ `~{ $name }` はすでに定義されている（{ $line }行目）
diag-E0409-undefined = `{ $cmd } { $name }` は定義されていない（行頭に `{ $example }` と書いて定義する。解除は `{ $cmd } off`）
diag-E0409-undefined-no-off = `{ $cmd } { $name }` は定義されていない（行頭に `{ $example }` と書いて定義する。内蔵のものへは音色 `@番号` で戻す）
diag-E0409-undefined-wavetable = `@wavetable { $name }` は定義されていない（行頭に `@wavetable { $name } = 波形1 波形2 …` と書いて定義する。別の表は `%wt` で選ぶ）
diag-E0410-duplicate = `{ $cmd } { $name }` はすでに定義されている（{ $line }行目）
diag-E0411-across = 加速・減速（`t目標,長さ`）がループ点 `*` をまたいでいる。ループ点の前で終わるか、ループ点から始める
diag-E0412-across = パラメータの変化（`%名前=値,長さ`）がループ点 `*` をまたいでいる。ループ点の前で終わるか、ループ点から始める
diag-E0413-duplicate = マーカー `{ $name }` は、このトラックの{ $line }行目で付けてある（1 つのトラックには同じ名前を 1 つだけ。区間の頭をそろえるなら、ほかのトラックの同じ位置に同じ名前を書く）
diag-E0414-in-loop = マーカー `@mark { $name }` はループ `[ ]` やマクロの中に書けない（位置が 1 つに決まらない）
diag-E0415-undefined = ショット `{ $name }` は定義していない（`@shot { $name } = 音源 MML` で定義する）
diag-E0416-duplicate = ショット `{ $name }` は{ $line }行目で定義してある
diag-E0417-too-long = ショット `{ $name }` が長すぎる：{ $secs } 秒（{ $max } 秒まで）
diag-E0418-misaligned = マーカー `{ $name }` の位置がトラックでずれている：トラック { $track } は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }、{ $line }行目のトラック { $other } は { $other_bar } 小節目 { $other_beat } 拍目{ $other_extra }（差は `{ $rest }` の長さ。同じ名前のマーカーは、どのトラックでも同じ位置に置く）
diag-E0419-undefined = 層 `{ $name }` は定義していない（`@layer { $name } = 音色` で定義する）
diag-E0420-duplicate = 層 `{ $name }` は{ $line }行目で定義してある
diag-E0421-not-timbre = 層 `{ $name }` の中身には音色（`@n` と `%名前=値`、マクロ）だけを書ける。音符・休符・時間で動かす値・`@env` などの演奏は、層を選んだトラックに書く
diag-E0422-undefined = バス `{ $name }` は定義していない（`#bus { $name } …` で定義する）
diag-E0423-cycle = バス `{ $name }` は `%bus` をたどると自分に戻る（バスは先へ送るだけ）
diag-E0424-send = 出口 `{ $name }` はほかのバスへ送れない（出口の音は曲の外へ出る。まとめたいときは、送るバスを `#bus` で作る）
diag-E0424-not-out = `%out=` の送り先は `#out` で定義した出口の名前（`{ $name }` は出口ではない。バスへ送るときは `%bus=`）
diag-E0424-many = 出口は 1 曲に { $max } 個まで（`{ $name }` で超えた）
diag-E0425-missing = マクロ `${ $name }` には引数が { $expected } 個要る（`${ $name }( … )` と、`(` を空白なしで続けて書く）
diag-E0425-spaced = マクロ `${ $name }` の引数の `(` は、空白なしで続けて書く
diag-E0425-count = マクロ `${ $name }` の引数は { $expected } 個だが、{ $count } 個渡している
diag-E0426-uneven = トラック { $track } のくり返しが { $bar } 小節目の頭にちょうど着かない（1 回分は `{ $pass }`。{ $count } 回で残りが `{ $left }` になり、もう 1 回で行き過ぎる）
diag-E0426-break = トラック { $track } のくり返しを抜ける `|` が、{ $bar } 小節目の頭にちょうど来ない（始まりから `|` までは `{ $part }`）
diag-E0426-past = トラック { $track } はもう { $bar } 小節目の頭に着いているか、過ぎている（今は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }）。くり返す所がない
diag-E0426-empty = トラック { $track } のくり返しの中身が時間を進めないので、{ $bar } 小節目の頭に着かない
diag-E0426-for-uneven = トラック { $track } のくり返しが { $bars } 小節分にちょうど収まらない（1 回分は `{ $pass }`。{ $count } 回で残りが `{ $left }` になり、もう 1 回で行き過ぎる）
diag-E0426-for-break = トラック { $track } のくり返しを抜ける `|` が、始めた所から { $bars } 小節先にちょうど来ない（始まりから `|` までは `{ $part }`）
diag-E0426-for-start = トラック { $track } の `]:+{ $bars }` が小節の途中から始まっている（今は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }。小節の頭から `{ $late }` の長さだけ後ろ）。`]:+` のくり返しは小節の頭から始める
diag-E0426-for-empty = トラック { $track } のくり返しの中身が時間を進めないので、{ $bars } 小節分にならない
diag-E0501-missing = `#synth` の後に音源の名前が必要
diag-E0501-unknown = 音源 `{ $name }` はない（使える音源: { $names }）
diag-E0502-bad-choice = オプション `{ $key }` の値 `{ $value }` は使えない（{ $choices }）
diag-E0502-bad-range = オプション `{ $key }` の値 `{ $value }` は使えない（{ $min }〜{ $max } の整数）
diag-E0502-twice = オプション `{ $key }` が2回ある
diag-E0502-unknown = 音源 `{ $synth }` にオプション `{ $key }` はない（使えるオプション: { $names }）
diag-E0502-unknown-none = 音源 `{ $synth }` にオプション `{ $key }` はない（オプションはない）
diag-E0503-name = 音源 `{ $synth }` のトラックは { $max } 本（A〜{ $last }）まで。トラック { $name } は使えない（トラックの名前がチャンネルを決める）
diag-E0503-bus = 音源 `{ $synth }` が送れるトラックは { $max } 本まで。トラック（層を含む）が { $tracks } 本とバスが { $buses } 本ある
diag-E0504-unknown = 音源 `{ $synth }` にパラメータ `{ $name }` はない（使えるパラメータ: { $names }）
diag-E0504-unknown-none = 音源 `{ $synth }` にパラメータ `{ $name }` はない（パラメータはない）
diag-E0504-bus = `#bus` に書けるのはトラックのミキサーの値だけ（`trim`・`fader`・`comp`・`eq…`・`rev`・`bus` など）。`{ $name }` は違う
diag-E0504-mix = トラックのミキサーに値 `{ $name }` はない
diag-E0505-unknown = 音源 `{ $synth }` に音色 @{ $value } はない（使える音色: { $tones }）
diag-E0506-too-many = 音源 `{ $synth }` は 1 トラックで { $max } 音まで同時に鳴らせる（和音は { $count } 音）。トラックを分けて 1 音ずつ書く
diag-E0506-mono = 音源 `{ $synth }` は 1 トラックで 1 音ずつしか鳴らせない（和音は { $count } 音）。トラックを分けて 1 音ずつ書くか、アルペジオ（分散和音）にする
diag-E0507-range-twice = `#synth` に書けるトラックの範囲は 1 つだけ（`{ $range }` は 2 つ目）
diag-E0507-range-order = トラックの範囲 `{ $range }` が逆向き。前の名前を先に書く（例：`A-F`）
diag-E0507-mixed = 範囲のない `#synth` は全部のトラックの音源なので、ほかの `#synth` と一緒に書けない。どの `#synth` にも範囲を書く（例：`#synth fm4 A-F` と `#synth sn76489 G-J`）
diag-E0507-count = 1 曲で使える音源は { $max } つまで
diag-E0507-overlap = このトラックの範囲は、{ $line } 行目の `#synth` の範囲と重なっている
diag-E0507-unassigned = トラック `{ $name }` がどの `#synth` の範囲にも入っていない。範囲に足す
diag-E0507-bus-number = 音源を組み合わせた曲では、番号のバス（`%bus={ $value }`）は同じ音源のトラックへだけ送れる。音源をまたいで送るときは `#bus` で名前のバスを定義して `%bus=名前` で送る
diag-E0508-lyrics = トラック { $track } の音源 `{ $synth }` は歌えないので、`#lyrics` は書けない（歌詞は `#synth voice` などの歌える音源のトラックに書く）
diag-E0503-range = 音源 `{ $synth }` のチャンネルは { $max } 個だが、範囲 `{ $range }` は { $count } トラック
diag-E0604-not-wav = `{ $path }` は WAV ファイル（RIFF / WAVE）として読めない
diag-E0604-unsupported = `{ $path }` は対応していない WAV の形式（形式 { $format }、{ $bits } ビット。対応は整数 PCM の 8・16・24・32 ビットと浮動小数点の 32 ビット）
diag-E0604-no-channels = `{ $path }` はチャンネル数が 0
diag-E0604-empty = `{ $path }` には音が入っていない
diag-E0604-too-long = `{ $path }` は長すぎる（{ $max } 秒まで）
diag-E0604-bad-rate = `{ $path }` はサンプルレートが 0
diag-E0605-too-short = `{ $path }` は 1 周期（{ $frame } 点）より短い。1 周期の点の数が違うなら `frame=` で書く
diag-E0605-too-many-frames = `{ $path }` の列（1 周期の波形）が多すぎる（{ $frames } 列。{ $max } 列まで）。1 周期の点の数が違うなら `frame=` で書く
diag-E0605-bad-frame = `{ $path }` の 1 周期の点の数 { $frame } は使えない（{ $min }〜{ $max }）
diag-E0605-extract-no-pitch = `{ $path }` のどこからも音の高さを推定できない（`extract=` は、声や楽器のように音の高さのある録音から 1 周期を取り出す）
diag-E0605-memory = `{ $path }` を足すと、取り込んだ表のメモリが 1 曲の上限（{ $max }MB）を超える
diag-E0605-slots = `@wavetable { $name }` を置くスロットがない（`#wavetable` と `@wavetable` を合わせて { $max } 個まで）
diag-E0605-wav-not-wav = `{ $path }` は WAV ファイル（RIFF / WAVE）として読めない
diag-E0605-wav-unsupported = `{ $path }` は対応していない WAV の形式（形式 { $format }、{ $bits } ビット。対応は整数 PCM の 8・16・24・32 ビットと浮動小数点の 32 ビット）
diag-E0605-wav-no-channels = `{ $path }` はチャンネル数が 0
diag-E0605-wav-empty = `{ $path }` には音が入っていない
diag-E0605-wav-bad-rate = `{ $path }` はサンプルレートが 0
diag-E0601-not-given = `{ $path }` が渡されていない（渡されているもの: { $names }）
diag-E0601-not-given-none = `{ $path }` が渡されていない（読み込めるものがない）
diag-E0601-read-failed = `{ $path }` を読めない: { $error }
diag-E0601-sample-unavailable = `{ $path }` を読み込めない（この環境では `#sample` を使えない）
diag-E0601-sample-no-dir = `{ $path }` を読み込めない（録音を読むフォルダーが指定されていない。MCP サーバーなら --sample-dir で指定する）
diag-E0601-sample-outside = `{ $path }` を読み込めない（録音のフォルダーの中のパスだけを読める。`..`・絶対パス・外へ出るリンクは使えない）
diag-E0601-wavetable-unavailable = `{ $path }` を読み込めない（この環境では `#wavetable` を使えない）
diag-E0601-unavailable = `{ $path }` を読み込めない（この環境では `#include` を使えない）
diag-E0601-library-none = `{ $path }` を読めない（組み込みの音色集を持つ音源がない。拡張音源の機能を入れてビルドする）
diag-E0601-library-synth = `{ $path }` の音源の音色集がない（使える音色集: { $names }）
diag-E0601-library-file = `{ $path }` という音色集はない（あるもの: { $names }）
diag-E0601-sample-builtin = `{ $path }` という組み込みの録音はない（あるもの: { $names }）
diag-E0602-self = `{ $path }` は自分自身を読み込んでいる（循環）
diag-E0602-too-deep = `#include` の入れ子が深すぎる（{ $max } 段まで）
diag-E0603-directive = 読み込まれる側には `#{ $head }` を書けない（書けるのは定義と `#include` だけ）
diag-E0603-track = 読み込まれる側にはトラック行を書けない（書けるのは定義と `#include` だけ）
diag-E0603-sample = 読み込まれる側の `#sample` に書けるのは組み込みの録音（`@pcm/kick` のように `@` で始まるもの）だけ。ファイルの録音は曲の本文に書く
diag-W0101-unused = マクロ `${ $name }` は使われていない
diag-W0102-unknown = 知らない指令 `#{ $name }`（使える指令: { $names }）
diag-W0103-at-end = ループ点 `*` が曲の終わりにあるので、ループ再生では無音が続く
diag-W0104-unused = エンベロープ `@env { $name }` は使われていない
diag-W0105-unused-arp = アルペジオ `@arp { $name }` は使われていない
diag-W0105-unused-duty = 音色のエンベロープ `@duty { $name }` は使われていない
diag-W0105-unused-detune = デチューン `@detune { $name }` は使われていない
diag-W0105-unused-vib = ビブラート `@vib { $name }` は使われていない
diag-W0105-unused-wave = 波形 `@wave { $name }` は使われていない
diag-W0105-unused-fm = FM 音源の音色 `@fm { $name }` を使っていない
diag-W0105-unused-wavetable = ウェーブテーブル `@wavetable { $name }` は使われていない
diag-W0115-slot = `%gr_src={ $value }` はサンプルのスロット { $slot } から粒を読むが、そこに `#sample` がないのでグラニュラーは何も鳴らさない（`#sample { $slot } "ファイル.wav"` で登録する）
diag-W0115-pcm = `@{ $tone }` は録音のスロット { $tone } を選ぶが、そこに `#sample` がないので鳴らない（`#sample { $tone } "ファイル.wav"` で登録する）
diag-W0116-wave = 音源 `{ $synth }` は波形メモリを持たないので、`@wave` は何も変えない。波形メモリのある音源（`scc`・`dmg`・`basic` の `@5`・`va` の `@13`）を使う
diag-W0116-fm = 音源 `{ $synth }` は FM 音源の音色を持たないので、`@fm` は何も変えない。`fm4` で使う
diag-W0116-wavetable = 音源 `{ $synth }` はウェーブテーブルを持たないので、`@wavetable` は何も変えない。`va` の `@13` で使う
diag-W0117-unsupported = 音源 `{ $synth }` は層を持てないので、`@layer2`・`@layer3` は効かない
diag-W0118-unused = 層 `{ $name }` は定義したが使っていない
diag-W0119-many = ロールが { $count } 打になる（256 打を超えている。打つ長さを確かめる）
diag-W0120-bus = 音源 `{ $synth }` はトラックのミキサーを使わないので、`#bus` は効かない
diag-W0120-mix = 音源 `{ $synth }` はまだトラックのミキサーを使わないので、`%mix.名前` は効かない
diag-W0120-out = 音源 `{ $synth }` はトラックのミキサーを使わないので、`#out` は効かない
diag-W0121-unused = バス `{ $name }` を使っていない（`%bus={ $name }` で送るトラックがない）
diag-W0122-binary = マイコン向けのバイナリでは、トラックのミキサーの値・`#bus`・`#out` は使われない（音源 `{ $synth }` が中で混ぜた音になる）
diag-W0123-fm = `@fm { $name }` の帰還が 7 で、雑音が多く音割れのように聞こえる（雑音にしたいのでなければ 6 以下にする）
diag-W0124-peak = 区間 { $section }（{ $bar } 小節目から）の最大値が { $peak }dB で、音割れしているか、その手前（音量 `v` を下げる）
diag-W0124-peak-bar = { $bar } 小節目からの区間の最大値が { $peak }dB で、音割れしているか、その手前（音量 `v` を下げる）
diag-W0125-extra = 歌詞の音節が { $syllables } 個あるが、音節を受け取る音符は { $notes } 個しかない（ここから後ろの音節は歌わない）
diag-W0125-short = 歌詞の音節が { $syllables } 個で、音節を受け取る音符（{ $notes } 個）より少ない（残りの音符は前の音節の母音で歌う）
diag-W0126-rrev = `%rrev` を書いたが、`#synth { $synth }` に先読みの長さ `rrev_lead` がないので逆再生リバーブは鳴らない（`#synth { $synth } rrev_lead=300` のように書く）
diag-W0114-duty = 音源 `{ $synth }` は音色の番号でパルス幅・波形を選ばないので、`@duty` は音色を動かさず別の音色に切り替えてしまう
diag-W0106-buzz = `%env=1` でエンベロープが約 { $hz } Hz で繰り返している（`%env_shape={ $shape }` `%env_period={ $period }`）ので、音の高さはエンベロープで決まり（バズ音）、{ $what }はほとんど効かない
diag-W0106-unpitched = 音源 `{ $synth }` の音色 `@{ $tone }`（{ $tone_desc }）には音の高さがないので、{ $what }は効かない
diag-W0107-short = トラック { $track } の長さ（{ $length } tick）が曲の長さ（{ $song } tick）より { $short } tick 短い（全音符 = 1920）。ループ再生では、戻るまでこのトラックが鳴らない（意図どおりでなければ、最後に `{ $rest }` を足すとそろう）
diag-W0108-clamped = 相対音量で音量が { $want } になるので、{ $got } で止めた（音量は 0〜15）
diag-W0109-voice = トラック { $track } の音源は音の高さをずらせない（`Voice::supports_pitch` が false）ので、ビブラート・デチューン・アルペジオ・ポルタメントは効かない（`Voice::set_pitch` を実装し、`supports_pitch` で true を返す）
diag-W0110-voice = トラック { $track } の和音は、音源（`Voice`）が単音なので 1 音目だけが鳴る（和音を鳴らすには、同時発音のできる音源で鳴らす）
diag-W0111-unused = ショット `{ $name }` は定義したが使っていない
diag-W0113-early = トラック { $track } の `@bar { $bar }` が { $bar } 小節目の頭より `{ $rest }` の長さだけ前にある（今は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }）。手前のどこかが `{ $rest }` の長さだけ短い
diag-W0113-late = トラック { $track } の `@bar { $bar }` が { $bar } 小節目の頭より `{ $rest }` の長さだけ後ろにある（今は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }）。手前のどこかが `{ $rest }` の長さだけ長い
diag-W0113-free = トラック { $track } の `@bar` が小節の頭にない（今は { $at_bar } 小節目 { $at_beat } 拍目{ $at_extra }）。手前のどこかが `{ $long }` の長さだけ長いか、`{ $short }` の長さだけ短い
diag-W0112-overwritten = この変化は同じ位置で同じパラメータを書き直したので、何もしないまま打ち切られる（`%名前=値,音長` を続けて書いても順につながらない。次の変化は音符の後ろに書く）
diag-W0501-outside = 音源 `{ $synth }` ではこの高さ（{ $note }）を正しく出せない（{ $low }〜{ $high }）

## 診断の文の中で使う言葉

term-arpeggio = アルペジオ
term-duty = 音色のエンベロープ（`@duty`）
term-wave = 波形（`@wave`）
term-fm = FM 音源の音色（`@fm`）
term-cent-value = セント値
term-cents = セント
term-delay = 遅れ
term-depth = 深さ
term-detune = デチューン
term-gate = ゲート
term-octave = オクターブ
term-pitch-effects = 音程エフェクト（ビブラート・デチューン・アルペジオ）
term-portamento = ポルタメント
term-shot = ショット
term-semitone-value = 半音値
term-semitones = 半音
term-speed = 速さ
term-tempo = テンポ
term-tone-number = 音色番号
term-transpose = 移調の半音数
term-vibrato = ビブラート
term-vibrato-and-detune = ビブラートとデチューン
term-volume = 音量
term-volume-change = 音量の増減

## 診断の表示の部品
note-suggestion = （修正候補: { $suggestion }）
note-called-from = （{ $line } 行目の `${ $name }` の呼び出しで）
note-called-from-file = （{ $file } の { $line } 行目の `${ $name }` の呼び出しで）
