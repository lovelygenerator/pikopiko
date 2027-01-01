# Strings of the MCP server (pikopiko-mcp). Keep the keys of every language the same
# (ftl-check checks them on every build).
# The command line strings (help and errors on standard error) and the tool errors read by the AI.
# The usage errors come from clap through lingokit (`cli-error-<kind>` in cli.ftl).
# The tool descriptions and instructions live in the pikopiko core (locales/tools-*.ftl).

## Help

mcp-about = MCP server for pikopiko (standard input/output)
mcp-arg-out-dir =
    Folder where render_mml writes WAV files (default: pikopiko-mcp in the temp folder).
    Nothing is written outside it
mcp-arg-max-seconds = Maximum length that render_mml writes (seconds, default 120)
mcp-after-help =
    Language: --lang, then PIKOPIKO_LANG (en / ja), LC_ALL, LC_MESSAGES, LANG, otherwise the OS setting.
    The tool descriptions and instructions read by the AI are in English;
    set PIKOPIKO_MCP_LOCALIZE_SCHEMA=true to show them in the display language.
mcp-config-example = Example MCP client configuration (claude_desktop_config.json and so on):

## Command line errors

mcp-err-bad-seconds = the --max-seconds value `{ $value }` must be a positive number
mcp-err-serve = server error: { $error }

## Tool errors and notes (read by the AI, in the `error`, `hex_omitted` and `audio_omitted` fields)

mcp-tool-unknown-dialect = unknown dialect `{ $name }` (available: { $names })
mcp-tool-too-large = the MML is too large ({ $total } bytes including includes; up to { $max } bytes)
mcp-tool-failed = cannot { $what } because the MML has { $errors } error(s). Fix them using the diagnostics (code and suggestion), check with check_mml, then try again
mcp-tool-what-describe = describe the song
mcp-tool-what-build = convert to the binary
mcp-tool-what-render = write the WAV
mcp-tool-encode-failed = cannot convert to the binary: { $error }
mcp-tool-hex-omitted = { $bytes } bytes is too large to return as text (up to { $max } bytes; raise it with --max-inline, or write the file with `pikopiko build -o`)
mcp-tool-bad-sample-rate = sample_rate { $value } is out of range ({ $min }–{ $max })
mcp-tool-bad-loops = loops { $value } is out of range (0–{ $max })
mcp-tool-bad-fade = fade { $value } is out of range ({ $min }–{ $max } seconds)
mcp-tool-bad-lufs = lufs { $value } is out of range ({ $min }–{ $max } LUFS)
mcp-tool-bad-eq = eq cannot read "{ $item }" (names: { $names }; bands: lowcut1:HZ, highcut1:HZ, lowcut:HZ[:Q], highcut:HZ[:Q], lowshelf:HZ:DB, highshelf:HZ:DB, peak:HZ:DB[:Q]; join with ,)
mcp-tool-eq-too-many = eq allows up to { $max } bands
mcp-tool-bad-name = name must be 1–64 characters of letters, digits, `_` and `-` (no extension)
mcp-tool-ref-no-dir = reference needs a folder of reference sounds: start the server with --ref-dir (or PIKOPIKO_MCP_REF_DIR)
mcp-tool-ref-bad-name = reference must be a plain file name inside the reference folder (no folders, `..` or absolute paths): { $name }
mcp-tool-ref-read = cannot read the reference { $name }: { $error }
mcp-tool-ref-not-wav = the reference { $name } is not a WAV file (convert it to WAV first)
mcp-tool-ref-truncated = the reference { $name } is cut short (a chunk runs past the end of the file)
mcp-tool-ref-unsupported = the reference { $name } uses a WAV encoding that cannot be read (format { $format }, { $bits } bits; use 16/24-bit PCM or 32-bit float)
mcp-tool-ref-note = cannot read the note name { $note } (e.g. c5, f+4, b-3)
mcp-tool-ref-range = the part of the reference is empty or outside the file (check reference_from, reference_to and reference_release)
mcp-tool-too-long = the output would be { $secs } s, over the limit of { $max } s. Shorten the song or reduce loops
mcp-tool-write-failed = cannot write { $path }: { $error }
mcp-tool-audio-omitted = the WAV is { $bytes } bytes, over the { $max } bytes that can be embedded. Use the file at path
mcp-tool-stems-vgm = stems cannot be used with format vgm or vgz (VGM records register writes and makes no sound). Use format wav
mcp-tool-stems-too-long = writing the stems renders the song { $renders } times (the whole song and { $tracks } tracks), { $secs } s in total, over the limit of { $max } s. Shorten the song, reduce loops or leave out stems
mcp-tool-tracks-omitted = the per-track numbers were left out: measuring them renders the song { $renders } times, { $secs } s in total, over the limit of { $max } s
mcp-tool-render-aborted = rendering stopped abnormally
mcp-tool-what-edit-timbre = adjust the timbre
mcp-tool-what-measure-tone = measure the timbre
mcp-tool-what-format = format the song
mcp-tool-bad-width = width { $value } is out of range (0–{ $max })
mcp-tool-what-transpose = transpose the song
mcp-tool-bad-semitones = semitones { $value } is out of range (-48 to 48)
mcp-tool-no-track = there is no track { $name } (tracks: { $names })
mcp-tool-unknown-format = There is no audio format { $name } (wav, mp3)
mcp-tool-bad-track = Cannot use { $value } as a track (one letter, A to Z)
mcp-tool-bad-octave = Cannot use { $value } as an octave shift (a whole number from -4 to 4)
mcp-tool-mp3-unavailable = cannot write { $path }: this server was built without MP3 support (the mp3 feature). Use format wav
mcp-tool-unknown-render-format = There is no render format { $name } (wav, vgm, vgz)
mcp-tool-vgm-failed = cannot write VGM: { $error }
mcp-tool-vgm-unavailable = cannot write VGM: this server was built without VGM support (the vgm feature). Use format wav
mcp-tool-mp3-failed = cannot write { $path }: the MP3 encoder rejected the sound
mcp-tool-unknown-category = There is no timbre category { $name } ({ $names })
mcp-tool-unknown-synth = There is no synth { $name } ({ $names })
mcp-tool-unknown-library = There is no tone library { $name } ({ $names })
mcp-tool-unknown-instrument = There are no tones for the instrument { $name } ({ $names })
mcp-tool-unknown-target = There is no place `{ $name }` to adjust (places: { $names }). Write a track as `A` and a macro as `$name`
mcp-tool-unknown-preset = Synth { $synth } has no preset `{ $name }` (names: { $names })
mcp-tool-unknown-knob = Synth { $synth } has no knob `{ $name }` (names: { $names })
mcp-tool-bad-knob-steps = Steps { $value } of knob { $name } are out of range (-{ $max } to { $max })
mcp-tool-unknown-param = Synth { $synth } has no parameter `{ $name }` (names: { $names })
mcp-tool-edit-timbre-invalid = The timbre cannot be adjusted because the result has errors. Read diagnostics and keep the values in range

## resources and prompts
mcp-resource-spec = MML grammar specification (same as the get_spec tool)
mcp-resource-synths = Description of every synth: tones, parameters, options, presets (same as list_synths)
mcp-resource-synth = Description of the synth { $name } (same as list_synths with only)
mcp-resource-tone = Tone library file { $file } (same as get_tones); load it in a song with #include
mcp-resource-not-found = There is no resource { $uri }
mcp-prompt-compose = Compose a song step by step: read the spec, write MML, check and fix it, then verify it by numbers
mcp-prompt-fix_diagnostics = Fix the errors and warnings of an MML text by reading the diagnostics from check_mml
mcp-prompt-design_timbre = Design one timbre: write it, measure it with measure_tone, and adjust it to the target values
mcp-prompt-arg-genre = Genre or mood of the song (for example: hi-tech full-on trance)
mcp-prompt-arg-tempo = Tempo in BPM (optional)
mcp-prompt-arg-length = Length, for example 32 bars (optional)
mcp-prompt-arg-mml = The MML text to fix
mcp-prompt-arg-sound = The sound to design, in words (for example: a soft, warm pad)
mcp-prompt-arg-synth = Synth name (optional; default va)
mcp-prompt-missing-arg = The prompt { $prompt } needs the argument { $arg }
mcp-prompt-unknown = There is no prompt { $name } (names: { $names })
mcp-prompt-body-compose =
    Compose a song in the genre "{ $genre }" with pikopiko. Tempo: { $tempo }. Length: { $length } (leave a value empty to choose it yourself).
    1. Read the grammar with get_spec (or the pikopiko://spec resource) and the synth with list_synths. Use presets and tone libraries (get_tones, #include) instead of writing every timbre by hand.
    2. First write a plan (sections, bars, key, chords), then write the MML.
    3. Write the dynamics (v) together with the notes: one arch every 2-4 bars for the melody, three levels for the hi-hat, quiet notes around the snare. Change one or two tracks every 4 and 8 bars. Split the sections with @mark, and use fewer notes right before the biggest one.
    4. Call check_mml and fix every error. Read the warnings too. Repeat until ok is true.
    5. Call describe_mml and compare the length, notes and range with your plan.
    6. Call render_mml and read stats: it must not be silent and must not clip. Fix timbres with edit_timbre.
    7. Read hints in render.sections.mix and fix them one at a time in this order: dynamics, rhythm, loudness between sections, width, peaks. Then render again (details in the pikopiko://guide/finishing resource). Leave what is intentional. Ask a person to compare before and after by ear.
mcp-prompt-body-fix_diagnostics =
    Fix this MML so that check_mml reports no errors. Call check_mml, read each diagnostic (code, position, suggestion), change only what is needed, and call check_mml again until ok is true. Then read the warnings. Keep the music the same.

    { $mml }
mcp-prompt-body-design_timbre =
    Design a timbre for the synth "{ $synth }": { $sound }.
    1. Read the synth with list_synths and look for a close timbre in the tone libraries (get_tones).
    2. Write the timbre, adjust it with edit_timbre (knobs), and run measure_tone for its category.
    3. Compare the measured values with the target ranges, fix what is outside, and repeat. Apply the suggested %gain at the end.
mcp-arg-max-inline = Largest binary that build_mml returns as text (bytes, 32k = 32768; default 32k)
mcp-err-bad-inline = the --max-inline value `{ $value }` must be a positive size (for example 65536 or 64k)
mcp-tool-bad-inline = Unknown inline format `{ $value }` (names: { $names })
mcp-resource-guide-mml = User guide: how to write MML (Japanese)
mcp-resource-guide-ai = User guide: working with generative AI and this MCP server (Japanese)
mcp-resource-guide-finishing = User guide: finishing a song (dynamics, rhythm, loudness between sections, width, peaks) (Japanese)
mcp-arg-tones = Folder of your own tone library (repeatable; also PIKOPIKO_TONES). Read with #include "@name/kind"
mcp-arg-ref_dir = Folder of reference sounds (WAV) that measure_tone can compare with (also PIKOPIKO_MCP_REF_DIR). Only files directly inside it are read
mcp-arg-sample_dir = Folder that #sample and #wavetable recordings (WAV) are read from (also PIKOPIKO_MCP_SAMPLE_DIR). Paths in the song are relative to it; files outside it are never read
mcp-err-tones-read = cannot read the tone library file { $path }: { $error }
mcp-err-tones-toml = { $path } is not valid TOML
mcp-err-tones-field = { $path }: the item `{ $field }` is missing or has the wrong type
mcp-err-tones-name = { $path }: `{ $name }` is not a valid name (lowercase letters, digits and `_` only)
mcp-warn-tones-clash = warning: the tone library `{ $name }` has the same name as a built-in one, so the built-in one is read (rename yours)
mcp-arg-synth_def = Definition file of derived synths (TOML; repeatable; also PIKOPIKO_SYNTHS). Narrows the channels, tones and parameter ranges of a built-in synth under a new name
mcp-err-synthdef-read = cannot read the synth definition file { $path }: { $error }
mcp-err-synthdef-toml = { $path } is not valid TOML
mcp-err-synthdef-field = { $path }: the item `{ $field }` is missing or has the wrong type
mcp-err-synthdef-derive = { $path } (`{ $name }`): { $error }
mcp-arg-http = Serve over Streamable HTTP at this address (e.g. 127.0.0.1:8080) instead of standard input/output. Needs the mcp-http feature. Writes no files: audio is returned inside the result
mcp-arg-token = Bearer token that HTTP clients must send (also PIKOPIKO_MCP_TOKEN). Required unless the address is loopback
mcp-arg-allow_host = Host name the HTTP server accepts in the Host header (repeatable; needed to serve beyond localhost, e.g. example.com:8080)
mcp-arg-max_concurrency = How many requests the HTTP server handles at once (default 4). Others get 503
mcp-err-http-unavailable = this build has no HTTP support (build with the mcp-http feature)
mcp-err-bad-http-addr = cannot read the --http address { $value } (e.g. 127.0.0.1:8080)
mcp-err-http-token-required = --http on { $addr } needs a token (--token or PIKOPIKO_MCP_TOKEN); without one, only a loopback address such as 127.0.0.1 is allowed
mcp-err-http-empty-token = the token is empty
mcp-err-bad-concurrency = cannot read the --max-concurrency value { $value } (a whole number, 1 or more)
mcp-http-listening = listening on http://{ $addr }/ (Streamable HTTP; stop with Ctrl-C)
mcp-tool-audio-too-big = the result is { $bytes } bytes, over the { $max } bytes this server can return. Make the song shorter (or use a lower sample_rate)
