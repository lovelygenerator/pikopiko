# pikopiko-runtime のエラーの文（キーは `err-…`）。build.rs（pikopiko-textgen）が表にして埋め込み、
# `Display` は既定の言語（英語）の文を出す。どの言語も同じキーを持つ。

## イベント列バイナリ
err-decode-truncated = データが途中で切れている
err-decode-version = 対応していない形式の版 { $version }
err-decode-tracks = トラック数 { $count } は扱えない
err-decode-header = ヘッダーが不正
err-decode-bad-op = トラック { $track } の { $at } バイト目の命令が不正
err-decode-bad-ref = トラック { $track } の { $at } バイト目の参照が不正
err-decode-bad-loop = トラック { $track } のループ点が不正
err-decode-too-complex = 参照の入れ子が複雑すぎる

## 効果音の割り込み
err-sfx-bad-slot = 効果音の枠の番号が範囲外
err-sfx-bad-channels = 効果音のチャンネルの割り当てが正しくない
err-sfx-busy = 優先度の高い効果音がチャンネルを使っている

## 効果音音源 sfx のパラメータの読み取り
err-params-bad-tone = 音色の番号が正しくない: { $word }
err-params-unknown-param = 知らないパラメータ: { $word }
err-params-bad-value = 値が数ではない: { $word }
err-params-out-of-range = 値が範囲の外: { $word }
err-params-bad-token = 読めない語: { $word }
err-rack-too-many-synths = 組み合わせられる音源は { $max } 個まで
err-rack-too-many-tracks = 振り分けられるトラックは { $max } 本まで
err-rack-no-such-synth = 音源の番号 { $synth } はない
err-rack-no-free-channel = 音源の番号 { $synth } に空いているチャンネルがない
