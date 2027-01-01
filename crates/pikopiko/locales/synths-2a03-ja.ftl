# 音源 2a03 の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-2a03 = Ricoh 2A03（ファミコン / NES の APU。DPCM は含まない）。パルス 2ch（トラック A・B）、三角波 1ch（トラック C）、ノイズ 1ch（トラック D）。トラック C は音量が 0 か 1 以上かだけが効き、トラック D は音の高さを無視する（`%noise_period` で決める）。サンプルが欲しいときは他の音源のドラムを使う
synth-2a03-tone-0 = パルス波、デューティ 12.5%（三角波・ノイズのトラックは音色を無視する）
synth-2a03-tone-1 = パルス波、デューティ 25%
synth-2a03-tone-2 = パルス波、デューティ 50%（既定）
synth-2a03-tone-3 = パルス波、デューティ 75%（25% と同じ音で位相だけ逆）
synth-2a03-param-noise_mode = トラック D のノイズの種類。0 = 長周期（白色ノイズに近い。既定）、1 = 短周期（金属的な音。93 段で一巡する）
synth-2a03-param-noise_period = トラック D のノイズの速さ。実機の周期の表の番号で、0 が最も高く 15 が最も低い（既定 6）
synth-2a03-param-sweep_shift = パルスのスイープの量。0 = 使わない、1〜7 = 1 回ごとに 値 ÷ 2^シフト だけ音程が動く
synth-2a03-param-sweep_period = スイープの間隔（0〜7）。120Hz を (値 + 1) で割った速さで動く
synth-2a03-param-sweep_neg = スイープの向き。0 = 音程が下がる（周期が伸びる）、1 = 上がる（実機の向きどおり。`dmg` とは 0・1 の向きが逆）
synth-2a03-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右。実機にはない（NES の出力はモノラル）。変えた瞬間にノイズが出ることがある
synth-2a03-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-2a03-option-clock = クロック周波数（Hz）。NTSC = 1789773、PAL = 1662607

# 音色集の音色（`synth-2a03-library-<名前>`）
synth-2a03-library-apu_lead = デューティ 25% のリード。少し遅れてビブラートがかかる
synth-2a03-library-apu_soft_lead = デューティ 50% のゆっくり立ち上がるリード。ビブラートとわずかな揺れ
synth-2a03-library-apu_echo_lead = デューティ 12.5% のリード。伸ばすと 1 オクターブ上が一瞬混ざる
synth-2a03-library-apu_pluck = デューティ 25% のすぐ減衰するプラック
synth-2a03-library-apu_fifth_pluck = デューティ 50% の頭に 5 度上が鳴るプラック
synth-2a03-library-apu_blip_pluck = デューティ 12.5% のごく短いブリップ
synth-2a03-library-apu_bell = デューティ 12.5% のベル。頭にオクターブ上が鳴り、長く減衰する
synth-2a03-library-apu_glass_bell = デューティ 25% の短く硬いベル。2 オクターブ上から下りる
synth-2a03-library-apu_chime = デューティ 50% のチャイム。和音を素早く上から下りる
synth-2a03-library-apu_bass = 三角波のベース（トラック C）
synth-2a03-library-apu_drop_bass = 頭にオクターブ上が鳴る三角波のベース（トラック C）
synth-2a03-library-apu_short_bass = すぐ止まる三角波のベース（トラック C）
synth-2a03-library-apu_kick = 三角波の高さを急に落とすキック（トラック C）
synth-2a03-library-apu_short_kick = 高いところから落ちる短いキック（トラック C）
synth-2a03-library-apu_long_kick = 少し長く鳴るキック（トラック C）
synth-2a03-library-apu_snare = 長周期ノイズのスネア（トラック D）
synth-2a03-library-apu_short_snare = 高いノイズの短いスネア（トラック D）
synth-2a03-library-apu_low_snare = 低いノイズのスネア（トラック D）
synth-2a03-library-apu_hat = 閉じたハイハット（トラック D）
synth-2a03-library-apu_open_hat = 開いたハイハット（トラック D）
synth-2a03-library-apu_tick_hat = 短周期ノイズの金属的なチック（トラック D）
synth-2a03-library-apu_crash = 離した後も響くクラッシュ（トラック D）
synth-2a03-library-apu_dark_crash = 低いノイズで長く響くクラッシュ（トラック D）
synth-2a03-library-apu_splash = 短めのスプラッシュ（トラック D）
synth-2a03-library-apu_tom = 三角波のタム。鳴らした高さが音程（トラック C）
synth-2a03-library-apu_low_tom = 低めで長いタム（トラック C）
synth-2a03-library-apu_drop_tom = 高いところから落ちるタム（トラック C）
synth-2a03-library-apu_strings = 25% のパルスのゆっくり立ち上がるストリングス。ビブラートつき
synth-2a03-library-apu_solo_strings = 12.5% のパルスのソロのストリングス。深めのビブラート
synth-2a03-library-apu_tremolo_strings = 50% のパルスのトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-2a03-library-apu_brass = 50% のパルスのブラス。下から音程が上がって入る
synth-2a03-library-apu_fall_brass = 25% のパルスのブラス。離すと音程が下へ落ちる（フォール）
synth-2a03-library-apu_swell_brass = 12.5% のパルスのブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-2a03-library-apu_guitar = 50% のパルスのギター。伸ばすと遅れてビブラートがかかる
synth-2a03-library-apu_power_guitar = 25% のパルスのパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-2a03-library-apu_mute_guitar = 12.5% のパルスのブリッジミュートのギター。短く切れる
synth-2a03-library-apu_timpani = 50% のパルスのティンパニ。出だしの音程が少し高く、長く響く
synth-2a03-library-apu_steel_drum = 25% のパルスのスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-2a03-library-apu_cowbell = 12.5% のパルスのカウベル。5 度上と細かく行き来して金属的に鳴る
synth-2a03-library-apu_siren = 50% のパルスのサイレン。音程がゆっくり大きく上下する
synth-2a03-library-apu_riser = 25% のパルスのライザー。2 オクターブ下から少しずつ上がる
synth-2a03-library-apu_alarm = 12.5% のパルスのアラーム。2 つの高さと音量を交互に鳴らす

# 音色集のファイルのコメント（`synth-2a03-tonefile-<ファイル>-<n>`。日本語はファイルのコメントと同じ）
synth-2a03-tonefile-all-1 = 2A03 の音色集をまとめて読む（#include "@apu/all"）
synth-2a03-tonefile-bass-1 = 2A03 の音色集：ベース（#include "@apu/bass"）。トラック C の三角波（音量は変わらず、鳴るか止まるかだけ）。o2 前後で使う
synth-2a03-tonefile-bell-1 = 2A03 の音色集：ベル（#include "@apu/bell"）。トラック A・B。o5 前後の単音の旋律で使う
synth-2a03-tonefile-crash-1 = 2A03 の音色集：クラッシュ（#include "@apu/crash"）。トラック D のノイズ。離した後も響く（@env の / の後ろ）
synth-2a03-tonefile-drums-1 = 2A03 の音色集：ドラムをまとめて読む（#include "@apu/drums"）
synth-2a03-tonefile-hat-1 = 2A03 の音色集：ハイハット（#include "@apu/hat"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-2a03-tonefile-kick-1 = 2A03 の音色集：キック（#include "@apu/kick"）。トラック C の三角波の高さを急に落とす
synth-2a03-tonefile-lead-1 = 2A03 の音色集：リード（#include "@apu/lead"）。トラック A・B のパルス。o5 前後の旋律で使う。音量は曲の v で決める
synth-2a03-tonefile-pluck-1 = 2A03 の音色集：プラック（#include "@apu/pluck"）。トラック A・B。アルペジオ向け
synth-2a03-tonefile-snare-1 = 2A03 の音色集：スネア（#include "@apu/snare"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-2a03-tonefile-tom-1 = 2A03 の音色集：タム（#include "@apu/tom"）。トラック C の三角波。鳴らした高さが音程
synth-2a03-tonefile-strings-1 = 2A03 の音色集：ストリングス（#include "@apu/strings"）。トラック A・B のパルス。o4 前後の旋律で使う
synth-2a03-tonefile-brass-1 = 2A03 の音色集：ブラス（#include "@apu/brass"）。トラック A・B のパルス。o4 前後の旋律で使う
synth-2a03-tonefile-guitar-1 = 2A03 の音色集：ギター（#include "@apu/guitar"）。トラック A・B のパルス。o3 前後のリフで使う
synth-2a03-tonefile-perc-1 = 2A03 の音色集：音程のある打楽器（#include "@apu/perc"）。トラック A・B のパルス。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-2a03-tonefile-fx-1 = 2A03 の音色集：効果音（#include "@apu/fx"）。トラック A・B のパルス。長い音で鳴らす展開の効果音
