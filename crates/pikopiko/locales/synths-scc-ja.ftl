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
