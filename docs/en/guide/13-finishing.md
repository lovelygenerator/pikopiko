# Finishing a song

What to fix, in which order, and how to check it when the notes are right but the song still sounds "laid out by a machine".

Whether a generative AI or a person wrote the song, the same things are usually missing. In order of effect:

1. [Dynamics](#1-dynamics): every note has the same strength
2. [Rhythmic variation](#2-rhythmic-variation): the same bar keeps repeating
3. [Loudness between sections](#3-loudness-between-sections): the big section is no bigger than the one before it
4. [Frequency ranges and width](#4-frequency-ranges-and-width): muddy low end, narrow stereo
5. [Gluing and peaks](#5-gluing-and-peaks): the parts do not hold together, or the song clips

The examples are `demo_future_bass_structured.mml` (before) and `demo_future_bass_finished.mml` (after). The structure, chords and melody are the same; only the five points above differ (both are in `crates/pikopiko/songs/va/`).

## Measure

Before fixing anything, look at what is missing in numbers.

```sh
pikopiko render song.mml -o song.wav --report
```

After the tables for sections and tracks, it prints one line about the mix of the whole song and the places worth listening to. For a generative AI, the result of the MCP tool `render_mml` has the same numbers in `render.sections.mix`.

| Number | What it shows | Aim for | Hint (`kind` in `hints`) |
| --- | --- | --- | --- |
| `playing` (`velocities` per track) | How many different strengths are used | 3 or more on prominent tracks | `flat_velocity`: 32 notes or more, all the same |
| `playing` (`repeated_bars`) | How many identical bars in a row | Change something every 4–8 bars | `repeated_bars`: 16 bars or more |
| `contrast_db` | Loudest section minus quietest section | 4 dB or more | `flat_sections` |
| `side_db` | Stereo width (side / mid) | Half of commercial hits are between -11 and -6 dB | `narrow`: below -15 dB |
| `true_peak_db` | Peak including the peaks between samples | -1 dBTP or less | `true_peak_over` |
| `lingering` | Thin tones that ring without a break | Check that a track plays them | `lingering_tone`: a third of the song or more |
| `lufs` | Loudness of the whole song | The same for all your songs (around -14 for streaming) | none |

Hints are not errors. Music that is flat on purpose, such as ambience, and short loops can keep them. Split the song with `@mark` so that real sections are compared (without it, every 8 bars).

Numbers only tell you where to listen. Decide whether it got better by comparing before and after at the same loudness (`--lufs -14`): the louder one always seems better, so an unmatched comparison tells you nothing.

## 1. Dynamics

This has the largest effect. Change `v` note by note, for a reason rather than at random.

- **Melody**: stronger around the top of the phrase, weaker on its last note and on connecting notes. One arch every 2–4 bars.
- **Hi-hat**: three levels for on-beats, off-beats and the notes between. Let the pattern take two bars to come around.
- **Snare**: add quiet ghost notes (around `v4`) before and between the main hits.
- **Move the timbre too**: with `%vel_tone` at 30–50, weak notes become softer in tone, which sounds more natural than a change in volume alone.

```mml
#synth va
A t120 @7 %decay=4 %humanize=30 o4 l16 [v11 c v5 c v9 c v4 c v10 c v5 c v8 c v6 c]4
B @8 %humanize=25 o4 [r4 v14 c4 r8. v4 c16 v13 c4]2
C @1 %vel_tone=40 %release=20 o5 v10 e8 v11 g8 v13 > c4 < v11 b8 v9 g8 v8 e4 v9 d8 v10 f8 v12 a4 v9 g2
```

Add a little onset variation (`%hum_time`) only to `%poly=1` timbres such as a piano. Keep drums on the grid and give them expression through dynamics (larger timing deviations do not make a better groove).

## 2. Rhythmic variation

- **Chords**: mix short stabs with held chords. Move where the melody rests, hold where it moves.
- **Drums**: a small change every 4 bars and a larger one every 8 (a fill, a beat left out, a moved kick).
- **The second time around**: change one note, double it an octave higher, or add an answer.

Changing every track at once sounds restless. Change one or two tracks at a time.

## 3. Loudness between sections

If every section is loud, the big one does not stand out. Take away before it instead of adding to it.

- Use fewer notes in the intro and the break. Leaving out the bass and the kick alone lowers them by about 4 dB.
- Put a short silence (an eighth note to a beat) right before the biggest section.
- Save some tracks for the big section: an upper chord layer, a sub bass, a crash.
- Do not compress the whole mix too hard. It flattens the sections as well.

## 4. Frequency ranges and width

- **One low part at a time**: lower the bass while the kick sounds (`%duck`), and cut the lows of everything but the kick and the bass with `%hpf`.
- **In the center**: kick, snare, bass and the lead melody.
- **To the sides**: chords (`%width`), arpeggios and ornaments (`%pan`). Keep low chords narrow and widen only the high layer, and the mix stays clear.
- **Chords against the melody**: lower the chords by 2–3 dB in the range of the melody (around 1–3 kHz).
- **Reverb**: do not send the low end. Check with `lingering` and by ear that nothing keeps ringing in it.

## 5. Gluing and peaks

Send the drums, the accompaniment and the voices to one bus each and shape them with light compression and EQ. The balance between sections then takes three faders.

```mml
#synth va
#bus drums %comp=40 %comp_mix=30
#bus music %comp=20 %eq_type=1 %eq_freq=70 %eq_gain=20
A t120 @5 %bus=drums o2 v15 [c4]4
B @1 %voices=9 %detune=35 %width=95 %hpf=46 %duck=80 %vel_tone=40 %bus=music o4 v12 'c e g b'2 v9 'c e g b'8 r8 v11 'c e g b'4
C @0 %duck=85 %hpf=20 o2 v13 c2 v11 c4 v12 g4
```

Look at the peak last. If `true_peak_over` appears, lower `%master`. If the song is not loud enough, fix overlapping lows and the loudest track before raising `%master`.

## The order in short

1. Measure with `--report` and read the hints.
2. Fix one thing at a time: dynamics, rhythm, sections, ranges and width, gluing.
3. After each fix, compare before and after at the same loudness. If it is not better, undo it.
4. Do not change the melody, chords or structure. If you want to, you are composing again, not finishing.
