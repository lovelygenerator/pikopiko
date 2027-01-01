# 音源 dmg の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-dmg = ゲームボーイ（DMG）の APU。パルス 2ch（トラック A・B。A はスイープつき）、波形メモリ 1ch（トラック C。32 個の 4 ビット。`@wave` で差し替える）、ノイズ 1ch（トラック D）。トラック C の音量は 4 段だけ（`v` の 0 = 消音、1〜5 = 25%、6〜10 = 50%、11〜15 = 100%）。トラック D は音の高さを無視する
synth-dmg-tone-0 = パルス波、デューティ 12.5%（トラック C：正弦波）
synth-dmg-tone-1 = パルス波、デューティ 25%（トラック C：三角波）
synth-dmg-tone-2 = パルス波、デューティ 50%（既定。トラック C：のこぎり波）
synth-dmg-tone-3 = パルス波、デューティ 75%（トラック C：矩形波）
synth-dmg-tone-4 = トラック C だけ：パルス波、デューティ 25%
synth-dmg-tone-5 = トラック C だけ：パルス波、デューティ 12.5%
synth-dmg-tone-6 = トラック C だけ：オルガン
synth-dmg-tone-7 = トラック C だけ：奇数倍音
synth-dmg-param-noise_shift = ノイズ（トラック D）のクロックのシフト、0〜15。大きいほど低い。14・15 はノイズが止まる（実機と同じ）
synth-dmg-param-noise_div = ノイズのクロックの除数、0〜7。0 は 0.5 として扱う。大きいほど低い
synth-dmg-param-noise_width = 0 = 15 ビットのシフトレジスタ（白色ノイズに近い。既定）、1 = 7 ビット（金属的な音）
synth-dmg-param-sweep_shift = トラック A のスイープの量。0 = 使わない、1〜7 = 1 回ごとに 値 ÷ 2^シフト だけ音程が動く。最も高い値を超えるときは鳴り止む
synth-dmg-param-sweep_period = スイープの間隔（0〜7）。1〜7 は 128Hz の 値 回ごとに動く。0 はスイープしない（実機のレジスタと同じ）
synth-dmg-param-sweep_neg = スイープの向き。0 = 音程が上がる、1 = 下がる（実機の向きどおり。`2a03` とは 0・1 の向きが逆）
synth-dmg-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右。実機のチャンネルごとのステレオの切り替えの代わり。変えた瞬間にノイズが出ることがある
synth-dmg-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-dmg-option-clock = クロック周波数（Hz）。既定は 4194304

# 音色集の音色（`synth-dmg-library-<名前>`）
synth-dmg-library-gb_lead = デューティ 25% のリード。少し遅れてビブラートがかかる
synth-dmg-library-gb_soft_lead = デューティ 50% のゆっくり立ち上がるリード。ビブラートとわずかな揺れ
synth-dmg-library-gb_echo_lead = デューティ 12.5% のリード。伸ばすと 1 オクターブ上が一瞬混ざる
synth-dmg-library-gb_pluck = デューティ 25% のすぐ減衰するプラック
synth-dmg-library-gb_fifth_pluck = デューティ 50% の頭に 5 度上が鳴るプラック
synth-dmg-library-gb_blip_pluck = デューティ 12.5% のごく短いブリップ
synth-dmg-library-gb_bell = デューティ 12.5% のベル。頭にオクターブ上が鳴り、長く減衰する
synth-dmg-library-gb_glass_bell = デューティ 25% の短く硬いベル。2 オクターブ上から下りる
synth-dmg-library-gb_chime = デューティ 50% のチャイム。和音を素早く上から下りる
synth-dmg-library-gb_bass = 三角波のベース（トラック C）
synth-dmg-library-gb_saw_bass = のこぎり波のはじくベース（トラック C）
synth-dmg-library-gb_soft_bass = 正弦波の柔らかいベース（トラック C）
synth-dmg-library-gb_kick = パルスの高さを急に落とすキック
synth-dmg-library-gb_short_kick = 高いところから落ちる短いキック
synth-dmg-library-gb_thin_kick = デューティ 25% の細いキック
synth-dmg-library-gb_snare = 白色ノイズのスネア（トラック D）
synth-dmg-library-gb_short_snare = 高いノイズの短いスネア（トラック D）
synth-dmg-library-gb_low_snare = 低いノイズのスネア（トラック D）
synth-dmg-library-gb_hat = 閉じたハイハット（トラック D）
synth-dmg-library-gb_open_hat = 開いたハイハット（トラック D）
synth-dmg-library-gb_tick_hat = 7 ビットのノイズの金属的なチック（トラック D）
synth-dmg-library-gb_crash = 離した後も響くクラッシュ（トラック D）
synth-dmg-library-gb_dark_crash = 低いノイズで長く響くクラッシュ（トラック D）
synth-dmg-library-gb_splash = 短めのスプラッシュ（トラック D）
synth-dmg-library-gb_tom = 正弦波のタム。鳴らした高さが音程（トラック C）
synth-dmg-library-gb_low_tom = 三角波の低めで長いタム（トラック C）
synth-dmg-library-gb_drop_tom = のこぎり波の高いところから落ちるタム（トラック C）
synth-dmg-library-gb_strings = 25% のパルスのゆっくり立ち上がるストリングス。ビブラートつき
synth-dmg-library-gb_solo_strings = 12.5% のパルスのソロのストリングス。深めのビブラート
synth-dmg-library-gb_tremolo_strings = 75% のパルスのトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-dmg-library-gb_brass = 50% のパルスのブラス。下から音程が上がって入る
synth-dmg-library-gb_fall_brass = 25% のパルスのブラス。離すと音程が下へ落ちる（フォール）
synth-dmg-library-gb_swell_brass = 12.5% のパルスのブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-dmg-library-gb_guitar = 50% のパルスのギター。伸ばすと遅れてビブラートがかかる
synth-dmg-library-gb_power_guitar = 25% のパルスのパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-dmg-library-gb_mute_guitar = 12.5% のパルスのブリッジミュートのギター。短く切れる
synth-dmg-library-gb_timpani = 50% のパルスのティンパニ。出だしの音程が少し高く、長く響く
synth-dmg-library-gb_steel_drum = 25% のパルスのスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-dmg-library-gb_cowbell = 12.5% のパルスのカウベル。5 度上と細かく行き来して金属的に鳴る
synth-dmg-library-gb_siren = 50% のパルスのサイレン。音程がゆっくり大きく上下する
synth-dmg-library-gb_riser = 25% のパルスのライザー。2 オクターブ下から少しずつ上がる
synth-dmg-library-gb_alarm = 12.5% のパルスのアラーム。2 つの高さと音量を交互に鳴らす

# 音色集のファイルのコメント（`synth-dmg-tonefile-<ファイル>-<n>`。日本語はファイルのコメントと同じ）
synth-dmg-tonefile-all-1 = DMG の音色集をまとめて読む（#include "@gb/all"）
synth-dmg-tonefile-bass-1 = DMG の音色集：ベース（#include "@gb/bass"）。トラック C の波形メモリ（音量は 4 段）。o2 前後で使う
synth-dmg-tonefile-bell-1 = DMG の音色集：ベル（#include "@gb/bell"）。トラック A・B。o5 前後の単音の旋律で使う
synth-dmg-tonefile-crash-1 = DMG の音色集：クラッシュ（#include "@gb/crash"）。トラック D のノイズ。離した後も響く（@env の / の後ろ）
synth-dmg-tonefile-drums-1 = DMG の音色集：ドラムをまとめて読む（#include "@gb/drums"）
synth-dmg-tonefile-hat-1 = DMG の音色集：ハイハット（#include "@gb/hat"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-dmg-tonefile-kick-1 = DMG の音色集：キック（#include "@gb/kick"）。トラック A・B のパルスの高さを急に落とす
synth-dmg-tonefile-lead-1 = DMG の音色集：リード（#include "@gb/lead"）。トラック A・B のパルス（A はスイープを使わないとき）。o5 前後の旋律で使う。音量は曲の v で決める
synth-dmg-tonefile-pluck-1 = DMG の音色集：プラック（#include "@gb/pluck"）。トラック A・B。アルペジオ向け
synth-dmg-tonefile-snare-1 = DMG の音色集：スネア（#include "@gb/snare"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-dmg-tonefile-tom-1 = DMG の音色集：タム（#include "@gb/tom"）。トラック C の波形メモリ（音量は 4 段）。鳴らした高さが音程
synth-dmg-tonefile-strings-1 = DMG の音色集：ストリングス（#include "@gb/strings"）。トラック A・B のパルス。o4 前後の旋律で使う
synth-dmg-tonefile-brass-1 = DMG の音色集：ブラス（#include "@gb/brass"）。トラック A・B のパルス。o4 前後の旋律で使う
synth-dmg-tonefile-guitar-1 = DMG の音色集：ギター（#include "@gb/guitar"）。トラック A・B のパルス。o3 前後のリフで使う
synth-dmg-tonefile-perc-1 = DMG の音色集：音程のある打楽器（#include "@gb/perc"）。トラック A・B のパルス。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-dmg-tonefile-fx-1 = DMG の音色集：効果音（#include "@gb/fx"）。トラック A・B のパルス。長い音で鳴らす展開の効果音
