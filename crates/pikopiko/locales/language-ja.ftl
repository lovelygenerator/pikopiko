# 言語サービスの層（pikopiko::language）のホバーの説明（キーは `hover-…`）と、補完の候補の補足
# （キーは `complete-…`）。build.rs（pikopiko-textgen）が本体の表にして埋め込み、`Analysis::hover` と
# `Item::detail_in` が引く。使う側の `.ftl` に
# 同じキーを書けば上書きできる。どの言語も同じキーを持つ。値の範囲は文の中に書く（数は言語によらない）。

hover-note = 音符。後ろに臨時記号（`+` `-`）・音長・付点を置ける。
hover-rest = 休符。後ろに音長・付点を置ける。
hover-tie = `^`：直前の音符か休符を伸ばす。
hover-slur = `&`：前後の音符・和音を切らずにつなぐ（和音の後の `&` の次は和音）。
hover-octave = オクターブ（0〜9、既定 4）。
hover-octave-up = オクターブを 1 上げる（結果は 0〜9）。
hover-octave-down = オクターブを 1 下げる（結果は 0〜9）。
hover-length = 既定の音長（既定 4）。付点と、tick の音長 `l%90`（全音符 = 1920）も書ける。
hover-tempo = テンポ（BPM、1〜999.99、既定 120）。曲全体に効く。
hover-tempo-ramp = 加速・減速。今のテンポから目標のテンポ（1〜999.99）へ、音長をかけて直線で変える。
hover-volume = 音量（0〜15、既定 12）。
hover-volume-relative = 相対音量。今の音量に足す・引く（1〜15）。0〜15 の外は端で止める。
hover-transpose = 移調。以降の音を半音単位でずらす（-24〜24、既定 0）。前の `k` に足さない。
hover-gate = ゲート（音を鳴らす割合 q/8、1〜8、既定 8）。
hover-gate-cut = ゲートの切り詰め。音の終わりを tick で早く離す（0〜1920、既定 0）。
hover-tone = 音色。番号の意味は音源ごとに違う。
hover-param = 音源のパラメータ。`%名前=値,音長` で時間をかけて動かせる。
hover-tick-length = tick で書く音長（全音符 = 1920）。
hover-loop-start = くり返しの始まり。`]n` で n 回（1〜255）、`]:n` で n 小節目の頭まで、`]:+n` で n 小節分くり返す。
hover-loop-end = くり返しの終わり。後ろの数がくり返す回数（1〜255）。
hover-loop-until = くり返しの終わり。`:` の後ろの番号の小節の頭に着くまでくり返す（小節は曲の頭から 1 で数える）。
hover-loop-for = くり返しの終わり。くり返しを始めた所から、`+` の後ろの数の小節分だけくり返す（小節の頭から始める）。
hover-loop-until-count = 回数
hover-loop-break = ループの最後の回はここで抜ける。
hover-loop-point = 曲のループ点（BGM のループ再生でここへ戻る）。
hover-macro = マクロ。行頭の `$名前 = …` で定義し、`$名前` で呼ぶ。引数つきは `$名前(x) = …` と `$名前(c e g)`。
hover-macro-param = 引数つきマクロの仮引数。呼び出しで渡した引数に置き換わる。後ろに英数字が続くときは `${ "{" }名前{ "}" }` と書く。
hover-env = 音量エンベロープ。行頭の `@env 名前 = …` で定義し、次の音から使う。
hover-vib = ビブラート（遅れ 0〜255 フレーム、速さ 1〜200（0.1Hz）、深さ 0〜200 セント）。`off` で解除。省略記法 `mp 名前` / `mpof`。
hover-detune = デチューン（ピッチエンベロープ、-4800〜4800 セント）。`off` で解除。省略記法 `ep 名前` / `epof`。
hover-arp = アルペジオ（ノートエンベロープ、-48〜48 半音）。`off` で解除。省略記法 `en 名前` / `enof`。
hover-duty = 音色のエンベロープ（デューティ比・波形の切り替え、値は音色の番号 0〜15）。`off` で解除。
hover-wave = 波形メモリの波形（符号つき 8 ビットの値をちょうど 32 個）。音源の波形メモリを書き換える。
hover-wavetable = ウェーブテーブル（`@wave` の波形を並べた表。`lofi` で階段の形のまま）。`va` の `@13` で鳴らし、`wt_pos` で波形の間を動く。
hover-fm = FM 音色（アルゴリズム・フィードバックと 4 つのオペレーターの値、ちょうど 42 個）。`fm4` のチャンネルの音色を差し替える。
hover-mark = マーカー。その位置に名前を付ける。音には影響しない。
hover-bar = 小節の頭の確認。ここが小節の頭（その番号の小節の頭）でなければ警告。音には影響しない。
hover-swing = スウィングをこの位置から変える（粒度 8・16、割合 50〜75）。`off` でそのトラックはまっすぐ。
hover-shot = ショット。行頭の `@shot 名前 = 音源 MML` で定義し、`!名前` か `!名前,音量`（0〜15）で鳴らす。時間は進めない。
hover-portamento = ポルタメント `{ "{" }c e{ "}" }4`。1 つ目の音から 2 つ目の音へ滑らせる。後ろの音長が全体の長さ。
hover-chord = 和音 `' 音 音 … '`。囲んだ音（2〜8 音）を同時に鳴らす。後ろの音長が全体の長さ。
hover-roll = ロール `音長:分割,目標`。前の音符か和音の長さを、分割の長さで打ち続ける（`e1:32` は 32 打）。`,目標` を付けると、今の音量から目標（0〜15）へ打つたびに音量を変える。
hover-grace = 前打音 `(e)d4`。括弧の中の音（1〜4 音）を前打音の長さ（`@grace`、既定は 64 分音符）ずつ鳴らし、直後の本音符へ切らずにつなぐ。前打音の長さは本音符から取る。
hover-ornament = 名前つきの装飾。`:cut` は 2 半音上、`:tap` は 2 半音下の前打音。`:roll` は本音符を付点なら 3 つ（ロング・ロール）、ほかは 2 つ（ショート・ロール）に分け、カットとタップで区切る。`:cran` は本音符を 4 つに分け、7・5・4 半音上のカットで区切る。`:slide` は 2 半音下から前打音 2 つ分の長さで滑り上がる。
hover-grace-length = 前打音 1 つの長さ（`@grace 64`・`@grace %20`。既定は 64 分音符）。このトラックのこの位置から効く。
hover-track = トラック名。名前（A = 0）がチャンネルの番号になる。
hover-comment = コメント（行末まで）。
hover-directive-dialect = この曲を読む方言。
hover-directive-synth = この曲を鳴らす音源とそのオプション（`キー=値`）。
hover-directive-meter = 拍子（拍の数/拍の音符）。小節と拍の数え方に使う。
hover-directive-swing = 曲全体のスウィング（粒度 8・16、割合 50〜75）。
hover-directive-frame = 1 フレームの長さ（1 秒あたりのフレーム数、50 か 60）。
hover-directive-include = 共有の定義を読み込む。
hover-directive-sample = 録音（WAV）を読み込む：`#sample スロット "ファイル" 元の高さ loop=始まり,終わり on=トラック`（元の高さ・`loop=`・`on=` は省略できる）。`va` のサンプラー `@14` と `pcm` が鳴らす。元の高さは MIDI のノート番号（`o4 c` = 60）。`loop=` はループ点（WAV のフレームの位置。`loop=off` でループしない。書かなければ WAV の `smpl` チャンク）。`on=` はそのトラックを受け持つ音源だけに渡す。`@` で始まるパスは組み込みの録音（`@pcm/kick` など）。
hover-directive-wavetable = 1 周期の波形を並べた WAV をウェーブテーブルとして取り込む（`va` は `@13 %wt=9 %wt_slot=スロット` で鳴らす）。
hover-directive-bus = 曲の中のバス（音を鳴らさず、`%bus=名前` で送られた音にミキサーの値のエフェクトを掛ける）。
hover-directive-out = 曲の出口（書き方は `#bus` と同じ。使う側がつなぐと、曲の全体の仕上げを通らずに外へ出る）。
hover-directive-lyrics = トラック（`A`〜`Z` の 1 文字）の音符に歌詞を割り当てる：`#lyrics トラック 歌詞`。音節を書いた順に 1 つずつ割り当て、同じトラックの行は続けて読む。歌える音源（`voice`）で使う。
hover-directive-meta = 曲の情報（曲名・作曲者・著作権・アーティスト・コメント）。
hover-range = 値の範囲
hover-default = 既定値
hover-defined-at = 定義
hover-sounds-at = 鳴る位置

# 補完の候補の補足（`composer::complete` の `Item::detail`・`detail_key`）。キーは `complete-…`。
complete-command-l = 音長の既定
complete-command-o = オクターブ
complete-command-t = テンポ
complete-command-v = 音量
complete-command-q = ゲート
complete-command-k = 移調
complete-macro-param = このマクロの仮引数
complete-directive-synth = 音源の選択
complete-directive-include = ファイルの読み込み
complete-directive-sample = 録音の読み込み
complete-directive-wavetable = ウェーブテーブルの取り込み
complete-directive-title = 曲名
complete-directive-composer = 作曲者
complete-directive-copyright = 著作権
complete-directive-artist = アーティスト
complete-directive-comment = コメント
complete-directive-lyrics = トラックの歌詞
complete-directive-frame = フレームの長さ
complete-directive-meter = 拍子
complete-directive-swing = スウィング
complete-directive-bus = 曲の中のバス
complete-directive-out = 曲の出口
complete-directive-dialect = 方言
complete-bus = バス
complete-out = 出口
