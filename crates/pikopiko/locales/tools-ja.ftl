# AI が読む文（MCP サーバーとスタジオの AI 連携）：ツールの説明（`tool-<名前>`）、使い方の案内（`tool-guide`）、
# 引数の説明（`tool-param-<名前>`）。build.rs（pikopiko-textgen）が表にし、pikopiko::report::tools::for_lang で引く。
# どの言語も同じキーを持つ。

## ツール
tool-get-spec = pikopiko の MML 文法仕様（Markdown、全文）を返す。MML を書く前に最初に1回読むこと。コマンド、値の範囲、診断コード（E0102 など）の表、音源、音量エンベロープ（@env 名前）、ビブラート（@vib 名前）、デチューン（@detune 名前）、アルペジオ（@arp 名前）、ポルタメント（{"{"}c e{"}"}4）、和音（'c e g'4）が載っている。省略記法（mp、ep、en など）より @ の形（正規形）で書くこと。
tool-list-synths = 使える音源（basic、ay-3-8912、ym2149。va 機能つきのビルドでは拡張音源 va、sfx・sfx-hd 機能つきでは効果音音源 sfx・sfx-hd も）と、音源ごとのトラック数の上限、同時発音数（polyphony。1 トラックで和音 `'c e g'4` に使える音の数。1 なら和音は使えない）、音色（@n）、パラメータ（%名前=値）、#synth のオプション、音色のプリセット（presets。macro の行 `$名前 = ...` を曲の先頭に書き、トラックで `$名前` と呼ぶ）を返す。 音色を大まかに寄せるつまみ（knobs。名前・表示名・説明と、動かすパラメータと 1 段の変化量 targets、段の最大 steps）も返す。 only に音源の名前を渡すと、その音源だけを返す（全部の一覧は大きいので、使う音源が決まっていれば絞る）。 組み込みの音色集の音色（library。名前・種類・説明と、読み込む file。曲の先頭に `#include "<file>"` を書き、トラックで `$名前` と呼ぶ）も返す。
tool-check-mml = MML を検査する。ok（エラーなし）、errors / warnings の件数、diagnostics（code、severity、span の line / col / len、message、suggestion）を返す。MML にエラーがあっても、このツール自体は失敗にしない（結果が答え）。ok が true になるまで、diagnostics を見て直して再検査する。
tool-describe-mml = MML の概要を数値で返す。耳で確かめられない代わりに使う。演奏時間、テンポ、ループ点、音源、推定した調（key：name・mode・confidence。confidence が 0.7 未満なら調がはっきりしない）、トラックごとの音数・音域（o4c 形式の音名）・使った音色・使ったエンベロープ。エラーがあると失敗し、diagnostics を返す。
tool-build-mml = MML をイベント列バイナリ（マイコン・Wasm の no_std ランタイム用）に変換し、形式の版と大きさの内訳（全体、ヘッダー、トラックごと、エンベロープ表、後方参照なしの場合）を返す。include_hex で16進数も返す。容量に制限がある環境向け。
tool-render-mml = MML を 16bit ステレオの WAV に書き出す。書き出し先は サーバーに設定されたフォルダの中だけ（path で返す）。stats で鳴っているか確かめる: peak（最大振幅）、rms、clipped_frames（割れ）、silent（無音）、silent_head_secs / silent_tail_secs（前後の無音）。sections は曲を @mark（なければ 8 小節）ごとの区間に分け、区間ごとの loud_db（音量）・peak_db・low / high（250Hz 未満・5kHz 超の力の割合）・width と、注意 notes（loud_jump＝区間どうしの 6dB 以上の音量差、near_clipping、low_heavy）を返す。イントロが小さすぎる・区間の釣り合いが悪い、を見つけるのに使う。長さの上限を超える曲は失敗する。
tool-edit-timbre = 曲の音色を直す。target を省略すると、直せる場所（トラックの頭と、音色だけのマクロ `$名前`）と今の音色（tone・params・呼んでいるマクロ）の一覧を返す（書き換えない）。target（`A` か `$名前`）を渡すと、preset（同じ音源のプリセットに差し替え）→ knobs（つまみの名前 → 段 -5〜+5。今の音色からの相対）→ params（パラメータの名前 → 値）の順に書き換えた MML の全文（mml）と、検査の結果、直した場所の今の音色（timbre）を返す。トラックに書いた値は呼んでいるマクロの値を上書きし、マクロを直すとそれを使う全部のトラックが変わる。「明るく」「厚く」「柔らかく」「余韻を長く」「広く」「歪ませて」のような直しは knobs（list_synths の knobs）で、細かい値は params で。
tool-measure-tone = 1 つの音色（timbre：`@n %名前=値 …`。定義の行や音色集の名前も渡せる。引数 timbre の説明）を、種類（category：lead・pluck・pad・chord・bell・keys・vocal・strings・guitar・bass・kick・snare・hat・crash・tom・fx・perc・brass）ごとに決めた試聴フレーズ（t120 の短い曲）で鳴らして数値で測る。耳で聴けない代わりに使う。tone.metrics に音量 loud_db（400ms の窓の最大）・最大値 peak_db・立ち上がり attack_ms・伸び sustain（離す直前 ÷ 最大）・余韻 tail_s・250Hz 未満の割合 low・5kHz 超の割合 high・倍音の多さ harm（重心 ÷ 基音）・モノラルにしたときの減り mono_loss_db・広がり width・1/3 オクターブの帯域 bands と、時間の動き：motion（持続部を 50ms ごとに区切ったスペクトルの重心（オクターブ）の標準偏差。フィルターの開閉・ウェーブテーブルの動き）・flux（帯域の形の変わる速さ。キラキラ・粒感）・amp_mod（音量の揺れ。トレモロ・うなり・ゲート）・click_db（音の境目のサンプルの跳び。プチッ）を返す。alias: true なら alias_db（試聴を 4 倍のレートでも鳴らして求めた折り返し雑音、dB。重い）と rate_diff（2kHz 未満の 2 つのレートの差。大きければ不具合の候補）も返す。時間の動きと折り返しの項目にはまだ目安がなく、distance にも入らない。tone.deviations に種類ごとの目安から外れた項目、tone.gain に目安の音量にそろえる %gain の値（今の %gain（書いていなければ既定値）に tone.gain_factor を掛けて音源の範囲に収めたもの。そのまま書き込む）と、tone.gain_db にその差を返す。層（@layer2・@layer3）のある音色では、トラックの %gain は層 1 にだけ効くので、tone.layer_gains に層ごとの %gain の値（layer・gain。層に書いた %gain に同じ倍率を掛けたもの）も返す：トラックと層の %gain を両方書き換える。%gain のない音源（basic・AY など。音量は曲の v で決める）では gain_* を返さず、音量・最大値・帯域の割合は目安と比べない。tone.similar に同じ種類の音色集の音色とプリセットのうち近い 3 つ（name・distance・too_close。too_close が true なら既存の音色とほとんど同じなので、別の音色にするならもっと離す）、tone.mml は測るために鳴らした曲、path は試聴のファイル（人が聴いて確かめる用。format で WAV か MP3）。音色を作ったら測り、外れた項目と音量を直してから曲に使う。実在の音に寄せるときは、reference に参照音の WAV のファイル名（サーバーの起動時に指定したフォルダー --ref-dir の直下だけ）と、reference_from・reference_to・reference_release（秒）・reference_note を渡す：結果に reference（参照音の数値）と comparison（distance・音量の差 gain_db（%gain で直す）・帯域ごとの差 bands_db（dB、こちら − 参照）・項目ごとの差 diffs（大きい順。1 ほどではっきり違う））が付く。comparison.distance が小さくなるよう音色を直す。
tool-get-tones = 組み込みの音色集の 1 つのファイル（file：`@va/bass` など。list_synths の library の file）の中身を返す。text はファイルの本文、tones は `#include` すると `$名前` で呼べる音色（name・kind・file・body（`@n %…` の中身）・description。まとめて読むファイル `@va/all` などは中の全部）。新しい音色を作るときに、同じ種類の音色の body を手本にする。
tool-format-mml = MML を整形する（空白と折り返しだけで、曲の中身は変わらない。展開後の曲が整形の前後で同じになることを確かめ、安全に整形できない行は元のまま返す）。mml（整形後の全文）と changed（入力と違うか）を返す。normalize を付けると、省略記法（`mp` `ep` `en` など）を `@vib` `@detune` `@arp` の形に書き換える。MML に誤りがあれば診断つきで失敗する。手で書いた曲や AI が書いた曲の見た目を、保存する前にそろえるのに使う。

## 引数
tool-param-only = 返す音源 1 つの名前か別名（`va`・`ay` など）。省くと全部（全部の一覧は大きい）。
tool-param-file = 音色集の名前（`@va/bass` など。list_synths の library の file）。
tool-param-category = 音色の種類（lead・pluck・pad・chord・bell・keys・vocal・strings・guitar・bass・kick・snare・hat・crash・tom・fx・perc・brass）。試聴フレーズと目安がこれで決まる。
tool-param-timbre = 音色の中身（`@n %名前=値 …`。`$名前 = …` のマクロの行でもよい）。複数の行なら最後の行が音色で、その前に音色が使う定義（`@env 名前 = …`・`@vib`・`@arp`・`@detune` の定義の行。basic・AY の音色は定義を名前で呼ぶ）や `#include` の行を置ける。音色集の音色は `$kawaii_pluck` のように名前だけでよい（手本の数値を見るときに。読み込みはサーバーが足す）。
tool-param-synth = 鳴らす音源。省略すると `va`。
tool-param-dialect = 既定の方言（`pikopiko` / `classic` / `classic-reversed`）。省略すると `pikopiko`（厳密）。曲の先頭の `#dialect` が優先される。
tool-param-include-audio = `true` なら、WAV を返事にも埋め込む（1 MiB まで。音声を扱えるクライアント向け）。
tool-param-include-hex = `true` なら、バイナリを16進数の文字列でも返す（`inline: "hex"` と同じ）。
tool-param-knobs = つまみの名前 → 段（-5〜+5）。今の音色（preset を渡せば差し替えた後）を元にした相対。つまみは list_synths の knobs。
tool-param-params = パラメータの名前 → 値（`%名前=値` の値）。つまみの後に書くので、同じ名前ならこちらが勝つ。
tool-param-includes = `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。サーバーはファイルを読まないので、読ませたいものはここに渡す。渡していない名前を `#include` すると E0601。
tool-param-eq = 書き出す前にかける出力の EQ。ゲームが鳴らすときにかける補正と同じもの（`small-speaker` は小さいスピーカーで鳴らない低音を削る、`subsonic` は 30Hz より下を削る、`famicom` はファミコンの出力回路を模す。または `lowcut:150`・`highshelf:8000:-3`・`peak:2500:-4:1.5` のようなバンドを `,` でつなぐ。6 個まで）。stats は EQ の後で測る。省略すると補正なし。
tool-param-loops = ループ点（`*`、なければ頭）へ戻る回数（0〜8）。BGM の試聴用。省略すると 0（1回だけ）。
tool-param-peak = `true` なら曲を書き出し、音割れしている（しそうな）区間も警告にする（W0124。区間の最大値が -0.3dB を超えたら）。書き出すので遅くなる。省略すると `false`。
tool-param-mml = MML の全文。
tool-param-format = ファイルの形式。measure_tone（試聴）は `wav` か `mp3`（省略すると `wav`。WAV を読めない再生アプリで聴くときは `mp3`）。render_mml は `wav`（既定）・`vgm`・`vgz`（gzip した VGM）。VGM は ay-3-8912 / ym2149 の曲のレジスタの書き込みの記録で、音は作らないので stats と sections は返さず、sample_rate・loops・eq・include_audio は使わない。
tool-param-name = ファイル名（拡張子なし、英数字・`_`・`-` の 64 文字まで）。省略すると入力から決まる名前（同じ入力なら同じファイルに書く）。
tool-param-preset = 音源のプリセットの名前（list_synths の presets）。直す場所の音色をその中身に差し替える。
tool-param-sample-rate = サンプルレート（Hz、8000〜48000）。省略すると 44100。
tool-param-normalize = `true` で省略記法（`mp` `ep` `en` など）を `@vib` `@detune` `@arp` の形に書き換える。省略すると `false`。
tool-param-width = 折り返す幅（文字数、0〜1000）。0 で折り返さない。省略すると 100。
tool-param-target = 直す場所：トラック名（`A`）か音色のマクロ（`$名前`）。省略すると、直せる場所と今の音色の一覧を返す。
tool-param-alias = `true` なら折り返し雑音（alias_db・rate_diff）も測る。試聴を 4 倍のレートでも鳴らす（約 5 倍の時間がかかる）。省略すると `false`。
tool-param-reference = 比べる参照音（WAV。16・24 bit の PCM か 32 bit の浮動小数点）のファイル名。サーバーの起動時に指定した参照音のフォルダー（--ref-dir か PIKOPIKO_MCP_REF_DIR）の直下の名前だけ。フォルダーの指定がなければエラー。5 秒以下の 1 音が向く。
tool-param-reference-from = 参照音の使う部分の始め（ファイルの頭からの秒）。省略すると頭。
tool-param-reference-to = 参照音の使う部分の終わり（ファイルの頭からの秒）。省略すると終わり。
tool-param-reference-release = 参照音で音を離した位置（ファイルの頭からの秒）。ここから後を余韻として測る。省略すると使う部分の終わり。
tool-param-reference-note = 参照音の基音の音名（`c5`・`f+4`・`b-3`。o4 の a = 440Hz）。省略すると harm を比べない。

## 使い方の案内（MCP の instructions）
tool-guide =
    pikopiko の MML（チップチューン）を書いて、検査して、確かめるためのサーバー。

    進め方:
    1. 最初に get_spec で文法仕様を読む（コマンドは小文字、シャープは `+`、ループ回数は必須、など厳密）。
    音源（AY-3-8912 など）を使うなら list_synths で音色とパラメータも確かめる（only に音源の名前を渡すとその音源だけ）。
    音源にプリセット（presets）があれば、使う分の macro の行（`$名前 = ...`）を曲の先頭にそのまま書き、
    トラックで `$名前` と呼ぶ。呼んだ後に `%名前=値` を書けば上書きできる（va のトランスの音色など）。
    音色集（library）の音色は、`#include "@va/bass"` のように file を曲の先頭に書くだけで `$名前` で呼べる（中身を書き写さない分、曲が短くなる）。
    効果音の音源（sfx・sfx-hd）は音符 1 つで効果音を 1 回鳴らす。音符の長さは鳴らす時刻だけを決め、`o4 c` が基準の高さ。
    音色の変化は正規形で書く：音量エンベロープ `@env 名前`、ビブラート `@vib 名前`、
    デチューン `@detune 名前`、アルペジオ `@arp 名前`（定義は行頭の `@vib 名前 = 遅れ 速さ 深さ`、
    `@arp 名前 = * 0 4 7`（半音）など）、ポルタメント `{"{"}c e{"}"}4`。
    省略記法 `mp` `mpof` `ep` `epof` `en` `enof` も通るが、書くときは `@` の形を使う（format_mml の normalize で書き換えられる）。
    移調は `k-3`（以降の音を半音でずらす。絶対値）、相対音量は `v+2` / `v-2`。
    和音は `'c e g'4`（単引用符。list_synths の polyphony が 2 以上の音源だけ。1 ならトラックを分ける）。
    曲名などは `#title 曲名` `#composer 名前` を先頭に書く。共有の定義を `#include "名前"` で読ませるときは、
    ツールの引数 includes（名前 → 本文）で本文を渡す（サーバーはファイルを読まない）。
    長い曲は、区間の頭に `@bar 9`（ここが 9 小節目の頭）を、フレーズのマクロの最後に `@bar` を書いておく。
    1 拍の数え違いがあると check_mml が W0113 で、どれだけ短い・長いかを教える。区間の頭は、同じ名前の `@mark` を
    各トラックの同じ位置に書くとそろっているか確かめられる（ずれれば E0418）。
    2. MML を書いたら check_mml で検査する。diagnostics の code と位置と suggestion を見て直し、
    ok が true になるまで繰り返す。警告（warning）も読む。
    3. describe_mml で、演奏時間・テンポ・推定した調（key）・トラックごとの音数と音域・使った音色が狙いどおりか数値で確かめる。
    4. render_mml で WAV に書き出し、stats（最大振幅、無音、割れ）で鳴っているか確かめる。
    build_mml はマイコン・Wasm 用のバイナリに変換し、大きさを返す。
    音色が狙いと違えば edit_timbre で直す（「明るく」などは knobs、プリセットの入れ替えは preset）。返ってきた mml を使って続ける。
    音色を新しく作ったら measure_tone で種類ごとの試聴フレーズで鳴らして測り、deviations と gain（そのまま書き込む %gain の値）で直してから使う。similar の too_close が true なら、既存の音色をそのまま使うか、もっと違う音色にする。音色を作る手本には get_tones で音色集の中身を読む。

    同じ MML からは必ず同じ音が出る。
tool-param-inline = バイナリを文字列でも返す書き方：`hex`・`base64`・`rust`（ゲームのソースに貼る `pub static SONG: [u8; N]`）。サーバーの上限（既定 32 KiB）より大きいときは返さない。include_hex より優先される。
