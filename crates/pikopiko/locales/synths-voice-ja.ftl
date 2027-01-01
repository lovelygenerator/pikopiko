# 歌う音源 voice の説明（キーは `synth-<音源>`・`-tone-<番号>`・`-param-<名前>`。pikopiko::synth::text_key）。
# build.rs（pikopiko-textgen）が表にして埋め込み、SynthSpec::description などが引く。どの言語も同じキーを持つ。

synth-voice = 歌う音源。録音を使わず、音声学の一般的な値で作った架空の歌い手が、旋律を #lyrics の歌詞で歌う（1 トラック 1 人、単音）。音の高さは書いた音符のとおり。音色は組み込みの声で、% で声の値を上書きする
synth-voice-tone-0 = plain：成人男性の普通の声（o3 前後が自然）
synth-voice-tone-1 = sweet：甘く柔らかな女の子の声（o4 前後）
synth-voice-tone-2 = genki：元気な掛け声の女の子の声（o4 前後。抑揚がなめらか）
synth-voice-param-lyric = 次の音符の歌詞の音節。#lyrics から翻訳が書く（手では書かない）
synth-voice-param-tract = 声道の長さの違い（%）。100 で成人男性、115〜125 で女性、それより上は子ども
synth-voice-param-oq = 声帯が開いている割合（%）。小さいほどはっきりした声、大きいほど柔らかい声
synth-voice-param-breath = 息のノイズ（‰）
synth-voice-param-bright = 高域の持ち上げ（%）。0 で持ち上げない
synth-voice-param-jitter = 周期ごとの音程の揺れ（‰）
synth-voice-param-shim = 周期ごとの音量の揺れ（シマー、‰）
synth-voice-param-vib = ビブラートの深さ（セント）
synth-voice-param-vrate = ビブラートの速さ（0.1Hz 単位。55 で 5.5Hz）
synth-voice-param-vdelay = 音の頭からビブラートが始まるまで（ms）
synth-voice-param-cons = 子音のノイズの大きさ（%）
synth-voice-param-smooth = 抑揚のなめらかさ（%）。上げると音程が行き過ぎて戻る動きになり、つながる音節の区切りで音量を落とさない
synth-voice-param-drift = ゆっくりした音程の揺らぎ（セント）
synth-voice-param-presence = 明瞭さの帯域（3kHz 付近）の持ち上げ（dB）
synth-voice-param-swell = 音節の中の音量の山（%）
synth-voice-param-ring = 歌い手の響き（4kHz 付近の狭い山）の持ち上げ（dB）
synth-voice-param-air = 高域の空気感（0〜30。10 までは上のフォルマント、それより上は 5kHz からの持ち上げの dB）
synth-voice-param-high = 高い音域の補正（%）。声の高さに合わせて口の共鳴を広げ、第 1 フォルマントを声の高さの少し上に保つ（高い声で母音ごとの大きさをそろえる）。0 は補正しない
