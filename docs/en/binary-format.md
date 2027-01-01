# Event-sequence binary format

The byte format that `pikopiko::export::binary::encode` builds from a `Song` on the PC side and that `pikopiko_runtime::binary::Sequencer` plays on the runtime side. The Japanese edition (`docs/binary-format.md`) is the source of truth; this edition follows it section by section.

- There is exactly one format (the version in the header is `1`). The tables for volume envelopes, vibrato, detune and arpeggio are always written, with a count of 0 when unused.
- Time is counted with **a quarter note = 10080 ticks**. Septuplets, nonuplets, fractional tempo, markers, time signatures and a 1/50-second frame can all be written in the same format.
- For future extensions there are two openings that add things without raising the version: the **extension header** (3.4) and the **extension of extension commands** (`ESCAPE` in chapter 4). The version is raised only for a change that old readers cannot read.
- A reader refuses unknown versions, unknown required extension blocks and unknown commands instead of reading them (it never plays a different sound silently).

A song written in this format sounds sample-for-sample the same as the one played by `pikopiko::Player`, at the same sample rate.

## 1. Terms

- **tick**: time where a quarter note = 10080 ticks (`pikopiko::PPQ`). `Sequencer::header().ppq` returns it.
- **unit**: the header's `unit` ticks. All waits in commands are counted in units.
- **variable-length integer**: an unsigned LEB128 integer (7 bits at a time, low bits first; the top bit set means more bytes follow). Up to 32 bits (at most 5 bytes).

## 2. Overall layout

There are no commands for chords (`'c e g'4`, spec.md 3.10) or shots (`!name`, spec.md 3.16; `EncodeError::Shot`). A song with chords makes `binary::encode` return `EncodeError::Chord` (built-in synths are monophonic, so chords already fail the check earlier).

```text
header
track 0 length (variable-length integer)  track 0 commands
track 1 length (variable-length integer)  track 1 commands
...
```

## 3. Header

| Byte | Content |
| --- | --- |
| 0 | upper 4 bits = version (`1`), lower 4 bits = flags (bit 0 = has a loop point, bit 1 = one frame is 1/50 s, bit 2 = has the marker and time-signature table, bit 3 = has an extension header) |
| 1 | synth (`0` = basic, `1` = ay-3-8912, `2` = ym2149, `255` = other). Informational only; not used for playback |
| 2 | number of tracks (1–26) |
| variable | `unit`: ticks per unit (1 or more) |
| variable | `length`: length of the song (units) |
| variable | `loop`: the loop point (units). Only when flags bit 0 is 1 |
| variable | marker and time-signature table (3.0). Only when flags bit 2 is 1 |
| variable | envelope table (3.1) |
| variable | vibrato table and detune table (3.2) |
| variable | arpeggio table (3.3) |
| variable | extension header (3.4). Only when flags bit 3 is 1 |

- Flags bit 1 is set when the song has `#frame 50` (spec.md 6.2). When it is not set, one frame is 1/60 s. `Sequencer::header().frame_hz` returns it.
- Data whose version is not `1` is refused with `DecodeError::Version`. All four flag bits have a meaning, so there are no unknown bits.
- Song information (`#title` and so on) is not put in the binary.

The synth's clock and the stereo placement are not put in the binary. The side that creates the synth at runtime decides them.

### 3.0 Marker and time-signature table (flags bit 2)

Placed only for songs that use markers (`@mark`, spec.md 3.15) or a time signature other than 4/4 (`#meter`). Songs with neither (including a song that only writes `#meter 4/4`) do not get it, so their bytes do not change.

| Byte | Content |
| --- | --- |
| 1 | numerator of the time signature (beats per bar, 1–32) |
| 1 | denominator of the time signature (the beat note: 1, 2, 4, 8, 16 or 32) |
| variable | number of markers (0–255) |
| variable × count | the position of each marker (units), in the order written (position order; equal positions are allowed), at most `length` |

- Marker names are not stored. Markers are referred to by number (0-based, in position order). On the PC side, `Song::marker_index` looks up the number from a name.
- Marker positions also take part in the greatest common divisor that decides the time unit (`unit`).
- `Sequencer::header()` returns `markers` (the count) and `meter` (numerator, denominator), and `Sequencer::marker_tick(number)` returns a position. Without the table: 0 markers and 4/4.

### 3.1 Envelope table

```text
count (variable-length integer, 0–255)
envelope 0: number of steps n (variable-length integer, 1 or more)  repeat (variable-length integer)  release (variable-length integer)  steps × n bytes
envelope 1: ...
```

- Repeat and release are the step number + 1 (0 means none).
- A step is one byte: upper 4 bits = value (0–15), lower 4 bits = number of frames − 1 (1–16 frames). One frame = 1/60 s (1/50 s if flags bit 1 is set; the same below).
- Checks: the sustain part (before the release) has at least one step, the repeat lies inside the sustain part, and the release has at least one step. Otherwise `DecodeError::Header`.
- How an envelope moves (how steps advance, multiplication with `v`, the release) follows [spec.md 3.7](spec.md#37-volume-envelopes) and `pikopiko_runtime::envelope`.
- When unused, the count is 0 (the same for the following tables).

### 3.2 Vibrato table and detune table

Right after the envelope table, the vibrato table and then the detune table are placed.

```text
vibrato count (variable-length integer, 0–255)  count × 3 bytes (delay, speed, depth)
detune count (variable-length integer, 0–255)
  detune 0: number of steps n (variable-length integer, 1 or more)  repeat (variable-length integer)  release (variable-length integer)  steps × n (3 bytes each)
  detune 1: ...
```

- The 3 bytes of a vibrato are the delay (frames), the speed (in units of 0.1 Hz) and the depth (cents). Their meaning follows [spec.md 3.8](spec.md).
- The repeat and release of a detune are, as for envelopes, the step number + 1 (0 means none).
- A detune step is 3 bytes: cents (`i16`, little-endian) and the number of frames (1–255). One frame = 1/60 s (1/50 s with flags bit 1).
- Checks: a detune must satisfy the same conditions as an envelope (sustain part of at least one step, repeat inside the sustain part, release of at least one step), and every step must have 1 or more frames. Otherwise `DecodeError::Header`.
- How the pitch offset moves (delay, triangle wave, how steps advance, the release) follows `pikopiko_runtime::pitch`. The triangle wave is computed with integers only, so it sounds the same on every platform.

### 3.3 Arpeggio table

Placed right after the detune table. Its shape is **the same as the detune table**, and the cents of a step are semitones × 100 (the steps of `@arp m = 0 4 7` are 0, 400 and 700 cents).

```text
arpeggio count (variable-length integer, 0–255)
  arpeggio 0: number of steps n (variable-length integer, 1 or more)  repeat (variable-length integer)  release (variable-length integer)  steps × n (3 bytes each)
  arpeggio 1: ...
```

- The checks are the same as for the detune table.
- The pitch offset is added to detune, vibrato and portamento (`pikopiko_runtime::pitch::PitchChannel`).

### 3.4 Extension header (flags bit 3)

An opening for adding tables and the like without raising the version. Placed after the arpeggio table and before the track lengths. The defined blocks are the waveform table (number `0x81`, required), the tone-envelope table (number `0x82`, required), the synth assignment table (number `0x83`, required), the FM patch table (number `0x84`, required) and the recording table (number `0x85`, required); only songs that use each have the respective block. When there are several, they are placed in ascending number order.

```text
number of blocks (variable-length integer, 1–255)
block 0: number (1 byte)  length (variable-length integer)  content (length bytes)
block 1: ...
```

- A block whose number has the top bit (`0x80`) set is **required**. Data with an unknown required block is refused with `DecodeError::Header`.
- A block that is not required has its content skipped if it is unknown (only the length is checked).
- An empty extension header (0 blocks) must not be written. Data whose flag is set but whose count is 0 is invalid (so that one song has exactly one byte sequence).
- The number of blocks is returned by `Sequencer::header().extensions`.

**Waveform table block** (number `0x81`; required): the table of waveform-memory waveforms (`@wave` in spec.md 3.8).

```text
number of waveforms (variable-length integer, 1–255)
waveform 0: 32 bytes (signed 8-bit, -128 to 127)  waveform 1: ... 
```

- The block length is exactly "the bytes of the waveform count + waveform count × 32". Data where it differs, where the waveform count is 0, or that has two waveform-table blocks is refused with `DecodeError::Header`.
- The track's `WAVE` command (chapter 4) selects a waveform by its number in this table. The number of waveforms is returned by `Sequencer::header().waves`.

**Tone-envelope table block** (number `0x82`; required): the table of tone envelopes (`@duty` in spec.md 3.8).

```text
number of envelopes (variable-length integer, 1–255)
envelope 0: number of steps (variable-length integer)  loop (variable-length integer)  release (variable-length integer)  steps (one byte per step)
envelope 1: ...
```

- The shape of one entry is the same as the volume envelope table (3.1): a step packs "value (0–15) and length (frames)" into one byte; for the loop and release, 0 means "none" and any other value is the step number + 1. The value is a tone number and is passed to `Synth::set_tone`.
- The block length is exactly the bytes of the count plus the bytes of all entries. Data where it differs, where the count is 0, where a sequence of steps is invalid, or that has two tone-envelope-table blocks is refused with `DecodeError::Header`.
- The track's `DUTY` command (chapter 4) selects an entry by its number in this table. The count is returned by `Sequencer::header().duties`.

**Synth assignment table block** (number `0x83`, required): for songs that combine synths (a ranged `#synth`, spec.md chapter 8), the synth names and each track's synth. Only songs whose track numbers differ from the synth channel numbers have it (a song with one synth and no shift does not, and keeps the same bytes as before).

```text
number of synths (varint, 1–4)
synth 0: name length (varint, 1–64) name (UTF-8; the canonical `#synth` name)
synth 1: ...
each track's synth number (one byte per track; 0 to synths − 1, 255 = belongs to no synth)
```

- A synth's channel is the position of the track among the tracks of that synth, in track order (with `#synth ay A-C` and `#synth basic D-E`, `D` is channel 0 of `basic`).
- Synth options (clock, stereo layout and so on) are not stored. The player decides them when it creates the synth by name.
- Data whose names are not UTF-8, whose lengths are out of range, whose numbers are not below the number of synths (other than 255), whose map does not match the track count exactly, or that has two assignment blocks is refused with `DecodeError::Header`.
- The number of synths is `Sequencer::header().synths` (0 without the table), names come from `Sequencer::synth_name`, each track's synth from `Sequencer::track_synth`, and a synth's channel count from `Sequencer::synth_channels`. `Sequencer::route_rack` assigns the tracks to a synth bundle (`pikopiko_runtime::rack::Rack`) as the table says.
- Header byte 1 (synth number) is the number of the first synth (still informational only).

**FM patch table block** (number `0x84`, required): the table of FM synth patches (`@fm` in spec.md 3.8). Only songs that use `@fm` have it.

```text
number of patches (varint, 1–255)
patch 0: 42 bytes (algorithm, feedback, then AR DR SR RR SL TL KS ML DT AM of operators 1–4)
patch 1: ...
```

- One entry is `pikopiko_runtime::PATCH_LEN` (42) bytes and is passed to `Synth::set_patch` as is. The synth clamps values that are out of range.
- The block length must equal the bytes of the count plus 42 × the count. Data that differs, data with a count of 0, and data with two FM patch blocks are refused with `DecodeError::Header`.
- A track's `PATCH` command (chapter 4) selects by number in this table. The count is `Sequencer::header().fm_patches`.

**Recording table block** (number `0x85`, required): the recordings of the `pcm` synth, which plays recordings (`#sample` in spec.md 6.4). There is one for each `pcm` synth that has `#sample` recordings. The contents are the synth number (1 byte; the number in the synth assignment table, or 0 without the table) followed by the recording table bytes of `synth::pcm` as is (all numbers little-endian).

```text
rate (u16, Hz, 8000–32000)
number of recordings (u8, 0–8)
per recording: slot (u8, 0–7; plus 128 for an ADPCM recording) root key (u8, MIDI note number) length (u16, samples, at least 1)
  loop start (u16) loop length (u16, 0 = no loop; start + length ≤ length)
  for ADPCM: start predictor (i16) start step index (u8, 0–88) loop-start predictor (i16) loop-start step index (u8, 0–88)
  data (PCM: signed 8 bits × length; ADPCM: 4 bits × length, two per byte, low 4 bits first)
```

- ADPCM (`#synth pcm format=adpcm`) is the common IMA method (an 89-step table) and decodes to 16-bit values. Decoding starts from the written state (predictor and step index) at the head of the recording and at the loop start. A table without ADPCM recordings has the same bytes as before ADPCM was added.

- The data is made by the same conversion as the PC `Player` (mono, DC removed, rate changed, rounded to 8 bits). `Sequencer::pcm_bank_of(synth number)` returns the table (`pcm_bank()` returns the first one), and it can be lent to `PcmSynth::new` without copying (with the binary in flash, no RAM is used). The total size is `Sequencer::header().pcm_bank` (bytes).
- Each recording table is at most 1 MB (1048576 bytes). Data with a different shape, a length that does not match, a rate or slot out of range, the same slot twice, a loop outside the recording, two blocks for the same synth, or a synth number outside the assignment table is refused with `DecodeError::Header`.
- Sound effects play with the recording table of the BGM synth (the `#sample` lines of the sound effect song are not used).

## 4. Commands

The commands of each track run from top to bottom. A command consists of the upper 3 bits of its first byte (the command) and the lower 5 bits (the argument `a`).

The decoder keeps the following state for each track.

| State | Initial value | Content |
| --- | --- | --- |
| `key` | 60 | the previous pitch (MIDI note number) |
| `wait` | 0 | the number of units waited last |
| `vel` | 12 | volume (0–15) |

| Command | Value | Length | Action |
| --- | --- | --- | --- |
| `NOTE_REL` | 0 | 1 | `key += a - 16` (-16 to +15). Stops the sound, then plays `key` at `vel` |
| `NOTE_WAIT` | 1 | 1 | Plays the same as `NOTE_REL`, then waits `wait` units (`wait` is unchanged) |
| `WAIT` | 2 | 1 | Waits `a + 1` units (1–32). `wait = a + 1` |
| `VOLUME` | 3 | 1 | `vel = a` (0–15; 16 or more is invalid) |
| `OFF_WAIT` | 4 | 1 | Stops the sound. If `a` is 1 or more, waits `a` units and sets `wait = a` |
| `TONE` | 5 | 1–2 | Sets the tone to `a` (0–30). If `a = 31`, the next byte is the tone |
| `LEGATO_REL` | 6 | 1 | `key += a - 16`. Plays without stopping the sound (if a note is sounding, only the pitch changes) |
| `EXT` | 7 | variable | Extension command. `a` is given by the next table |

| Extension command | Value | What follows | Action |
| --- | --- | --- | --- |
| `NOTE_ABS` | 0 | 1 byte (pitch 0–127) | Sets `key`, stops the sound, then plays |
| `LEGATO_ABS` | 1 | 1 byte (pitch 0–127) | Sets `key` and plays without stopping the sound |
| `PARAM` | 2 | variable (number), variable (value) | Sets a synth parameter (`Synth::set_param`). The number is a variable-length integer (0–127 takes 1 byte). The current synth interface takes 1 byte, so the runtime accepts up to 255 and refuses 256 or more |
| `TEMPO` | 3 | variable (BPM 1–999) | Changes the tempo (for the whole song) |
| `WAIT_LONG` | 4 | variable (units, 1 or more) | Waits. `wait` = that value |
| `REF` | 5 | variable (distance), variable (length) | Runs the "length" bytes found "distance" bytes back from the start of this command, then moves on to the next command |
| `LOOP` | 6 | variable (length of the restore block), the restore block | The loop point. In normal execution the restore block is skipped, and the current `key`, `wait` and `vel` are remembered |
| `CHANNEL` | 7 | 1 byte (track number) | Used only inside a restore block. Changes the target track of the following commands |
| `ENVELOPE` | 8 | 1 byte (envelope table number) | Selects the volume envelope used from the next note (a number outside the table is invalid) |
| `VIBRATO` | 9 | 1 byte (vibrato table number + 1) | Selects the vibrato used from the next note. 0 clears it (a number outside the table is invalid) |
| `DETUNE` | 10 | 1 byte (detune table number + 1) | Selects the detune used from the next note. 0 clears it (a number outside the table is invalid) |
| `PORTAMENTO` | 11 | 2 bytes (cent difference, `i16` little-endian, -12700 to 12700), variable (frames, 0–65535) | Moves the pitch of the note just played linearly by the cent difference over `frames` × one frame (1/60 s or 1/50 s) and holds it. With 0 frames it moves at once. Placed right after a command that plays a note (it cannot be placed in a restore block) |
| `ARP` | 12 | 1 byte (arpeggio table number + 1) | Selects the arpeggio used from the next note. 0 clears it (a number outside the table is invalid) |
| `TEMPO_FINE` | 13 | variable (1/1000 BPM, 1000–999990) | Changes to a fractional tempo (for the whole song; `t128.5` is 128500). An integer tempo is written with the shorter `TEMPO` |
| `WAVE` | 14 | 1 byte (waveform table number) | Rewrites this track's channel waveform memory with the waveform of the extension header's waveform table (3.4) (`Synth::set_wave`; nothing happens for synths without waveform memory). A number outside the table is invalid. May also be placed in a restore block |
| `DUTY` | 15 | 1 byte (tone-envelope table number + 1) | Selects the tone envelope used from the next note. 0 clears it (stops the tone that was moving; the tone to return to is written by the encoder as the last `TONE` it wrote before the `DUTY`, or the song's default tone if there is none). A number outside the table is invalid. May also be placed in a restore block |
| `PATCH` | 16 | 1 byte (FM patch table number) | Replaces the tone of this track's channel with the patch of the extension header's FM patch table (3.4) (`Synth::set_patch`; nothing happens for synths without FM patches). A number outside the table is invalid. May also be placed in a restore block (after a sound effect ends, it returns to the last tone, keeping its order relative to `TONE`) |
| `ESCAPE` | 31 | 1 byte (extension command number) | The extension of extension commands. 17–30 are free; to add more, the number is placed in the byte after this command. No commands are defined now; the encoder does not write it and the decoder refuses it |

Commands that play and stop notes reach the synth through the volume envelope (`pikopiko_runtime::envelope::EnvChannel`). On a track that has selected a tone envelope (`DUTY`), the tone is set to the first step's tone before a note is played, and a step advances every frame (`pikopiko_runtime::duty::DutyChannel`; the same order as `Player`). On a track that has not selected an envelope, it is the same as calling the synth directly as the "Action" column says.

- `NOTE_*` (stop, then play) first releases a note that has not been released (entering the release if there is one), then plays a new note (cutting off a release in progress).
- `LEGATO_*` only changes the pitch of a note that has not been released, and the envelope continues.
- `OFF_WAIT` releases the note. If there is a release it plays it, and stops when it ends.

Pitch effects (vibrato, detune, arpeggio) move by the same rules as the volume envelope.

- If the note was released, this is a new note, so it switches to the selected vibrato, detune and arpeggio and starts the delay and steps from the beginning. With `LEGATO_*` on a note that has not been released, the progress is kept.
- The pitch offset is passed with `Synth::set_pitch` **before** `Synth::note_on`, which plays the note.
- When a note is released, detune and arpeggio enter their release if they have one. Vibrato moves only while the note (including its release) is sounding.
- The movement of `PORTAMENTO` is added to vibrato and detune (`PitchChannel::glide`). It disappears when a note is newly played (`NOTE_*`, or `LEGATO_*` on a released note). It continues with legato. The number of frames uses the value held by the `Song` before encoding as it is (the tempo was already applied during expansion).

### 4.1 Back reference (REF)

- The referenced range must lie within the same track, in the part before this command.
- A reference may contain a reference. Nesting is up to 4 levels (`MAX_REF_DEPTH`).
- The referenced range must not contain `LOOP`.
- The encoder makes a reference only where the decoder state (`key`, `wait`, `vel`) at the entry of the range is the same.

### 4.2 Loop point (LOOP)

- When there is a loop point (flags bit 0), every track has exactly one `LOOP`, at the same time as the header's `loop`. It cannot be placed inside a reference.
- Only the first track's `LOOP` has a restore block; the restore blocks of the other tracks are empty (length 0).
- Only `TONE`, `WAVE`, `PARAM`, `TEMPO`, `TEMPO_FINE`, `ENVELOPE`, `VIBRATO`, `DETUNE`, `ARP`, `DUTY` and `CHANNEL` can be placed in a restore block. The first target is the first track.
- The procedure when looping back:
  1. `reset` the synth. Return the tempo to 120. Set the time to the loop point. Stop the envelopes, tone envelopes and pitch effects of all tracks, and clear their selection.
  2. Move each track to just after its `LOOP` and restore the remembered `key`, `wait` and `vel`.
  3. Run the restore block (the tone, waveform, parameters, tempo, envelope, vibrato, detune and arpeggio last set before the loop point; tones and waveforms in the order written).
  4. Continue from the command at the loop point's time.
- When a song without a loop point is played in a loop, each track returns to its start (the state is the initial value).

### 4.3 End of the song

When the time reaches the header's `length`, the song ends. A track's commands may end before that (the last wait is omitted).

## 5. Playback procedure (Sequencer)

The same procedure as `pikopiko::Player`; for each frame:

1. If paused, do nothing and output silence (`step` is `false`). On the first call, `reset` the synth.
2. If waiting for a move (seek or a jump to a marker), move (see "Moves" below).
3. Run the commands up to the current time, from track 0 in order. If the tempo (× the tempo scale) changed, call `Synth::set_tempo`. Queue the markers, beats and bars that were passed as notices.
4. If the time reached the song's length: if a jump at the end of the song is waiting, move there; if playing in a loop, return by the procedure of 4.2 (notice `Looped`); otherwise stop the sound of all channels; if the synth has a tail (`Synth::tail_frames`, such as a sound effect that has not finished), skip 5, 6 and 8 during it and play it with `Synth::next` alone, and finish on the frame that ends the tail (notice `Finished`; without a tail, finish on the frame of the song's end, which is silent). During the tail `is_finished` is `false`, and a move, `stop` or `restart` ends the tail.
5. Advance each track's volume envelope by one sample (call `Synth::set_volume` when a step changes, and `Synth::note_off` when a release ends).
6. Advance each track's pitch effects by one sample (call `Synth::set_pitch` when the offset changes).
7. Make one frame with `Synth::next`, multiply by the volume and clamp to ±1.0.
8. Advance the time: `acc += tempo (1/1000 BPM) × PPQ × tempo scale (in 1/1000 units, 1000 for normal speed)`, and advance the ticks by as much as `acc` exceeds `60 × sample rate × 1000 × 1000`. PPQ is 10080. An integer tempo (`TEMPO`) is held multiplied by 1000.

`Sequencer::step` performs only 1–6 and 8, without calling 7 (`Synth::next`), and is used for sound-effect interruption (playing one synth from the BGM and sound-effect `Sequencer`s with `pikopiko_runtime::interrupt::Interrupt::render`). `render` is the same as calling `step` and `next` one frame at a time.

**Moves** (`Sequencer::seek`, `jump_to_marker`): `reset` the synth, reread each track from its start, and run only the selections of tones, parameters, tempo and envelope kinds among the commands before the destination (no sound is played). Set the time to the destination and recount the markers and beats that will be passed. A jump to a marker can be chosen as immediately, the start of the next beat, the start of the next bar (the time signature is in 3.0; 4/4 if absent) or the end of the song (instead of the loop), and the notice `Jumped` is issued after the move. Inside a sound-effect interruption, if a sound effect is playing, only the BGM state is restored, not the whole synth (`Interrupt::reset_bgm`).

When the side that holds the song data wants to avoid self-reference, it can keep a state in which the reference to the song data is removed with `Sequencer::unbind` (`'static`), and for each `render` do `bind(data)` → `render` → `unbind`. The `data` passed to `bind` must be the same bytes that `new` validated (otherwise `None`). `render` while unbound is silent.

## 6. Examples

`#synth ay` / `A t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2` (32 notes) becomes 40 bytes (47 bytes without back references). The time unit is an eighth note (5040 ticks). No tables are used, so four counts of 0 line up.

```text
10                     version 1, no loop
01                     synth ay-3-8912
01                     1 track
b0 27                  unit = 5040 ticks (eighth note)
20                     length = 32 units
00 00 00 00            0 envelopes, vibratos, detunes and arpeggios
1d                     track 0 length = 29 bytes
e3 8c 01               TEMPO 140
10                     NOTE_REL +0      (c)
40                     WAIT 1
34 33 29 3c 2b 2d 2c   NOTE_WAIT +4 +3 -7 +12 -5 -3 -4   (e g c >c <g e c)
30                     NOTE_WAIT +0     (the second c)
e5 08 07               REF back 8 bytes, 7 bytes          (e g c >c <g e c)
35 34 2c 2b 3c 2d 2c   NOTE_WAIT +5 +4 -4 -5 +12 -3 -4   (f a f c >c <a f)
34 2c                  NOTE_WAIT +4 -4  (a, the second f)
e5 08 06               REF back 8 bytes, 6 bytes          (a f c >c <a f)
14                     NOTE_REL +4      (the last a. The wait to the end of the song is omitted)
```

(Numbers are hexadecimal. For your own song, `pikopiko build song.mml -o song.bin --json` shows the size breakdown.)

Example of an envelope table: `@env p = 15 * 9 / 3` / `A @env p c d`.

```text
10                     version 1, no loop
00                     synth basic
01                     1 track
e0 4e                  unit = 10080 ticks (quarter note)
02                     length = 2 units
01                     1 envelope
03 02 03               3 steps, repeat = step 1 (+1 makes 2), release = step 2 (+1 makes 3)
f0 90 30               steps: 15×1, 9×1, 3×1
00 00 00               0 vibratos, detunes and arpeggios
05                     track 0 length = 5 bytes
e8 00                  ENVELOPE table number 0
10                     NOTE_REL +0      (c)
40                     WAIT 1
12                     NOTE_REL +2      (d. The wait to the end of the song is omitted)
```

Example of vibrato and detune tables: `@vib w = 12 55 30` / `@detune d = 0 -20 * 20` / `A @vib w @detune d c d` becomes 33 bytes.

```text
10                     version 1, no loop
00                     synth basic
01                     1 track
e0 4e                  unit = 10080 ticks (quarter note)
02                     length = 2 units
00                     0 envelopes
01                     1 vibrato
0c 37 1e               delay 12 frames, speed 55 (5.5 Hz), depth 30 cents
01                     1 detune
03 03 00               3 steps, repeat = step 2 (+1 makes 3), no release
00 00 01               0 cents × 1 frame
ec ff 01               -20 cents × 1 frame
14 00 01               +20 cents × 1 frame
00                     0 arpeggios
07                     track 0 length = 7 bytes
e9 01                  VIBRATO table number 0 (+1)
ea 01                  DETUNE table number 0 (+1)
10                     NOTE_REL +0      (c)
40                     WAIT 1
12                     NOTE_REL +2      (d. The wait to the end of the song is omitted)
```

Example of an arpeggio table: `@arp m = * 0 4 7` / `A @arp m c d` becomes 28 bytes.

```text
10                     version 1, no loop
00                     synth basic
01                     1 track
e0 4e                  unit = 10080 ticks (quarter note)
02                     length = 2 units
00                     0 envelopes
00                     0 vibratos
00                     0 detunes
01                     1 arpeggio
03 01 00               3 steps, repeat = step 0 (+1 makes 1), no release
00 00 01               0 cents × 1 frame
90 01 01               +400 cents (4 semitones) × 1 frame
bc 02 01               +700 cents (7 semitones) × 1 frame
05                     track 0 length = 5 bytes
ec 01                  ARP table number 0 (+1)
10                     NOTE_REL +0      (c)
40                     WAIT 1
12                     NOTE_REL +2      (d. The wait to the end of the song is omitted)
```

Example of a waveform table: `@wave w = -128 -120 … 112 120` (32 sawtooth values) / `A @wave w c d` becomes 60 bytes.

```text
18                     version 1, no loop, with extension header (flags bit 3)
00                     synth basic
01                     1 track
e0 4e                  unit = 10080 ticks (quarter note)
02                     length = 2 units
00 00 00 00            0 envelopes, vibratos, detunes and arpeggios
01                     extension header: 1 block
81                     block: number 0x81 (waveform table; required)
21                     length = 33 bytes
01                     1 waveform
80 88 90 98 a0 a8 b0 b8  waveform 0: -128 -120 -112 … 120 (32 signed 8-bit values)
c0 c8 d0 d8 e0 e8 f0 f8
00 08 10 18 20 28 30 38
40 48 50 58 60 68 70 78
05                     track 0 length = 5 bytes
ee 00                  WAVE table number 0
10                     NOTE_REL +0      (c)
40                     WAIT 1
12                     NOTE_REL +2      (d. The wait to the end of the song is omitted)
```

Example of an extension header: after the tables of `A c`, two blocks that a reader need not understand (the encoder does not write them, but a reader skips this shape).

```text
18                     version 1, no loop, with extension header (flags bit 3)
00                     synth basic
01                     1 track
e0 4e                  unit = 10080 ticks (quarter note)
01                     length = 1 unit
00 00 00 00            0 envelopes, vibratos, detunes and arpeggios
02                     extension header: 2 blocks
01 02 aa bb            block: number 0x01 (not required), length 2, content aa bb
7f 00                  block: number 0x7f (not required), length 0
01                     track 0 length = 1 byte
10                     NOTE_REL +0      (c)
```
