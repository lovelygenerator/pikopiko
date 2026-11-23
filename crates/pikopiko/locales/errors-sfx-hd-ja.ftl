# pikopiko::synth::sfx_hd のエラーの文（キーは `err-…`）。build.rs（pikopiko-textgen）が表にして埋め込み、
# `Display` は既定の言語（英語）の文を出す。どの言語も同じキーを持つ。

err-hd-params-bad-tone = 音色の番号が正しくない: { $word }
err-hd-params-unknown-param = 知らないパラメータ: { $word }
err-hd-params-bad-value = 値が数ではない: { $word }
err-hd-params-out-of-range = 値が範囲の外: { $word }
err-hd-params-bad-token = 読めない語: { $word }
