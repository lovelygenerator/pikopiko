# 音源 pcm の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`・`-library-<名前>`。
# `pikopiko::synth::text_key` を見る）。build.rs（pikopiko-textgen）が静的な表にする。
# キーはどの言語でも同じにする。

synth-pcm = 録音を鳴らす 8 ビットの PCM 音源。4ch（トラック A〜D）。`#sample` で読み込んだ WAV を 8 ビットに変換し、`@0`〜`@7` でスロットを選んで鳴らす。鍵盤の高さで再生の速さが変わる（元の高さで元の速さ）。ドラムを足すときは、範囲つきの `#synth` で fm4 などと組み合わせる
synth-pcm-tone-0 = `#sample 0` の録音
synth-pcm-tone-1 = `#sample 1` の録音
synth-pcm-tone-2 = `#sample 2` の録音
synth-pcm-tone-3 = `#sample 3` の録音
synth-pcm-tone-4 = `#sample 4` の録音
synth-pcm-tone-5 = `#sample 5` の録音
synth-pcm-tone-6 = `#sample 6` の録音
synth-pcm-tone-7 = `#sample 7` の録音
synth-pcm-param-pan = このトラックのパン位置。0 = 左、8 = 中央、16 = 右
synth-pcm-param-oneshot = 1 = 最後まで鳴らす（ドラム向け）、0 = 音を離したら止める
synth-pcm-param-interp = 0 = サンプルの間を補わない（8 ビットらしい粗さ）、1 = 直線で補う
synth-pcm-param-release = 音を離したときに下げる長さ（ミリ秒、0〜2000。0 は約 1ms）。ループする録音と `%oneshot=0` に効く
synth-pcm-option-rate = 録音の速さ（Hz）。既定は 16000（8000〜32000）。高いほど高い音まで入るが、録音が大きくなる
synth-pcm-option-format = 録音の持ち方。pcm8 = 8 ビットの PCM（既定）、adpcm = 4 ビットの ADPCM（大きさは約半分、16 ビットの精度で戻す。高い音は少し濁る）

synth-pcm-library-pcm_kick = 組み込みのキックを録音どおりに鳴らす
synth-pcm-library-pcm_tight_kick = すぐに切れる短いキック。速い刻み向け
synth-pcm-library-pcm_low_kick = 高さを落として太く長くしたキック
synth-pcm-library-pcm_snare = 組み込みのスネアを録音どおりに鳴らす
synth-pcm-library-pcm_high_snare = 高さを上げて軽くしたスネア
synth-pcm-library-pcm_clap = 組み込みのクラップ
synth-pcm-library-pcm_rim = 組み込みのリムショット
synth-pcm-library-pcm_hat = 組み込みのクローズのハイハット
synth-pcm-library-pcm_open_hat = 組み込みのオープンのハイハット
synth-pcm-library-pcm_pedal_hat = オープンのハイハットを短く切った、ペダルで閉じる音
synth-pcm-library-pcm_crash = 組み込みのクラッシュを録音どおりに鳴らす
synth-pcm-library-pcm_splash = 高さを上げて早く消える小さなシンバル
synth-pcm-library-pcm_dark_crash = 高さを落とした暗く長いシンバル
synth-pcm-library-pcm_tom = 組み込みのタム。高さを変えてタムの鳴らし分けに使う
synth-pcm-library-pcm_high_tom = 高さを上げたタム
synth-pcm-library-pcm_low_tom = 高さを落としたフロアタム
synth-pcm-library-pcm_timpani = タムを大きく落とした、ティンパニのような低い太鼓
synth-pcm-library-pcm_gong = クラッシュを大きく落とした、銅鑼のように長く響く音
synth-pcm-library-pcm_metal = オープンのハイハットを落とした、金属を叩く響き

synth-pcm-tonefile-kick-1 = pcm の音色集：キック（#include "@pcm/kick"）。組み込みのキックをスロット 0 に読み、o1 a で録音どおりの速さで鳴る
synth-pcm-tonefile-snare-1 = pcm の音色集：スネア（#include "@pcm/snare"）。組み込みのスネア・クラップ・リムをスロット 1・4・7 に読み、o1 a で録音どおりの速さで鳴る
synth-pcm-tonefile-hat-1 = pcm の音色集：ハイハット（#include "@pcm/hat"）。組み込みのハイハットをスロット 2・3 に読み、o1 a で録音どおりの速さで鳴る
synth-pcm-tonefile-crash-1 = pcm の音色集：シンバル（#include "@pcm/crash"）。組み込みのクラッシュをスロット 6 に読み、o1 a で録音どおりの速さで鳴る
synth-pcm-tonefile-tom-1 = pcm の音色集：タム（#include "@pcm/tom"）。組み込みのタムをスロット 5 に読み、o1 a で録音どおりの速さで鳴る。高さを変えて鳴らし分けられる
synth-pcm-tonefile-perc-1 = pcm の音色集：音程のある打楽器（#include "@pcm/perc"）。組み込みのオープンのハイハット・タム・クラッシュをスロット 3・5・6 に読み、高さを落として響きを伸ばす
synth-pcm-tonefile-drums-1 = pcm の音色集：ドラムをまとめて読む（#include "@pcm/drums"）
synth-pcm-tonefile-all-1 = pcm の音色集：全部をまとめて読む（#include "@pcm/all"）
