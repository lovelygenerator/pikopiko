# pikopiko::mixer のエラーの文（キーは `err-…`）。build.rs（pikopiko-textgen）が表にして埋め込み、
# `Display` は既定の言語（英語）の文を出す。どの言語も同じキーを持つ。

err-output-no-device = 音声出力デバイスが見つからない
err-output-device-not-found = 音声出力デバイス { $name } が見つからない
err-output-format = 対応していないサンプル形式: { $format }
err-output-backend = 音声出力のエラー: { $error }
err-output-device-busy = 音声出力デバイスが使用中（ほかのアプリが使っている可能性がある）
err-output-device-unavailable = 音声出力デバイスが使えない（外された可能性がある）
err-output-host-unavailable = 音声のシステムが動いていない
err-output-permission-denied = 音声出力デバイスを使う許可がない
err-output-resource-exhausted = 音声出力を開くためのシステムの資源が足りない
err-output-stream-invalidated = 音声出力が使えなくなった（開き直す必要がある）
err-output-unsupported-config = 音声出力デバイスがこの設定に対応していない
err-output-unsupported-operation = 音声出力デバイスがこの操作に対応していない
err-mixer-queue-full = ミキサーのキューがいっぱい
err-mixer-too-many-sounds = 同時に鳴らせる曲の数を超えた
err-mixer-not-playing = その曲はもう鳴っていない
err-mixer-sample-rate-mismatch = 出力の EQ の設定のサンプルレートがミキサーと違う
err-mixer-no-such-bus = そのバスはない（バスの番号は、バスの数より小さくする）
err-mixer-not-lookahead = この曲は先読みせずに鳴らし始めたので、先読みの長さは変えられない
err-mixer-no-such-out = この曲にその名前の出口（`#out`）はない
