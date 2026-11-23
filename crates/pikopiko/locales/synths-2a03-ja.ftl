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
synth-2a03-option-clock = クロック周波数（Hz）。NTSC = 1789773、PAL = 1662607
