# Error messages of pikopiko-runtime, by key (`err-…`). Built into a static table by build.rs
# (pikopiko-textgen); `Display` prints this English text. Keep the keys the same in every language.

## Event binary
err-decode-truncated = The data is cut off
err-decode-version = Unsupported format version { $version }
err-decode-tracks = Cannot handle { $count } tracks
err-decode-header = The header is invalid
err-decode-bad-op = Invalid instruction at byte { $at } of track { $track }
err-decode-bad-ref = Invalid reference at byte { $at } of track { $track }
err-decode-bad-loop = Invalid loop point in track { $track }
err-decode-too-complex = References are nested too deeply

## Sound-effect interrupts
err-sfx-bad-slot = The sound-effect slot number is out of range
err-sfx-bad-channels = The sound-effect channel assignment is invalid
err-sfx-busy = A higher-priority sound effect is using the channel

## 効果音音源 sfx のパラメータの読み取り
err-params-bad-tone = Invalid tone number: { $word }
err-params-unknown-param = Unknown parameter: { $word }
err-params-bad-value = The value is not a number: { $word }
err-params-out-of-range = The value is out of range: { $word }
err-params-bad-token = Cannot read: { $word }
err-rack-too-many-synths = Up to { $max } synths can be combined
err-rack-too-many-tracks = Up to { $max } tracks can be routed
err-rack-no-such-synth = There is no synth number { $synth }
err-rack-no-free-channel = Synth number { $synth } has no free channel
