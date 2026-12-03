# Error messages of pikopiko::synth::va, by key (`err-…`). Built into a static table by build.rs
# (pikopiko-textgen); `Display` prints this English text. Keep the keys the same in every language.

err-sample-not-wav = Cannot read it as WAV (RIFF / WAVE)
err-sample-unsupported = Unsupported WAV format (format { $format }, { $bits } bits; supported: 8/16/24/32-bit integer PCM and 32-bit float)
err-sample-no-channels = The number of channels is 0
err-sample-empty = It contains no sound
err-sample-too-long = Too long (up to { $max } seconds)
err-sample-bad-rate = The sample rate is 0
err-sample-bad-slot = Sample slot { $slot } is out of range (the sampler has slots 0-7)
err-sample-not-drum = Tone @{ $tone } is not a drum (samples can be set on the drum tones @5–@11 and @21–@25)
err-dx7-unrecognized = Not a DX7 bulk dump (4104 bytes), single-voice dump (163 bytes) or packed voice (128 bytes)
err-dx7-bad-value = Voice { $voice } has a value outside the DX7 range
