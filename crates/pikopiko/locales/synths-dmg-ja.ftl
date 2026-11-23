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
synth-dmg-option-clock = クロック周波数（Hz）。既定は 4194304
