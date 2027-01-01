# pikopiko MML Grammar Specification

Grammar version: 0.25 (incompatible changes may happen until 1.0; changes are recorded in `CHANGELOG.md`)

This is the English translation of the pikopiko MML grammar. The Japanese version (`docs/spec.md`) is the authoritative one; if the two disagree, the Japanese version wins. The library exposes this text as `pikopiko::SPEC_EN` (the Japanese one as `pikopiko::SPEC`), and the CLI prints it with `pikopiko spec` when the language is English. Every code example that starts with ` ```mml ` is run by the automated tests.

## 1. Basic rules

- Every line is one of: a directive line, a track line, a macro definition line, an envelope definition line, or a blank/comment line.
- Directive lines (`#dialect`, `#synth`, `#title`, ...) come before track lines and macro lines (chapter 6).
- A `;` starts a comment that runs to the end of the line.
- **All commands are lowercase.** Uppercase letters are used only for track names at the start of a line.
- Numbers, dots and accidentals are written **directly after** the command they belong to, with no space (`c4` is fine, `c 4` is an error).
- Spaces between commands are free.
- Out-of-range values are errors; they are never clamped. There is only one way to write each thing.
- The rules in this chapter are those of the standard dialect `pikopiko`. Other dialects relax some of them (chapter 7).

## 2. Tracks

An uppercase letter `A`–`Z` at the start of a line is the track name. Put one or more spaces after it, then the contents.

```mml
A t120 l8 o4 cdefgab>c
B l4 o3 c e g e
```

- Several lines with the same track name are joined from top to bottom. State such as the octave carries over. A loop may span lines.
- Listing several names, as in `AB c d e`, writes the same contents to both tracks.
- The track number (from 0) is given by the track name (`A` = 0, `B` = 1, ..., `Z` = 25), not by the order the tracks are written. The number is the synth channel, so on synths whose channels have different roles (the 2A03 triangle is track `C`, for example) the name selects the channel.
- Names that are skipped become empty, silent tracks (writing only `C` makes `A` and `B` empty and plays `C` on the third channel). There are at most 26 tracks; some synths allow fewer (chapter 8). Names beyond the synth's channels cannot be used (E0503).
- All tracks start at the same time.

```mml
A o4 l8 [cdef
A gab>c<]2
```

## 3. Commands

| Syntax | Meaning | Range | Default | Example |
| --- | --- | --- | --- | --- |
| `c` `d` `e` `f` `g` `a` `b` | Note. May be followed by an accidental, a length and dots | — | — | `c4.` |
| `+` / `-` | Sharp / flat (at most one, right after the note) | — | — | `f+8` `b-` |
| `r` | Rest. May be followed by a length and dots | — | — | `r2` |
| `^` | Extends the previous note or rest | length | — | `c4^16` |
| `&` | Joins the notes before and after without a break | — | — | `c4&e4` |
| `o` | Octave | 0–9 | 4 | `o5` |
| `>` / `<` | Octave up by one / down by one | result 0–9 | — | `>c` |
| `l` | Default length. Dots allowed | length | 4 | `l8.` |
| `t` | Tempo (BPM). Applies to the whole song. Up to two decimal places (3.12) | 1–999.99 | 120 | `t150` `t128.5` |
| `ttarget,length` | Accelerando / ritardando. Changes linearly from the current tempo to the target over the given length (3.12) | target 1–999.99 | — | `t60,1` |
| `v` | Volume | 0–15 | 12 | `v10` |
| `v+` / `v-` | Relative volume. Adds to / subtracts from the current volume (3.11). Results outside 0–15 stop at the edge (W0108) | 1–15 | — | `v+2` `v-3` |
| `k` | Transpose. Shifts the following notes by semitones (3.11). Absolute; does not add to the previous `k` | -24–24 | 0 | `k-3` |
| `q` | Gate (portion of the length that sounds, q/8) | 1–8 | 8 | `q6` |
| `q%` + number | Gate cut. Releases the end of each note earlier by ticks (3.14). A state separate from `q` | 0–1920 (whole note = 1920) | 0 | `q%30` |
| `@mark` + name | Marker (3.15). Names this position. Does not affect the sound | — | — | `@mark chorus` |
| `@swing` + unit + percent / `@swing off` | Changes swing from this point (3.17). Delays off-beat notes. `off` keeps the track straight | unit 8 or 16, percent 50–75 | — | `@swing 8 62` `@swing off` |
| `@bar` / `@bar` + number | Bar check (3.15). Warns if this is not the start of a bar (of that bar). Does not affect the sound | 1 or more | — | `@bar` `@bar 9` |
| `@shot name = synth MML` | Shot definition (at the start of a line, 3.16). The body is one track of MML for that synth | The name starts with a lowercase letter | — | `@shot hit = basic @1 o4 c16` |
| `!name` / `!name,volume` | Plays a shot (3.16). Does not advance time | Volume 0–15 | The track's `v` | `!hit` `!hit,10` |
| `:division` / `:division,target` after a length | Roll (3.19). Repeats the preceding note or chord for its length in strokes of the division. With `,target`, the volume moves toward the target one stroke at a time | Target 0–15 | — | `e1:32` `e1:32,15` |
| `(note …)` + note | Grace notes (3.22). Plays the notes in the parentheses for the grace length each and slurs into the main note right after. The time is taken from the main note | 1–4 notes | — | `(e)d4` `(a g)f+8` |
| `:cut` / `:tap` / `:roll` / `:cran` / `:slide` after a length | Named ornament (3.22). A cut 2 semitones above, a tap 2 semitones below, a roll split by a cut and a tap, a cran split by three cuts, and a slide up from below | — | — | `d4:cut` `d4.:roll` `d4:slide` |
| `@grace` + length | Length of one grace note (3.22) | Length | 64th note | `@grace 32` `@grace %20` |
| `@` | Tone. The meaning of the number depends on the synth (chapter 8) | per synth | per synth | `@3` |
| `%name=value` | Synth parameter (chapter 8) | per synth | per synth | `%env=1` |
| `%name=value,length` | Moves a parameter over time. Changes linearly from the current value to the target over the given length (3.13) | per synth | — | `%cutoff=100,1` |
| `%` + number as a length | A length in ticks. Written after a note, rest, `l` or `^` (3.1) | 1–489600 (whole note = 1920) | — | `c%120` |
| `[` … `]n` | Repeat n times (may be nested) | n is 1–255 | — | `[cd]4` |
| `[` … `]:n` | Repeat until the start of bar n (3.5) | n is 1 or more | — | `[cdef]:17` |
| `[` … `]:+n` | Repeat for n bars from here (3.5) | n is 1 or more | — | `[cdef]:+8` |
| `\|` | Leave the loop here on its last pass | at most one per loop | — | `[cd\|ef]3` |
| `*` | Song loop point (looping BGM jumps back here) | at most one per track | — | `A c4 * d e` |
| `$name = …` | Macro definition (at the start of a line) | name: letters, digits and `_` | — | `$riff = cdef` |
| `$name` | Macro call | — | — | `A $riff` |
| `$name(argument, …)` | Call of a macro with arguments (defined as `$name(parameter, …) = …`, 3.23) | 1–8 arguments | — | `$stab(c e g)` |
| `@env name = …` | Volume envelope definition (at the start of a line, 3.7) | name: letters, digits and `_` | — | `@env pluck = 15 12 9 6 3 0` |
| `@env name` | Volume envelope used from the next note (3.7) | — | none | `A @env pluck c` |
| `@vib name = delay speed depth` | Vibrato definition (at the start of a line, 3.8) | delay 0–255 frames, speed 1–200 (0.1 Hz), depth 0–200 cents | — | `@vib w = 12 55 30` |
| `@vib name` / `@vib off` | Vibrato used (cleared) from the next note (3.8). Short forms `mp name` / `mpof` | — | none | `A @vib w c` |
| `@detune name = cents …` | Detune (pitch envelope) definition (at the start of a line, 3.8) | -4800–4800 cents | — | `@detune d = 0 -20 * 20` |
| `@detune name` / `@detune off` | Detune used (cleared) from the next note (3.8). Short forms `ep name` / `epof` | — | none | `A @detune d c` |
| `@arp name = semitones …` | Arpeggio (note envelope) definition (at the start of a line, 3.8) | -48–48 semitones | — | `@arp maj = * 0:2 4:2 7:2` |
| `@arp name` / `@arp off` | Arpeggio used (cleared) from the next note (3.8). Short forms `en name` / `enof` | — | none | `A @arp maj c2` |
| `@duty name = value …` | Tone envelope (duty / waveform switching) definition (at the start of a line, 3.8) | value is a tone number 0–15 (same step syntax as `@env`) | — | `@duty p = 0:2 1:2 2:2` |
| `@duty name` / `@duty off` | Tone envelope used (cleared) from the next note (3.8) | — | none | `A @duty p c2` |
| `@wave name = value×32` | Wavetable waveform definition (at the start of a line, 3.8) | exactly 32 signed 8-bit values (-128 to 127) | — | `@wave w = 0 25 49 … (32 values)` |
| `@wave name` | Writes the waveform into the synth's wave memory (3.8) | — | none | `A @wave w c2` |
| `@fm name = values×42` | FM patch definition (at the start of a line, 3.8) | Algorithm, feedback and the values of four operators (exactly 42) | — | `@fm b = 4 5 / 31 10 0 7 4 30 0 2 3 0 / …` |
| `@fm name` | Replaces the tone of the FM synth's channel with that patch (3.8) | — | none | `A @fm b c2` |
| `@wavetable name [lofi] = waveform names …` | Wavetable definition (a row of `@wave` waveforms; at the start of a line, 3.8) | 2 to 64 `@wave` names | — | `@wavetable t = w1 w2 w3` |
| `@wavetable name` | Plays the defined wavetable (`va` `@13`; 3.8) | — | none | `A @13 @wavetable t c2` |
| `{ note note }` length | Portamento. Slides from the first note to the second. The length after it is the total length (3.9) | exactly two notes, with only `>` `<` between them | — | `{c e}4` |
| `' note note … '` length | Chord. Plays the enclosed notes at the same time. The length after it is the total length (3.10) | 2–8 notes and only `>` `<`, up to the synth's polyphony | — | `'c e g'4` |
| `;` | Comment to the end of the line | — | — | `; intro` |

### 3.1 Lengths

A length is written as `n` for an `n`th note. Allowed values are numbers up to 1920 that divide the whole note (40320 ticks internally).

| Kind | Example values |
| --- | --- |
| Powers of two | 1, 2, 4, 8, 16, 32, 64, 128 |
| Triplets | 3, 6, 12, 24, 48, 96 |
| Quintuplets | 5, 10, 20, 40, 80 |
| Septuplets | 7, 14, 28, 56, 112 |
| Nonuplets | 9, 18, 36, 72, 144 |

Not allowed: numbers that do not divide the whole note, such as 11 and 13, and numbers above 1920 (write those in ticks, below).

- Each dot `.` adds half of the previous part (`4.` = quarter + eighth). If the dotted result cannot be expressed in whole ticks, it is an error.
- Without a length, the default length (`l`) is used. `c.` puts a dot on the default length.
- For tuplets, set `n` to (the length being divided) × (the number of notes). A quarter-note triplet is `12`, a septuplet `28`, a nonuplet `36`. A half-note septuplet is `14`.
- **Ticks**: writing a tick count after `%` gives that length (`c%120` is a sixteenth note). Ticks are counted with **whole note = 1920, quarter note = 480**. Usable on notes, rests, `l` and `^` (`r%45`, `l%90`, `c4^%30`). Dots are not allowed (E0302). 1–489600 (255 whole notes). 0 is E0302; too large is E0301. This corresponds to the "clock count" lengths of other MMLs.
- Inside the library, a quarter note is 10080 ticks (`pikopiko::PPQ`), 21 times the ticks written in MML (`%n`).

```mml
A l8 c d4 e. f16 g4.. r8 ; various lengths
A l12 cde cde l4 c      ; triplets
A l28 c d e f g a b     ; quarter-note septuplet
A l36 c d e f g a b > c d < ; quarter-note nonuplet
A c%120 d%360 r%480 l%240 e f ; in ticks (sixteenth, dotted eighth, quarter rest, eighth)
```

### 3.2 Pitch

`o4c` is middle C (MIDI note 60), and `o4a` is 440 Hz. The pitch is `(octave + 1) × 12 + note + accidental`; outside 0–127 it is an error. `>` **raises** the octave.

```mml
A o4 c > c < c   ; C, the C an octave up, back to the first C
A o0 c o9 g      ; c in o0 and the highest note, g in o9 (127)
```

### 3.3 `^` and `&`

- `^` adds **only length**. It does not take a pitch (`c4^16`). It also works on rests.
- `&` joins the note to the **next note**. Same pitch: one long note. Different pitch: the pitch changes without restarting the sound (legato).
- The gate `q` applies only to the last part of joined notes.

```mml
A q6 c4^8 r4^8 c4&c8 c4&e4
```

### 3.4 Tones

Tones of the default synth `basic`. Tones of other synths are in chapter 8.

| Number | Waveform |
| --- | --- |
| `@0` | Square wave (12.5% duty) |
| `@1` | Square wave (25%) |
| `@2` | Square wave (50%, default) |
| `@3` | Triangle wave |
| `@4` | Noise (the pitch changes the grain of the noise) |
| `@5` | Wave memory (32 values, rewritten with `@wave`; a triangle at first; 3.8) |

Each track plays one note at a time (write chords with several tracks). Only synths whose polyphony is 2 or more can play chords in one track (3.10).

```mml
A @1 o5 l8 cege
B @3 o3 l4 c g
C @4 o6 l16 [c r c c]2
```

### 3.5 Loops and macros

```mml
$bass = o2 l8 [c c >c< c]2
A t140 [$bass | r4]2
A [cd|ef]3 ; same as cdef cdef cd
```

- A macro may be defined after the place where it is used. A macro may call another macro, but calling itself (even indirectly) is an error.
- Changes such as the octave made inside a macro remain after the call.
- A macro that is defined but never used is a warning (W0101).
- Phrases with the same shape that differ in one part can be written once as a macro with arguments (3.23).
- **`[ … ]:17`**: repeats until the start of bar 17 (bars count from 1 at the start of the song and their length follows `#meter`, the same as `@bar`). The number of passes follows from the length of the body, and the song is exactly the same as with that count written as `]n`. The count limit of `]n` (255) does not apply.

```mml
#meter 4/4
A l4 [c d e f]:5 [g1 | a1]:8 r1 ; until the start of bar 5, then until the start of bar 8 (leaving at `|`)
B l1 [r]:5 [c]:9 d
```

- No spaces between `]`, `:` and the number (in any dialect). A missing number or 0 is E0231.
- With `|`, the last pass leaves there, and it repeats until the point where it leaves falls exactly on the start of the target bar.
- Not landing exactly on the start of the target bar is E0426: the passes do not divide evenly and go over, the track is already at or past it before starting, or the body takes no time. The message shows the length of one pass and what is left, or the current position. The body is never cut in the middle (when a partial pass is needed, write where to leave with `|`).
- In a place that is passed several times (such as inside a loop with a count), the second pass is already past the target, so it is E0426. There, use `]:+8` below.
- **`[ … ]:+8`**: repeats for 8 bars from where the repeat starts (the length of a bar follows `#meter`). How the number of passes is decided, `|`, no spaces, and E0426 when it does not divide evenly are the same as `]:17`. A missing number or 0 is E0231. It counts from the current position each time it is passed, so the same macro can be called anywhere and any number of times, and it can be written inside a loop with a count.

```mml
$hat = l8 [c]8
$sec(p, n) = [$p]:+$n
A [$hat]:+8 [$hat]:+4            ; 8 bars, then 4 bars
B $sec($hat, 8) $sec($hat, 4)    ; the same as A (macros with arguments: 3.23)
```

- Starting `]:+8` in the middle of a bar is E0426 (so that a miscounted beat before it is noticed; the message shows the current position and how far it is from the start of the bar). Write a phrase that starts mid-bar on purpose with a count (`]n`), and fill the start of bar 1 with a rest in a song with a pickup.

### 3.6 Loop point

`*` is the song's loop point, used to "repeat from after the intro" like game BGM. When looping playback is on, playback returns to the loop point at the end of the song (to the start of the song if there is no `*`).

```mml
A t140 o4 l8 c e g >c< * [d f a >d<]2 [e g b >e<]2
B o3 l2 c * d e f e
```

- At most one loop point per track. It cannot be inside a repeat `[ ]`, nor inside a macro that is expanded two or more times (E0405).
- There is one loop point for the whole song. If several tracks have a `*`, they must all be at the same time (E0406). Tracks without a `*` are fine.
- When jumping back, sounding notes stop, and tones, parameters and tempo return to their values at the loop point.
- Whether to loop is decided by the player, not by the song (`Command::SetLooping` in the library, `--loop` in the CLI).
- The song length is the end of the longest track. In looping playback all tracks jump back together at the end of the song, so shorter tracks are silent until then. In a song with a loop point this is a warning (W0107), whose message shows the rest to add to line them up.

### 3.7 Volume envelopes

To change the volume while a note sounds, define an envelope with `@env name = …` at the start of a line, and select it in a track with `@env name`. It works with every synth.

If `@` is followed by a digit it is a tone (3.4); if it is followed by a lowercase letter it is a command, and the presence of `=` decides between definition and selection. The forms `~name = …` and `~name` cannot be written (E0222; the diagnostic's suggestion shows the `@env` form).

```mml
@env pluck = 15 12 9 6 3 0               ; falls one step per frame and fades out
@env pad   = 4 8 12 15 * 13 14           ; repeats from * on until the note is released
@env soft  = 8 15 * 12 / 9:3 6:3 3:3     ; after / is the release tail
A t140 @env pluck v12 o5 l8 c d e f g4 r4
B @env soft o3 q6 l2 c e
C @env pad @3 o2 c1
```

- One frame is 1/60 s (1/50 s in songs with `#frame 50`, 6.2). It does not depend on the tempo.
- A step is `value` (0–15, one frame) or `value:frames` (frames 1–255). Separate steps and symbols with spaces (`15 * 9` is fine, `15 *9` is an error).
- The played volume is `v × value ÷ 15` (rounded). A value of 15 keeps `v` as is.
- `*` starts the repeat. While the note sounds, the part from `*` to `/` (or the end of the line) repeats. Without `*`, the last value before `/` is held. At most one `*`.
- `/` starts the release. When the note is released (end of the gate `q`, a rest, the next note), the values after `/` play in order and then the sound stops. Without `/`, the sound stops at the moment of release. At most one `/`.
- At least one value is required before `/` (the values while the note sounds). If `*` or `/` is written, at least one value is required after it.
- `@env name` takes effect from the **next note** of that track. Tracks start without an envelope. To remove one, select a flat envelope such as `@env flat = 15`.
- The envelope restarts for every new note. It does not restart on notes joined with `&`.
- If the next note comes during the release, the release is cut off (each track still plays one note at a time). The release also stops at the end of the song, so put a rest at the end if you want it heard.
- On AY / YM, tracks with `%env=1` use the hardware envelope instead (8.2).
- A definition may come after the place where it is used. An unused definition is a warning (W0104).

```mml
@env a = 15:4 12:4 9:4 6:4 * 5:8 4:8 / 3:2 2:2 1:2
@env flat = 15
A l8 @env a c d e @env flat f g @env a a4 r4
```

### 3.8 Vibrato, detune, arpeggio and tone envelope

Effects that wobble or shift the pitch. As with `@env`, define them with a name at the start of a line and select them in a track. The presence of `=` decides between definition and selection.

```mml
@vib wobble = 12 55 30                 ; after 12 frames, 5.5 Hz, 30 cents
@detune wide = 0 -20 * 20 -20          ; a list of cent values (repeats -20 and 20)
@arp maj = * 0:2 4:2 7:2               ; a list of semitones (repeats C, E, G for 2 frames each)
A @vib wobble @detune wide o4 l8 c d e f
B mp wobble g a mpof b c                ; short forms
C @arp maj o4 c2 f2 en maj g2 enof c2  ; arpeggio (and its short forms)
```

- **`@vib name = delay speed depth`**: delay = frames from the start of the note until the vibrato begins (0–255; one frame is 1/60 s, or 1/50 s with `#frame 50`), speed = in 0.1 Hz units (1–200), depth = cents (0–200). All three numbers are required.
- **`@detune name = cents …`**: a list of pitch offsets in cents (-4800–4800, ±4 octaves). Also usable for sound-effect sweeps (`@detune up = 0:2 600:2 1200:2 2400:2 4800`). `value:frames`, `*` (repeat) and `/` (release) mean the same as in `@env` (3.7).
- **`@arp name = semitones …`**: moves the pitch by a list of semitones (-48–48). Used for the chiptune "one voice sounding like a chord" arpeggio, or for the falling pitch of drums. `value:frames`, `*` and `/` mean the same as in `@env` (3.7); the length of each step is set with `value:frames`. Corresponds to ppmck's `@EN` (note envelope).
- **`@duty name = value …`**: switches the tone (the tone number such as `@1`) by a list of steps, frame by frame. On synths that select the pulse duty by tone number (such as the `basic` pulse waves), it moves the pulse width per note to animate the timbre (a staple of NES music). Values are tone numbers (0–15). `value:frames`, `*` and `/` mean the same as in `@env` (3.7), and it starts from the beginning on every note. `@duty off` removes it and returns to the tone written last (`@number`). A malformed definition (no `=`, no name, an unreadable step, a misplaced `*` `/`) is E0223, and a value outside 0–15 is E0301 (as for the other effect definitions). Which tone numbers are valid depends on the synth, as does the handling of out-of-range ones. On a synth whose tone number is not a pulse width or waveform choice (such as AY or `va`) it would switch to unrelated tones, so warning W0114 is given. It is also part of the event-sequence binary (an extension-header table and the `DUTY` command, see `docs/binary-format.md`) and sounds the same as with `Player`.
- **`@wave name = value …`**: writes a one-cycle waveform you made into the wave memory of a synth that has one (the five channels of `scc`, the wave channel of `dmg`). Exactly 32 signed 8-bit values (-128 to 127). It is used at the synth's own resolution (`scc` as it is, `dmg` the upper 4 bits). Writing `@wave name` in a track rewrites the wave memory of that track's channel at that position (even in the middle of a sounding note). A tone (`@number`, which picks a built-in waveform) also rewrites the wave memory, so whichever is written later stays. `basic` plays it as tone `@5`, and `va` plays it with `@13` and `%wt=8` (the 32 values are split into harmonics and rebuilt, so high notes do not alias). On synths without wave memory (such as AY) nothing happens, so the compiler warns (W0116). It is part of the event-sequence binary (a wave table in the extension header plus an extended instruction, see `docs/binary-format.md`) and sounds the same as with `Player`. A song can have up to 255 `@wave` definitions.
- **`@fm name = values …`**: makes your own patch for the FM synth (`fm4`). There are exactly 42 values, in the order `algorithm feedback / operator 1 / operator 2 / operator 3 / operator 4`, and one operator is the 10 values `AR DR SR RR SL TL KS ML DT AM` (`/` is only a separator for readability and may be left out). Ranges: algorithm 0–7, feedback 0–7 (applied to operator 1), AR DR SR 0–31, RR SL 0–15, TL 0–127 (larger is quieter), KS 0–3, ML 0–15 (0 means ×0.5), DT 0–7 (4–7 shift downwards), AM 0–1. A value out of range is E0301; not exactly 42 values, or not numbers, is E0223. Writing `@fm name` in a track replaces the tone of that track's channel at that point (from the next note). A tone (`@number`) also replaces the patch, so whichever is written later wins. Volume `v` still changes the carriers' level. On a synth without FM patches nothing happens, and warning W0116 is given. It goes into the event-stream binary (the FM patch table of the extension header and an extension command, `docs/binary-format.md`) and plays with the same sound as `Player`. Up to 255 `@fm` definitions per song.
- **`@wavetable name [lofi] = waveform names …`**: makes a wavetable whose frames are `@wave` waveforms (2 to 64) in the order written. Writing `@wavetable name` in a track makes a synth with wavetables (`va` `@13`) play that table, and `%wt_pos` moves from the first waveform (0) to the last (100), mixing neighbouring waveforms in between. It is the same as `%wt=9 %wt_slot=slot`: the table is placed, when it is first used in the song, in a free one of the 8 slots shared with `#wavetable` (6.5) (E0605 if none is free). Definitions that are not used take no slot. There are two ways to rebuild the waveforms: by default, smoothly from only the harmonics 32 points can hold (up to the 15th), as `@wave` does with `%wt=8`; with `lofi`, keeping the 32-step staircase shape (including the high harmonics its corners make, for the hard sound of an 8-bit wave memory). Either way harmonics are cut to match the pitch, so high notes do not alias. Waveform names are looked up when the table is used (an undefined name is E0409). Waveforms listed in a table count as used. On a synth without wavetables nothing happens, and warning W0116 is given. There is no `off`; choose another table with `%wt`.
- Vibrato, detune, arpeggio and portamento **add up** (for example, an arpeggio's +4 semitones plus a detune of -20 cents). For chords (3.10), every note gets the same offset.
- Once selected, they take effect from the **next note** of that track. Remove them with `@vib off`, `@detune off`, `@arp off`, `@duty off`. `off` is reserved for removing and cannot be used as a name in a definition (E0224). On notes joined with `&` (legato), detune and arpeggio continue without restarting.
- A definition may come after the place where it is used. An unused definition is a warning (W0105).
- **Short forms**: aliases matching other MML dialects. They mean exactly the same as the `@` forms and can be written in the standard dialect too.

| Short form | Same as |
| --- | --- |
| `mp name` | `@vib name` |
| `mpof` | `@vib off` |
| `ep name` | `@detune name` |
| `epof` | `@detune off` |
| `en name` | `@arp name` |
| `enof` | `@arp off` |

- Definitions are written only in the `@` form (`mp name = …` is not allowed). The specification and the diagnostics' suggestions show the `@` form.
- **Current implementation**: in `Player` (`play`, `render`), vibrato, detune and arpeggio affect the sound. Portamento `{ }` is in 3.9. Songs using vibrato, detune, portamento or arpeggio can be built with `pikopiko build` into the event binary format; `Sequencer` plays them sample-for-sample the same as `Player` ([binary-format.md](https://github.com/lovelygenerator/pikopiko/blob/main/docs/binary-format.md)).
- **AY / YM limitation**: the period registers are integers, so the higher the note, the coarser the pitch steps; a shallow vibrato sounds stepped.
- **Notes the pitch effects do not affect**: on the following notes, vibrato, detune, arpeggio and portamento have no (or almost no) effect on the pitch. Using them there is warned about once per track, at the first place (W0106).
  - Tones without a pitch, such as noise only (`@1`) on AY / YM. The `basic` noise (`@4`) changes its grain with the pitch, so it is affected.
  - The AY / YM **buzz sound**: a track with `%env=1` whose hardware envelope is a repeating shape (`%env_shape` 8, 10, 12 or 14) repeating at 20 Hz or faster. The audible pitch is set by the envelope period. The repeat rate is clock ÷ (256 × `%env_period`) for the saw shapes (8, 12) and half of that for the triangle shapes (10, 14). Slower repeats are volume wobble (tremolo), so they are not warned about.

```mml
@vib w = 12 55 30
@detune d = 0 -20:2 * 20 / -50:3
@arp m = * 0:3 3:3 7:3
A @vib w @detune d c4 @vib off @detune off d4
B mp w e4 mpof f4
C @arp m c2 @arp off c2 en m e2 enof e2
```

```mml
@duty p = 0:2 * 1:2 2:2
A @duty p o4 l8 c d e f @duty off g a
```

```mml
@wave sine = 0 25 49 71 90 106 117 125 127 125 117 106 90 71 49 25 0 -25 -49 -71 -90 -106 -117 -125 -127 -125 -117 -106 -90 -71 -49 -25
A @wave sine o4 l8 c d e f
```

```mml error=E0223
@wave sine = 0 25 49 71 90 106 117 125 127 125 117 106 90 71 49 25 0 -25 -49 -71 -90 -106 -117 -125 -127 -125 -117 -106 -90 -71 -49 -25
@wavetable one = sine
A @wave sine c
```

```text
#synth fm4
@fm bell = 4 5 / 31 10 0 7 4 30 0 2 3 0 / 31 12 2 6 5 0 0 1 3 0 / 31 10 0 7 4 30 0 7 3 0 / 31 14 3 6 6 0 0 1 3 0
A @fm bell o5 l8 c e g >c
```

```mml error=E0223
@fm short = 4 5 / 31 10 0 7 4 30 0 2 3 0
A @fm short c
```

### 3.9 Portamento

Smoothly connects two notes. Enclose two notes in `{ }`, as in `{c e}4`; **the length after it is the total length**. No definition is needed.

```mml
A t120 o4 {c e}4 g4        ; slide from c to e, then g
A o4 l8 {e c}4 {c >c}2     ; a downward slide, and one octave up with > in between
```

- Only two notes (accidentals allowed, no lengths) and `>` `<` **between** the two notes may be written inside. Anything else is an error (E0225). In MCK and ppmck `{ccc}4` is a tuplet, but in pikopiko `{ }` is portamento **in every dialect**; with three or more notes, E0225 shows how to write a tuplet (with lengths, as in `c12 c12 c12`). A `>` `<` between the notes changes the second note's octave and remains afterwards (in `{c >c}4 d`, the `d` is the upper `d`).
- The first note sounds and, **while it sounds** (the length including the gate `q`), moves linearly to the second note's pitch and then holds it. The sound stays the first note's, so tone, volume and envelopes behave as for a single note. The movement is in cents, not semitone steps.
- The slide time is set in frames (1/60 s, or 1/50 s with `#frame 50`) from the tempo at expansion time (including `t` in any track). It does not follow the playback tempo multiplier.
- `^` can extend it (`{c e}4^4`; the slide time stays the `{ }` length and the target pitch is held afterwards). It cannot be joined with `&` (E0210). If both notes have the same pitch, it is just a note.
- It adds up with vibrato and detune. The slide offset is gone on the next note.
- When the slide goes outside what the synth can produce, the pitch during the slide follows the synth's steps (coarse in AY's high range).
- A pitch outside 0–127 is E0304; an octave outside 0–9 is E0305.

```mml
A t120 q6 o4 {c e}4 r4 {g >c}2
```

### 3.10 Chords

Plays several notes at the same time. Enclose notes in single quotes `'`, as in `'c e g'4`; **the length after it is the total length**.

```text
#synth va
A t140 @1 o4 l2 'c e g' 'c f a' 'd g b' 'c e g > c'
```

- The number of notes one track can play at once (polyphony) is set per synth; exceeding it is an error (E0506). **All built-in synths (`basic`, `ay-3-8912`, `ym2149`, `buzzer`) have a polyphony of 1**, so chords cannot be used with them (write separate tracks). The extension synth `va` has 8 (user guide, chapter 19). Check the polyphony with `pikopiko synths`.
- Only notes (accidentals allowed, no lengths) and `>` `<` may be written inside. Spaces are optional (`'ceg'` is the same). 2–8 notes. Anything else is an error (E0226). Close the `'` on the same line.
- A `>` `<` inside changes the octave of the notes after it, but **does not remain after the chord**. After the chord the octave returns to what it was before (in `o4 'c e g > c'2 'd f a > d'2 e4`, the second chord and the final `e` both start from o4). This differs from `>` `<` inside portamento `{ }`, which remain (3.9): a chord is stacked notes, portamento is melodic movement.
- `^` can extend it (`'c e g'4^8`).
- A chord that follows the previous note with no gap (with `q8`) still releases the previous note and plays as a new note (the same as single notes; the synth starts its envelope again). To join it to the previous note (a single note or a chord) without releasing, write `&` before the chord (`'c e g'4 & 'c f a'4`, `c4 & 'c e g'4`). A joined chord is passed to the synth as joined, and the synth handles the transition (for example, notes in both chords keep sounding and only the changed notes are swapped). After a chord, `&` must be followed by a chord (a single note or a rest is E0210; extend a chord with `^`).
- Volume, tone, parameters, volume envelope, vibrato and detune apply equally to all notes of the chord. A chord is always a new note, so envelopes and vibrato restart.
- A note whose pitch is outside 0–127 is E0304; an octave outside 0–9 is E0305.
- The event binary (`pikopiko build`) has no chord instruction, so songs with chords cannot be built into it.
- Chord notations of other MMLs are not accepted. Sakura (sakuramml) backquotes `` `ceg` `` are an error (E0227) that points to `'`. Some MMLs write `[ceg]4`, but pikopiko reads it as a repeat (3.5), so be careful. In every dialect chords are written `'c e g'` (chapter 7).

```mml error=E0506
A o4 'c e g'4
```

### 3.11 Transpose and relative volume

```mml
$riff = l8 c e g e
A $riff k5 $riff k0 $riff          ; only the second one is 5 semitones up (from F)
B v12 [v-2 c4]5                    ; 2 quieter on every pass (10, 8, 6, 4, 2)
```

- **`k-3` / `k3`**: shifts the pitch of the following notes, portamentos and chords in semitones (-24–24, default 0). It is **absolute** and does not add to the previous `k` (`k3 k3` is 3 semitones). Written inside a macro, it does not add to the caller's `k`, and like `o` it remains after the macro. Reset with `k0`. Corresponds to ppmck's `K`. Positive values take no `+` (`k+3` is E0212; `+` is for relative volume).
- If the shifted pitch is outside 0–127, it is E0304. This is different from `pikopiko::composer::edit::transpose` in the library (which rewrites the MML text); `k` does not rewrite anything.
- **`v+2` / `v-2`**: adds to / subtracts from the current volume (by 1–15). If the result is outside 0–15, it stops at the edge (0 or 15) with warning W0108. Inside a loop it applies on every pass, which is handy for fade-ins and fade-outs.
- Both are resolved at expansion time (`k` into pitches, `v+` `v-` into volumes), so the event binary format does not change.
- Volume has 16 steps (0–15) on every synth. For finer control on the extension synth `va`, use the synth's `%` parameters.

### 3.12 Decimal tempos, accelerando and ritardando

```mml
A t128.5 l8 c d e f g a b > c   ; a decimal tempo
B t120 c4 t60,1 c1              ; after a quarter note, from 120 to 60 over a whole note (ritardando)
C t100 c2 t140,2. c2.           ; to 140 over a dotted half note (accelerando)
```

- **Decimal tempos**: up to two decimal places, as in `t128.5` and `t89.25` (1–999.99). A third decimal place is an error (E0301; no rounding). No digit after the decimal point is E0202.
- **Accelerando / ritardando `ttarget,length`**: changes linearly from the current tempo (the tempo in effect at that point, from any track) to the target tempo over the length after `,`. The length is written as for `l` (dots and tick lengths `%n` allowed). Like `t`, it does not advance time.
  - In practice, the change is split every thirty-second note (60 ticks), and each section uses the tempo at its start. The target tempo is reached at the end. The sections are computed with integers at expansion time, so it sounds the same everywhere.
  - If another `t` (from any track) comes during the change, the change stops there and that tempo is used.
  - The part beyond the end of the song is not used.
  - It must not cross the loop point `*` (E0411). End it before the loop point or start it at the loop point.
- There is one tempo for the whole song (chapter 4). Whichever track it is written in, it changes the tempo of the whole song.
- Songs using decimal tempos (including decimal tempos in the middle of an accelerando or ritardando) can also be built by `pikopiko build` into the event binary format ([binary-format.md](https://github.com/lovelygenerator/pikopiko/blob/main/docs/binary-format.md)).

```mml error=E0411
A c4 t140,2 c4 * c2
```

### 3.13 Moving parameters over time

```mml
#synth ay
A %noise=0 @1 o4 c4 %noise=31,1 c1   ; noise period from 0 to 31 over a whole note
B %pan=0 %pan=16,2. c1               ; left to right over a dotted half note
```

- **`%name=target,length`**: changes a synth parameter (chapter 8) linearly from its current value to the target over the length after `,`. The length is written as for `l` (dots and tick lengths `%n` allowed). Like `ttarget,length` (3.12), it does not advance time. The target must be within the parameter's range (otherwise E0301).
  - The current value is the value in effect at that point. Track parameters look at the same track; whole-synth parameters look at whatever any track wrote. If nothing was written yet, it is the synth's default.
  - In practice, the change is split every sixty-fourth note (30 ticks), and each section uses the value at its start (integer, rounded down). Steps equal to the previous one are not placed. The target is reached at the end. The sections are computed with integers at expansion time, so it sounds the same everywhere.
  - If the same parameter is written during the change (`%name=value` or `%name=value,length`; for whole-synth parameters, in any track), the change stops there and the written value is used.
  - Something written later at the same position (back to back, without advancing time) also stops it. `%cutoff=127,1 %cutoff=40,1` does not mean "up, then down": the first change is cut off before it does anything and only the second one applies (W0112). To change in sequence, write the next change after a note (`%cutoff=127,1 c1 %cutoff=40,1 c1`).
  - The part beyond the end of the song is not used.
  - It must not cross the loop point `*` (E0412). End it before the loop point or start it at the loop point.
- It works with any synth's parameters. Use it for expression, such as opening the filter (`%cutoff`) of the extension synth `va` or changing the reverb amount. It is expanded into a series of `%name=value`, so the event binary format does not change (it only grows by the number of steps).

```mml error=E0412
#synth ay
A c4 %noise=9,2 c4 * c2
```

```mml error=W0112
#synth ay
A %noise=31,1 %noise=0,1 c1
```

### 3.14 Gate cut

```mml
A t140 l8 q%30 c d e f g4 r4   ; every note is released 30 ticks (a sixty-fourth note) early
B q6 q%15 o3 c2 g2             ; first shortened to 6/8 by q6, then 15 ticks taken off
```

- **`q%n`**: releases the end of the note `n` ticks early (whole note = 1920, the same unit as the tick length `c%120`). 0–1920. `q%0` cuts nothing (default).
- It is a state separate from `q` (a ratio), and both apply. The length is first shortened to length × q/8 by `q`, then `q%n` is subtracted. Writing `q` does not change `q%n`, and vice versa.
- If the result is shorter than 1 tick, the note sounds for 1 tick (notes never disappear).
- For notes joined with `&`, it applies only to the end of the whole joined note (like `q`). Portamento (3.9) moves within the shortened sounding time.
- `q` and `q%n` apply to the notes written after them. Changing them after a note does not change the length of that note (in `A q6 c4 q8 c4`, the first note is 6/8 long).
- Since it cuts the same amount regardless of length, use it to give notes of every length the same crispness (`q` cuts more from longer notes).

### 3.15 Markers and bar checks

```mml
#meter 4/4
A t140 l4 @mark intro c e g e @mark verse c d e f g1 @mark chorus [c e g >c<]2
B o3 l1 c c g g c c
```

- **`@mark name`**: names that position (tick) of the track. The name starts with a lowercase letter and may contain lowercase letters, digits and `_` (missing or malformed: E0229). It does not affect the sound.
- It can be written in any track. A track can have each name only once (two of them: E0413). It cannot be written inside a loop `[ ]` or a macro (it would be passed several times, so the position is not unique; E0414).
- Writing the same name in several tracks checks that the sections start together. At the same position it is still one marker; at different positions it is E0418 (showing which track is off and by how much; only the first one per track).
- Games use markers to jump (immediately, at the next beat, at the next bar, at the end of the song) and to be notified when a marker is passed (see the user guide). It is different from the loop point `*` and does not affect how the song repeats.
- Beats and bars are counted according to `#meter` (chapter 6; default 4/4, bars counted from the start of the song).
- Markers are not included in the event binary.

```mml
A t140 l4 c d e f @bar 2 g a b > c < @bar 3 [c d e f @bar]2
B l1 c @bar 2 d @bar 3 e f
```

- **`@bar`**: checks that this is the start of some bar. **`@bar 9`**: checks that this is the start of bar 9 (bars count from 1 at the start of the song; their length follows `#meter`). It does not affect the sound and is not included in the event binary.
- If the expanded position does not match, warning W0113. The message shows the current position (bar and beat) and how much is missing or extra before it, written as a rest (`r4` etc.). A `@bar` without a number shows both the too-long and the too-short case.
- It can be written inside loops `[ ]` and macros (it is checked every time it is passed, and only the first mismatch per track is reported; the message names the track, so for a `@bar` inside a macro you can tell which track used it when it went off). Once a track is off, later `@bar` warnings in that track are not reported until a numbered `@bar` matches again (they only repeat the earlier error and disappear when the first one is fixed). A `@bar` at the end of a phrase macro catches miscounted phrase lengths. A numbered `@bar 9` can match only one place, so use the plain form where it is passed several times.
- A number of 0 or a non-number is E0231.
- Where a repeat until a bar `]:9` (3.5) lands counts as a matching numbered `@bar 9` (there is no need to write `@bar 9` after it). A repeat for a number of bars `]:+8` counts as a matching `@bar` without a number: a whole bar miscounted before it is not an error, so write a numbered `@bar` where you want to check that.

### 3.16 Shots

```mml
@shot hit = basic @1 o4 c16
@shot zap = basic @0 o6 l64 c < c < c
A t140 o2 l4 [c !hit c c !hit,8 c]2
B o5 l2 c !zap e g
```

- **`@shot name = synth MML`** (at the start of a line): defines a short named sound (a shot). The right-hand side is a synth name followed by one track of MML for that synth (checked and expanded like track `A` of a song with `#synth synth`). The name starts with a lowercase letter and may contain lowercase letters, digits and `_`. A malformed definition is E0230; two definitions with the same name are E0416.
- The right-hand side can use the song's definitions (macros, `@env`, and pitch effects such as `@vib`) and `#frame`. Without `t` in the right-hand side, it plays at the tempo at the start of the song. Shots cannot be played inside the right-hand side (E0230). The right-hand side can be up to 10 seconds long (E0417). An unavailable synth is E0501.
- **`@shot name duck = synth MML`**: each time the shot plays, the song's synth is notified (a synth with a sidechain ducks as it does for its kick tones; `%duck` of the extension synth `va`).
- **`!name`**: plays the shot at that position of the track. It does not advance time (`c4 !hit` and `!hit c4` play at the same position). `!name,volume` sets the volume (0–15); without it, the track's current `v` is used. An undefined name is E0415. It can be written inside loops and macros. A shot that is defined but never played is W0111.
- Shots are rendered in advance and mixed on top of the song's synth. Their pitch and pan are as rendered, and they do not pass through the song synth's effects (a synth with a limiter mixes them in before its final stage, such as saturation and the limiter, so they do not clip; the extension synth `va` does this). They follow track mute/solo and the overall volume. Up to 8 shots sound at the same time in the whole song (the oldest one stops when exceeded).
- Shots are not included in the event binary (PC playback only).

### 3.17 Swing

```mml
#swing 8 62
A t90 l8 o4 c e g e c e g e
B t90 @swing off l8 o3 c4 g4 c4 g4
```

- **`#swing unit percent`** (whole song) and **`@swing unit percent`** (inside a track, from that point on): delays the off-beat notes so the rhythm bounces. The unit is 8 (eighth notes) or 16 (sixteenth notes), and the percent is 50–75 (out of range or not a number is E0228).
- Two notes of the unit form a pair, and the percent is the share of the pair taken by the first note. 50 leaves the timing as is, about 66 is a 2:1 triplet feel, 58–62 is a gentle bounce. The start and end of a pair do not move, so beats, bar positions, `@bar` and the length of the song do not change.
- **`@swing off`**: turns swing off for that track (cancels `#swing`). Use it to swing only the hi-hat, or to keep the bass straight. `@swing 8 58` changes the amount instead.
- The timing is shifted after expansion, only for note starts and ends, chords and shots; tempo changes are not shifted. The event binary carries the shifted times as they are (the binary format does not change).
- `#swing` can appear once (a second one is E0218) and cannot come after the body (E0217). The contents of `@shot` are not swung.
- Do not apply it on top of notes you already wrote with triplets (`x6` etc.); they would swing twice.

### 3.18 Layers (stacking timbres)

```text
#synth va
@layer body = @13 %wt=2 %cutoff=70 %attack=30 %release=60 %lay_level=80
@layer air  = @4 %hpf=90 %attack=0 %decay=20 %sustain=10 %lay_level=25
A t120 @1 %voices=9 @layer2 body @layer3 air o4 'c e g'1
A @layer3 off 'd f a'1
```

- **`@layer name = timbre`** (at the start of a line): defines a timbre (layer) to stack on a track. The right-hand side is a timbre for one track only (`@n`, `%name=value` and macros). The name starts with a lowercase letter and may contain lowercase letters, digits and `_`. A malformed definition is E0232, the same name twice is E0420, and `off` cannot be used (E0224). Notes, rests, values that change over time (`%name=value,length`), `@env` and the like on the right-hand side are E0421. A layer that is defined but never used is W0118.
- **`@layer2 name`** and **`@layer3 name`**: stack the layer on the track (the track itself is layer 1). Takes effect from the next note. `@layer2 off` removes it. The number is 2 or 3, written right after `@layer` with no space (anything else is E0232). An undefined layer is E0419. Selecting again later in the song resets that layer's timbre to the new definition.
- A layer is expanded into a **hidden track** that copies the track's performance (notes, rests, `&`, chords, `v`, `k`, `q`, `@env`, `@vib`, `@detune`, `@arp` and portamento), so the notes never drift apart. The timbre (`@n`, `%`, `@duty`, `@wave`, `@wavetable`, `@fm`) and shots are not copied. Performance parameters (`%expr`, `%humanize`, `%hum_time`, `%macro1` to `%macro3`, the damper pedal `%pedal`, and the overall brightness `%tone_bright` and length `%tone_len`) are copied (writing `%pedal=0` on the track stops the ring of its layers at the same point).
- Hidden tracks come after the written tracks (named `track:layer number`, such as `A:2`). From the library, `Song::layer_parent` gives the parent track.
- Notes that start after the layer is removed are not played. Notes that started before are released where the track releases them.
- Only synths with a layer input (`lay_of`) can have layers (currently the extension synth `va`). Other synths give W0117 and ignore them. See the synth's description for how layers are mixed and for the per-layer values (volume, key and velocity ranges and so on). Layers cannot be selected inside a shot (E0232).

### 3.19 Rolls

```mml
A t120 o2 v5 e1:32,14 e4 r2.
B t120 o5 v8 g2:16 g2:8,4
```

- **`length:division`**: written right after the length of a note or chord, repeats it for that length in strokes of the division (timpani and snare rolls, string tremolo, repeated notes). `e1:32` is the same as 32 `e32` in a row. The division is written like a length (number and dots, or `%` ticks).
- **`,target`** (0–15): the first stroke uses the current `v` and the last one the target, with the volume moving in a straight line one stroke at a time (rounded to integers). The track's `v` stays at the target after the roll. With a single stroke, it plays at the target.
- The length is the length written on the note (or the default length from `l`); anything added with `^` is not included. If the length is not divisible by the division, or the division is longer, it is E0233 and the note plays once without a roll. More than 256 strokes is W0119.
- Rolls are expanded into notes when the song is compiled, so they play on every synth and go into the event-sequence binary as they are (the binary format does not change). `q`, `q%`, `k`, `@env` and so on apply to each stroke, and swing applies just as it would to notes written out by hand.
- A roll cannot follow a rest or a portamento `{ }` (E0233). A roll cannot be extended with `^` (E0204), nor joined with `&` before or after it (E0210).

### 3.20 Buses, outputs and mixer values

```text
#synth va
#bus drums %trim=50 %comp=60 %comp_mix=35 %bus=glue
#bus glue %fader=90
A t120 @5 %bus=drums o2 c4 c4
B t120 @6 %bus=drums r4 c4
C t120 @1 %mix.pan=4 o4 e4 g4
```

These can be written with synths that use the track mixer (per-track effects, volume, pan and sends): `va`, `sfx` and `sfx-hd`, and with the chip synths when played on a PC (`basic`, `ay-3-8912`, `ym2149`, `2a03`, `dmg`, `scc`, `sn76489`, `fm4`, `pcm`).

- **`#bus name %name=value…`** (a directive, chapter 6): defines a bus that makes no sound. The name starts with a lowercase letter and uses lowercase letters, digits and `_` (a malformed name or the same name twice is E0234). The values are track mixer values only (`trim`, `fader`, `comp`, `comp_mix`, `eq…`, `tdrive`, `rev`, `dly`, `cho`, `bus` and so on; a timbre value of the synth is E0504, out of range is E0301). The values are fixed at the start of the song and do not change on the way (to change them on the way, make a track of rests only and send to it with `%bus=number`).
- **`%bus=name`**: sends the track's sound, after its effects, to that bus. The bus applies the effects of its values to the gathered sound and then sends it to the master. An undefined name is E0422. A bus can also have `%bus=name` and send to another bus (a loop is E0423). Only `%bus` takes a name as its value (others are E0219).
- A bus is a hidden track added at the end of the song (named `#drums`) and counts as a track. Tracks, layers and used buses together can be at most the smaller of the synth's track limit and 32 (more is E0503; with the chip synths, buses may go beyond the synth's channels, up to 32 in total). A bus that no track sends to with `%bus=name` is not added (W0121).
- **`%mix.name=value`**: writes a track mixer value. Even when the synth has a parameter of the same name, it writes the mixer value. A name the mixer does not have is E0504. A name the synth also has (`pan` of the chip synths) written as `%name` sets the synth's value (the real hardware's routing); write the mixer value as `%mix.name` (the synth's list shows it as `mix.pan`). With synths that do not use the track mixer (`buzzer`), `#bus`, `#out` and `%mix.name` have no effect (W0120).
- **Chip synths**: only a song that writes mixer values, buses or outputs passes each channel's sound (after the synth's own pan and volume) through the track mixer. Other songs sound the same as before. Songs on the chip synths get no limiter (as before). In the binary for microcontrollers (`build`), mixer values and buses are not used (the synth mixes the channels itself; `build` reports W0122).
- **`#out name %name=value…`** (a directive, chapter 6): defines an **output** of the song. Its form, name, values, being a hidden track and the way to send to it (`%bus=name`) are the same as `#bus`, and buses and outputs share one set of names (the name of a bus again is E0234). The difference: when the side that plays the song (such as the game-wide mixer) connects the output, its sound leaves the song without going through the song's final stage (the master effects and the limiter; the master volume `%master` still applies). When it is not connected, it sounds the same as `#bus`. Where it connects is not written in the song (the library's `MixerHandle::route_out` and `Player::route_out`).
- **`%out=name`**: sends to an output. It sends the same way as `%bus=name`, and checks that the target is an output defined with `#out` (the name of a `#bus` or a number is E0424, an undefined name is E0422). It can be written on tracks and on buses. Sending to an output with `%bus=name` also works.
- An output cannot send to another bus (`%bus` or `%out` in the values of an output is E0424, because its sound leaves the song). A bus can send to an output. A song can have up to 8 outputs (more is E0424). Sends to reverb, delay and chorus from an output's track still return to the song's master.

```text
#synth va
#out drums %comp=60
#bus kit %trim=80 %out=drums
A t120 @5 %bus=kit o2 l4 c c c c
B t120 @6 %out=drums r4 c r4 c
C t120 @1 o4 e2 g2
```

### 3.21 Lyrics

```text
#synth voice
A t100 @1 o4 l4 c d e f e d c r
#lyrics A ka e ru no u ta ga
```

Gives lyrics to a track of a singing synth (`voice`; see the chapter on the singing synth in the user guide).

- **`#lyrics track lyrics`** (a directive, chapter 6): assigns the syllables of the lyrics, in the order written, one to each note of the track (one letter `A` to `Z`). It can be written any number of times; lines for the same track are read in order. It may also appear in the middle of the body (so it can sit next to the melody). A missing or malformed track name is E0235.
- Write the lyrics in hiragana, katakana or romaji. Each syllable is one mora and goes to one note. The available sounds are the plain kana (the a, ka, sa, ta, na, ha, ma, ya, ra and wa rows and wo), the voiced kana (the ga, za, da and ba rows), the p sounds (the pa row), contracted sounds (a kana of the i column followed by a small ya, yu or yo: the kya, sha, cha, nya, hya, mya, rya, gya, ja, bya and pya rows; one syllable), the moraic nasal `ん` (one syllable) and the small tsu `っ`. `ぢ` and `づ` are sung like `じ` and `ず`. Spaces and `、` `。` are skipped. Sounds written with a small a, i, u, e or o kana (fa, ti and so on) and `ゔ` are E0235.
- Romaji is read the way a Japanese input method reads it, joined (`kaeru`) or separated by spaces. `si` and `shi` are `し`, `ti` and `chi` are `ち`, `tu` and `tsu` are `つ`, `hu` and `fu` are `ふ`, `zi` and `ji` are `じ`, `di` and `du` are `ぢ` and `づ`. Contracted sounds are `kya`, `sha` (`sya`), `cha` (`tya`), `ja` (`zya`, `jya`) and so on. `ん` is `nn`, `n'`, or an `n` followed by neither a vowel nor `y` (`hon`, `honda`). An `n` followed by a vowel is the na row, so "konnichiwa" is written `konnnichiha` or `kon'nichiha` (`konnichiha` reads as `こんいちは`). `っ` is a doubled consonant (`gakkou`, `kitte`; before `ち`, `tch` or `cch`).
- `っ` makes no syllable and takes no note. It closes the end of the previous syllable (80 ms or 40% of that note, whichever is shorter), silencing the voice, and the consonant of the next syllable bursts on the beat (`がっこう` takes three notes: `が`, `こ`, `う`). If the next syllable comes after a rest or the lyrics end, the voice stops abruptly at the glottis (`あっ`). `っ` with no syllable before it is E0235.
- The sound of `ん` depends on the next syllable: m with closed lips before the ma, ba and pa rows, n before the ta, da, na, ra and za rows, ŋ before the ka and ga rows, and a nasalized vowel before vowels and the ya, wa, sa and ha rows and at the end of a phrase (before a rest or at the end of the lyrics).
- `ー` (`-`) is a syllable that extends the vowel of the previous syllable (`らー` is "ra", "a"; `きゃー` is "kya", "a"; `んー` is "n", "n"). Without a previous syllable it is E0235.
- A syllable goes to a note played after the previous sound has stopped. A note joined with `&` keeps the previous syllable and only changes the pitch (one syllable sung over several notes). Rests take no syllable. The second and later passes of a loop (`[ ]`) take the following lyrics.
- More or fewer syllables than notes is W0125 (with fewer, the remaining notes sing the vowel of the previous syllable).
- Lyrics for a track of a synth that cannot sing are E0508.

### 3.22 Ornaments

```mml
A t110 l8 o5 (e)d4 f+ a4 (b)a f+ d4.:roll e4:cut d
B t110 l8 o5 @grace %20 (a g)f+4 e d4:tap r4.
C t110 l8 o4 d4.:cran f+4:slide a d4. r4.
```

Writes the ornaments of Irish and Celtic whistles, pipes and fiddles: notes of the same pitch are separated not by tonguing but by a momentary note of another pitch.

- **Grace notes `(note …)`**: write notes without lengths (1–4) and `>` `<` inside the parentheses, and the main note right after the closing `)` with no space. The notes inside play in turn for the grace length each and slur into the main note (the same as `&`; the synth changes the pitch without cutting the sound). The grace notes take their time from the head of the main note (the grace note falls on the beat). `(e)d4` is the same as `e%30&d%450`. `>` `<` inside the parentheses do not remain after them (as in chords).
- **Named ornaments**: write `:cut` (a grace note 2 semitones above), `:tap` (a grace note 2 semitones below) `:roll` (a roll), `:cran` (a cran) or `:slide` (a slide) right after the length of a note. `d4:cut` is `(e)d4` and `d4:tap` is `(c)d4`. For other intervals in other keys or on other instruments, write grace notes `( )`.
- **`:roll`**: a length whose third is a power-of-two note (a dotted length such as `d4.`) is split into 3: "main, cut + main, tap + main" (a long roll); any other length is split into 2: "cut + main, tap + main" (a short roll). All parts are slurred. `d4.:roll` is the same as `d8&e%30&d%210&c%30&d%210`. It is different from the roll `:division` (3.19).
- **`:cran`**: the main note is split into 4 (any remainder goes to the last part), and the 2nd to 4th parts start with cuts 7, 5 and 4 semitones above (A, G and F# on a low D; an ornament for the low notes of the pipes). All parts are slurred. `d4.:cran` is the same as `d%180&a%30&d%150&g%30&d%150&f+%30&d%150`.
- **`:slide`**: the note 2 semitones below plays for two grace notes while sliding up to the main pitch (the same motion as portamento `{ }`), and the rest is slurred into the main note. `d4:slide` slides like `{c d}%60` and slurs into `d%420` (a form you cannot write by hand, since `&` cannot follow a portamento).
- **`@grace length`**: the length of one grace note from this point of the track (a 64th note by default; about 31 ms at t120). Write the length as a number with dots or as ticks with `%`.
- When the grace notes are as long as or longer than the main note (one part of it for a roll or a cran, two grace notes for a slide) or the roll cannot be split, it is E0236 and the note plays once without the ornament. Malformed ornaments (an unclosed `(`, a length or something other than a note inside, not 1–4 notes, no main note after `)`, a named ornament on a chord, an unknown name, a roll `:` or a named ornament on a note with grace notes, no length after `@grace`) are also E0236.
- After an ornament, the main note can be extended with `^` and joined with `&` as usual, and an ornament can follow `&`. Ornaments are expanded into notes when the song is compiled, so they play on every synth and go into the event-sequence binary as they are (the binary format does not change). `q`, `k`, `@env` and so on apply to the expanded notes.

### 3.23 Macros with arguments

```mml
$hit(x) = ${x}4 r8 ${x}8 r4 ${x}4                 ; definition: ( ) right after the name (no space)
$prog(p, h) = k0 $p k-4 $p k1 $h k0

$bass = o2 l8 [c c >c< c]2
$half = o2 c2 c2
A t140 l4 $hit(c) $hit(> e) < $hit(g)
B $prog($bass, $half)                              ; the name of a macro can be passed too
```

Write phrases with the same shape once, and write only what differs at the call. **A call is the same as writing the body there by hand with the arguments filled in**: changes such as the octave remain after the call, and `&`, `@bar` and swing continue through it. The sound and the event binary are the same as when written by hand.

- **Definition** `$name(parameter, …) = body`: parameter names use letters, digits and `_` like macros, 1–8 of them. A macro without arguments is written `$name = …` as before.
- **Call** `$name(argument, …)`: `(` follows the name with no space, and everything up to `)` is on the same line. Arguments are separated by `,`, and spaces around them are ignored. A different number of arguments than in the definition, or no `( )`, is E0425.
- **In the body**, write `$parameter`. **When a letter, digit or `_` follows directly, write `${parameter}`** (`$x4` means "the macro named `x4`"). `${ }` is only for parameters.
- Arguments are inserted as they are, token by token, so besides notes and chords (`'$x'4`) they can be the numbers of `o$n`, `v$n`, `l$n`, `]$n`, `]:$n` and `]:+$n`, lengths, and macro names. They cannot yet be the values and names in `%name=value`, `@env name` and `!name` (put those in a macro and pass the macro).
- A `,` that is not inside `( )` separates arguments. Put anything that contains `,` (`%cutoff=100,1`, `!hit,8`) in a macro and pass the macro.
- An argument must be closed within itself. E0237 covers a pair of `[ ]`, `( )`, `{ }` or `' '` that does not match, `|` outside a loop, an empty argument, a missing `)`, a malformed or repeated parameter name, 9 or more parameters, and a malformed `${ }`.
- In the body, a parameter wins over a macro with the same name. A `$name` written in an argument keeps its meaning at the call.
- Right after a macro without parameters (or an undefined name), `(` starts grace notes (3.22) as before, as in `$riff(e)d4`.
- The body can call other macros with arguments. Calling itself is E0402 even with different arguments. More than 32 nested calls, or more than 262,144 filled-in tokens in one song, is E0404.
- An error in the body points at the line of the definition, and its message also names the line of the call. An error in an argument points inside the call. The same error is reported only once however many times the macro is called.
- It can be called on the right-hand side of `@shot` and `@layer` too. For definitions read with `#include`, the body is read in the dialect of its file and the arguments in the dialect of the caller. `@mark` is E0414, and `*` passed twice or more is E0405 (the same as ordinary macros).

## 4. Initial state

Each track starts in the state `o4 l4 v12 q8 q%0 k0`, without envelopes, with the synth's default tone (`@2` for `basic`). There is one tempo for the whole song, `t120` by default. A `t` in any track changes the tempo of the whole song from that point.

## 5. Diagnostic codes

Once defined, the meaning of a code never changes. A diagnostic with a `suggestion` can often be fixed by replacing the marked text with that string.

| Code | Severity | Meaning |
| --- | --- | --- |
| E0101 | error | Unsupported character |
| E0102 | error | Uppercase command (write commands in lowercase) |
| E0103 | error | Number too large |
| E0104 | error | `#` is not allowed (write sharps with `+`) |
| E0201 | error | No track name at the start of the line |
| E0202 | error | A number is required right after the command |
| E0203 | error | A loop count is required right after `]` |
| E0204 | error | `^` has no preceding note or rest |
| E0205 | error | `\|` outside a loop |
| E0206 | error | More than one `\|` in a loop |
| E0207 | error | `[` is not closed |
| E0208 | error | `]` without a matching `[` |
| E0209 | error | Missing or invalid macro name |
| E0210 | error | `&` is not between two notes (chord to chord and note to chord can be joined; chord to single note cannot) |
| E0212 | error | Number, dot or accidental not attached to any command |
| E0213 | error | More than one accidental |
| E0214 | error | No space after the track name |
| E0215 | error | Unknown directive |
| E0216 | error | Unknown dialect |
| E0217 | error | Directive after track or macro lines |
| E0218 | error | The same directive appears twice |
| E0219 | error | Not in the form `%name=number` (only `%bus` takes a name as its value; 3.20) |
| E0220 | error | No envelope name after `~` or `@env` |
| E0221 | error | Malformed volume envelope (`@env`) definition (no `=`, unreadable step, misplaced `*` `/`, empty part, more than 255 steps) |
| E0222 | error | The old `~name` syntax was removed (write `@env name`) |
| E0223 | error | Malformed definition or name of `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@fm` (including the short forms; for `@wave`, not exactly 32 numbers, or not numbers; for `@fm`, not exactly 42 numbers, or not numbers; for `@wavetable`, not 2 to 64 names, or a word that is not a name) |
| E0224 | error | `off` is reserved and cannot name a vibrato, detune, arpeggio, tone envelope or layer |
| E0225 | error | Malformed portamento `{ }` (not exactly two notes, a length inside, something not allowed inside, not closed, `}` without a matching `{`) |
| E0226 | error | Malformed chord `' '` (one note or fewer, or nine or more, a length inside, something not allowed inside, not closed on the same line) |
| E0227 | error | Chord enclosed in backquotes (write `'c e g'`) |
| E0228 | error | Missing or invalid directive value (chapter 6) |
| E0229 | error | Missing or malformed marker name for `@mark` (3.15) |
| E0230 | error | A malformed `@shot` definition, no name after `!`, a shot volume out of range, or a shot played inside a shot body (3.16) |
| E0231 | error | An invalid bar number after `@bar` or `]:`, or an invalid number of bars after `]:+` (both are 1 or more; 3.15, 3.5) |
| E0232 | error | Malformed `@layer` definition or selection (layer number other than 2 or 3, missing name, missing `=`, selected inside a shot; 3.18) |
| E0233 | error | Malformed roll (`:` not after a note or chord, missing division, target outside 0–15 or missing after `,`, length not divisible by the division, division longer than the length; 3.19) |
| E0234 | error | Malformed `#bus` or `#out` (missing name, malformed name, the same name defined twice, a value not in the form `%name=value`; 3.20) |
| E0235 | error | Malformed `#lyrics` (missing or malformed track name, no lyrics, a sound that cannot be sung, an extension or `っ` with no syllable before it; 3.21) |
| E0236 | error | Malformed ornament (an unclosed `(`, a length or something other than a note inside, not 1–4 notes, no main note right after `)`, a named ornament on a chord, an unknown ornament name, a roll or ornament on a note with grace notes, no length after `@grace`, grace notes longer than the main note, a roll that cannot be split; 3.22) |
| E0237 | error | Malformed macro with arguments (an empty or unclosed `( )` of parameters, a malformed or repeated name, 9 or more, no `)` after the arguments, an empty argument, a pair such as `[ ]` that does not match, a malformed `${ }`; 3.23) |
| E0301 | error | Value out of range |
| E0302 | error | Unusable length, a dot that does not divide evenly, or a mistake in a tick length (`%`) (0, no number, a dot) |
| E0304 | error | Pitch outside 0–127 |
| E0305 | error | `>` `<` moves the octave outside 0–9 |
| E0401 | error | Undefined macro |
| E0402 | error | Macro calls itself (circular reference) |
| E0403 | error | Macro defined twice |
| E0404 | error | Song too long after expansion |
| E0405 | error | Two or more loop points `*`, or one inside a repeat |
| E0406 | error | Loop points are at different times in different tracks |
| E0407 | error | Undefined envelope |
| E0408 | error | Envelope defined twice |
| E0409 | error | Undefined vibrato, detune, arpeggio, tone envelope, waveform or wavetable |
| E0410 | error | Vibrato, detune, arpeggio, tone envelope or waveform defined twice |
| E0411 | error | An accelerando / ritardando (`ttarget,length`) crosses the loop point `*` (3.12) |
| E0412 | error | A parameter change (`%name=value,length`) crosses the loop point `*` (3.13) |
| E0413 | error | Two markers with the same name in one track (3.15) |
| E0414 | error | A marker inside a loop `[ ]` or a macro (its position is not unique; 3.15) |
| E0415 | error | Playing an undefined shot (3.16) |
| E0416 | error | Two shot definitions with the same name (3.16) |
| E0417 | error | A shot body is too long (up to 10 seconds; 3.16) |
| E0418 | error | Markers with the same name are at different positions in different tracks (3.15) |
| E0419 | error | Selected a layer that is not defined (3.18) |
| E0420 | error | Defined a layer with the same name twice (3.18) |
| E0421 | error | The body of a layer contains something other than a timbre (notes, rests, values that change over time, `@env` and so on; 3.18) |
| E0422 | error | `%bus=name` sends to a bus that is not defined (3.20) |
| E0423 | error | The buses send to each other in a loop (3.20) |
| E0424 | error | A wrong output (`#out`): it sends to another bus, a song has 9 or more, or the target of `%out=` is not an output (3.20) |
| E0425 | error | The number of macro arguments differs from the definition, or a macro with arguments is called without `( )` (including a space between the name and `(`; 3.23) |
| E0426 | error | A repeat written with bars, `]:17` or `]:+8`, does not land exactly on the start of its target bar (it does not divide evenly, the track is already at or past it, `]:+8` starts in the middle of a bar, or the body takes no time; 3.5) |
| E0501 | error | Unknown synth |
| E0502 | error | Invalid synth option |
| E0503 | error | Too many tracks for the synth (a track name beyond the synth's channels) |
| E0504 | error | The synth has no such parameter |
| E0505 | error | The synth has no such tone |
| E0506 | error | The chord has more notes than the synth's polyphony (built-in synths: 1) |
| E0507 | error | Invalid synth combination (ranged `#synth`): mixed with a `#synth` without a range, overlapping, backwards or repeated ranges, five or more synths, a track outside every range, or a numbered bus `%bus=number` that sends to a track of another synth in a song that combines synths (chapter 8) |
| E0508 | error | `#lyrics` for a track of a synth that cannot sing (3.21) |
| E0601 | error | `#include` or `#sample` cannot be read (reading is not available, the file does not exist, ...; 6.3) |
| E0602 | error | `#include` is circular or nested more than 8 levels deep |
| E0603 | error | The included file contains something other than definitions (track lines, directives other than `#include` and `#sample` with a built-in recording) |
| E0604 | error | A recording read by `#sample` cannot be used as a WAV file (not a WAV, unsupported format, no sound, or too long) |
| E0605 | error | A WAV imported by `#wavetable` cannot be made into a table (not readable as a WAV, no pitch found with `extract=`, shorter than one cycle, more than 256 frames, cycle length outside 32-4096 points, or the imported tables of one song exceed 64MB), or there is no free slot for a `@wavetable` (8 slots shared with `#wavetable`; 3.8, 6.5) |
| W0101 | warning | Unused macro (except those read with `#include`) |
| W0102 | warning | Skipped directive (lenient dialects only) |
| W0103 | warning | The loop point is at the end of the song |
| W0104 | warning | Unused envelope (except those read with `#include`) |
| W0105 | warning | Unused vibrato, detune, arpeggio, tone envelope, waveform or wavetable (except those read with `#include`) |
| W0106 | warning | Vibrato, detune, arpeggio or portamento used on a note whose pitch they do not affect (a tone without pitch such as `@1` on AY / YM, or the AY / YM buzz sound; 3.8) |
| W0107 | warning | In a song with a loop point, a track is shorter than the song |
| W0108 | warning | A relative volume (`v+` `v-`) went outside 0–15 and stopped at the edge |
| W0109 | warning | A custom voice (`Player::with_voices`) cannot shift its pitch, so vibrato, detune, arpeggio and portamento have no effect (library only; not reported when checking a song) |
| W0111 | warning | A shot is defined but never played (3.16) |
| W0112 | warning | A parameter change (`%name=value,length`) is cut off before it does anything, because the same parameter is written again at the same position (3.13) |
| W0113 | warning | A `@bar` is not at the start of a bar (of bar 9 for `@bar 9`; 3.15) |
| W0114 | warning | `@duty` is used on a synth that does not select the pulse width or waveform by tone number (such as AY or `va`; the first place in the song; 3.8) |
| W0115 | warning | The slot chosen by `%gr_src` of `va` or by a tone (`@n`) of `pcm` has no `#sample` (the first place per slot; the granular effect or that channel plays nothing) |
| W0116 | warning | `@wave` is used on a synth without a wave memory (such as AY or `buzzer`), `@wavetable` on a synth without wavetables (other than `va`), or `@fm` on a synth without FM patches (other than `fm4`) (the first place in the song for each. 3.8) |
| W0117 | warning | Used `@layer2` or `@layer3` with a synth that cannot have layers (first place per track; 3.18) |
| W0118 | warning | Unused layer (excluding those loaded with `#include`; 3.18) |
| W0119 | warning | A roll with more than 256 strokes (3.19) |
| W0120 | warning | `#bus`, `#out` or `%mix.name` with a synth that does not use the track mixer (no effect; 3.20) |
| W0121 | warning | A bus or output that no track sends to with `%bus=name` (3.20) |
| W0122 | warning | The binary for microcontrollers (`build`) does not use track mixer values, `#bus` or `#out` (3.20) |
| W0123 | warning | The feedback of an `@fm` written in the song is 7 (noisy; sounds like distortion. Not given for definitions in included tone libraries. 3.8) |
| W0124 | warning | In the rendered sound, the peak of a section is above -0.3 dB (clipping or about to clip). Not given by analysis; only when rendering to check (`check --peak` in the CLI, `peak` of `check_mml` in MCP) |
| W0110 | warning | A custom voice (`Player::with_voices`) is monophonic, so only the first note of a chord plays (library only; not reported when checking a song) |
| W0125 | warning | The number of lyric syllables does not match the number of notes that take a syllable (3.21) |
| W0126 | warning | `%rrev` is above 0 on `va`, but `#synth va` has no `rrev_lead` (the first place in the song; the reverse reverb is silent) |
| W0501 | warning | A note the synth cannot play at the right pitch |

### 5.1 Examples of mistakes

Each of the following produces the diagnostic code shown.

```mml error=E0102
A C D E
```

```mml error=E0104
A c#
```

```mml error=E0201
cdef
```

```mml error=E0212
A c 4
```

```mml error=E0203
A [cd]
```

```mml error=E0207
A [cd
```

```mml error=E0301
A v16
```

```mml error=E0302
A c11
```

```mml error=E0302
A c%120.
```

```mml error=E0304
A o9 a
```

```mml error=E0305
A o9 > c
```

```mml error=E0401
A $nothing
```

```mml error=E0402
$x = c $x
A $x
```

```mml error=E0210
A c & r
```

```mml error=W0101
$unused = c
A d
```

```mml error=E0405
A c * d * e
```

```mml error=E0406
A c * d
B c d * e
```

```mml error=W0103
A c d *
```

```mml error=E0220
A @env
```

```mml error=E0221
@env pluck 15 12 9
A @env pluck c
```

```mml error=E0221
@env pad = 15 * / 9
A @env pad c
```

```mml error=E0222
~pluck = 15 9
A ~pluck c
```

```mml error=E0301
@env loud = 20 15
A @env loud c
```

```mml error=E0407
A @env pluck c
```

```mml error=E0408
@env a = 15 9
@env a = 15 6
A @env a c
```

```mml error=E0223
@vib w = 12 55
A @vib w c
```

```mml error=E0223
@wave w = 0 1 2
A @wave w c
```

```mml error=E0223
@duty p 0 1 2
A c
```

```mml error=E0224
@vib off = 0 50 20
A c
```

```mml error=E0225
A {c e g}4
```

```mml error=E0226
A 'c4 e g'4
```

```mml error=E0228
#title
A c
```

```mml error=E0227
A `ceg`4
```

```mml error=E0409
A @detune nothing c
```

```mml error=E0410
@vib w = 0 50 20
@vib w = 0 60 20
A @vib w c
```

```mml error=W0105
@vib unused = 0 50 20
A c
```

```mml error=W0104
@env unused = 15 9
A c
```

```mml error=W0106
#synth ay
@vib w = 0 50 20
A @1 @vib w c
```

```mml error=W0106
#synth ay
@vib w = 0 50 20
A %env=1 %env_shape=8 %env_period=10 @vib w c
```

```mml error=W0107
A c4 * d4 e4
B c4 * d4
```

```mml error=E0230
@shot hit
A c
```

```mml error=E0415
A c !hit
```

```mml error=E0416
@shot hit = basic @1 c16
@shot hit = basic @0 c16
A !hit c
```

```mml error=E0417
@shot long = basic o4 c1 c1 c1 c1 c1 c1
A !long c
```

```mml error=W0111
@shot hit = basic @1 c16
A c
```

```mml error=E0232
@layer a = @1
A @layer4 a c
```

```mml error=E0419
A @layer2 nope c
```

```mml error=E0420
@layer a = @1
@layer a = @2
A @layer2 a c
```

```mml error=E0421
@layer a = @1 c d
A @layer2 a c
```

```mml error=W0117
@layer a = @1
A @layer2 a c
```

```mml error=W0118
@layer a = @1
A c
```

```mml error=E0233
A c4:6
```

```mml error=W0119
A c%1920:%5
```

```mml error=E0234
#bus Drums %comp=60
A c
```

```mml error=E0235
#synth voice
A c d
#lyrics A fafa
```

```mml error=E0236
A (e d)d32
```

```mml error=W0120
#synth buzzer
#bus drums %comp=60
A c
```

```mml error=W0120
#synth buzzer
#out drums
A c
```

```mml error=W0113
A l4 c d e @bar 2 f
```

```mml error=W0114
#synth ay
@duty d = 0 1
A @duty d c
```

```mml error=W0116
#synth ay
@wave w = 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0
A @wave w c
```

```mml error=W0113
A l4 [c d e @bar]2
```

```mml error=E0231
A c @bar 0 d
```

```mml error=E0231
A [c1]:
```

```mml error=E0426
A l4 [c d e]:3
```

```mml error=E0426
A c4 [d1]:+4
```

```mml error=E0237
$f() = c
A $f(c)
```

```mml error=E0237
$f(x) = $x
A $f([c)
```

```mml error=E0425
$f(x) = $x
A $f(c, d)
```

```mml error=E0425
$f(x) = $x
A $f (c)
```

```mml error=E0418
A l4 c d e f @mark verse g
B l4 c d e @mark verse f
```

```mml error=E0413
A @mark verse c @mark verse d
```

```mml error=E0215
#tittle My Song
A c
```

```mml error=E0216
#dialect clasic
A c
```

```mml error=E0217
A c
#synth ay
```

```mml error=E0219
#synth ay
A %env c
```

```mml error=E0501
#synth sn76489
A c
```

```mml error=E0502
#synth ay pan=left
A c
```

```mml error=E0503
#synth ay
A c
B c
C c
D c
```

```mml error=E0504
#synth ay
A %vibrato=3 c
```

```mml error=E0505
#synth ay
A @3 c
```

```mml error=E0508
A c
#lyrics A か
```

```mml error=W0501
#synth ay
A o0 c
```

## 6. Directives

Directives are lines starting with `#` that set things for the whole song. Each can be written once, before track lines, macro lines and definition lines (`#comment`, `#bus` and `#out` can be written any number of times).

| Directive | Meaning | Example |
| --- | --- | --- |
| `#dialect name` | Dialect used to read this song (chapter 7) | `#dialect classic` |
| `#synth name key=value …` | Synth that plays this song, and its options (chapter 8) | `#synth ay-3-8912 clock=1773400 pan=abc` |
| `#meter beats/unit` | Time signature (3.15). How bars and beats are counted; does not affect the sound. Default 4/4. Beats 1–32, unit 1, 2, 4, 8, 16 or 32 | `#meter 3/4` |
| `#swing unit percent` | Swing for the whole song (3.17). Unit 8 or 16, percent 50–75 (share of the pair taken by the first note). Can be changed per track with `@swing` | `#swing 8 62` |
| `#swing unit percent` | Swing for the whole song (3.17). Unit 8 or 16, percent 50-75 (share of the pair taken by the first note). Can be changed per track with `@swing` | `#swing 8 62` |
| `#bus name %name=value…` | A bus in the song (3.20). With synths that use the track mixer (`va`, `sfx`, `sfx-hd`); tracks send to it with `%bus=name`. Can be written any number of times | `#bus drums %comp=60 %comp_mix=35` |
| `#out name %name=value…` | An output of the song (3.20). Written like `#bus`; when the player connects it, its sound leaves the song. Can be written any number of times (up to 8) | `#out drums %comp=60` |
| `#lyrics track lyrics` | Assigns lyrics to the notes of a track (3.21), for a singing synth (`voice`). Any number of times, also in the middle of the body | `#lyrics A ka e ru no u ta` |
| `#frame 50` / `#frame 60` | Length of one frame (frames per second, 6.2). Default 60 | `#frame 50` |
| `#include "path"` | Reads shared definitions (6.3). Can be written any number of times | `#include "common.mml"` |
| `#sample slot "path" [root key] [loop=…] [on=track]` | Reads a recording (WAV, 6.4). The synth uses it (the `va` sampler `@14`, `pcm`) | `#sample 0 "vox.wav" 60` |
| `#wavetable slot "path" [frame=points] [morph=1\|2\|4\|8] [extract=frames] [norm=0\|1]` | Imports a WAV of single-cycle waveforms as a wavetable (6.5). The synth uses it (`va` `@13 %wt=9`) | `#wavetable 0 "growl.wav"` |
| `#title text` | Title | `#title Stage 1` |
| `#composer text` | Composer | `#composer Name` |
| `#copyright text` | Copyright notice | `#copyright (c) 2026 Name` |
| `#artist text` | Artist (performer, arranger, ...) | `#artist Name` |
| `#comment text` | Comment. Any number of lines, joined with newlines | `#comment Boss battle theme` |

### 6.1 Song information

`#title` `#composer` `#copyright` `#artist` `#comment` are song information and do not affect the sound. The value runs from after the directive name to the end of the line (surrounding spaces removed; anything after `;` is a comment and not part of the value). A missing value is E0228.

```mml
#title Stage 1
#composer Name
#comment Theme for stage 1.
#comment Repeats from the loop point.
A t150 l8 o4 c d e f * g a b >c
```

- Song information goes into `Song::meta` and appears in the CLI's `info`, the MCP tool `describe_mml`, and exported WAV files (the `LIST`/`INFO` chunk). It is not included in the event binary.
- In `classic` and `classic-reversed`, uppercase forms such as `#TITLE` are also read.

### 6.2 Frame length

Volume envelopes (3.7), the vibrato delay, detune and arpeggio (3.8), and the portamento slide time (3.9) are counted in frames. One frame is 1/60 s by default; with `#frame 50` it is 1/50 s (to play songs for 50 Hz machines, such as the ZX Spectrum and PAL machines, at the same speed as on those machines). Only 50 and 60 are allowed (others are E0228).

```mml
#frame 50
#synth ay
@env pluck = 15 12 9 6 3 0
A t125 @env pluck l8 o4 c e g >c
```

- The vibrato speed is written in Hz, so it wobbles at the same speed with `#frame 50`.
- Tempo (`t`) and lengths do not depend on frames. Times in extension synths (ms and so on) do not change either.

### 6.3 Sharing definitions (`#include`)

When several songs use the same tones (`@env` and so on) or phrases (macros), write a file with only the definitions and read it with `#include "path"`.

```text
; common.mml (the included file: definitions only)
@env pluck = 15 12 9 6 3 0
@vib wobble = 12 55 30
$kick = @0 o2 c16
```

```text
; stage1.mml
#include "common.mml"
A @env pluck @vib wobble l8 o4 c e g >c
B [$kick r8.]4
```

- Enclose the path in `"` (missing or empty: E0228). It is relative to the folder of the including file; a nested `#include` is relative to the file that contains it.
- It goes where other directives go (before track lines, macro lines and definition lines; after them is E0217). It can be written any number of times.
- The included file may contain only definitions (macros, `@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@fm`), comments, blank lines, nested `#include`, and `#sample` lines that load built-in recordings (paths starting with `@`; 6.4). Track lines and other directives are E0603. The included file is read with the dialect in effect in the including file at that point.
- Included definitions can be used exactly as if written in the song. Defining the same name in the song as well is a duplicate error (E0403, E0408, E0410). Unused-definition warnings (W0101, W0104, W0105) are not given for included definitions.
- Including the same file twice skips it the second time. Including itself (even indirectly) or nesting deeper than 8 levels is E0602.
- A name that starts with `@` (`#include "@va/bass"`) is not a file: it reads a synth's **built-in tone library** (`@<synth>/<name>`). It contains only tone definitions (macros `$name = @n %…`; the `pcm` library also has `#sample` lines for the built-in recordings its tones play) and can be read without passing a loader (the same in MCP). Tone libraries are written in the standard dialect and are read in the standard dialect whatever dialect includes them. List the available libraries with `pikopiko library` in the CLI or `list_synths` (`library`) in MCP. A missing synth or library name is E0601 (it lists the available ones). A file whose name starts with `@` cannot be read with `#include`.
- Reading is done by the caller. The CLI reads files. In the library, pass `CompileOptions::include` (`include::Files` for files, `include::Sources` for name/text pairs); without it, the result is E0601. The MCP tools take the argument `includes` (name → text). The library can also take definitions as a string, with no file, through `CompileOptions::prelude` (the same as including them before the song).
- Diagnostics inside included files are reported at that file's position (`Diagnostic::file` with line and column).
- Since `;` starts a comment, a path cannot contain `;`.

```mml error=E0601
#include "common.mml"
A c
```

### 6.4 Loading recordings (`#sample`)

`#sample slot "path" [root key] [loop=…] [on=track]` reads a recording (a WAV file) and hands it to the synth. The synths that use it today are `va` (its sampler tone `@14` picks one with `%smp=slot` and plays it) and `pcm` (tones `@0`–`@7` choose slots 0–7; it converts them to 8 bits and plays them).

- The slot is 0 to 7. Writing the same slot again keeps the later one. Out of range is E0228.
- Enclose the path in `"`. It is relative to the folder of the song file (the same as `#include`; missing, empty or malformed is E0228). If the file cannot be read, or no way of reading was given, it is E0601. In MCP it is read relative to the sample folder, only when the server was started with `--sample-dir` (anything outside that folder is E0601).
- A path that starts with `@` is a built-in recording (no file is read, so it works without a loader). The ones available now are the `pcm` drum kit: `@pcm/kick`, `@pcm/snare`, `@pcm/hat`, `@pcm/open_hat`, `@pcm/clap`, `@pcm/tom`, `@pcm/crash` and `@pcm/rim`. An unknown name is E0601.
- The root key is a MIDI note number (0-127, `o4 c` = 60) and can be left out (the synth's default; `va` uses 60).
- `on=track` (`A`–`Z`) chooses the synth it goes to: only the synth that handles that track (ranged `#synth`). Without it, the recording goes to every synth of the song. The same slot with a different target is a different recording (each synth uses the one written last). A track that no synth handles is E0228. Use it, for example, to play different drums on two combined `pcm` synths.
- `loop=` sets loop points and can be left out. `loop=start,end` gives positions in samples (frames) of the original WAV (the end is excluded and must be after the start), `loop=start` loops to the end of the recording, and `loop=off` does not loop. Without it, a loop in the WAV's `smpl` chunk is used if there is one. `pcm` and the `va` sampler `@14` loop (they repeat the loop while the note is held; after release `pcm` fades out over `%release` and `va` follows its volume envelope. With loop points `va` loops regardless of `%smp_loop`, and `%smp_start` only sets where playback starts). A malformed value is E0228.
- It goes where `#include` goes (before track lines, macro lines and definition lines; after them is E0217). In an included file only built-in recordings (paths starting with `@`) may be loaded (a file recording is E0603). A `#sample` in the song itself for the same slot and the same `on=` as one from an included file wins, wherever it is written (so a song can swap a library's recording for its own).
- Whether the contents can be read as a WAV is checked when the synth is built. If they cannot, the slot stays empty.

### 6.5 Importing wavetables (`#wavetable`)

`#wavetable slot "path" [key=value …]` imports a WAV file made of single-cycle waveforms laid end to end, and hands it to the synth as a wavetable. The synth that uses it today is `va`: its wavetable tone `@13` picks one with `%wt=9 %wt_slot=slot` and moves between its frames with `%wt_pos`.

- The slot is 0 to 7. Writing the same slot again keeps the later one. Out of range is E0228. Tables from `@wavetable` (3.8) use the same slots, placed in ones `#wavetable` does not use.
- The path works as for `#sample` (relative to the folder of the song file; missing, empty or malformed is E0228; E0601 where files cannot be read). It goes where `#sample` goes (after the body is E0217, in an included file E0603).
- The length of one cycle comes from the WAV's `clm ` chunk (written by common formats), otherwise from `frame=`, otherwise 2048. The file is cut into frames of one cycle each (at most 256 frames; a remainder is dropped). Lengths that are not a power of two work too and are resampled to 2048 points when loaded.
- The keys are `frame=points` (32-4096), `morph=1|2|4|8` (default 1: between neighbouring frames, make N−1 frames that mix each harmonic with its amplitude moving linearly and its phase turning the shorter way; mixing the waveforms directly lets harmonics with different phases cancel and thins the sound in between, and this avoids that. The in-between frames are made only between pairs that would thin out when mixed directly; pairs that mix the same either way, such as frames with aligned phases, get none, so the memory is at most that of (frames − 1) × N + 1 frames) , `extract=frames` (2-256: read the file as a recording rather than as cycles laid end to end, and take one cycle from each of evenly spaced places where there is sound; the pitch is estimated at each place and the fundamental's phase is set to 0, so mixing between frames does not thin the sound; a recording with no pitch anywhere (silence or only noise) is E0605; `frame=` and the WAV's `clm ` chunk are not used) and `norm=0|1` (the default 1 levels the peak of each frame; 0 uses one factor for the whole table and keeps the level differences between frames). An unknown key or a value out of range is E0228.
- Stereo is mixed to mono. DC (an offset of the average) is removed.
- The contents are checked when the song is compiled. If they cannot be made into a table, it is E0605. The imported tables of one song may use up to 64MB in total (one table of 256 frames of 2048 points is about 2.2MB; for the in-between frames of `morph=N`, compilation counts the size as if every pair got them).
- High harmonics are thinned to match the pitch being played, so high notes do not alias.

```mml error=E0228
#wavetable 9 "growl.wav"
A c
```

## 7. Dialects

Dialects switch how strictly MML is read. The default is the strict `pikopiko`, which follows the rules of chapter 1. The other dialects are entry points for reading existing MML. Whatever the dialect, the result is handled the same way (expansion and playback).

| Dialect | Uppercase commands | `#` sharps | Space in `c 4` | Direction of `>` | Omitted `[ ]` count |
| --- | --- | --- | --- | --- | --- |
| `pikopiko` (default) | error | error | error | up | error |
| `classic` | same as lowercase | allowed | allowed | up | 2 times |
| `classic-reversed` | same as lowercase | allowed | allowed | **down** | 2 times |

- In every dialect, a run of uppercase letters at the start of a line followed by a space is a track name.
- In `classic` and `classic-reversed`, song information directives (`#TITLE` and so on, 6.1) are read case-insensitively, and unknown directives (such as `#PROGRAMER`) are skipped with warning W0102.
- Chords are written `'c e g'` in every dialect (3.10). Sakura backquotes `` `ceg` `` get E0227 with guidance.
- `{ }` is portamento in every dialect (3.9). MCK and ppmck tuplets `{ccc}4` are E0225 with guidance on writing them with lengths. The classic dialects also read uppercase `K` (transpose, 3.11).
- The dialect can also be set with the library's `CompileOptions` or the CLI's `--dialect`. A `#dialect` in the song takes precedence.

```mml error=W0102
#dialect classic
#TITLE A song from another tool
#PROGRAMER Name
A T150 O4 L8 C# D E [F G]
```

## 8. Synths

`#synth` selects the synth that plays the song. Synths differ in the maximum number of tracks, the `@` tones, the `%` parameters and the `#synth` options. Without it, `basic` is used (if the compile settings narrow the selectable synths and the list has no `basic`, the first synth of the list; `CompileOptions::synths` in Rust). The CLI's `pikopiko synths` prints the same list.

- Write `%name=value` without spaces. Left/right placement (`%pan`) is in 8.4. A "track" parameter applies only to the track it is written in; a "whole synth" parameter applies to the whole synth whichever track writes it (like the tempo).
- A pitch outside the range the synth can produce is warning W0501 (it plays, but not at the right pitch).

**Combining synths**: write `#synth name options… range`, with a range of track names (`A-C`, `D`), to combine up to four synths in one song (to build real-hardware pairs such as an FM chip with a PSG).

```mml
#synth ay A-C
#synth basic D-E
A o5 l8 c e g e
B @1 o4 l4 c c
D o3 l2 c g
E @3 l8 c r c r
```

- The first name of a range is channel 0 of that synth (`D` above is the first channel of `basic`). Channel roles follow track names, as with a single synth.
- `%` parameters, `@` tones, and the key range are checked against the synth the track belongs to. "Whole synth" parameters affect only the tracks of the same synth.
- A `#synth` without a range drives every track, so it cannot be combined with other `#synth` lines (E0507). Overlapping or backwards ranges, a track outside every range, and a fifth `#synth` are also E0507. A range with more tracks than the synth has channels is E0503.
- Names outside every range are silent empty tracks as long as you do not write them.
- `#bus` and `#out` (3.20) can take sound from tracks of different synths (when played on PC). Bus and output values are checked against the synth of the first `#synth` (the names and ranges of the track mixer values are the same for every synth). The sent sound goes through the bus effects before it is added to the rest. The send level follows the first synth: it is scaled by the ratio of each synth's overall volume (`%master`). A numbered bus (`%bus=number`) can only send to a track of the same synth (sending to a track of another synth is E0507).
- The limiter is applied once, after the synths are added (only in songs with a synth that has a limiter: `va`, `sfx`, `sfx-hd`). Balance the synths with each track's `v` and `%mix.trim` (on synths that have it).
- Songs that combine synths cannot be converted to VGM (export error). A sound effect for interruption (`Player::register_sfx`) on such a song borrows only the tracks of the effect's synth (a `#synth` with no range). They can be written to the event binary, which then carries a synth assignment table (`binary-format.md`). A song that combines synths and uses buses or outputs cannot be written to the event binary (export error).

```mml error=E0507
#synth ay A-C
#synth basic C-E
A c
```

```mml error=E0507
#synth ay A-C
#synth basic D
A c
F c
```

### 8.1 `basic` (default)

The standard pikopiko sound source. Up to 26 tracks; every track can use the five tones of 3.4. No options.

| Parameter | Range | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `%pan` | 0–16 | 8 | track | Pan position. 0 = left, 8 = center, 16 = right (8.4) |
| `%alias` | 0–1 | 0 | synth | 1 turns off band-limiting and uses the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 band-limits the steps of the square waves and the wave memory (`@5`) |

```mml
A %pan=4 o5 l8 c e g e
B %pan=12 @3 o3 l2 c g
```

### 8.2 `ay-3-8912`

General Instrument AY-3-8910 / 8912 (PSG). Aliases `ay-3-8910`, `ay-3-8913`, `ay8910`, `ay8912`, `ay`. Used in the ZX Spectrum 128, Amstrad CPC, MSX and others.

- Up to 3 tracks (tracks A, B, C are channels A, B, C).
- Pitches are made by dividing the clock by integers, so they have the same slight detuning as the real synth.
- Volume `v0`–`v15` has the same 16 logarithmic steps as the real synth.

| Tone | Contents |
| --- | --- |
| `@0` | Square wave (tone only, default) |
| `@1` | Noise only |
| `@2` | Square wave + noise |

| Parameter | Range | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `%env` | 0–1 | 0 | track | 1 leaves the volume to the hardware envelope (`v` and `@env` are ignored). The envelope restarts on every note (not on notes joined with `&`) |
| `%env_shape` | 0–15 | 0 | whole synth | Envelope shape (table below). Writing it restarts the envelope |
| `%env_period` | 1–65535 | 1024 | whole synth | Envelope period. One period = 256 × value ÷ clock seconds |
| `%noise` | 0–31 | 0 | whole synth | Noise period. Smaller is higher. 0 is the same as 1 |
| `%pan` | 0–16 | 8 | track | Pan position. 0 = left, 8 = center, 16 = right. Until written, the position from the `pan` option (8.4) |
| `%alias` | 0–1 | 0 | synth | 1 turns off band-limiting and uses the previous sound that samples the waveform at each sample point (high notes get aliasing grit). 0 band-limits the waveform steps |

| `%env_shape` | Shape |
| --- | --- |
| 0–3, 9 | Decay, then silence |
| 4–7, 15 | Attack, then silence |
| 8 | Repeated decay |
| 10 | Decay and attack back and forth |
| 11 | Decay, then hold at maximum |
| 12 | Repeated attack |
| 13 | Attack, then hold at maximum |
| 14 | Attack and decay back and forth |

| Option | Values | Default | Meaning |
| --- | --- | --- | --- |
| `clock` | 100000–10000000 | 1773400 | Clock (Hz). ZX Spectrum 128 = 1773400, MSX = 1789772, Amstrad CPC = 1000000 |
| `pan` | `mono` / `abc` / `acb` | `mono` | Initial pan position of each channel. `mono` = all 8, `abc` = A 0, B 8, C 16, `acb` = A 0, C 8, B 16. Each can be changed with `%pan` |

```mml
#synth ay-3-8912 clock=1773400 pan=abc
A t150 @0 v13 o5 l8 [c e g >c<]2
B %env=1 %env_shape=10 %env_period=600 o3 c1
C @1 %noise=4 v10 l16 [c r r c]4
```

### 8.3 `ym2149`

Yamaha YM2149 (compatible with the AY-3-8910). Alias `ym2149f`. Used in the Atari ST and others. Tones, parameters and options are the same as `ay-3-8912`, with two differences:

- The envelope has 32 steps and is smoother.
- The default `clock` is 2000000 (Atari ST).

```mml
#synth ym2149
A %env=1 %env_shape=14 %env_period=300 o4 l2 c g
```

### 8.4 Pan (`%pan`) and its limitations

`%pan=position` places each track (channel) left or right. Available on `basic`, `ay-3-8912` and `ym2149`.

```mml
#synth ay-3-8912 pan=abc
A t140 o5 l8 c e g >c<            ; A: starts on the left (0) because of pan=abc
B %pan=6 o4 l4 e g                ; B: a little left of center
C %pan=16 @1 %noise=4 l16 [c r]4  ; C: right
```

- 17 positions, 0–16. 0 = fully left, 8 = center, 16 = fully right.
- The volume uses the "balance" method. At the center (8), both sides keep the original volume. Moving to one side lowers only the other side (for example, 4 is left 100%, right 50%; 0 is left 100%, right 0%).
- Until `%pan` is written, a channel is at the position given by the `#synth` `pan` option (8 for all channels with `mono`). A channel with `%pan` uses that instead.
- When jumping back to the loop point or seeking, the pan position returns to its value at that point (like other parameters).
- If all channels are at the center, the output is sample-for-sample the same as a mono song without `%pan`.
- The "balance" method in this section belongs to synths that have their own pan, such as `basic`, `ay-3-8912` and `ym2149`. With synths that use the track mixer (`va`, `sfx`, `sfx-hd`), `%pan` pans with **equal power**: a mono sound keeps the same loudness wherever it is placed (at the center both sides are unchanged; fully to one side, that side is √2 times and the other is 0). For a stereo sound, the part common to both sides is panned with equal power, and the difference between the sides (the width) with the balance method. A centered sound does not change.

**Drawbacks and limitations**

| Item | Details |
| --- | --- |
| Not on real hardware | The AY-3-8912 and YM2149 have no pan feature (it depends on how each channel's output is wired). Songs using `%pan` do not sound the same on real machines (ZX Spectrum and so on). To reproduce real hardware, use only the `pan` option (`mono` / `abc` / `acb`) |
| Center sounds louder | With the balance method, a centered sound comes from both sides at the original volume. A sound moved to one side comes from one side only, so it sounds quieter than a centered one at the same `v` (about 3 dB) |
| Clipping | The center lowers neither side, so with many tracks at the center the left and right sums grow and can be cut at ±1.0 (clipping). Lower `v` or spread the tracks left and right |
| Switching noise | Changing `%pan` in the middle of a song changes the volume in a step, which can cause a click. It is less noticeable during rests |
| Resolution | Only 17 positions, and there is no command for smooth movement (auto-pan). To move it, write `%pan` many times (the binary grows accordingly) |
| Unit | Per track. Notes within the same track cannot be placed separately (write chords in separate tracks) |
| Size | In the event binary, each `%pan` is a 3-byte instruction (it uses the data space of microcontrollers) |
| Register access | Writing registers with `AySynth::write_register` does not change the pan position. Change it separately with `AySynth::set_pan` |

### 8.5 `buzzer`

A synth for microcontrollers without a DAC that drive a piezo buzzer (passive buzzer) with a PWM square wave. Alias `beep`. The synth does not make a waveform; it only decides "the frequency and tone (duty cycle) to play now", and the microcontroller applies them to the PWM frequency and duty cycle (on a PC, the same square wave reproduces it).

- Up to 4 tracks, but **only one note sounds at a time**. When two or more tracks are sounding, it switches between them every `slot` milliseconds and mixes them into one voice (a fast arpeggio). With only one sounding track it does not switch. The more tracks, the longer each one waits, so 2–3 tracks (melody and bass) is a good guide.
- While a channel borrowed by an interrupting sound effect is sounding, only that channel plays (sound effects take priority over BGM). When the sound effect ends, the BGM switching resumes.
- Volumes `v1`–`v15` all sound at the same loudness (a buzzer cannot change its volume). `v0` is silent. `@env` is useful for cutting notes (staccato and so on).
- Pitches are the exact equal-temperament frequencies (`@vib` `@detune` `{ }` work too). There is no noise tone.

| Tone | Contents |
| --- | --- |
| `@0` | Square wave (50% duty, default) |
| `@1` | Square wave (25%) |
| `@2` | Square wave (12.5%) |

On a piezo buzzer, changing the duty cycle changes the timbre (overtones) more than the volume.

| Parameter | Range | Default | Scope | Meaning |
| --- | --- | --- | --- | --- |
| `%alias` | 0–1 | 0 | synth | 1 turns off band-limiting of the square wave played on a PC and uses the previous sound that samples it at each sample point (high notes get aliasing grit). 0 band-limits the steps. The PWM output on a microcontroller does not change |

| Option | Range | Default | Meaning |
| --- | --- | --- | --- |
| `slot` | 1–100 | 16 | How long each track plays (milliseconds) when several tracks are sounding. Shorter sounds more like a chord, longer more like an arpeggio |

```mml
#synth buzzer slot=20
A t150 o5 l8 c e g >c< b g e d
B @1 o3 l4 c g a f
```
