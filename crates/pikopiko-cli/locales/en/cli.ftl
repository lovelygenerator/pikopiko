# Command line tool (pikopiko) strings. Keep the keys of every language the same
# (ftl-check checks them on every build).
# The help and the usage errors come from clap through lingokit: commands are `cli-<command>-about`,
# arguments `cli-<command>-arg-<id>` or `cli-arg-<id>`, clap errors `cli-error-<kind>`.

## Help

cli-about = parse MML and play chiptunes
cli-check-about = Check the grammar and print diagnostics
cli-info-about = Print the track count, duration, note range and more
cli-render-about =
    Write a WAV file (16-bit stereo, 44100 Hz by default).
    --loops also writes N passes back to the loop point
cli-build-about =
    Convert to the event binary (for the no_std runtime) and print the size breakdown.
    If it exceeds --max-size, the file is still written and the exit code is 1
cli-spec-about = Print the MML grammar specification (for generative AI)
cli-synths-about = List the synths with their tones, parameters and options
cli-library-about = List the tones of the built-in tone libraries (#include "@va/bass")
cli-library-arg-library = Only this library (@va, @va/bass)
cli-library-arg-instrument = Only the tones of this instrument (piano, violin, ...), to compare its variations
cli-dx7-about =
    Convert a Yamaha DX7 patch (SysEx) to a va @15 tone (MML macro lines).
    The conversion is approximate; measure the loudness with `pikopiko tone` and fix %gain
cli-dx7-arg-file = DX7 file (a 32-voice bank .syx, a single-voice dump, or a packed voice; standard input is not supported)
cli-dx7-arg-voice = Only this voice (1-based; a bank has 32)
cli-dx7-arg-list = Only list the voice names
cli-dx7-arg-name = Macro name for the converted voice (needs --voice, or a single-voice file)
cli-dx7-list-line = { $n }: { $name } (algorithm { $algorithm })
cli-err-dx7-voice = --voice must be an integer from 1 to { $max }
cli-err-dx7-name-needs-voice = --name needs --voice (or a file with a single voice)
cli-err-dx7-no-va = this build has no va synth, so DX7 patches cannot be converted
cli-tone-about =
    Play one timbre with the audition phrase of its category and measure it (loudness, attack, tail, bands and more).
    Prints the items outside the targets and the %gain factor that reaches the target loudness
cli-play-about =
    Play it now. --track plays only that track, --from sets the start position,
    --buffer sets the output buffer size (smaller means less latency)

cli-arg-lang = Display language (en / ja). Takes precedence over PIKOPIKO_LANG
cli-arg-file = MML file (- for standard input)
cli-arg-dialect =
    Default dialect (pikopiko / classic / classic-reversed).
    A #dialect at the top of the song takes precedence
cli-arg-json = Print JSON
cli-arg-output = Output file
cli-check-arg-peak = Also render the song and warn about sections that clip or are about to clip (W0124)
cli-render-arg-rate = Sample rate (8000 to 192000, default 44100)
cli-render-arg-loops = Also write N passes back to the loop point (1 to 1000)
cli-render-arg-eq = Output EQ applied before writing (famicom, small-speaker, subsonic, lowcut:150, peak:2500:-4, ... joined with ,)
cli-build-arg-max_size = Size budget in bytes (e.g. 4096, 16k = 16384)
cli-play-arg-track = Play only this track
cli-play-arg-from = Start position (90, 1:30, 1:30.5, ...)
cli-play-arg-looping = Loop forever (Ctrl-C to stop)
cli-play-arg-loops = Loop N times (1 to 1000)
cli-play-arg-buffer = Output buffer size in frames (16 to 16384)

cli-tone-arg-category = Timbre category (lead, pluck, pad, chord, bell, keys, vocal, strings, guitar, bass, kick, snare, hat, crash, tom, fx, perc, brass, wind)
cli-tone-arg-file = File with the timbre (the last line is @n %... or a macro line $name = ...; definitions such as @env and #include lines can come before it; a tone of the tone library only needs $name; - for standard input)
cli-tone-arg-synth = Synth to play it with (default va)
cli-tone-arg-output = Also write the audition as a WAV file (MP3 if the name ends in .mp3)
cli-tone-arg-alias = Also measure aliasing (plays the audition again at 4 times the rate, so it is slower)
cli-tone-arg-track = Track to play the audition on (A, B, ...; default A, or the track of a library tone such as track D for noise drums)
cli-tone-arg-octave = Octaves to shift the audition phrase by (-4 to 4; default 0, or the value of a library tone). The harmonic measure follows the shift
cli-tone-arg-reference = Reference sound (WAV: 16/24-bit PCM or 32-bit float) to compare with. Without a timbre file, only the reference is measured
cli-tone-arg-ref_from = Start of the part of the reference to use (seconds from the head of the file; default the head)
cli-tone-arg-ref_to = End of the part of the reference to use (seconds from the head of the file; default the end)
cli-tone-arg-ref_release = Where the note is released in the reference (seconds from the head of the file; default the end of the part)
cli-tone-arg-ref_note = Fundamental of the reference as a note name (c5, f+4, b-3; o4 a = 440 Hz). Without it, harm is not compared
cli-after-help =
    Use - as <FILE> to read from standard input.
    Language: --lang, then PIKOPIKO_LANG (en / ja), LC_ALL, LC_MESSAGES, LANG, otherwise the OS setting.
    Exit codes: 0 success / 1 the MML has errors / 2 usage or I/O error

## Usage and I/O errors

cli-err-unknown-dialect = unknown dialect { $name } (available: { $names })
cli-err-bad-time = cannot read the --from time { $value } (e.g. 90, 1:30, 1:30.5)
cli-err-loops-range = --loops must be an integer from 1 to 1000
cli-err-bad-size = cannot read the --max-size value { $value } (e.g. 4096, 16k)
cli-err-buffer-range = --buffer must be an integer from 16 to 16384 (frames)
cli-err-rate-range = --rate must be an integer from 8000 to 192000
cli-err-eq-item = --eq cannot read "{ $item }" (names: { $names }; bands: lowcut1:HZ, highcut1:HZ, lowcut:HZ[:Q], highcut:HZ[:Q], lowshelf:HZ:DB, highshelf:HZ:DB, peak:HZ:DB[:Q])
cli-err-eq-too-many = --eq allows up to { $max } bands
cli-err-unknown-library = There is no tone library { $name } ({ $names })
cli-err-unknown-instrument = There are no tones for the instrument { $name } ({ $names })
cli-err-read-stdin = cannot read standard input: { $error }
cli-err-read-file = cannot read { $path }: { $error }
cli-err-write-file = cannot write { $path }: { $error }
cli-err-no-track = there is no track { $name } (tracks: { $names })
cli-err-from-too-late = --from { $secs } s is past the end of the song ({ $length } s)
cli-err-no-audio = this pikopiko was built without the audio feature, so play is not available
cli-err-audio = audio output error: { $error }
cli-err-encode = cannot convert to the event binary: { $error }
cli-err-json = cannot write JSON
cli-err-mp3-unavailable = cannot write { $path }: this build has no MP3 support (the mp3 feature)
cli-err-mp3-failed = cannot write { $path }: the MP3 encoder rejected the sound
cli-err-unknown-category = There is no timbre category { $name } ({ $names })

## check

cli-diag-suggestion = suggestion
cli-check-ok = ok: no errors ({ $warnings ->
    [one] 1 warning
   *[other] { $warnings } warnings
})
cli-check-failed = { $errors ->
    [one] 1 error
   *[other] { $errors } errors
}, { $warnings ->
    [one] 1 warning
   *[other] { $warnings } warnings
}

## info

cli-info-title = Title
cli-info-composer = Composer
cli-info-artist = Artist
cli-info-copyright = Copyright
cli-info-comment = Comment
cli-info-duration = Duration: { $secs } s ({ $ticks } ticks, ppq { $ppq })
cli-info-tempo = Tempo: { $tempos }
cli-info-key = Key (estimated): { $name } (confidence { $confidence })
cli-info-synth = Synth: { $synth }
cli-info-tracks = Tracks: { $count }
cli-info-notes = notes
cli-info-range = range
cli-info-range-value = { $low }–{ $high }
cli-info-tones = tones
cli-info-envelopes = envelopes

## synths

cli-synths-aliases = Aliases: { $aliases }
cli-synths-summary = Tracks: up to { $tracks } / polyphony (notes in one chord per track): { $polyphony } / default tone: @{ $tone }
cli-synths-scope-track = per track
cli-synths-scope-synth = whole synth
cli-synths-param = %{ $name }={ $min }–{ $max } (default { $default }, { $scope }): { $description }
cli-synths-option = #synth { $synth } { $name }=<{ $values }> (default { $default }): { $description }
cli-synths-presets = Presets (put the line below at the top of the song and call it with $name in a track):
cli-synths-knobs = Broad knobs (steps -5 to +5. The line below is the change per step. Usable with the MCP tool edit_timbre):

## render, build, play

cli-render-done = wrote { $path } ({ $secs } s, { $rate } Hz)
cli-build-done = wrote { $path }: { $total } bytes (header { $header }{ $envelopes }, tracks { $tracks }; { $uncompressed } bytes without back references)
cli-build-envelopes = , of which envelope table { $bytes }
cli-build-over = size is over the budget: { $total } bytes (budget { $max } bytes, { $over } bytes over)
cli-play-status = playing: { $secs } s, { $rate } Hz, synth { $synth }{ $mode }{ $buffer }
cli-play-loops = , looping { $count ->
    [one] once
   *[other] { $count } times
}
cli-play-loop-forever = , looping (Ctrl-C to stop)
cli-play-buffer = , buffer { $frames } frames

## tone

cli-tone-header = Timbre measurement (category { $category }, synth { $synth })
cli-tone-ok = Within the targets
cli-tone-out = Outside the target: { $metric } = { $value } (target { $range })
cli-tone-gain = { $db } dB to the target loudness (%gain={ $gain }: the current %gain multiplied by { $factor })
cli-tone-gain-none = This synth has no %gain (the song sets the loudness with v). Loudness, peak and band shares are not compared with the targets
cli-tone-layer-gain = Layer { $layer }: %gain={ $gain } (the %gain of the layer multiplied by the same factor)
cli-tone-similar = Close timbre: { $name } (distance { $distance })
cli-tone-too-close = Too close: { $name } (distance { $distance }; move further away to make a different timbre)
cli-tone-wrote = Wrote the audition to { $path }
cli-tone-reference-header = Reference: { $path }
cli-tone-col-ours = ours
cli-tone-col-reference = reference
cli-tone-col-diff = diff
cli-tone-distance = Distance to the reference: { $distance } (loudness { $gain } dB; fix that with %gain)
cli-tone-top-diffs = Largest differences (difference, size; about 1 is clearly different):
cli-tone-bands-diff = Band difference in dB (ours - reference; - means ours has less):
cli-err-tone-nothing = give a timbre file, --ref, or both
cli-err-ref-seconds = cannot read the reference time { $value } (seconds, e.g. 1.5 or 0:01.5)
cli-err-tone-track = cannot use { $value } as a track (one letter, A to Z)
cli-err-tone-octave = cannot use { $value } as an octave shift (a whole number from -4 to 4)
cli-err-ref-not-wav = { $path } is not a WAV file (convert it to WAV first)
cli-err-ref-truncated = { $path } is cut short (a chunk runs past the end of the file)
cli-err-ref-unsupported = { $path } uses a WAV encoding that cannot be read (format { $format }, { $bits } bits; use 16/24-bit PCM or 32-bit float)
cli-err-ref-note = cannot read the note name { $note } (e.g. c5, f+4, b-3)
cli-err-ref-range = the part of the reference is empty or outside the file (check --ref-from, --ref-to and --ref-release)
cli-render-arg-fade = Fade out the last SECS seconds with a cosine curve (0.1 to 60)
cli-render-arg-lufs = Gain the whole render to a target integrated loudness in LUFS (-40 to -5). It is a gain, not a limiter: the peak stays under -1 dBFS, so a quiet-peaked song may stop short of the target
cli-err-lufs-range = --lufs must be a number from -40 to -5
cli-render-lufs-done = Loudness { $measured } LUFS -> { $target } LUFS (gain { $gain } dB)
cli-render-lufs-limited = The peak would pass -1 dBFS, so the gain was stopped short of the target (use a limiter in the song to get louder)
cli-render-lufs-silent = Nothing to measure: the render is silent, so --lufs was skipped
cli-render-arg-stems = Also write one WAV per track into DIR (<name>_<track>.wav, through the same master processing, so the stems do not add up to the full mix)
cli-err-fade-range = --fade must be a number of seconds from 0.1 to 60
cli-render-stem-done = wrote track { $track } to { $path }
cli-play-arg-watch = Reload when the file (or an included file) changes, keeping the position (Ctrl-C to stop)
cli-play-arg-watch_interval = How often to check the files with --watch, in milliseconds (50 to 5000, default 250)
cli-play-arg-device = Output device: its name, part of its name, or its id (see --list-devices). Default: the default device
cli-play-arg-rate = Sample rate of the sound in Hz (8000 to 192000; default: the device's)
cli-play-arg-list_devices = List the audio output devices and exit (no FILE needed)
cli-err-no-device = there is no output device { $name } (devices: { $names })
cli-err-device-ambiguous = more than one output device matches { $name } ({ $names }); give the full name or the id
cli-devices-none = no audio output device found
cli-devices-detail = ({ $rate } Hz, { $channels } ch)
cli-devices-id = id: { $id }
cli-err-watch-interval-range = --watch-interval must be an integer from 50 to 5000 (milliseconds)
cli-err-watch-stdin = --watch needs a file (it cannot watch standard input)
cli-watch-start = watching { $count } file(s): { $secs } s. Save the file to reload
cli-watch-reloaded = reloaded: { $secs } s
cli-watch-kept = keeping the previous version playing
cli-fmt-about = Tidy whitespace and wrap long lines (the song's output never changes)
cli-fmt-arg-write = Overwrite the file instead of printing
cli-fmt-arg-check = Exit with 1 if the file needs formatting (prints nothing)
cli-fmt-arg-width = Wrap track lines longer than this many characters (0 = never; default 100)
cli-err-fmt-width-range = --width must be an integer from 0 to 1000
cli-err-fmt-stdin-write = --write needs a file (it cannot overwrite standard input)
cli-fmt-needed = { $path } needs formatting
cli-fmt-written = formatted { $path }
cli-fmt-unchanged = { $path } is already formatted
cli-build-arg-inline = Also print the binary as text: hex, base64 or rust (a `pub static SONG: [u8; N]`)
cli-err-bad-inline = --inline must be one of: { $names } (got `{ $value }`)
cli-fmt-arg-normalize = Rewrite the abbreviations mp / ep / en (and mpof / epof / enof) in the @ form (@vib, @detune, @arp)

cli-transpose-about = Transpose the notes of a song by semitones (all tracks, or the ones you pick)
cli-transpose-arg-by = Semitones to move the notes (-48 to 48; negative is down)
cli-transpose-arg-tracks = Transpose only these tracks (comma-separated, e.g. A,B); macro definitions stay as they are
cli-transpose-arg-write = Overwrite the file instead of printing
cli-err-transpose-by-range = --by must be an integer from -48 to 48
cli-err-transpose-no-tracks = --tracks needs at least one track name (e.g. --tracks A,B)
cli-transpose-skipped-macro = { $path }:{ $line }:{ $col }: warning: this macro call was not transposed (its notes are in the macro definition, which other tracks may share)
cli-transpose-written = transposed { $notes } note(s) in { $path }
cli-transpose-unchanged = { $path } is unchanged
cli-render-arg-report = Print per-section loudness, band and width numbers of the rendered song (sections start at @mark, or every 8 bars), and a per-track table when there are several tracks
cli-render-arg-json = With --report, print JSON
cli-render-report-header = Section        Bar    Start   Loud dB   Peak dB   Low  High  Width
cli-render-report-total = total
cli-render-report-tracks-header = Track           RMS dB  Loud dB  Peak dB   Low  High  Width
cli-render-report-loud-jump = Section { $section }: changes by { $value } dB from the previous section (a jump of 6 dB or more)
cli-render-report-near-clipping = Section { $section }: the peak is { $value } dB, close to clipping
cli-render-report-low-heavy = Section { $section }: { $value } of the power is below 250 Hz (low-heavy)
cli-render-mix-summary = Mix: loudness { $lufs } LUFS, true peak { $peak } dBTP, width { $side } dB (side / mid), loudness range between sections { $contrast } dB
cli-render-mix-true-peak-over = The true peak is { $value } dBTP: it can clip on streaming services or when converted to MP3 (aim for -1 dBTP or less)
cli-render-mix-narrow = The stereo width is only { $value } dB (half of commercial hits are between -11 and -6 dB)
cli-render-mix-flat-sections = The sections differ by only { $value } dB in loudness, so changes of scene are hard to feel (aim for 4 dB or more)
cli-render-mix-lingering-tone = A thin tone at { $target } rings for { $value } seconds without a break (if no track plays it, a reverb tail or an oscillation is left over)
cli-render-mix-flat-velocity = Track { $target }: all { $value } notes have the same velocity
cli-render-mix-repeated-bars = Track { $target }: the same bar repeats { $value } times in a row
cli-render-arg-vgm_gzip = Compress a .vgm output with gzip (a .vgz name does this by itself)
cli-render-vgm-done = wrote VGM { $path } ({ $bytes } bytes)
cli-err-vgm = cannot write VGM: { $error }
cli-err-vgm-disabled = this build has no VGM output (build with the `vgm` feature)
cli-arg-tones = Folder of your own tone library (read as #include "@name/kind"; repeatable; also PIKOPIKO_TONES)
cli-err-tones-read = cannot read the tone library file { $path }: { $error }
cli-err-tones-toml = { $path } is not valid TOML
cli-err-tones-field = { $path }: the item `{ $field }` is missing or has the wrong type
cli-err-tones-name = { $path }: `{ $name }` is not a valid name (lowercase letters, digits and `_` only)
cli-warn-tones-clash = warning: the tone library `{ $name }` has the same name as a built-in one, so the built-in one is read (rename yours)
cli-library-user-header = your tone libraries:
cli-library-arg-check = Check your own tone library folder (names, errors, descriptions, targets, closeness)
cli-check-level-error = error
cli-check-level-warning = warning
cli-check-clash = the name is the same as a built-in tone library, so the built-in one is read (rename it)
cli-check-no-description = no description for the current language (add one to pikopiko-tones.toml)
cli-check-no-synth = the target synth `{ $synth }` does not exist (synths: { $names })
cli-check-unknown-kind = the kind has no audition phrase, so its tones are not measured (kinds: { $names })
cli-check-dup-tone = the tone name is defined more than once in this library
cli-check-compile = cannot compile: { $error }
cli-check-gain = the loudness is off the target by { $db } dB (set %gain to { $gain })
cli-check-too-close = too close to the existing tone `{ $name }` (distance { $distance }); change it more or drop it
cli-check-summary = { $tones } tone(s) checked: { $errors } error(s), { $warnings } warning(s)
cli-arg-synth_def = Definition file of derived synths (TOML; repeatable; also PIKOPIKO_SYNTHS). Narrows the channels, tones and parameter ranges of a built-in synth under a new name
cli-err-synthdef-read = cannot read the synth definition file { $path }: { $error }
cli-err-synthdef-toml = { $path } is not valid TOML
cli-err-synthdef-field = { $path }: the item `{ $field }` is missing or has the wrong type
cli-err-synthdef-derive = { $path } (`{ $name }`): { $error }
