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
err-encode-synth-name = 音源の名前 `{ $name }` はバイナリに入れられない（1〜64 バイト）
err-encode-synth-bus = 音源を組み合わせた曲のバス・出口（`#bus`・`#out`）はバイナリにできない（PC で鳴らすときだけ使える）
err-encode-too-many-fm-patches = FM 音源の音色（`@fm`）が多すぎてバイナリにできない：{ $count } 個（{ $max } 個まで）
err-encode-pcm-bank-too-large = 録音の表（`pcm` の `#sample`）が大きすぎてバイナリにできない：{ $count } バイト（{ $max } バイトまで。`rate=` を下げるか、録音を短くする）
err-encode-chord = 和音（`'c e g'`）はバイナリにできない（イベント列バイナリは和音の命令を持たない）
err-encode-too-many-envelopes = 音量エンベロープが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-vibratos = ビブラートが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-detunes = デチューンが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-arps = アルペジオが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-markers = マーカーが { $count } 個ある（{ $max } 個まで）
err-encode-too-many-waves = 波形が { $count } 個ある（{ $max } 個まで）
err-voice-out-of-range = voice: `{ $name }` が範囲の外
err-voice-unknown-key = voice: 知らない値 `{ $text }`
err-voice-bad-value = voice: `{ $text }` を読めない（`名前=数` で書く）
err-voice-bad-syllable = voice: 音節 `{ $text }` を読めない（`ka:60:0.5` の形で書く）
err-voice-empty = voice: 歌う音節がない
err-voice-sample-rate = voice: サンプルレート { $rate } は低すぎる
err-vocoder-out-of-range = vocoder: `{ $name }` が範囲の外
err-derive-bad-name = `{ $name }` は音源の名前に使えない（英小文字で始め、英小文字・数字・`-`・`_` だけ）
err-derive-name-taken = 音源の名前 `{ $name }` はすでに使われている
err-derive-unknown-base = 土台の音源 `{ $base }` がない（土台にできるのは組み込みの音源だけ）
err-derive-bad-channels = チャンネル数 { $value } は範囲の外（1〜{ $max }）
err-derive-unknown-tone = 音色 { $tone } は土台の音源にない
err-derive-unknown-param = パラメータ `{ $param }` は土台の音源にない
err-derive-bad-param-range = `{ $param }` の範囲が土台の範囲の外（または min <= default <= max でない）
err-derive-too-late = 音源の一覧を使いはじめたあとなので登録できない
err-note-edit-invalid = テキストに誤りがある（{ $count } 件）
err-note-edit-not-found = その位置に音符がない
err-note-edit-in-loop = 音符が繰り返しの中にある（1 か所を直すと全部の回に効く）
err-note-edit-in-macro = 音符がマクロの定義の中にある（呼ぶ全部の場所に効く）
err-note-edit-included = 音符が読み込んだファイルの中にある
err-note-edit-grouped = 音符が和音・ポルタメント・ロールの一部
err-note-edit-tied = 音符が & でつながっているか ^ で伸ばしてある
err-note-edit-no-rest = 置く・伸ばす場所に、足りる長さの休符がない
err-note-edit-bad-length = その長さは音長でも tick でも書けない
err-note-edit-out-of-range = 高さが書ける範囲（オクターブ 0〜9）の外
err-note-edit-unresolved = 時刻を書いた位置に結び付けられないか、書き換えるとほかの音符の時刻が変わる
