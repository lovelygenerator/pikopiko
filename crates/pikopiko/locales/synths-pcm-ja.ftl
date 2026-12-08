# 音源 pcm の説明（キーは `synth-<音源>`・`-tone-<n>`・`-param-<名前>`・`-option-<名前>`。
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
