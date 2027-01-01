# Error messages of pikopiko::mixer, by key (`err-…`). Built into a static table by build.rs
# (pikopiko-textgen); `Display` prints this English text. Keep the keys the same in every language.

err-output-no-device = No audio output device found
err-output-device-not-found = No audio output device named { $name }
err-output-format = Unsupported sample format: { $format }
err-output-backend = Audio output error: { $error }
err-output-device-busy = The audio output device is busy (another application may be using it)
err-output-device-unavailable = The audio output device is not available (it may have been disconnected)
err-output-host-unavailable = The audio system is not running
err-output-permission-denied = Not allowed to use the audio output device
err-output-resource-exhausted = Not enough system resources to open the audio output
err-output-stream-invalidated = The audio output stopped working and must be opened again
err-output-unsupported-config = The audio output device does not support this setting
err-output-unsupported-operation = The audio output device does not support this operation
err-mixer-queue-full = The mixer queue is full
err-mixer-too-many-sounds = Too many songs playing at once
err-mixer-not-playing = That song is no longer playing
err-mixer-sample-rate-mismatch = The output EQ settings were made for a different sample rate than the mixer's
err-mixer-no-such-bus = No such bus (the bus number must be below the number of buses)
err-mixer-not-lookahead = This song was started without lookahead, so its lookahead cannot be changed
err-mixer-no-such-out = This song has no output (`#out`) with that name
