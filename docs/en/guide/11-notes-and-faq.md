# Notes and FAQ

## Notes and limits

- **The grammar is still 0.x.** Incompatible changes are possible until 1.0. Changes are recorded in [CHANGELOG.md](../../../CHANGELOG.md).
- For effects you can use volume envelopes ([Volume envelopes](04-mml.md#volume-envelopes)) and vibrato, detune, arpeggio and portamento ([Pitch effects (vibrato, detune, arpeggio, portamento)](04-mml.md#pitch-effects-vibrato-detune-arpeggio-portamento)). Transposition `k` and relative volume `v+` `v-` are in spec.md 3.11. On AY / YM, the higher the register, the coarser the pitch steps.
- `pikopiko play` and `Output` use the default device. The buffer size can be chosen ([Using it on smartphones and Bevy](03-playback.md#using-it-on-smartphones-and-bevy)), but the device and sample rate cannot be chosen yet.
- **Each track of a built-in synth is monophonic.** Write chords with several tracks. Only a synth whose number of simultaneous voices (`polyphony`) is 2 or more can take a chord such as `'c e g'4` in one track (spec.md 3.10. The extension synth `va` has 8 voices).
- **A dialect only switches how loose the writing may be.** Existing dialects such as MCK and Sakura cannot be loaded completely (their own syntax is an error).
- The AY-3-8912 / YM2149 volume table is an approximation based on measurements.
- There is one tempo for the whole song. A `t` in any track affects all of it.
- The number of events after expansion is at most 1 million (beyond that, E0404).
- A small pop noise may be heard at the moment a sound switches or a volume-envelope step changes greatly (because volume changes in steps, as on real hardware).

## FAQ

**Q. I wrote `C D E` in capitals and got an error.**
A. Commands are lowercase only. Capitals are used for the track name at the start of a line.

**Q. `c 4` gives an error.**
A. Numbers such as note lengths are attached with no space (`c4`).

**Q. I want to write a sharp with `#`.**
A. Use `+`. `#` cannot be used so that there is only one way to write it.

**Q. What is the difference between `^` and `&`?**
A. `c4^8` adds lengths (no pitch is written). `c4&e4` ties to the next note (legato if the pitch differs).

**Q. How many frames does each call to render() advance?**
A. The length of the buffer you pass. `Player` advances its internal time, so the caller only has to pass the buffer.

**Q. Does the sound drift if the game's frame rate drops?**
A. No. Time advances only by the number of samples.
