# pikopiko のエラーの文（キーは `err-…`）。build.rs（pikopiko-textgen）が表にして埋め込み、
# `Display` は既定の言語（英語）の文を出す。どの言語も同じキーを持つ。

## 効果音の登録（Player）
err-player-sfx-synth-mismatch = 効果音の曲の音源が BGM と違う
err-player-sfx-encode = 効果音の曲をイベント列バイナリにできない
err-player-sfx-bad-tracks = 効果音の曲のトラックがない、または多すぎる（4 本まで）
err-player-sfx-full = 登録できる効果音の数を超えた
err-player-sfx-unknown = 登録していない効果音
err-player-sfx-bad-channels = 効果音のチャンネルの割り当てが正しくない
err-player-sfx-busy = 優先度の高い効果音がチャンネルを使っている

## イベント列バイナリへの変換
err-encode-no-tracks = トラックがない曲はバイナリにできない
err-encode-too-many-tracks = トラックが { $count } 本ある（{ $max } 本まで）
err-encode-too-long = 曲が長すぎてバイナリにできない
err-vgm-synth = VGM にできるのは、レジスタを持つ音源（ay-3-8912・ym2149）の曲だけ（`{ $synth }` は不可）
err-vgm-too-long = 曲が長すぎて VGM にできない（約 1 時間まで）
err-encode-too-many-duties = 音色エンベロープ（`@duty`）が { $count } 個ある（{ $max } 個まで）
err-encode-shot = ショット（`!名前`）はバイナリにできない（ショットは PC の `Player` だけで鳴らす）
err-encode-chord = 和音（`'c e g'`）はバイナリにできない（イベント列バイナリは和音の命令を持たない）
err-encode-too-many-envelopes = 音量エンベロープが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-vibratos = ビブラートが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-detunes = デチューンが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-arps = アルペジオが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-markers = マーカーが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-waves = 波形が { $count } 個ある（{ $max } 個まで）
