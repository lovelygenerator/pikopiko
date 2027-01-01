# 効果音音源 sfx-hd の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`・`-option-<名前>`・`-preset-<名前>`。
# pikopiko::synth::text_key）。build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。
# どの言語も同じキーを持つ。

synth-sfx-hd = 現代系の効果音の音源。4 つの層（正弦波・三角波・鋸歯状波・矩形波・ノイズ・金属音）を重ね、層ごとに音の高さとフィルターを掃引する。ディストーション・リバーブ・リミッターつき。音符 1 つで 1 回鳴らす（ワンショット）。音色はカテゴリのプリセットで、% で上書きする。音符の高さで音程とフィルターがずれる（o4 c が基準）
synth-sfx-hd-tone-0 = レーザー（鋸歯状波と矩形波が下がり、頭にノイズ）
synth-sfx-hd-tone-1 = ブラスター・銃の発射音（ノイズの破裂と低い胴鳴り）
synth-sfx-hd-tone-2 = 爆発（長いノイズ、沈むサブの爆音、遅れて降る破片）
synth-sfx-hd-tone-3 = 打撃・当たった音（沈む胴鳴り、乾いた破裂音、金属の響き）
synth-sfx-hd-tone-4 = アイテムを取る音（上がる 2 音ときらめき）
synth-sfx-hd-tone-5 = UI のクリック音（ごく短い）
synth-sfx-hd-tone-6 = UI の決定音（5 度上がる 2 音）
synth-sfx-hd-tone-7 = 風切り音（帯域のノイズがふくらんで上がる）
synth-sfx-hd-tone-8 = チャージ（3 つの層が 1 秒かけて上がる）
synth-sfx-hd-tone-9 = 電撃（急に下がる矩形波、金属音、共振の強いノイズ）
synth-sfx-hd-param-l1_src = 層 1：音源。0 = なし、1 = 正弦波、2 = 三角波、3 = 鋸歯状波、4 = 矩形波、5 = ノイズ、6 = 金属音（6 つの矩形波を半端な比で重ねる）
synth-sfx-hd-param-l1_level = 層 1：音量（%）
synth-sfx-hd-param-l1_pitch = 層 1：始まりの音の高さ（ノート番号。o4 c で鳴らしたとき。ノイズでは使わない）
synth-sfx-hd-param-l1_pend = 層 1：終わりの音の高さ（ノート番号）。pitch から ptime かけて近づく
synth-sfx-hd-param-l1_ptime = 層 1：音の高さが pend に着くまでの時間（ms）。初めに速く、後でゆっくり動く
synth-sfx-hd-param-l1_attack = 層 1：立ち上がりの時間（ms）
synth-sfx-hd-param-l1_decay = 層 1：立ち上がった後、-60dB まで下がる時間（ms）
synth-sfx-hd-param-l1_delay = 層 1：鳴り始めるまでの遅れ（ms）
synth-sfx-hd-param-l1_ftype = 層 1：フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス
synth-sfx-hd-param-l1_cut = 層 1：フィルターの始まりの周波数（ノート番号と同じ目盛り。69 = 440Hz、135 = 約 20kHz）。音符の高さに合わせて動く
synth-sfx-hd-param-l1_cend = 層 1：フィルターの終わりの周波数。attack と decay の間に cut から直線で動く
synth-sfx-hd-param-l1_res = 層 1：フィルターの共振（レゾナンス）
synth-sfx-hd-param-l2_src = 層 2：音源。0 = なし、1 = 正弦波、2 = 三角波、3 = 鋸歯状波、4 = 矩形波、5 = ノイズ、6 = 金属音（6 つの矩形波を半端な比で重ねる）
synth-sfx-hd-param-l2_level = 層 2：音量（%）
synth-sfx-hd-param-l2_pitch = 層 2：始まりの音の高さ（ノート番号。o4 c で鳴らしたとき。ノイズでは使わない）
synth-sfx-hd-param-l2_pend = 層 2：終わりの音の高さ（ノート番号）。pitch から ptime かけて近づく
synth-sfx-hd-param-l2_ptime = 層 2：音の高さが pend に着くまでの時間（ms）。初めに速く、後でゆっくり動く
synth-sfx-hd-param-l2_attack = 層 2：立ち上がりの時間（ms）
synth-sfx-hd-param-l2_decay = 層 2：立ち上がった後、-60dB まで下がる時間（ms）
synth-sfx-hd-param-l2_delay = 層 2：鳴り始めるまでの遅れ（ms）
synth-sfx-hd-param-l2_ftype = 層 2：フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス
synth-sfx-hd-param-l2_cut = 層 2：フィルターの始まりの周波数（ノート番号と同じ目盛り。69 = 440Hz、135 = 約 20kHz）。音符の高さに合わせて動く
synth-sfx-hd-param-l2_cend = 層 2：フィルターの終わりの周波数。attack と decay の間に cut から直線で動く
synth-sfx-hd-param-l2_res = 層 2：フィルターの共振（レゾナンス）
synth-sfx-hd-param-l3_src = 層 3：音源。0 = なし、1 = 正弦波、2 = 三角波、3 = 鋸歯状波、4 = 矩形波、5 = ノイズ、6 = 金属音（6 つの矩形波を半端な比で重ねる）
synth-sfx-hd-param-l3_level = 層 3：音量（%）
synth-sfx-hd-param-l3_pitch = 層 3：始まりの音の高さ（ノート番号。o4 c で鳴らしたとき。ノイズでは使わない）
synth-sfx-hd-param-l3_pend = 層 3：終わりの音の高さ（ノート番号）。pitch から ptime かけて近づく
synth-sfx-hd-param-l3_ptime = 層 3：音の高さが pend に着くまでの時間（ms）。初めに速く、後でゆっくり動く
synth-sfx-hd-param-l3_attack = 層 3：立ち上がりの時間（ms）
synth-sfx-hd-param-l3_decay = 層 3：立ち上がった後、-60dB まで下がる時間（ms）
synth-sfx-hd-param-l3_delay = 層 3：鳴り始めるまでの遅れ（ms）
synth-sfx-hd-param-l3_ftype = 層 3：フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス
synth-sfx-hd-param-l3_cut = 層 3：フィルターの始まりの周波数（ノート番号と同じ目盛り。69 = 440Hz、135 = 約 20kHz）。音符の高さに合わせて動く
synth-sfx-hd-param-l3_cend = 層 3：フィルターの終わりの周波数。attack と decay の間に cut から直線で動く
synth-sfx-hd-param-l3_res = 層 3：フィルターの共振（レゾナンス）
synth-sfx-hd-param-l4_src = 層 4：音源。0 = なし、1 = 正弦波、2 = 三角波、3 = 鋸歯状波、4 = 矩形波、5 = ノイズ、6 = 金属音（6 つの矩形波を半端な比で重ねる）
synth-sfx-hd-param-l4_level = 層 4：音量（%）
synth-sfx-hd-param-l4_pitch = 層 4：始まりの音の高さ（ノート番号。o4 c で鳴らしたとき。ノイズでは使わない）
synth-sfx-hd-param-l4_pend = 層 4：終わりの音の高さ（ノート番号）。pitch から ptime かけて近づく
synth-sfx-hd-param-l4_ptime = 層 4：音の高さが pend に着くまでの時間（ms）。初めに速く、後でゆっくり動く
synth-sfx-hd-param-l4_attack = 層 4：立ち上がりの時間（ms）
synth-sfx-hd-param-l4_decay = 層 4：立ち上がった後、-60dB まで下がる時間（ms）
synth-sfx-hd-param-l4_delay = 層 4：鳴り始めるまでの遅れ（ms）
synth-sfx-hd-param-l4_ftype = 層 4：フィルターの種類。0 = ローパス、1 = ハイパス、2 = バンドパス
synth-sfx-hd-param-l4_cut = 層 4：フィルターの始まりの周波数（ノート番号と同じ目盛り。69 = 440Hz、135 = 約 20kHz）。音符の高さに合わせて動く
synth-sfx-hd-param-l4_cend = 層 4：フィルターの終わりの周波数。attack と decay の間に cut から直線で動く
synth-sfx-hd-param-l4_res = 層 4：フィルターの共振（レゾナンス）
synth-sfx-hd-param-drive = ディストーション（tanh で丸める）の強さ
synth-sfx-hd-param-rev = リバーブに送る量（%）
synth-sfx-hd-param-rev_size = リバーブの広さ（残響の長さ）
synth-sfx-hd-param-length = すべての時間（ptime・attack・decay・delay）に掛ける倍率（%）
synth-sfx-hd-param-vol = 音量（%）
synth-sfx-hd-param-pan = パン位置。0 = 左、8 = 中央、16 = 右
synth-sfx-hd-library-hd_laser = レーザー（音色 @0 のまま）
synth-sfx-hd-library-hd_laser_heavy = 太く長いレーザー。低い層を足し、強めに歪ませる
synth-sfx-hd-library-hd_blaster = ブラスター（音色 @1 のまま）
synth-sfx-hd-library-hd_shotgun = 散弾銃。長いノイズの破裂と重い胴鳴り
synth-sfx-hd-library-hd_explosion = 爆発（音色 @2 のまま）
synth-sfx-hd-library-hd_explosion_big = 大きく長い爆発。広いリバーブ
synth-sfx-hd-library-hd_explosion_small = 小さな爆発・敵を倒した音
synth-sfx-hd-library-hd_impact = 打撃（音色 @3 のまま）
synth-sfx-hd-library-hd_hit_metal = 金属に当たった音。金属の響きを長く
synth-sfx-hd-library-hd_pickup = アイテム（音色 @4 のまま）
synth-sfx-hd-library-hd_coin = コイン。短く高い 2 音
synth-sfx-hd-library-hd_ding = ベル風の長い 2 音。ゆっくり減衰する
synth-sfx-hd-library-hd_click = クリック（音色 @5 のまま）
synth-sfx-hd-library-hd_confirm = 決定音（音色 @6 のまま）
synth-sfx-hd-library-hd_cancel = キャンセル音。下がる 2 音
synth-sfx-hd-library-hd_error = エラー音。低い矩形波を 2 回
synth-sfx-hd-library-hd_whoosh = 風切り音（音色 @7 のまま）
synth-sfx-hd-library-hd_dash = ダッシュ。短く鋭い風切り音
synth-sfx-hd-library-hd_swipe = 短く素早く切る風切り
synth-sfx-hd-library-hd_charge = チャージ（音色 @8 のまま）
synth-sfx-hd-library-hd_boost = ブースト（音色 @8 の短め）。短く立ち上がる
synth-sfx-hd-library-hd_levelup = レベルアップ。3 つの音が順に上がり、最後の音が響く
synth-sfx-hd-library-hd_zap = 電撃（音色 @9 のまま）

# 音色集のファイルのコメントの行（get_tones が表示の言語で本文を見せるときに差し替える）。キーは synth-<音源>-tonefile-<ファイル>-<何番目のコメントか>
synth-sfx-hd-tonefile-all-1 = sfx-hd の音色集をまとめて読む（#include "@sfx-hd/all"）
synth-sfx-hd-tonefile-shoot-1 = sfx-hd の音色集：ショット・レーザー（#include "@sfx-hd/shoot"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-explosion-1 = sfx-hd の音色集：爆発（#include "@sfx-hd/explosion"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-hit-1 = sfx-hd の音色集：ダメージ・ヒット（#include "@sfx-hd/hit"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-pickup-1 = sfx-hd の音色集：取得音（コイン・アイテム）（#include "@sfx-hd/pickup"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-ui-1 = sfx-hd の音色集：UI の音（クリック・決定・キャンセル・エラー）（#include "@sfx-hd/ui"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-move-1 = sfx-hd の音色集：動き（風切り音・ダッシュ）（#include "@sfx-hd/move"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
synth-sfx-hd-tonefile-powerup-1 = sfx-hd の音色集：チャージ・パワーアップ（#include "@sfx-hd/powerup"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が基準の高さ）
