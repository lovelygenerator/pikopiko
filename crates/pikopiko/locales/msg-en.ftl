# Diagnostic messages of pikopiko, by key: `diag-<code>-<name>` (the message templates, made with
# `msg!`) and `term-<name>` (words used inside messages). Built into a static table by build.rs
# (pikopiko-textgen). Keep the keys and the variables the same in every language.
# Variables are the same as in the Japanese template; a translation may leave some out.

diag-E0101-char = Unsupported character `{ $char }`
diag-E0101-comma = `,` is used only in accelerando / ritardando (`t140,2`)
diag-E0101-unknown-at-command = Unknown `@` command `@{ $word }` (available: `@env` `@vib` `@detune` `@arp`)
diag-E0102-uppercase = Write commands in lowercase (uppercase letters are only for track names at the start of a line): `{ $char }`
diag-E0103-too-large = Number too large
diag-E0104-sharp = Write sharps with `+` (`#` is not allowed)
diag-E0201-no-track = No track name (`A`–`Z`) at the start of the line
diag-E0202-after = A value for the { $what } is required right after `{ $cmd }` (no space)
diag-E0202-after-sign = A value for the { $what } is required right after the sign of `{ $cmd }` (no space)
diag-E0202-gate-cut = A tick count to cut is required right after `q%` (whole note = 1920)
diag-E0202-length = A length is required right after `l` (no space)
diag-E0202-param-ramp = A length over which to change the value is required right after `,` (e.g. `%cutoff=100,2`; no space)
diag-E0202-tempo-decimal = A digit is required right after the decimal point of the tempo (e.g. `t128.5`; no space)
diag-E0202-tempo-ramp = A length over which to change the tempo is required right after `,` (e.g. `t140,2`; no space)
diag-E0203-missing = A loop count is required right after `]`
diag-E0204-no-note = No note or rest before `^`
diag-E0205-outside = `|` can be used only inside a loop `[ ... ]`
diag-E0206-twice = Only one `|` per loop
diag-E0207-unclosed = `[` is not closed
diag-E0208-unopened = `]` without a matching `[`
diag-E0209-macro-name-missing = No macro name after `$` (letters, digits and `_` are allowed)
diag-E0210-after-chord = `&` cannot follow a chord (extend it with `^`)
diag-E0210-after-portamento = `&` cannot follow a portamento `{"{"} {"}"}` (extend it with `^`)
diag-E0210-before-chord = `&` cannot come before a chord (a chord that follows the previous note with no gap is joined smoothly by the synth)
diag-E0210-no-note-after = No note after `&`
diag-E0210-no-note-after-tie = No note after `&` (`&` joins a note to a note)
diag-E0210-no-note-before = No note before `&` (`&` joins a note to a note)
diag-E0212-stray = `{ $cmd }` is not attached to any command (no space between it and the command)
diag-E0212-transpose-plus = Positive values of transpose `k` take no `+` (write `k3`; `+` is for relative volume `v+2`)
diag-E0213-twice = Only one accidental per note
diag-E0214-space = A space is required after the track name (write commands in lowercase)
diag-E0215-unknown = Unknown directive `#{ $name }` (available: { $names })
diag-E0215-renamed = The directive `#{ $name }` was renamed to `#{ $new }`
diag-E0216-missing = A dialect name is required after `#dialect` ({ $names })
diag-E0216-unknown = Unknown dialect `{ $name }` (available: { $names })
diag-E0217-sample-position = `#sample` must come before track lines, macro lines and definition lines
diag-E0217-include-position = `#include` must come before track lines, macro lines and definition lines
diag-E0217-position = `#{ $name }` must come before track lines and macro lines
diag-E0218-synth = `#synth` can be written only once
diag-E0218-dialect = `#dialect` can be written only once (already set on line { $line })
diag-E0218-frame = `#frame` can be written only once (already set on line { $line })
diag-E0218-meter = `#meter` can be written only once (already set on line { $line })
diag-E0218-swing = `#swing` can be written only once (already on line { $line })
diag-E0218-twice = `#{ $key }` can be written only once (already set on line { $line })
diag-E0219-param-syntax = Write parameters as `%name=number` (no spaces, lowercase name)
diag-E0220-env-name-missing = No envelope name after `@env` (letters, digits and `_` are allowed)
diag-E0220-tilde-name-missing = No envelope name after `~` (letters, digits and `_` are allowed)
diag-E0221-env-at-line-start = `@env` at the start of a line is an envelope definition: write `@env name = value …` (to use it in a track, write `A @env name c`)
diag-E0221-loop-after-release = `*` (repeat) must come before `/` (release)
diag-E0221-loop-empty = At least one value to repeat is required after `*` (up to `/` or the end of the line)
diag-E0221-loop-twice = Only one `*` per envelope
diag-E0221-no-hold-values = An envelope needs at least one value for while the note sounds
diag-E0221-release-empty = At least one release value is required after `/`
diag-E0221-release-twice = Only one `/` per envelope
diag-E0221-tilde-at-line-start = `~` at the start of a line is an envelope definition: write `~name = value …` (to use it in a track, write `A ~name c`)
diag-E0221-too-many = A song can use at most { $max } envelopes
diag-E0221-unreadable = Cannot read `{ $word }` (a step is `value` or `value:frames`; `*` and `/` are also allowed; separate them with spaces)
diag-E0222-tilde-removed = `~name` was removed. Write `@env name`
diag-E0223-at-line-start = `{ $cmd }` at the start of a line is a definition: write `{ $cmd } name = …` (to use it in a track, write `A { $cmd } name c`)
diag-E0223-loop-after-release = `*` (repeat) must come before `/` (release)
diag-E0223-loop-empty = At least one value to repeat is required after `*` (up to `/` or the end of the line)
diag-E0223-loop-twice = Only one `*` per { $label }
diag-E0223-name-missing = No name after `{ $cmd }` (letters, digits and `_` are allowed)
diag-E0223-no-hold-values = A { $label } needs at least one value for while the note sounds
diag-E0223-release-empty = At least one release value is required after `/`
diag-E0223-release-twice = Only one `/` per { $label }
diag-E0223-too-many = A song can use at most { $max } { $what } definitions
diag-E0223-unreadable = Cannot read `{ $word }` (a step is `{ $value_name }` or `{ $value_name }:frames`; `*` and `/` are also allowed; separate them with spaces)
diag-E0223-vib-count = Write vibrato as `@vib name = delay speed depth` with three numbers (delay in frames, speed in 0.1 Hz, depth in cents)
diag-E0223-vib-not-number = Cannot read `{ $word }` (write the { $label } as a number)
diag-E0223-wave-count = A waveform is `@wave name = v0 v1 … v31`: exactly { $need } numbers are needed (found { $count })
diag-E0223-wave-not-number = Cannot read `{ $word }` (write each waveform value as an integer from -128 to 127)
diag-E0224-reserved = `off` is reserved for clearing and cannot be used in a definition
diag-E0225-count = Write portamento with two notes ({ $count } found). Example: `{"{"}c e{"}"}4`
diag-E0225-count-tuplet = Write portamento `{"{"} {"}"}` with two notes ({ $count } found). For a tuplet, use lengths instead of `{"{"} {"}"}` (for this length: `{ $example }`)
diag-E0225-count-tuplet-any = Write portamento `{"{"} {"}"}` with two notes ({ $count } found). For a tuplet, use lengths instead of `{"{"} {"}"}` (MCK / ppmck `{"{"}ccc{"}"}4` is `c12 c12 c12` in pikopiko)
diag-E0225-length-inside = Notes inside a portamento cannot have lengths (write the length after `{"}"}`)
diag-E0225-not-allowed = `{ $cmd }` cannot be written inside a portamento (only notes and `>` `<`)
diag-E0225-octave-position = `>` `<` inside a portamento go between the two notes (`{"{"}c >c{"}"}4`)
diag-E0225-unclosed = `{"{"}` is not closed (write portamento as `{"{"}c e{"}"}4`; only notes and `>` `<` are allowed inside)
diag-E0225-unopened = `{"}"}` without a matching `{"{"}`
diag-E0226-length-inside = Notes inside a chord cannot have lengths (write the length after the closing `'`)
diag-E0226-not-allowed = `{ $cmd }` cannot be written inside a chord (only notes and `>` `<`)
diag-E0226-too-few = Write a chord with two or more notes ({ $count } found). For one note, write a note. Example: `'c e g'4`
diag-E0226-too-many = A chord can have at most { $max } notes ({ $count } found). Use separate tracks
diag-E0226-unclosed = `'` is not closed (write a chord as `'c e g'4` and close it with `'` on the same line)
diag-E0227-backtick = Enclose chords in single quotes (`'c e g'4`). Backquotes are not allowed
diag-E0228-sample = `#sample` needs a slot, a path in `"` and optionally the root key (MIDI note number 0-127), like `#sample 0 "kick.wav" 60`
diag-E0228-swing = The value of `#swing` and `@swing` is `unit percent` (unit 8 or 16; percent is the share of the pair taken by the first note, 50-75; 50 means straight). Example: `#swing 8 62`
diag-E0228-sample-slot = The slot of `#sample` is 0 to { $max }
diag-E0228-frame = The value of `#frame` is 50 or 60 (frames per second)
diag-E0228-include-path = A path in `"` is required after `#include`
diag-E0228-meter = The value of `#meter` is `beats/unit` (beats 1–32, unit 1, 2, 4, 8, 16 or 32)
diag-E0228-value-missing = A value is required after `#{ $key }` (the value runs to the end of the line)
diag-E0229-name-missing = A marker name is required after `@mark` (starts with a lowercase letter; lowercase letters, digits and `_` are allowed)
diag-E0230-name-missing = A shot name is required after `@shot` (starts with a lowercase letter; lowercase letters, digits and `_` are allowed)
diag-E0230-eq-missing = The definition of shot `{ $name }` has no `=` (`@shot { $name } = synth MML`)
diag-E0230-synth-missing = A synth name is required after `=` in shot `{ $name }` (`@shot { $name } = va @11 o1 g4`)
diag-E0230-trigger-name = A shot name is required after `!` (`!kick`)
diag-E0230-in-shot = A shot `!{ $name }` cannot be played inside the body of a shot
diag-E0230-volume = The shot volume `!{ $name },{ $value }` must be 0 to 15
diag-E0231-number = The bar number `{ $value }` after `@bar` is not valid (bars count from 1; without a number it means "the start of some bar")
diag-E0301-envelope-value = Envelope value { $value } is out of range (0–15)
diag-E0301-frames = Frame count { $frames } is out of range (1–255)
diag-E0301-gate-cut = Value { $value } of `q%` is out of range (0–{ $whole }; whole note = { $whole })
diag-E0301-loop-count = Loop count { $value } is out of range (1–255)
diag-E0301-param = Value { $value } of `%{ $name }` is out of range ({ $min }–{ $max })
diag-E0301-relative-volume = Volume change { $value } is out of range (1–15)
diag-E0301-steps = The { $label } value { $value } is out of range (-{ $max }–{ $max } { $unit })
diag-E0301-tempo-decimals = Tempo decimals go up to two places (e.g. `t128.25`)
diag-E0301-tempo-range = Tempo is 1–999.99
diag-E0301-tick-too-large = Tick length { $value } is too large (up to { $max }; whole note = 1920)
diag-E0301-transpose = Value { $sign }{ $value } of transpose `k` is out of range (-24–24 semitones)
diag-E0301-value = Value { $value } of `{ $cmd }` is out of range ({ $min }–{ $max })
diag-E0301-vib = Vibrato { $label } { $value } is out of range ({ $min }–{ $max })
diag-E0301-wave = Waveform value { $value } is out of range ({ $min }–{ $max })
diag-E0302-default-dots = Dots ({ $dots }) on the default length of { $ticks } ticks are too fine to express (whole note = 1920)
diag-E0302-dots = Dots ({ $dots }) on a 1/{ $value } note are too fine to express
diag-E0302-length = Length { $value } cannot be used (it must be at most { $max } and divide { $whole }: 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64 and so on; septuplets are 28, nonuplets 36)
diag-E0302-tick-dot = A length in ticks (`%`) cannot have dots (write the length as a tick count)
diag-E0302-tick-missing = A tick count is required right after `%` (e.g. `c%120` is a sixteenth note; no space)
diag-E0302-tick-zero = A length in ticks must be at least 1 (whole note = 1920, quarter note = 480)
diag-E0304-range = Pitch is out of range (MIDI note number { $key }; 0–127 allowed)
diag-E0305-range = Octave goes out of range ({ $octave }; 0–9 allowed)
diag-E0401-undefined = Macro `${ $name }` is not defined
diag-E0402-recursive = Macro `${ $name }` calls itself
diag-E0403-duplicate = Macro `${ $name }` is already defined
diag-E0404-too-long = The song is too long after expansion (up to { $events } events and { $steps } processing steps)
diag-E0405-in-loop = The loop point `*` cannot be inside a repeat `[ ... ]`
diag-E0405-twice = Only one loop point `*` per track (there is one on line { $line } too, or a macro expanded it twice or more)
diag-E0406-mismatch = Loop points are at different positions in different tracks (the `*` on line { $line } is at tick { $first }, this one at tick { $here }; whole note = 1920)
diag-E0407-undefined = Envelope `@env { $name }` is not defined (define it with `@env { $name } = 15 12 9 …` at the start of a line)
diag-E0408-duplicate = Envelope `~{ $name }` is already defined (line { $line })
diag-E0409-undefined = `{ $cmd } { $name }` is not defined (define it with `{ $example }` at the start of a line; clear it with `{ $cmd } off`)
diag-E0410-duplicate = `{ $cmd } { $name }` is already defined (line { $line })
diag-E0411-across = An accelerando / ritardando (`ttarget,length`) crosses the loop point `*`. End it before the loop point or start it at the loop point
diag-E0412-across = A parameter change (`%name=value,length`) crosses the loop point `*`. End it before the loop point or start it at the loop point
diag-E0413-duplicate = Marker `{ $name }` is already placed in this track on line { $line } (a track can have each name only once; to line up sections, write the same name at the same position in the other tracks)
diag-E0414-in-loop = Marker `@mark { $name }` cannot be inside a loop `[ ]` or a macro (its position would not be unique)
diag-E0415-undefined = Shot `{ $name }` is not defined (define it with `@shot { $name } = synth MML`)
diag-E0416-duplicate = Shot `{ $name }` is already defined on line { $line }
diag-E0417-too-long = Shot `{ $name }` is too long: { $secs } s (up to { $max } s)
diag-E0418-misaligned = Marker `{ $name }` is at different positions in different tracks: track { $track } has it at bar { $at_bar }, beat { $at_beat }{ $at_extra }, and track { $other } on line { $line } at bar { $other_bar }, beat { $other_beat }{ $other_extra } (they differ by `{ $rest }`; markers with the same name must be at the same position in every track)
diag-E0501-missing = A synth name is required after `#synth`
diag-E0501-unknown = Unknown synth `{ $name }` (available: { $names })
diag-E0502-bad-choice = Value `{ $value }` of option `{ $key }` cannot be used ({ $choices })
diag-E0502-bad-range = Value `{ $value }` of option `{ $key }` cannot be used (an integer from { $min } to { $max })
diag-E0502-twice = Option `{ $key }` appears twice
diag-E0502-unknown = Synth `{ $synth }` has no option `{ $key }` (available: { $names })
diag-E0502-unknown-none = Synth `{ $synth }` has no option `{ $key }` (it has no options)
diag-E0503-name = Synth `{ $synth }` has { $max } tracks (A-{ $last }). Track { $name } is not available (the track name selects the channel)
diag-E0504-unknown = Synth `{ $synth }` has no parameter `{ $name }` (available: { $names })
diag-E0504-unknown-none = Synth `{ $synth }` has no parameter `{ $name }` (it has no parameters)
diag-E0505-unknown = Synth `{ $synth }` has no tone @{ $value } (available: { $tones })
diag-E0506-too-many = Synth `{ $synth }` can play up to { $max } notes at once per track (the chord has { $count }). Use separate tracks with one note each
diag-E0506-mono = Synth `{ $synth }` plays one note at a time per track (the chord has { $count }). Use separate tracks with one note each, or play it as an arpeggio (broken chord)
diag-E0604-not-wav = `{ $path }` is not a WAV file (RIFF / WAVE)
diag-E0604-unsupported = `{ $path }` has an unsupported WAV format (format { $format }, { $bits } bits; integer PCM 8/16/24/32 bit and 32-bit float are supported)
diag-E0604-no-channels = `{ $path }` has no channels
diag-E0604-empty = `{ $path }` has no sound in it
diag-E0604-too-long = `{ $path }` is too long (up to { $max } seconds)
diag-E0604-bad-rate = `{ $path }` has a sample rate of 0
diag-E0601-not-given = `{ $path }` was not given (given: { $names })
diag-E0601-not-given-none = `{ $path }` was not given (nothing can be included)
diag-E0601-read-failed = Cannot read `{ $path }`: { $error }
diag-E0601-sample-unavailable = Cannot load `{ $path }` (`#sample` is not available in this environment)
diag-E0601-unavailable = Cannot include `{ $path }` (`#include` is not available in this environment)
diag-E0601-library-none = Cannot include `{ $path }` (no synth with a built-in tone library; build with an extension synth feature)
diag-E0601-library-synth = No tone library for the synth of `{ $path }` (available: { $names })
diag-E0601-library-file = There is no tone library `{ $path }` (available: { $names })
diag-E0602-self = `{ $path }` includes itself (circular)
diag-E0602-too-deep = `#include` is nested too deeply (up to { $max } levels)
diag-E0603-directive = An included file cannot contain `#{ $head }` (only definitions and `#include` are allowed)
diag-E0603-track = An included file cannot contain track lines (only definitions and `#include` are allowed)
diag-W0101-unused = Macro `${ $name }` is not used
diag-W0102-unknown = Unknown directive `#{ $name }` (available: { $names })
diag-W0103-at-end = The loop point `*` is at the end of the song, so looping playback stays silent
diag-W0104-unused = Envelope `@env { $name }` is not used
diag-W0105-unused-arp = Arpeggio `@arp { $name }` is not used
diag-W0105-unused-duty = Tone envelope `@duty { $name }` is not used
diag-W0105-unused-detune = Detune `@detune { $name }` is not used
diag-W0105-unused-vib = Vibrato `@vib { $name }` is not used
diag-W0105-unused-wave = Waveform `@wave { $name }` is not used
diag-W0115-slot = `%gr_src={ $value }` reads grains from sample slot { $slot }, but no `#sample` is registered there, so the granular effect plays nothing (register one with `#sample { $slot } "file.wav"`)
diag-W0116-wave = Synth `{ $synth }` has no wave memory, so `@wave` changes nothing; use a synth with one (`scc`, `dmg`, `basic` `@5`, `va` `@13`)
diag-W0114-duty = Synth `{ $synth }` does not select the pulse width or waveform by tone number, so `@duty` switches to other tones instead of animating the timbre
diag-W0106-buzz = With `%env=1` the envelope repeats at about { $hz } Hz (`%env_shape={ $shape }` `%env_period={ $period }`), so the pitch is set by the envelope (buzz sound) and { $what } has almost no effect
diag-W0106-unpitched = Tone `@{ $tone }` of synth `{ $synth }` ({ $tone_desc }) has no pitch, so { $what } has no effect
diag-W0107-short = Track { $track } is { $length } ticks long, { $short } ticks shorter than the song ({ $song } ticks; whole note = 1920). In looping playback this track is silent until the jump back (if unintended, add `{ $rest }` at the end to line them up)
diag-W0108-clamped = Relative volume would make the volume { $want }, so it stopped at { $got } (volume is 0–15)
diag-W0109-voice = The voice of track { $track } cannot shift its pitch (`Voice::supports_pitch` is false), so vibrato, detune, arpeggio and portamento have no effect (implement `Voice::set_pitch` and return true from `supports_pitch`)
diag-W0110-voice = Chords on track { $track } play only their first note, because a voice (`Voice`) is monophonic (to play chords, use a synth with polyphony)
diag-W0111-unused = Shot `{ $name }` is defined but never played
diag-W0113-early = In track { $track }, `@bar { $bar }` is `{ $rest }` before the start of bar { $bar } (it is at bar { $at_bar }, beat { $at_beat }{ $at_extra }). Something before it is `{ $rest }` too short
diag-W0113-late = In track { $track }, `@bar { $bar }` is `{ $rest }` after the start of bar { $bar } (it is at bar { $at_bar }, beat { $at_beat }{ $at_extra }). Something before it is `{ $rest }` too long
diag-W0113-free = In track { $track }, `@bar` is not at the start of a bar (it is at bar { $at_bar }, beat { $at_beat }{ $at_extra }). Something before it is either `{ $long }` too long or `{ $short }` too short
diag-W0112-overwritten = This change is cut off before it starts because the same parameter is written again at the same position (`%name=value,length` written back to back does not chain; write the next change after a note)
diag-W0501-outside = Synth `{ $synth }` cannot play this pitch ({ $note }) correctly ({ $low }–{ $high })

## Words used inside diagnostic messages

term-arpeggio = arpeggio
term-duty = tone envelope (`@duty`)
term-wave = waveform (`@wave`)
term-cent-value = cents
term-cents = cents
term-delay = delay
term-depth = depth
term-detune = detune
term-gate = gate
term-octave = octave
term-pitch-effects = pitch effects (vibrato, detune, arpeggio)
term-portamento = portamento
term-shot = shots
term-semitone-value = semitones
term-semitones = semitones
term-speed = speed
term-tempo = tempo
term-tone-number = tone number
term-transpose = transpose amount
term-vibrato = vibrato
term-vibrato-and-detune = vibrato and detune
term-volume = volume
term-volume-change = volume change

## Parts of the diagnostic display
note-suggestion = { " " }(suggestion: { $suggestion })
