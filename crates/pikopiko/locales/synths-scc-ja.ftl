# 音源 scc の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-scc = Konami SCC（コナミの MSX 用カートリッジの波形メモリ音源）。5ch（トラック A〜E）で、各チャンネルが 32 サンプルの符号つき 8 ビットの波形・12 ビットの周期・4 ビットの音量を持つ。波形は `@wave`（-128〜127 の 32 個）で自作でき、内蔵の波形は `@0`〜`@7` で選ぶ
synth-scc-tone-0 = 正弦波
synth-scc-tone-1 = 三角波
synth-scc-tone-2 = のこぎり波
synth-scc-tone-3 = 矩形波（既定）
synth-scc-tone-4 = パルス波、デューティ 25%
synth-scc-tone-5 = パルス波、デューティ 12.5%
synth-scc-tone-6 = オルガン（第 3 倍音までの重なり）
synth-scc-tone-7 = 奇数倍音（明るい、リード系の音）
synth-scc-param-share = 0 = 5 チャンネルとも独立した波形（既定）、1 = 実機と同じく トラック E が トラック D の波形を使う
synth-scc-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右。実機にはない（SCC の出力はモノラル）。変えた瞬間にノイズが出ることがある
synth-scc-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-scc-option-clock = クロック周波数（Hz）。既定は MSX の CPU のクロック 3579545（NTSC）

# 音色集の音色（`synth-scc-library-<名前>`）
synth-scc-library-scc_lead = 奇数倍音の明るいリード。少し遅れてビブラートがかかる
synth-scc-library-scc_soft_lead = 矩形波のゆっくり立ち上がるリード。ビブラートとわずかな揺れ
synth-scc-library-scc_echo_lead = のこぎり波のリード。伸ばすと 1 オクターブ上が一瞬混ざる
synth-scc-library-scc_pluck = 矩形波のすぐ減衰するプラック
synth-scc-library-scc_fifth_pluck = パルス波の頭に 5 度上が鳴るプラック
synth-scc-library-scc_blip_pluck = オルガンの波形のごく短いブリップ
synth-scc-library-scc_bell = 正弦波のベル。頭にオクターブ上が鳴り、長く減衰する
synth-scc-library-scc_glass_bell = 細いパルス波の短く硬いベル。2 オクターブ上から下りる
synth-scc-library-scc_chime = 三角波のチャイム。和音を素早く上から下りる
synth-scc-library-scc_bass = のこぎり波のベース
synth-scc-library-scc_pluck_bass = パルス波のはじくベース。頭にオクターブ上が鳴る
synth-scc-library-scc_soft_bass = 三角波の柔らかいベース
synth-scc-library-scc_strings = のこぎり波のゆっくり立ち上がるストリングス。ビブラートつき
synth-scc-library-scc_solo_strings = 奇数倍音のソロのストリングス。深めのビブラート
synth-scc-library-scc_brass = のこぎり波のブラス。下から音程が上がって入る
synth-scc-library-scc_horn = オルガンの波形の柔らかいホルン
synth-scc-library-scc_kick = 正弦波の高さを急に落とすキック
synth-scc-library-scc_short_kick = 三角波の高いところから落ちる短いキック
synth-scc-library-scc_punch_kick = 矩形波の硬いキック
synth-scc-library-scc_tom = 正弦波のタム。鳴らした高さが音程
synth-scc-library-scc_low_tom = 三角波の低めで長いタム
synth-scc-library-scc_drop_tom = のこぎり波の高いところから落ちるタム
synth-scc-library-scc_tremolo_strings = オルガンの波形のトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-scc-library-scc_fall_brass = 25% のパルス波のブラス。離すと音程が下へ落ちる（フォール）
synth-scc-library-scc_swell_brass = 矩形波のブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-scc-library-scc_guitar = のこぎり波のギター。伸ばすと遅れてビブラートがかかる
synth-scc-library-scc_power_guitar = 矩形波のパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-scc-library-scc_mute_guitar = 奇数倍音の波形のブリッジミュートのギター。短く切れる
synth-scc-library-scc_timpani = 正弦波のティンパニ。出だしの音程が少し高く、長く響く
synth-scc-library-scc_steel_drum = オルガンの波形のスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-scc-library-scc_cowbell = 12.5% のパルス波のカウベル。5 度上と細かく行き来して金属的に鳴る
synth-scc-library-scc_siren = 矩形波のサイレン。音程がゆっくり大きく上下する
synth-scc-library-scc_riser = のこぎり波のライザー。2 オクターブ下から少しずつ上がる
synth-scc-library-scc_alarm = 奇数倍音の波形のアラーム。2 つの高さと音量を交互に鳴らす

# 音色集のファイルのコメント（`synth-scc-tonefile-<ファイル>-<n>`。日本語はファイルのコメントと同じ）
synth-scc-tonefile-all-1 = SCC の音色集をまとめて読む（#include "@scc/all"）
synth-scc-tonefile-bass-1 = SCC の音色集：ベース（#include "@scc/bass"）。トラック A〜E の波形メモリ。o2 前後で使う
synth-scc-tonefile-bell-1 = SCC の音色集：ベル（#include "@scc/bell"）。トラック A〜E。o5 前後の単音の旋律で使う
synth-scc-tonefile-brass-1 = SCC の音色集：ブラス（#include "@scc/brass"）。トラック A〜E の波形メモリ。o4 前後の旋律で使う
synth-scc-tonefile-drums-1 = SCC の音色集：ドラムをまとめて読む（#include "@scc/drums"）
synth-scc-tonefile-kick-1 = SCC の音色集：キック（#include "@scc/kick"）。波形の高さを急に落とす（SCC にノイズはない）
synth-scc-tonefile-lead-1 = SCC の音色集：リード（#include "@scc/lead"）。トラック A〜E の波形メモリ。o5 前後の旋律で使う。音量は曲の v で決める
synth-scc-tonefile-pluck-1 = SCC の音色集：プラック（#include "@scc/pluck"）。トラック A〜E。アルペジオ向け
synth-scc-tonefile-strings-1 = SCC の音色集：ストリングス（#include "@scc/strings"）。トラック A〜E の波形メモリ。o4 前後の旋律で使う
synth-scc-tonefile-tom-1 = SCC の音色集：タム（#include "@scc/tom"）。トラック A〜E の波形メモリ。鳴らした高さが音程
synth-scc-tonefile-guitar-1 = SCC の音色集：ギター（#include "@scc/guitar"）。トラック A〜E の波形メモリ。o3 前後のリフで使う
synth-scc-tonefile-perc-1 = SCC の音色集：音程のある打楽器（#include "@scc/perc"）。トラック A〜E の波形メモリ。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-scc-tonefile-fx-1 = SCC の音色集：効果音（#include "@scc/fx"）。トラック A〜E の波形メモリ。長い音で鳴らす展開の効果音
