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
err-encode-chord = Chords (`'c e g'`) cannot be converted to the binary (the event binary has no chord instruction)
err-encode-too-many-envelopes = There are { $count } volume envelopes (up to { $max })
err-encode-too-many-vibratos = There are { $count } vibratos (up to { $max })
err-encode-too-many-detunes = There are { $count } detunes (up to { $max })
err-encode-too-many-arps = There are { $count } arpeggios (up to { $max })
err-encode-too-many-markers = There are { $count } markers (up to { $max })
err-encode-too-many-waves = There are { $count } waves (up to { $max })
