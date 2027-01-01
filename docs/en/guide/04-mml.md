# Expressing music in MML (envelopes, effects, directives, shots, dialects)

## Volume envelopes

You can change the volume while a note sounds. Define it with `@env name = …` at the start of a line, and select it in a track by writing `@env name` (the `~name` form cannot be written. E0222). It works with every synth. For the grammar details see [spec.md 3.7](../spec.md#37-volume-envelopes).

```text
@env pluck = 15 12 9 6 3 0               ; falls one frame (1/60 s) at a time and fades out
@env pad   = 4 8 12 15 * 13 14           ; repeats everything after * until the note is released
@env soft  = 8 15 * 12 / 9:3 6:3 3:3     ; after / is the release tail (value:frames)
A t140 @env pluck v12 o5 l8 c d e f g4 r4
B @env soft o3 q6 l2 c e
```

| Syntax | Meaning |
| --- | --- |
| `value` / `value:frames` | Holds a value of 0–15 for one frame / for the given number of frames (1–255) |
| `*` | From here to `/` (or the end of the line) is repeated while the note sounds |
| `/` | Everything after this is the release tail after the note is released. The sound stops when it ends |

- The sounding volume is `v × value ÷ 15`. The same envelope can be reused at different sizes with `v`. A value of 15 is `v` as it is.
- Time is in units of 1/60 s regardless of the tempo (1/50 s if the song has `#frame 50`, [Frame length (50 Hz songs)](#frame-length-50-hz-songs)). Changing the tempo scale (`Command::SetTempoScale`) does not change the shape.
- `@env name` takes effect from the next note of that track. To remove it, select a flat envelope such as `@env flat = 15`.
- Notes joined with `&` do not restart it. If the next note arrives in the middle of a release tail, the tail is cut off.
- The tail is heard after a note released by `q` (gate) and at the start of a rest. If notes continue without rests at `q8` (the default), the tail is cut off at once by the next note.
- At the end of the song the tail stops too. To let a tail be heard in a sound effect, put a rest at the end.
- On a track with `%env=1` on AY / YM, the hardware envelope takes priority.

### Supporting it in your own synth

The `Player` (and `Sequencer`) advances the steps and calls `Synth::set_volume(ch, vel)` every time the volume changes (for a `Voice` like `basic`, `Voice::set_volume(vel)`). In your own `Synth` or `Voice`, change only the volume of the sounding note, leaving the phase and pitch as they are ([Replacing the per-track synth (Voice)](05-synths.md#replacing-the-per-track-synth-voice), [Adding your own synth](05-synths.md#adding-your-own-synth-synth)). When the tail ends, `note_off` is called.

### Common shapes

| Use | Example |
| --- | --- |
| Plucked sounds (piano, guitar-like) | `@env pluck = 15 13 11 9 8 7 6 5 4 3 2 1 0` |
| Percussion (combined with noise) | `@env hat = 15 8 4 2 0` |
| Slowly rising backing | `@env pad = 2 4 6 8 10 12 14 15` |
| Tremolo | `@env trem = 15:3 * 9:3 15:3` |
| A lead with a tail | `@env lead = 15 14 * 13 / 9:4 5:4 2:4` |

## Pitch effects (vibrato, detune, arpeggio, portamento)

Effects that wobble, shift or slide the pitch. The grammar's source of truth is 3.8 and 3.9 of [spec.md](../spec.md).

```mml
@vib wobble = 12 55 30                 ; after 12 frames, 5.5 Hz, 30 cents
@detune wide = 0 -20 * 20 -20          ; a list of cent values
@arp maj = * 0:2 4:2 7:2               ; a list of semitone values (arpeggio)
A @vib wobble @detune wide t120 o4 l8 c d e f
B {c g}2 {g >c}2                       ; portamento
C @arp maj o4 c2 f2                    ; makes one note sound like a chord
```

- **Vibrato** `@vib name = delay speed depth`: define it at the start of a line and select it in a track with `@vib name` (remove it with `@vib off`). It takes effect from the next note. Shorthand: `mp name` / `mpof`.
- **Detune** `@detune name = cent values …`: written like `@env` (`value:frames`, `*` repetition, `/` tail), it changes the pitch offset over time. Shorthand: `ep name` / `epof`.
- **Arpeggio** `@arp name = semitone values …`: written like `@env`, it moves the pitch in semitones over time (-48 to 48). The length of one step is set by `value:frames` (`* 0:2 4:2 7:2` repeats C, E, G two frames each). It is a standard way to make a monophonic synth sound like a chord, and `12 7 3 0` can also be used for the pitch drop of drums. It corresponds to `@EN` of ppmck, with the shorthand `en name` / `enof`.
- **Tone envelope** `@duty name = value …`: written like `@env`, it switches the tone number (0–15) frame by frame. On synths that choose the pulse duty by tone number, it moves the pulse width per note to change the timbre, a staple of Famicom music (`@duty p = 0:2 * 1:2 2:2`). In a track, select it with `@duty p`, and cancel it with `@duty off`, returning to the tone written last (`@number`). It is also in the binary of `pikopiko build` (it sounds the same as `Player`).
- **Portamento** `{c e}4`: enclose two notes in `{ }`, and the length written after it is the length of the whole. No definition is needed. While sounding, it slides linearly from the first note to the second and then holds. Writing `>` or `<` in between lets it cross octaves (`{c >c}2`).
- **Chords** `'c e g'4` (spec.md 3.10): enclose notes in single quotes, and the length after it is the length of the whole. A `>` or `<` inside does not remain after the chord (unlike portamento). Only synths with 2 or more simultaneous voices can use it (the built-in synths cannot). Vibrato, detune and arpeggio affect all the notes of a chord.
- The four of vibrato, detune, portamento and arpeggio add together. A song using any of them sounds the same in `Player`, in the binary of `pikopiko build`, and in the microcontroller-side `Sequencer`.
- The pitch changes every frame. On the built-in synths it moves in steps (as in old music drivers), and the extension synth `va` joins the small changes with straight lines to make them smooth ([The `va` extension synth](06-va.md#notation)).
- Limits: the portamento time is fixed at expansion from the tempo (including any track's `t`), so it does not follow a `Command::SetTempoScale` during playback. `&` cannot be used right after `{ }`. AY / YM have integer period registers, so pitch steps are coarse in the high register. Noise-only on AY / YM (`@1`) has no pitch, so none of them work. A buzz sound that repeats the envelope at 20 Hz or more with `%env=1` (`%env_shape` of 8, 10, 12 or 14) also barely responds, because its pitch is decided by the envelope (both give warning W0106. spec.md 3.8).
- When you make your own `Synth`, implement `Synth::set_pitch(ch, cents_q8)` (an offset in cents × 256). A custom `Voice` ([Replacing the per-track synth (Voice)](05-synths.md#replacing-the-per-track-synth-voice)) implements `Voice::set_pitch` and returns `true` from `supports_pitch()`. If you pass a song that uses pitch effects to `Player::with_voices()` with a synth that does not implement it, warning W0109 is returned (it never silently stops working).

## Song information, frame length, fine gate, sharing definitions

### Song information

The song name and so on are written with directives (spec.md 6.1). They do not affect the sound.

```text
#title Stage 1
#composer Name
#copyright (c) 2026 Name
#comment The song for stage 1.
#comment Repeats from the loop point.
A t150 l8 o4 c d e f * g a b >c
```

- There are five (`#title`, `#composer`, `#copyright`, `#artist`, `#comment`). The value runs to the end of the line. Only `#comment` can be written on any number of lines, joined by newlines.
- In the library it is `song.meta` (`SongMeta`, each an `Option<String>`). It also appears in the `meta` of `describe`, in the CLI's `info` (`meta` with `--json`), and in the MCP `describe_mml`.
- When written to WAV it goes into the `LIST` / `INFO` chunk (the title as `INAM`, the artist (or the composer if there is none) as `IART`, the copyright as `ICOP`, and the comment as `ICMT`). In the library, `pikopiko::export::wav::encode_pcm16_with_meta(&samples, rate, &song.meta)`.
- It is not included in the event-sequence binary ([Playing on microcontrollers and Wasm (event-sequence binary)](08-embedded.md)). To show the song name in a game, take it from the `Song` or the MML.

### Frame length (50 Hz songs)

Volume envelopes, the vibrato delay, detune, arpeggio and portamento advance one frame at a time (by default 1/60 s). A song written for a 50 Hz machine (ZX Spectrum or PAL machines) runs at the same speed as that machine if you write `#frame 50` at the top (spec.md 6.2).

```text
#frame 50
#synth ay
@env pluck = 15 12 9 6 3 0
A t125 @env pluck l8 o4 c e g >c
```

- The value is 50 or 60. The vibrato speed (Hz), tempo and note lengths do not change.
- You can find it with `Song::frame_hz`. In the runtime layer, build with `EnvChannel::with_frame_hz` / `PitchChannel::with_frame_hz` (`Player` and `Sequencer` are built with the song's value).
- Bit 1 of the flags in the event-sequence binary header is set (`Sequencer::header().frame_hz`). A song with `#frame 60` gives the same bytes as a song without `#frame`.

### Cutting the gate (`q%n`)

`q` shortens a note by a ratio of its length (q/8). To release a note earlier by the same amount of time regardless of its length, use `q%n` (spec.md 3.14).

```text
A t140 l8 q%30 c d e f g4 r4    ; every note is released 30 ticks (a 64th note) early
B q6 q%15 o3 c2 g2              ; first shorten with q6, then take away 15 ticks
```

- The unit is the same as the tick note length (`c%120`), with a whole note = 1920. 0–1920.
- `q` and `q%n` are remembered separately, and both take effect. If the note would become too short, it sounds for 1 tick.
- It corresponds to the "`q` that cuts by clock" of PMD, MUCOM88 and others. When moving such songs, convert the clock into ticks with a whole note = 1920 and write it as `q%n`.
- Only the time at which the note is released is decided at expansion, so the format of the event-sequence binary does not change.

### Sharing definitions (`#include`)

When many songs use the same tones and phrases, make a file of definitions only and read it with `#include` (spec.md 6.3).

```text
; common.mml (write definitions only)
@env pluck = 15 12 9 6 3 0
$kick = @0 o2 c16

; stage1.mml
#include "common.mml"
A @env pluck l8 o4 c e g >c
B [$kick r8.]4
```

- The CLI (`pikopiko check stage1.mml` and so on) reads from the folder where the song file is. For standard input or a song not yet saved, it reads from the current folder. Errors inside an included file are reported at that file's position, like `common.mml:3:5`.
- In MCP, instead of reading files, you pass the text in the `includes` argument ([Tools](10-ai.md#tools)).
- In the library, pass the way of reading to `CompileOptions`.

```rust
use pikopiko::compiler::include::{Files, Source, Sources};
use pikopiko::{compile_with, CompileOptions};

// From files (relative to the folder of the song file)
let files = Files::beside("music/stage1.mml");
let opts = CompileOptions::default().with_include(Some(&files));

// Without reading files, from pairs of name and text
let lib = Sources::new([("common.mml", "$riff = c d e")]);
let opts = CompileOptions::default().with_include(Some(&lib));
let (song, diags) = compile_with("#include \"common.mml\"\nA $riff", &opts);

// If the game holds the definitions as a string, pass it as a prelude (the same as including it before the body)
let prelude = [Source { name: "common", text: "$riff = c d e" }];
let opts = CompileOptions::default().with_prelude(&prelude);
let (song, diags) = compile_with("A $riff", &opts);
```

- A name that starts with `@`, such as `#include "@va/bass"`, reads a synth's built-in tone library rather than a file (no way of reading is needed. [Tone library](06-va.md#tone-library-include-va)).
- For your own loading (game assets, inside a ZIP and so on), implement `pikopiko::compiler::include::Include`. `load(path, name of the including side)` returns the name (used to tell whether it was loaded twice and to detect cycles) and the text.
- No warning is given if you do not use the included definitions. What can be written in the included side is only definitions and `#include`.
- `Diagnostic::file` holds the name of the included file, and the position (`Span::source` of 1 or more) is the line and column inside that text. A position in the song body has `Span::source` of 0 (`Span::is_main`). The position of a note born from an included macro also points inside the included text.

## Shots (one-shot layers)

You can define short named sounds (shots) and layer them from any track with `!name`. Typical uses are adding weight to a kick or snare, placing a riser or an accent sound, and using one as the trigger of sidechain ducking. A shot may be made with a different synth from the song's (for example, layering a kick made with the extension synth `va` onto a chiptune song). The grammar's source of truth is [spec.md 3.16](../spec.md#316-shots).

```text
#synth va
@shot kick duck = va @11 %decay=40 o1 g8          ; an 808 kick. Ducks va every time it plays
@shot snap = sfx-hd @0 o4 c16                       ; an sfx-hd patch
@shot riser = va @4 %ftype=2 %cutoff=10 %cutoff=127,1 o4 c1   ; noise that opens over one bar
A t150 @1 %duck=80 o4 l4 ['c e g'1]4
B o2 [r4 !kick r4 !kick,10 r4 r4 !snap]2 !riser
```

- The right-hand side is "the name of a synth" and "one track of MML for that synth". The current grammar (chords, `%name=value,length`, `@env`, macros) can be used as it is. For the tones and parameters of each synth, see [Synths](05-synths.md), [The `va` extension synth](06-va.md) and [Sound-effect synths](07-sfx.md).
- `!name` does not advance time. It sounds together with a note at the same position. `!name,volume` gives the volume (0–15); if omitted, it is the track's `v`.
- When the song's synth is `va`, shots are mixed in before the overall finishing of `va` (sub bass, distortion, limiter). They do not pass through the overall volume (`%master`) or reverb and the like. Layering them on a song already sounding at its limit does not cause clipping. With other synths, they are added to the synth's output.
- A shot with `duck` notifies the song's synth every time it plays. `va` ducks the tracks marked with `%duck` the same way as for the kick tone (pumping).
- The content is rendered into sound only once when the `Player` is built (when the output sample rate is decided), so while playing it only mixes, which is light and allocates no memory. The synth of the content is chosen from pikopiko's synths (`synth::ALL`). To use an extension synth, compile with its feature (`va`, `sfx-hd` and so on) (`pikopiko::synth::compile`, or `synth::ALL` in `CompileOptions::synths`).
- Pitch and pan stay as in the content. Effects of the song's synth (such as the reverb of `va`) are not applied, so when you need reverberation, add it on the content's side. They follow track mute and solo, the overall volume and pause. They stop on seek and stop, and do not stop on a loop.
- Up to 8 sound at once in the whole song (beyond that the oldest is faded out in 2 ms). One content is up to 10 seconds.
- The length of the song is decided by the notes as before, and a shot still sounding after the end is played to the end (it counts in the length of pre-rendering too).
- It cannot be made into an event-sequence binary (`EncodeError::Shot`). `pikopiko info` and the MCP `describe_mml` show a list of shots (name, synth, length, `duck`, number of times played).

## Macros with arguments (`$name(x) = …`)

Phrases with the same shape that differ in one part (the same rhythm with other notes, the same progression with another pattern) can be written once, with only the difference at the call. The grammar's source of truth is [spec.md 3.23](../spec.md#323-macros-with-arguments).

```text
$hit(x) = ${x}4 r8 ${x}8 r4 ${x}4                ; $x in the body; ${x} when a letter or digit follows
$prog(p, h) = k0 $p k-4 $p k1 $h k-5 $h k0       ; the shape of a chord progression

A l4 $hit(c) $hit(> e) < $hit('c e g')           ; pass notes or chords
B $prog($bass, $bass_half)                       ; pass macro names to play the same progression with another pattern
C $prog($sub, $sub_half)
```

- A call is the same as writing the body by hand with the arguments filled in. Changes of the octave or `l` remain after the call (as with ordinary macros). The sound and the size of the binary do not change.
- You can pass notes, chords, macro names, and numbers such as in `o$n`, `v$n`, `l$n`, `]$n`, `]:$n` and `]:+$n`. Passing only a value or a name, as in `%cutoff=$x`, `@env $x` or `!$x`, is not available yet, so put it in a macro such as `$bright = %cutoff=110` and pass that. The same goes for anything that contains `,` (`%cutoff=100,1`).
- `(` follows the name with no space. `$f (c)` is an error (E0425) with a suggestion that removes the space.
- `( )` after a macro without parameters is still grace notes, as in `$riff(e)d4`.
- When the body has an error, the diagnostic points at the line of the definition and its message also names the line of the call.
- Transposing (`transpose`) does not rewrite calls with arguments or their bodies and reports what it skipped. They are not targets of note editing or tone editing either.

## Bar checks (`@bar`)

In MML, miscounting a beat is not an error, and only that track keeps sounding shifted. When writing a long song by hand or having an AI write it, put `@bar` at the start of a bar, and `check` finds the shift and tells you how much too short or too long it is. It does not affect the sound. The grammar's source of truth is [spec.md 3.15](../spec.md#315-markers-and-bar-checks).

```text
$hook = o5 l16 [d d a d > c < d a d]2 @bar      ; @bar at the end of the phrase (should be one bar)
A t150 @mark intro [r1]8 @bar 9 @mark attack [$hook]16 @bar 25
B @mark intro l1 [d]8 @bar 9 @mark attack [c]16 @bar 25
```

- `@bar 9` means "this is the start of bar 9", and `@bar` means "this is the start of some bar". Bars are counted from 1 at the start of the song, and their length is decided by `#meter` (default 4/4).
- If it is shifted, warning W0113 is given. It shows the current position (which beat of which bar) and by how much the part before it is too short or too long, in terms of rests (example: "`@bar 2` is before the start of bar 2 by the length of `r4` (now bar 1, beat 4). Somewhere before it is shorter by the length of `r4`").
- Once one place is shifted, the starts of later sections stay shifted, but only the first one per track is reported (fix it and the later ones disappear).
- It can also be written inside loops `[ ]` and macros. The message includes the track name (an `@bar` inside a macro is reported for each track that used it). Writing `@bar` at the end of a phrase macro lets a miscount of the phrase length be found where the phrase is used. In places passed through many times, use `@bar` without a number (with a number it matches in only one place).
- To align the starts of sections between tracks, write an `@mark` with the same name at the same position in each track. If the positions are shifted, it is E0418, which shows which track is shifted by how much (it also serves as a marker a game can use to jump).

### Repeat until a bar (`[ … ]:17`)

To repeat the same phrase until the end of a section, you can write the target bar instead of a count. The example above becomes shorter like this. There is no count to work out, and when the length of a section changes you only fix the bar number. The grammar's source of truth is [spec.md 3.5](../spec.md#35-loops-and-macros).

```text
$hook = o5 l16 [d d a d > c < d a d]2
A t150 @mark intro [r1]:9 @mark attack [$hook]:25
B @mark intro l1 [d]:9 @mark attack [c]:25
```

- It also checks that it lands exactly on the start of the target bar, so there is no need to write `@bar` after it. If it does not divide evenly it is an error (E0426) that shows the length of one pass and what is left.
- To leave in the middle of the phrase only on the last pass, write `[… | …]:17` (it repeats until `|` falls on the start of the target bar).
- If a whole bar is miscounted before it, the number of passes changes and it still lands on the target, so it is not an error. If you pin the start of every section with `]:number` or `@bar number`, a miscount stays inside one section. An editor shows the computed number of passes when the cursor is on `]:17`.
- Do not write it inside the macro of a phrase that is used many times (the second time is already past the target, so it is an error). There, use `]:+8` from the next section.

### Repeat for a number of bars (`[ … ]:+8`)

With `+`, the number is not a bar number but "this many bars from here". It counts from where the repeat starts, so the same macro can be called anywhere in the song and any number of times. With the length as an argument, you can build a song by listing only phrases and lengths.

```text
$hat = l8 [c]8
$sec(p, n) = [$p]:+$n
A [$hat]:+8 [$hat]:+4             ; 8 bars, then 4 bars
B $sec($hat, 8) $sec($hat, 4)     ; the same as A
```

- Start it at the start of a bar. Starting in the middle is taken as a miscounted beat before it: it is an error (E0426) that shows how far it is from the start of the bar. In a song with a pickup, fill the start of bar 1 with a rest (`r2. c4 [d1]:+2`).
- The error when it does not divide evenly, leaving at `|`, and the number of passes shown in an editor are the same as `]:17`.
- A whole bar miscounted before it is not an error, because both the start and the end are still at the start of a bar. Pin the structure of the song with `]:number` or `@bar number`, and use `]:+n` inside macros.

## Swing (`#swing`, `@swing`)

Without hand-writing eighth or sixteenth notes as triplets, one line can push the offbeats later to make them bounce. Use it for a bouncing feel such as lofi, jazz or shuffle. The grammar's source of truth is [spec.md 3.17](../spec.md#317-swing).

```mml
#swing 8 62
A t90 l8 o4 c e g e c e g e
B t90 @swing off l8 o3 c4 g4 c4 g4
```

- `#swing 8 62`: for the whole song, it pairs eighth notes and shifts them so that the first note takes 62% of the pair (50 changes nothing, around 66 is the 2:1 of a triplet, and 58–62 is a restrained bounce). For sixteenth notes, set the granularity to 16, as in `#swing 16 58`.
- `@swing off` in a track returns only that track to straight, and `@swing 8 58` changes it to another ratio. Use it, for example, to make only the hi-hat bounce or keep only the bass straight.
- Beats, bars, `@bar` and the length of the song do not change. Do not apply it on top of notes you hand-wrote as triplets (they would bounce twice).

## Rolls (`length:division,target`)

Timpani and snare rolls, string tremolo and the repeated notes of chiptune can be written as one note instead of a row of short notes. The grammar's source of truth is [spec.md 3.19](../spec.md#319-rolls).

```mml
A t120 o2 v5 e1:32,14 e4 r2.
B t120 o4 v10 c2:16 r2
```

- `e1:32`: repeats a whole note in 32nd-note strokes (the same as 32 `e32` in a row). Chords roll the same way: `'d a'1:32`.
- With `,14`, the volume rises from the current `v` to 14 one stroke at a time (a crescendo); a smaller target gives a diminuendo. After the roll, `v` is the target.
- If the length is not divisible by the division, it is E0233 (for example `c4:6`). Rolls are expanded into notes when the song is compiled, so they play on every synth and go into the binary as they are.
- With `va`, combining it with a change of expression, as in `%expr=30 %expr=100,1 e1:32`, gives smoother dynamics than the 16 steps of `v`.

## Ornaments (grace notes `(e)d4`, `:cut`, `:tap`, `:roll`, `:cran`, `:slide`)

Writes the ornaments of Irish and Celtic whistles, pipes and fiddles: notes of the same pitch are separated by a momentary note of another pitch instead of being cut. The grammar's source of truth is [spec.md 3.22](../spec.md#322-ornaments).

```mml
#synth va
#include "@va/wind"
#include "@va/strings"
A t112 $tin_whistle o5 l8 (e)d4 f+ a4 (b)a f+ d4.:roll e4:cut d
B $irish_fiddle o4 l8 d4.:roll a4:cut f+ e4:tap d d4.
C $uilleann_pipes o4 l8 d4.:cran f+4:slide a d4.
```

- `(e)d4`: plays the note in the parentheses briefly as a grace note (a 64th note by default) and slurs into the main note `d4`. The grace note takes its time from the main note, so the beat does not move. Two to four notes also work (`(a g)f+8`).
- `d4:cut`, `d4:tap`: a grace note 2 semitones above or below (the same as `(e)d4` and `(c)d4`). When that pitch does not fit the key, write it with `( )`.
- `d4.:roll`: a dotted length becomes a long roll "main, cut + main, tap + main"; any other length becomes a short roll "cut + main, tap + main". It is different from the percussion roll `e1:32`.
- `d4.:cran`: splits the main note into 4 parts separated by cuts 7, 5 and 4 semitones above (A, G and F# on a low D). The cran of the low notes of the pipes.
- `f+4:slide`: slides up from 2 semitones below over two grace notes. The slide of whistles and fiddles.
- `@grace 32`, `@grace %20`: changes the length of one grace note (shorter for fast reels, longer for slow airs).
- The tones are in `@va/wind` (whistles, pipes and bellows) and `@va/celtic` (includes the kinds that hold Celtic instruments). Ornaments are expanded into notes when the song is compiled, so they play on every synth and go into the binary as they are.

## Dialects (parsing modes)

The default dialect `pikopiko` is strict, with one way of writing each thing (uppercase commands, a `#` sharp and spaces like `c 4` are errors). When reading loose MML written for other tools, switch the dialect.

| Dialect | Contents |
| --- | --- |
| `pikopiko` | The default. Strict |
| `classic` | Allows uppercase commands, a `#` sharp, spaces between a command and its number, and omitted loop counts (twice). It also reads song information (`#TITLE` and so on) in uppercase, and treats unknown directives (such as `#PROGRAMER`) as warnings and skips them |
| `classic-reversed` | `classic` with `>` and `<` reversed (`<` raises the octave) |

In either dialect, a run of uppercase letters at the start of a line followed by a space is a track name.

### Specifying it inside the song

```text
#dialect classic
A T150 O4 L8 C# D E [F G]
```

### Specifying it from the library

```rust
use pikopiko::{compile_with, CompileOptions, Dialect};

let opts = CompileOptions::default().with_dialect(Dialect::CLASSIC);
let (song, diags) = compile_with(src, &opts);
```

If the song has `#dialect`, it takes priority.

### Making your own dialect

Combine the fields of `Dialect`.

```rust
let mine = pikopiko::Dialect::PIKOPIKO
    .with_name("mine")
    .with_hash_sharp(true); // allow only #
```

| Field | Contents |
| --- | --- |
| `case_insensitive` | Treats uppercase commands the same as lowercase |
| `hash_sharp` | Accepts `#` as a sharp |
| `spaced_args` | Allows spaces between a command and its number |
| `octave_reversed` | Swaps the directions of `>` and `<` |
| `default_loop_count` | The count used when the count of `[ ]` is omitted (`None` makes omission an error) |

A custom dialect can only be used from the API (what `#dialect` can select is the built-in dialects).
