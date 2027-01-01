# 効果音音源 sfx の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`・`-option-<名前>`・`-preset-<名前>`。
# pikopiko::synth::text_key）。build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。
# どの言語も同じキーを持つ。

synth-sfx = レトロ系（8bit 風）の効果音の音源。sfxr 系のパラメータ 1 組で 1 回鳴らす（ワンショット）。音色はカテゴリのプリセット（コイン、レーザー、爆発、パワーアップ、ダメージ、ジャンプ、選択音、素の音）で、% で上書きする。音符の高さで音程がずれる（o4 c が %freq の高さ）
synth-sfx-tone-0 = コイン・アイテムを取る音（短い矩形波が跳ね上がる）
synth-sfx-tone-1 = レーザー・弾を撃つ音（高い音から急に下がる）
synth-sfx-tone-2 = 爆発（低いノイズが長く残る）
synth-sfx-tone-3 = パワーアップ（上がる音を短い間隔でくり返す）
synth-sfx-tone-4 = ダメージ・当たった音（ざらついた音が急に下がる）
synth-sfx-tone-5 = ジャンプ（音が上がる）
synth-sfx-tone-6 = 選択音（ごく短い高い音）
synth-sfx-tone-7 = 素の音（方形波を短く。自分で作るときの出発点）
synth-sfx-param-wave = 波形。0 = 矩形波、1 = 鋸歯状波、2 = 正弦波、3 = ノイズ、4 = 三角波
synth-sfx-param-freq = 始まりの音の高さ（ノート番号。o4 c の音符で鳴らしたときの高さ。60 = o4 c、69 = o4 a）
synth-sfx-param-slide = 音の高さの掃引。100 = なし、小さいほど下がり大きいほど上がる。100 からの差 d に対して d³/1000 半音/秒（±100 で ±1000 半音/秒）
synth-sfx-param-dslide = 掃引の加速。100 = なし。100 からの差 d に対して d³/100 半音/秒²
synth-sfx-param-min_freq = 音の高さがこのノート番号より下がったら音を止める。0 = 止めない
synth-sfx-param-vib_depth = ビブラートの深さ（10 セント単位。100 で ±1000 セント）
synth-sfx-param-vib_speed = ビブラートの速さ（0.5Hz 単位。100 で 50Hz）
synth-sfx-param-arp = アルペジオ：arp_time の後に音の高さを跳ばす量。48 = なし、48 からの差が半音の数（±48）
synth-sfx-param-arp_time = アルペジオで跳ぶまでの時間（10ms 単位）。0 = 跳ばない
synth-sfx-param-attack = 音量の立ち上がりの時間（10ms 単位）
synth-sfx-param-sustain = 立ち上がった後に音量を保つ時間（10ms 単位）
synth-sfx-param-punch = sustain の始めに音量を持ち上げる量（%）。sustain の間に元に戻る
synth-sfx-param-decay = 音量が 0 まで下がる時間（10ms 単位）
synth-sfx-param-duty = 矩形波のデューティ比（%）。50 = 方形波、小さいほど細い音
synth-sfx-param-duty_sweep = デューティ比の掃引。100 = なし、100 からの差 × 4 %/秒
synth-sfx-param-repeat = 音の高さ・アルペジオ・デューティを頭に戻す間隔（10ms 単位）。0 = 戻さない
synth-sfx-param-lpf = ローパスフィルターの周波数。30Hz × 2^(値/10)。100 = かけない
synth-sfx-param-lpf_sweep = ローパスの周波数の掃引。100 = なし、100 からの差 × 1/秒（lpf の単位）
synth-sfx-param-lpf_res = ローパスの共振（レゾナンス）
synth-sfx-param-hpf = ハイパスフィルターの周波数。30Hz × 2^(値/10)。0 = かけない
synth-sfx-param-hpf_sweep = ハイパスの周波数の掃引。100 = なし、100 からの差 × 1/秒（hpf の単位）
synth-sfx-param-flange = フランジャー（少し遅らせた音を重ねる）の遅れ（0.1ms 単位、最大 10ms）。0 = かけない
synth-sfx-param-flange_sweep = フランジャーの遅れの掃引。100 = なし、100 からの差 × 0.05 ms/秒
synth-sfx-param-vol = 音量（%）
synth-sfx-param-pan = パン位置（音源で鳴らすとき）。0 = 左、8 = 中央、16 = 右
synth-sfx-param-alias = 1 = 発振器を 4 倍の細かさで計算して平均するのをやめ、サンプルの時点で拾うだけの前の音にする（高い音で折り返しのざらつきが出る）。0（既定）は折り返しを減らしたすっきりした音
synth-sfx-library-coin = コイン（音色 @0 のまま）
synth-sfx-library-coin_double = 2 段に跳ね上がるコイン（1 オクターブ上へ）
synth-sfx-library-item_get = アイテムを取った音。三角波で柔らかく、5 度上へ
synth-sfx-library-laser = レーザー（音色 @1 のまま）
synth-sfx-library-laser_heavy = 太く長いレーザー。フランジャーで厚くする
synth-sfx-library-shot = 短い弾の音（ノイズ混じりのパルス）
synth-sfx-library-explosion = 爆発（音色 @2 のまま）
synth-sfx-library-explosion_big = 大きく長い爆発。低くゆっくり沈む
synth-sfx-library-explosion_small = 小さな爆発・敵を倒した音
synth-sfx-library-powerup = パワーアップ（音色 @3 のまま）
synth-sfx-library-levelup = レベルアップ。鋸歯状波で長く上がり続ける
synth-sfx-library-powerup_fast = 素早いパワーアップ。短く駆け上がる
synth-sfx-library-hit = ダメージ（音色 @4 のまま）
synth-sfx-library-hit_noise = ノイズで「ザッ」と当たる音
synth-sfx-library-hit_heavy = 重く鈍い打撃音。低くこもる
synth-sfx-library-jump = ジャンプ（音色 @5 のまま）
synth-sfx-library-jump_high = 大ジャンプ。高く長く上がる
synth-sfx-library-jump_low = 低い声のジャンプ。低い音から上がる
synth-sfx-library-select = 選択音（音色 @6 のまま）
synth-sfx-library-confirm = 決定音。短く 2 段に上がる
synth-sfx-library-cancel = キャンセル音。短く下がる
synth-sfx-library-cursor = カーソルの移動。ごく短い三角波
synth-sfx-library-heart = 回復アイテム。三角波で 1 度跳ね上がる
synth-sfx-library-laser_rapid = 連射用のごく短いショット
synth-sfx-library-explosion_far = 遠くの爆発。こもって小さめ
synth-sfx-library-powerdown = パワーダウン。矩形波の高さが下がっていく
synth-sfx-library-hit_soft = 軽い当たり。こもった短い音
synth-sfx-library-jump_double = 2 段ジャンプ。上がる途中で高さが跳ねる
synth-sfx-library-error_buzz = 操作できないときのブザー。低く短い矩形波

# 音色集のファイルのコメントの行（get_tones が表示の言語で本文を見せるときに差し替える）。キーは synth-<音源>-tonefile-<ファイル>-<何番目のコメントか>
synth-sfx-tonefile-all-1 = sfx の音色集をまとめて読む（#include "@sfx/all"）
synth-sfx-tonefile-pickup-1 = sfx の音色集：取得音（コイン・アイテム）（#include "@sfx/pickup"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-shoot-1 = sfx の音色集：ショット・レーザー（#include "@sfx/shoot"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-explosion-1 = sfx の音色集：爆発（#include "@sfx/explosion"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-powerup-1 = sfx の音色集：パワーアップ・レベルアップ（#include "@sfx/powerup"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-hit-1 = sfx の音色集：ダメージ・ヒット（#include "@sfx/hit"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-jump-1 = sfx の音色集：ジャンプ（#include "@sfx/jump"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
synth-sfx-tonefile-ui-1 = sfx の音色集：UI の音（選択・決定・キャンセル・カーソル）（#include "@sfx/ui"）。音色 @n（カテゴリ）に % で上書きした効果音。1 音符で 1 回鳴らす（o4 c が %freq の高さ）
