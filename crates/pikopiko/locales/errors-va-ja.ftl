# pikopiko::synth::va のエラーの文（キーは `err-…`）。build.rs（pikopiko-textgen）が表にして埋め込み、
# `Display` は既定の言語（英語）の文を出す。どの言語も同じキーを持つ。

err-sample-not-wav = WAV（RIFF / WAVE）として読めない
err-sample-unsupported = 対応していない WAV の形式（形式 { $format }、{ $bits } ビット。対応は整数 PCM の 8・16・24・32 ビットと浮動小数点の 32 ビット）
err-sample-no-channels = チャンネル数が 0
err-sample-empty = 音が入っていない
err-sample-too-long = 長すぎる（{ $max } 秒まで）
err-sample-bad-rate = サンプルレートが 0
err-sample-bad-slot = サンプルのスロット { $slot } は範囲の外（サンプラーのスロットは 0〜7）
err-sample-not-drum = 音色 @{ $tone } はドラムではない（@5〜@11・@21〜@25 のドラムの音色に登録できる）
err-dx7-unrecognized = DX7 のバルクダンプ（4104 バイト）・1 ボイスのダンプ（163 バイト）・詰めた 1 ボイス（128 バイト）のどれでもない
err-dx7-bad-value = ボイス { $voice } に DX7 の範囲の外の値がある
