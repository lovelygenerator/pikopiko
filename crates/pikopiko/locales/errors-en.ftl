# Error messages of pikopiko, by key (`err-…`). Built into a static table by build.rs
# (pikopiko-textgen); `Display` prints this English text. Keep the keys the same in every language.

## Sound-effect registration (Player)
err-player-sfx-synth-mismatch = The sound effect's synth differs from the BGM's
err-player-sfx-encode = The sound effect cannot be converted to the event binary
err-player-sfx-bad-tracks = The sound effect has no tracks or too many (up to 4)
err-player-sfx-full = Too many sound effects registered
err-player-sfx-unknown = The sound effect is not registered
err-player-sfx-bad-channels = The sound-effect channel assignment is invalid
err-player-sfx-busy = A higher-priority sound effect is using the channel

## Converting to the event binary
err-encode-no-tracks = A song with no tracks cannot be converted to the binary
err-encode-too-many-tracks = There are { $count } tracks (up to { $max })
err-encode-too-long = The song is too long to convert to the binary
err-vgm-synth = VGM can only be written for songs that use a register-based synth (ay-3-8912 or ym2149), not `{ $synth }`
err-vgm-too-long = The song is too long for VGM (about 1 hour at most)
err-encode-too-many-duties = There are { $count } tone envelopes (`@duty`) (up to { $max })
err-encode-shot = Shots (`!name`) cannot be converted to the binary (shots are played only by the PC `Player`)
err-encode-synth-name = Synth name `{ $name }` cannot be stored in the binary (1 to 64 bytes)
err-encode-synth-bus = Buses and outputs (`#bus`, `#out`) in a song that combines synths cannot be stored in the binary (they only play on PC)
err-encode-too-many-fm-patches = Too many FM tones (`@fm`) for the binary: { $count } (up to { $max })
err-encode-pcm-bank-too-large = The recording table (`#sample` of `pcm`) is too big for the binary: { $count } bytes (up to { $max }; lower `rate=` or shorten the recordings)
err-encode-chord = Chords (`'c e g'`) cannot be converted to the binary (the event binary has no chord instruction)
err-encode-too-many-envelopes = There are { $count } volume envelopes (up to { $max })
err-encode-too-many-vibratos = There are { $count } vibratos (up to { $max })
err-encode-too-many-detunes = There are { $count } detunes (up to { $max })
err-encode-too-many-arps = There are { $count } arpeggios (up to { $max })
err-encode-too-many-markers = There are { $count } markers (up to { $max })
err-encode-too-many-waves = There are { $count } waves (up to { $max })
err-voice-out-of-range = voice: `{ $name }` is out of range
err-voice-unknown-key = voice: unknown parameter `{ $text }`
err-voice-bad-value = voice: cannot read `{ $text }` (write `name=number`)
err-voice-bad-syllable = voice: cannot read syllable `{ $text }` (write `ka:60:0.5`)
err-voice-empty = voice: no syllables to sing
err-voice-sample-rate = voice: sample rate { $rate } is too low
err-vocoder-out-of-range = vocoder: `{ $name }` is out of range
err-derive-bad-name = `{ $name }` is not a valid synth name (starts with a lowercase letter; lowercase letters, digits, `-` and `_`)
err-derive-name-taken = the synth name `{ $name }` is already used
err-derive-unknown-base = there is no base synth `{ $base }` (only built-in synths can be a base)
err-derive-bad-channels = { $value } channels is out of range (1 to { $max })
err-derive-unknown-tone = the base synth has no tone { $tone }
err-derive-unknown-param = the base synth has no parameter `{ $param }`
err-derive-bad-param-range = the range of `{ $param }` is outside the base synth's range (or min <= default <= max does not hold)
err-derive-too-late = synths cannot be registered after the synth list is in use
err-note-edit-invalid = The text has errors ({ $count })
err-note-edit-not-found = There is no note at that position
err-note-edit-in-loop = The note is inside a repeat (changing it changes every pass)
err-note-edit-in-macro = The note is inside a macro definition (changing it changes every call)
err-note-edit-included = The note is in an included file
err-note-edit-grouped = The note is part of a chord, portamento or roll
err-note-edit-tied = The note is tied with & or extended with ^
err-note-edit-no-rest = There is no rest long enough where the note would go
err-note-edit-bad-length = That length cannot be written as a note length or in ticks
err-note-edit-out-of-range = The pitch is outside the writable range (octaves 0 to 9)
err-note-edit-unresolved = The time cannot be tied to a written position, or the edit would move other notes
