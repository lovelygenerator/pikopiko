# 音源 sn76489 の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-sn76489 = Texas Instruments SN76489（マスターシステム・メガドライブ・ゲームギア・BBC Micro の PSG）。矩形波 3ch（トラック A〜C）とノイズ 1ch（トラック D）、10 ビットの分周、2dB 刻みの 4 ビット減衰。ノイズのトラックは音の高さを無視し、音量だけが効く
synth-sn76489-tone-0 = 矩形波（トラック D は常にノイズ）
synth-sn76489-param-noise_mode = トラック D のノイズの種類。0 = 周期的ノイズ（低いパルス状の音）、1 = 白色ノイズ（既定）。書くとノイズのシフトレジスタが初期値に戻る
synth-sn76489-param-noise_rate = トラック D のノイズの速さ。0〜2 = クロック ÷ 512・1024・2048（速い順）、3 = トラック C の音の高さに連動。書くとノイズのシフトレジスタが初期値に戻る
synth-sn76489-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右。ゲームギアのステレオのレジスタの代わり（実機のチップにはない）。変えた瞬間にノイズが出ることがある
synth-sn76489-param-alias = 1 = 帯域制限をやめ、波形をサンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は波形の段差を帯域制限して、実機の出力に近いすっきりした音にする
synth-sn76489-option-clock = クロック周波数（Hz）。NTSC のマスターシステム・メガドライブ = 3579545、PAL = 3546893、BBC Micro = 4000000

# 音色集の音色（`synth-sn76489-library-<名前>`）
synth-sn76489-library-psg_lead = 矩形波のリード。少し遅れてビブラートがかかる
synth-sn76489-library-psg_soft_lead = ゆっくり立ち上がる柔らかいリード。ビブラートとわずかな揺れ
synth-sn76489-library-psg_echo_lead = 伸ばすと 1 オクターブ上が一瞬混ざるリード
synth-sn76489-library-psg_pluck = すぐ減衰する矩形波のプラック
synth-sn76489-library-psg_fifth_pluck = 頭に 5 度上が鳴るプラック
synth-sn76489-library-psg_blip_pluck = ごく短いブリップ
synth-sn76489-library-psg_bell = 頭にオクターブ上が鳴り、長く減衰するベル
synth-sn76489-library-psg_glass_bell = 2 オクターブ上から下りる短く硬いベル
synth-sn76489-library-psg_chime = 和音を素早く上から下りるチャイム
synth-sn76489-library-psg_bass = 矩形波のベース。o3 前後で使う
synth-sn76489-library-psg_pluck_bass = 頭にオクターブ上が鳴るはじくベース
synth-sn76489-library-psg_slap_bass = 2 オクターブ上から落ちるスラップ風のベース
synth-sn76489-library-psg_kick = 周期的ノイズの低いキック（トラック D）
synth-sn76489-library-psg_short_kick = 周期的ノイズの短いキック（トラック D）
synth-sn76489-library-psg_noise_kick = 白色ノイズの低いキック（トラック D）
synth-sn76489-library-psg_snare = 白色ノイズのスネア（トラック D）
synth-sn76489-library-psg_short_snare = 高いノイズの短いスネア（トラック D）
synth-sn76489-library-psg_low_snare = 低いノイズのスネア（トラック D）
synth-sn76489-library-psg_hat = 閉じたハイハット（トラック D）
synth-sn76489-library-psg_open_hat = 開いたハイハット（トラック D）
synth-sn76489-library-psg_tick_hat = 周期的ノイズの金属的なチック（トラック D）
synth-sn76489-library-psg_crash = 離した後も響くクラッシュ（トラック D）
synth-sn76489-library-psg_dark_crash = 低いノイズで長く響くクラッシュ（トラック D）
synth-sn76489-library-psg_splash = 短めのスプラッシュ（トラック D）
synth-sn76489-library-psg_strings = 矩形波のゆっくり立ち上がるストリングス。ビブラートつき
synth-sn76489-library-psg_solo_strings = 矩形波のソロのストリングス。深めのビブラート
synth-sn76489-library-psg_tremolo_strings = 矩形波のトレモロのストリングス。音量を細かく揺らして弓の刻みを出す
synth-sn76489-library-psg_brass = 矩形波のブラス。下から音程が上がって入る
synth-sn76489-library-psg_fall_brass = 矩形波のブラス。離すと音程が下へ落ちる（フォール）
synth-sn76489-library-psg_swell_brass = 矩形波のブラス。出だしを強く吹いてから一度弱め、ふくらませる
synth-sn76489-library-psg_guitar = 矩形波のギター。伸ばすと遅れてビブラートがかかる
synth-sn76489-library-psg_power_guitar = 矩形波のパワーコードのギター。根音・5 度・オクターブを素早く行き来する
synth-sn76489-library-psg_mute_guitar = 矩形波のブリッジミュートのギター。短く切れる
synth-sn76489-library-psg_timpani = 矩形波のティンパニ。出だしの音程が少し高く、長く響く
synth-sn76489-library-psg_steel_drum = 矩形波のスチールドラム。出だしだけ 1 オクターブ上で明るく響く
synth-sn76489-library-psg_cowbell = 矩形波のカウベル。5 度上と細かく行き来して金属的に鳴る
synth-sn76489-library-psg_siren = 矩形波のサイレン。音程がゆっくり大きく上下する
synth-sn76489-library-psg_riser = 矩形波のライザー。2 オクターブ下から少しずつ上がる
synth-sn76489-library-psg_alarm = 矩形波のアラーム。2 つの高さと音量を交互に鳴らす
synth-sn76489-library-psg_tom = 矩形波のタム。高さを 1 オクターブ上から素早く落とす（トラック A〜C）
synth-sn76489-library-psg_low_tom = 矩形波の低いタム。落ちる幅が狭く、少し長く響く（トラック A〜C）
synth-sn76489-library-psg_drop_tom = 矩形波のタム。高いところから大きく落ちる、エレクトロ風の音（トラック A〜C）

# 音色集のファイルのコメント（`synth-sn76489-tonefile-<ファイル>-<n>`。日本語はファイルのコメントと同じ）
synth-sn76489-tonefile-all-1 = SN76489 の音色集をまとめて読む（#include "@psg/all"）
synth-sn76489-tonefile-bass-1 = SN76489 の音色集：ベース（#include "@psg/bass"）。トラック A〜C。o2a より低い音は出ないので o3 前後で使う
synth-sn76489-tonefile-bell-1 = SN76489 の音色集：ベル（#include "@psg/bell"）。トラック A〜C。o5 前後の単音の旋律で使う
synth-sn76489-tonefile-crash-1 = SN76489 の音色集：クラッシュ（#include "@psg/crash"）。トラック D のノイズ。離した後も響く（@env の / の後ろ）
synth-sn76489-tonefile-drums-1 = SN76489 の音色集：ドラムをまとめて読む（#include "@psg/drums"）
synth-sn76489-tonefile-hat-1 = SN76489 の音色集：ハイハット（#include "@psg/hat"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-sn76489-tonefile-kick-1 = SN76489 の音色集：キック（#include "@psg/kick"）。トラック D のノイズ。音の高さは効かない。ノイズの種類と速さも決める
synth-sn76489-tonefile-lead-1 = SN76489 の音色集：リード（#include "@psg/lead"）。トラック A〜C の矩形波。o5 前後の旋律で使う。音量は曲の v で決める
synth-sn76489-tonefile-pluck-1 = SN76489 の音色集：プラック（#include "@psg/pluck"）。トラック A〜C。アルペジオ向け
synth-sn76489-tonefile-snare-1 = SN76489 の音色集：スネア（#include "@psg/snare"）。トラック D のノイズ。ノイズの種類と速さも決める
synth-sn76489-tonefile-strings-1 = SN76489 の音色集：ストリングス（#include "@psg/strings"）。トラック A〜C の矩形波。o4 前後の旋律で使う
synth-sn76489-tonefile-brass-1 = SN76489 の音色集：ブラス（#include "@psg/brass"）。トラック A〜C の矩形波。o4 前後の旋律で使う
synth-sn76489-tonefile-guitar-1 = SN76489 の音色集：ギター（#include "@psg/guitar"）。トラック A〜C の矩形波。o3 前後のリフで使う
synth-sn76489-tonefile-perc-1 = SN76489 の音色集：音程のある打楽器（#include "@psg/perc"）。トラック A〜C の矩形波。o2〜o4 で鳴らす。離した後も響く（@env の / の後ろ）
synth-sn76489-tonefile-fx-1 = SN76489 の音色集：効果音（#include "@psg/fx"）。トラック A〜C の矩形波。長い音で鳴らす展開の効果音
synth-sn76489-tonefile-tom-1 = SN76489 の音色集：タム（#include "@psg/tom"）。トラック A〜C の矩形波で、高さを落として鳴らす。o3 前後で使う
