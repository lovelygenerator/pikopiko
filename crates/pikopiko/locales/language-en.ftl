# Hover texts of the language service layer (pikopiko::language; keys are `hover-…`) and notes on
# completion items (keys are `complete-…`). build.rs (pikopiko-textgen) embeds them in the main table,
# and `Analysis::hover` and `Item::detail_in` look them up.
# A caller's `.ftl` with the same key overrides them. Every language has the same keys.

hover-note = Note. May be followed by an accidental (`+` `-`), a length and dots.
hover-rest = Rest. May be followed by a length and dots.
hover-tie = `^`: extends the previous note or rest.
hover-slur = `&`: joins the notes or chords before and after without a break (after a chord, `&` must be followed by a chord).
hover-octave = Octave (0–9, default 4).
hover-octave-up = Octave up by one (result 0–9).
hover-octave-down = Octave down by one (result 0–9).
hover-length = Default length (default 4). Dots and a length in ticks `l%90` (whole note = 1920) are allowed.
hover-tempo = Tempo (BPM, 1–999.99, default 120). Applies to the whole song.
hover-tempo-ramp = Accelerando / ritardando. Changes linearly from the current tempo to the target (1–999.99) over the given length.
hover-volume = Volume (0–15, default 12).
hover-volume-relative = Relative volume. Adds to / subtracts from the current volume (1–15). Results outside 0–15 stop at the edge.
hover-transpose = Transpose. Shifts the following notes by semitones (-24–24, default 0). Does not add to the previous `k`.
hover-gate = Gate (portion of the length that sounds, q/8, 1–8, default 8).
hover-gate-cut = Gate cut. Releases the end of each note earlier by ticks (0–1920, default 0).
hover-tone = Tone. The meaning of the number depends on the synth.
hover-param = Synth parameter. `%name=value,length` moves it over time.
hover-tick-length = A length in ticks (whole note = 1920).
hover-loop-start = Start of a repeat. `]n` repeats it n times (1–255), `]:n` repeats it until the start of bar n, `]:+n` repeats it for n bars.
hover-loop-end = End of a repeat. The number after it is the repeat count (1–255).
hover-loop-until = End of a repeat. Repeats until the start of the bar numbered after `:` (bars count from 1 at the top of the song).
hover-loop-for = End of a repeat. Repeats for the number of bars after `+`, counted from where the repeat starts (which must be the start of a bar).
hover-loop-until-count = Passes
hover-loop-break = Leaves the loop here on its last pass.
hover-loop-point = Song loop point (looping BGM jumps back here).
hover-macro = Macro. Defined with `$name = …` at the start of a line and called with `$name`. With arguments: `$name(x) = …` and `$name(c e g)`.
hover-macro-param = Parameter of this macro. Replaced with the argument given in the call. Write `${ "{" }name{ "}" }` when a letter or digit follows.
hover-env = Volume envelope. Defined with `@env name = …` at the start of a line; used from the next note.
hover-vib = Vibrato (delay 0–255 frames, speed 1–200 (0.1 Hz), depth 0–200 cents). `off` clears it. Short forms `mp name` / `mpof`.
hover-detune = Detune (pitch envelope, -4800–4800 cents). `off` clears it. Short forms `ep name` / `epof`.
hover-arp = Arpeggio (note envelope, -48–48 semitones). `off` clears it. Short forms `en name` / `enof`.
hover-duty = Tone envelope (duty / waveform switching, values are tone numbers 0–15). `off` clears it.
hover-wave = Wavetable waveform (exactly 32 signed 8-bit values). Writes the synth's wave memory.
hover-wavetable = Wavetable (a table of `@wave` waveforms; `lofi` keeps their staircase shape). Plays with `va` `@13`; `wt_pos` moves between the waveforms.
hover-fm = FM patch (algorithm, feedback and four operators: exactly 42 values). Replaces the tone of an `fm4` channel.
hover-mark = Marker. Names this position. Does not affect the sound.
hover-bar = Bar check. Warns if this is not the start of a bar (of that bar). Does not affect the sound.
hover-swing = Changes swing from this point (unit 8 or 16, percent 50–75). `off` keeps the track straight.
hover-shot = Shot. Defined with `@shot name = synth MML` at the start of a line and played with `!name` or `!name,volume` (0–15). Does not advance time.
hover-portamento = Portamento `{ "{" }c e{ "}" }4`. Slides from the first note to the second. The length after it is the total length.
hover-chord = Chord `' note note … '`. Plays the enclosed notes (2–8) at the same time. The length after it is the total length.
hover-roll = Roll `length:division,target`. Repeats the preceding note or chord for its length in strokes of the division (`e1:32` is 32 strokes). With `,target`, the volume moves from the current value to the target (0–15) one stroke at a time.
hover-grace = Grace notes `(e)d4`. Plays the notes in the parentheses (1–4) for the grace length each (`@grace`, a 64th note by default) and slurs into the main note right after. The grace notes take their time from the main note.
hover-ornament = Named ornament. `:cut` is a grace note 2 semitones above, `:tap` 2 semitones below. `:roll` splits the main note into 3 parts when it is dotted (long roll) or 2 otherwise (short roll), separated by a cut and a tap. `:cran` splits it into 4 parts separated by cuts 7, 5 and 4 semitones above. `:slide` slides up from 2 semitones below over two grace notes.
hover-grace-length = Length of one grace note (`@grace 64`, `@grace %20`; a 64th note by default). Takes effect from this point of the track.
hover-track = Track name. The name (A = 0) is the channel number.
hover-comment = Comment (to the end of the line).
hover-directive-dialect = The dialect this song is read with.
hover-directive-synth = The synth that plays this song and its options (`key=value`).
hover-directive-meter = Time signature (beats/beat note). Used to count bars and beats.
hover-directive-swing = Swing for the whole song (unit 8 or 16, percent 50–75).
hover-directive-frame = Length of one frame (frames per second, 50 or 60).
hover-directive-include = Reads shared definitions.
hover-directive-sample = Reads a recording (WAV): `#sample slot "file" root loop=start,end on=track` (the root, `loop=` and `on=` can be left out). The `va` sampler `@14` and `pcm` play it. The root is a MIDI note number (`o4 c` = 60). `loop=` sets loop points (frame positions in the WAV; `loop=off` turns looping off; without it the WAVs `smpl` chunk is used). `on=` gives it only to the synth that handles that track. A path that starts with `@` is a built-in recording (`@pcm/kick` and so on).
hover-directive-wavetable = Imports a WAV of single-cycle waveforms as a wavetable (`va` plays it with `@13 %wt=9 %wt_slot=slot`).
hover-directive-bus = A bus in the song (makes no sound; applies the effects of its mixer values to the sound sent with `%bus=name`).
hover-directive-out = An output of the song (written like `#bus`; when the player connects it, its sound leaves the song without the song's final stage).
hover-directive-lyrics = Gives lyrics to the notes of a track (one letter `A`–`Z`): `#lyrics track lyrics`. Syllables go to the notes in the order written, and lines for the same track continue each other. For synths that can sing (`voice`).
hover-directive-meta = Song information (title, composer, copyright, artist, comment).
hover-range = Range
hover-default = Default
hover-defined-at = Defined
hover-sounds-at = Sounds at

# Notes on completion items (`Item::detail` and `detail_key` of `composer::complete`). Keys are `complete-…`.
complete-command-l = Default note length
complete-command-o = Octave
complete-command-t = Tempo
complete-command-v = Volume
complete-command-q = Gate
complete-command-k = Transpose
complete-macro-param = Parameter of this macro
complete-directive-synth = Choose the synth
complete-directive-include = Read a file
complete-directive-sample = Read a recording
complete-directive-wavetable = Import a wavetable
complete-directive-title = Title
complete-directive-composer = Composer
complete-directive-copyright = Copyright
complete-directive-artist = Artist
complete-directive-comment = Comment
complete-directive-lyrics = Lyrics of a track
complete-directive-frame = Frame length
complete-directive-meter = Time signature
complete-directive-swing = Swing
complete-directive-bus = A bus in the song
complete-directive-out = An output of the song
complete-directive-dialect = Dialect
complete-bus = Bus
complete-out = Output
