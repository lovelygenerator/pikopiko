# Synths

## Built-in synths and choosing one

Choose the synth to play with `#synth` at the top of the song. If nothing is written, it is `basic`. A synth is software that makes sound; in the Rust API, the common interface of synths is the `Synth` trait, and its description is `SynthSpec` (`pikopiko::synth`).

| Synth | Contents |
| --- | --- |
| `basic` | The standard. Up to 26 tracks, with 6 tones on any track. The `basic` feature (on by default) |
| `ay-3-8912` | AY-3-8910/8912 (ZX Spectrum 128, Amstrad CPC, MSX and others). 3 channels, shared noise, hardware envelope. The `ay` feature of `pikopiko` (on by default) |
| `ym2149` | YM2149 (Atari ST and others). AY-compatible, with a 32-step envelope. The `ay` feature (on by default) |
| `buzzer` | A piezo buzzer (for microcontrollers without a DAC). One sound at a time, mixing tracks by switching among them at short intervals ([Piezo buzzer (buzzer)](#piezo-buzzer-buzzer)). The `buzzer` feature (on by default) |
| `sn76489` | TI SN76489 (Master System, Mega Drive, Game Gear, BBC Micro). 3 pulse waves + 1 noise, 10-bit dividers, attenuation in 2 dB steps ([SN76489](#sn76489)). Available with the `sn76489` feature of `pikopiko`, or the `sn76489` feature of the CLI and MCP (on by default) |
| `2a03` | The APU of the Famicom / NES (Ricoh 2A03. No DPCM). 2 pulse, 1 triangle, 1 noise, with sweep ([2A03](#2a03)). Aliases `apu`, `nes`, `famicom`. Available with the `apu2a03` feature of `pikopiko`, or the `apu2a03` feature of the CLI and MCP (on by default) |
| `scc` | Konami SCC (an MSX cartridge). A 5-channel wave-memory synth whose waveforms you can make with `@wave` ([SCC](#scc)). Available with the `scc` feature of `pikopiko`, or the `scc` feature of the CLI and MCP (on by default) |
| `dmg` | The APU of the Game Boy (DMG). 2 pulse (A has sweep), 1 wave memory, 1 noise ([Game Boy (dmg)](#game-boy-dmg)). Aliases `gameboy`, `gb`. Available with the `dmg` feature of `pikopiko`, or the `dmg` feature of the CLI and MCP (on by default) |
| `fm4` | 4-operator FM synth for 16-bit games (a fictional chip). 6 FM channels, the usual 8 FM algorithms and envelopes, and 8 built-in tones ([FM4](#fm4)). Available with the `fm4` feature of `pikopiko`, or the `fm4` feature of the CLI and MCP (on by default) |
| `pcm` | 8-bit PCM synth that plays recordings. 4 channels; `@0`–`@7` choose a `#sample` recording, and the key changes the playback speed ([PCM](#pcm)). Available with the `pcm` feature of `pikopiko`, or the `pcm` feature of the CLI and MCP (on by default) |
| `va` | An extension synth (optional). A virtual-analog synth (imitating an analog synthesizer). For synth music such as trance. Available with the `va` feature of `pikopiko`, or the `va` feature of the CLI and MCP (on by default) ([The `va` extension synth](06-va.md)) |
| `sfx` | A sound-effect synth (optional). Plays retro (8-bit style) sound effects once, from sfxr-style parameters. Available with the `sfx` feature of `pikopiko`, or the `sfx` feature of the CLI and MCP (on by default) ([Sound-effect synth sfx (retro)](07-sfx.md#sound-effect-synth-sfx-retro)) |
| `sfx-hd` | A sound-effect synth (optional). Plays modern sound effects once, from a patch of 4 stacked layers. Available with the `sfx-hd` feature of `pikopiko`, or the `sfx-hd` feature of the CLI and MCP (on by default) ([Sound-effect synth sfx-hd (modern)](07-sfx.md#sound-effect-synth-sfx-hd-modern)) |

For the details of each synth's tones, parameters and options, see [chapter 8 of spec.md](../spec.md#8-synths), or check with `pikopiko synths`.

The chip synths (`basic`, `ay-3-8912`, `ym2149`, `buzzer`, `sn76489`, `2a03`, `scc`, `dmg`) band-limit the steps of their square waves and wave memories (so high notes do not get the aliasing grit that the real hardware output does not have; the sound comes out one sample later). The fine steps of triangle waves and noise are left as they are. For the rougher sound of older emulators, write `%alias=1` on any track (it applies to the whole synth). `sfx` has the same `%alias` (it stops computing the oscillator 4 times per sample and averaging).

A sample song made with `basic` alone is `crates/pikopiko/songs/basic/demo_hard_bounce.mml` (155 BPM, a 32-bar 8-bit hard bounce). It uses a kick made by dropping a triangle wave's pitch sharply, noise claps and hi-hats, arpeggio, and a riser with portamento and detune. A version of the same song remade with `va`, and a version with only the tones swapped to `va`, are in the list of demo songs in [The `va` extension synth](06-va.md).

### Using it from the library

For a song that has `#synth`, `Player::new()` and `render_to_vec()` use that synth automatically. The calling code can be the same as for `basic`.

```rust
let song = pikopiko::compile("#synth ay\nA t150 o5 l8 cdefgab>c")?;
assert_eq!(song.primary_synth().name, "ay-3-8912");          // an alias is turned into the official name
assert_eq!(song.primary_synth().get("clock"), Some("1773400")); // omitted options are filled with defaults
let mut player = pikopiko::Player::new(std::sync::Arc::new(song), 48_000);
```

### Tone libraries (`#include "@basic/…"`, `#include "@ay/…"`, `#include "@buzzer/…"`)

`basic`, AY / YM and `buzzer` have a **tone library** collecting tones commonly used in chiptune. Writing `#include "@basic/<kind>"` (`@ay/<kind>` for AY / YM) at the top of the song loads the definitions of that kind of tone (macros and `@env`, `@vib`, `@arp`, `@detune`), and you can call `$name` in a track.

```text
#include "@basic/lead"
#include "@basic/bass"
#include "@basic/drums"
A t150 $pulse_lead v12 o5 l8 c d e g a4 g4
B $tri_bass v15 o2 l8 [c c >c< c]2
C $tri_kick v15 o1 l4 [a]4
D $noise_hat v9 o1 l8 [a]8
```

| Synth | Name to include | Tones |
| --- | --- | --- |
| `basic` | `@basic/lead` | `pulse_lead` (25% pulse wave, vibrato applied after a delay), `thin_lead` (a thin 12.5% pulse wave), `square_lead` (50% pulse wave) |
| `basic` | `@basic/pluck` | `pulse_pluck`, `echo_pluck` (the tail lingers a little), `tri_pluck` (triangle wave) |
| `basic` | `@basic/bell` | `chip_bell`, `tri_bell` (triangle wave, one octave higher only at the start), `soft_bell` (soft) |
| `basic` | `@basic/bass` | `tri_bass` (triangle wave), `pulse_bass` (pulse wave), `thin_bass` (a thin 25% sound) |
| `basic` | `@basic/strings` | `pulse_strings` (slow swell), `solo_strings` (deep vibrato), `tremolo_strings` (tremolo) |
| `basic` | `@basic/brass` | `pulse_brass` (scoops up), `fall_brass` (falls off on release), `swell_brass` (swells) |
| `basic` | `@basic/guitar` | `pulse_guitar` (delayed vibrato), `power_guitar` (power chord), `mute_guitar` (palm mute) |
| `basic` | `@basic/perc` | `tri_timpani` (timpani), `steel_drum` (steel drum), `cowbell` (cowbell) |
| `basic` | `@basic/fx` | `siren` (siren), `riser` (riser), `alarm` (alarm) |
| `basic` | `@basic/kick` | `tri_kick` (drops a triangle wave's pitch sharply), `short_kick` (short and tight), `pulse_kick` (pulse wave) |
| `basic` | `@basic/snare` | `noise_snare`, `tone_snare` (with body resonance), `short_snare` (short and dry) |
| `basic` | `@basic/hat` | `noise_hat`, `open_hat` (the tail lingers), `tick_hat` (very short) |
| `basic` | `@basic/crash` | `noise_crash` (rings after release), `long_crash` (longer still), `splash` (shorter) |
| `basic` | `@basic/tom` | `tri_tom`, `low_tom` (low and long), `pulse_tom` (pulse wave) |
| `basic` | `@basic/drums` | All of `@basic/kick`, `snare`, `hat`, `crash` and `tom` |
| `basic` | `@basic/all` | All of `basic` |
| AY / YM | `@ay/lead` | `ay_lead`, `ay_swell_lead` (rises slowly), `ay_square_lead` (an octave higher is mixed in now and then) |
| AY / YM | `@ay/pluck` | `ay_pluck`, `ay_octave_pluck` (one octave higher only at the start), `ay_stab_pluck` (cuts off quickly) |
| AY / YM | `@ay/bell` | `ay_bell`, `ay_short_bell` (fades quickly), `ay_chime` (a short chime) |
| AY / YM | `@ay/bass` | `ay_bass`, `ay_pluck_bass`, `ay_thin_bass` (a thin sound one octave higher) |
| AY / YM | `@ay/strings` | `ay_strings` (slow swell), `ay_solo_strings` (deep vibrato), `ay_tremolo_strings` (tremolo) |
| AY / YM | `@ay/brass` | `ay_brass` (scoops up), `ay_fall_brass` (falls off on release), `ay_swell_brass` (swells) |
| AY / YM | `@ay/guitar` | `ay_guitar` (delayed vibrato), `ay_power_guitar` (power chord), `ay_mute_guitar` (palm mute) |
| AY / YM | `@ay/perc` | `ay_timpani` (timpani), `ay_steel_drum` (steel drum), `ay_cowbell` (cowbell) |
| AY / YM | `@ay/fx` | `ay_siren` (siren), `ay_riser` (riser), `ay_alarm` (alarm) |
| AY / YM | `@ay/kick` | `ay_kick`, `ay_short_kick` (short and tight), `ay_noise_kick` (with noise) |
| AY / YM | `@ay/snare` | `ay_snare` (pulse wave and noise), `ay_short_snare` (short and dry), `ay_tone_snare` (stronger body resonance) |
| AY / YM | `@ay/hat` | `ay_hat`, `ay_open_hat` (the tail lingers), `ay_tick_hat` (very short) |
| AY / YM | `@ay/crash` | `ay_crash` (rings after release), `ay_long_crash` (longer still), `ay_splash` (shorter) |
| AY / YM | `@ay/tom` | `ay_tom`, `ay_low_tom` (low and long), `ay_noise_tom` (with noise) |
| AY / YM | `@ay/drums` | All of `@ay/kick`, `snare`, `hat`, `crash` and `tom` |
| AY / YM | `@ay/all` | All of AY / YM |
| `buzzer` | `@buzzer/lead` | `buzz_lead` (50% pulse wave, vibrato applied after a delay), `buzz_thin_lead` (a thin 12.5% pulse wave), `buzz_octave_lead` (jumps an octave up every few frames) |
| `buzzer` | `@buzzer/bass` | `buzz_bass` (50% pulse wave), `buzz_pulse_bass` (25% pulse wave), `buzz_walk_bass` (jumps an octave up) |
| `buzzer` | `@buzzer/fx` | `buzz_siren` (a 50% pulse wave siren), `buzz_riser` (climbs from two octaves below), `buzz_alarm` (alternates between two pitches) |
| `buzzer` | `@buzzer/all` | All of `buzzer` |

- `buzzer` has a fixed volume and cannot make noise, so it has only the monophonic `lead`, `bass` and `fx`. Its tones are made with the waveform (duty ratio), vibrato and arpeggio, and `@env` is not written. In lists and completion they also appear in the short alias form `@beep/lead` (either reads).
- A tone decides the waveform (`@n`) and all of `@env`, `@vib`, `@arp` and `@detune` (`off` for those not used). Switching tones does not leave the effects of the previous tone.
- Volume (`v`) is not decided. These two synths have no `%gain`, so the volume is decided by the song's `v`.
- The noise pitch of AY / YM is the synth-wide `%noise` (one noise is shared by all channels), so a tone does not decide it. `@ay/…` can also be used in a YM2149 song.
- Every synth here is monophonic, so there are no kinds that play as chords (pad, chord, keys).
- The libraries for `fm4`, `sn76489`, `2a03`, `scc` and `dmg` are described in each synth's section.
- The list is in `pikopiko library` (`--json`), the MCP `list_synths` (`library`) and `get_tones`, and from the library, `pikopiko::composer::library::tones(&pikopiko::synth::BASIC)`.
- They can also be measured with the tone-measuring tools (`pikopiko tone`, the MCP `measure_tone`). Definition lines such as `@env` can be placed before the tone, and a library tone needs only its name, like `$pulse_pluck` (even in a YM2149 song, `$ay_lead` alone loads `@ay/…`). These two synths have no `%gain`, so volume, peak and band shares are not compared with the targets, and no volume fix is given ([Measuring a tone with numbers](06-va.md#measuring-a-tone-with-numbers)).

### Using the mixer with the chip synths (PC)

When played on a PC, the chip synths (`basic`, `ay-3-8912`, `ym2149`, `2a03`, `dmg`, `scc`, `sn76489`) can also use the same track mixer values as `va` (`%fader`, `%comp`, `%rev` and so on), buses in the song (`#bus`) and outputs (`#out`) (section 3.20 of the grammar).

```text
#synth ay
#bus glue %comp=60
A t140 %bus=glue o4 l8 c e g e
B %bus=glue %mix.pan=4 %rev=25 o3 l4 c g
C @1 %dly=20 l16 [c r]4
```

- `%pan` is still the synth's own pan (the real hardware's routing). The mixer's pan is `%mix.pan` (the synth's list shows it as `mix.pan`).
- Only a song that writes mixer values, buses or outputs passes each channel through the mixer. Other songs sound the same as before.
- Buses can go beyond the synth's channels (you can add buses to the 3 tracks of the AY; up to 32 in total).
- No limiter is applied (as before). Played through the game-wide mixer, its limiter applies once at the end.
- In the binary for microcontrollers (`build`), mixer values and buses are not used; the synth mixes the channels itself.

### Combining synths (PC)

Give `#synth` a range of track names to combine up to four synths in one song (chapter 8 of the grammar). Use it for real-hardware pairs such as an FM chip with a PSG, or to play chip sounds and `va` in the same song.

```text
#synth ay A-C
#synth va D
A t140 o5 l8 c e g e
D @1 o3 l2 c g
```

- The first name of a range is that synth's channel 0 (`D` above is the first channel of `va`). Write `%` and `@` for the track's own synth.
- Nothing changes on the playing side: `pikopiko::synth::player`, `Player::new`, and the `render` functions build the song's synths and bundle them (`pikopiko::synth::create_for_song`, built on the runtime's `pikopiko_runtime::rack::Rack`). Different latencies (such as `va`'s look-ahead limiter) are aligned.
- The song tells you its synths through `Song::synths` (the list) and `Song::track_synths` (each track's synth index). A song with one synth still has exactly one, available as `Song::primary_synth`.
- `#bus` and `#out` work across synths (when played on PC). For example, chip drums and a `va` bass can share one bus compressor. Write the bus values for the synth of the first `#synth`. A numbered bus (`%bus=6`) can only send to a track of the same synth.
- The limiter is applied once, after the synths are added. Balance them with each track's `v` and `%mix.trim`.
- They cannot be converted to VGM. Sound-effect interruption borrows only the tracks of one synth in the combination (PC `Player`; see [Sound-effect interrupts](03-playback.md#sound-effect-interrupts)). They can be built into the microcontroller binary (`build`); see [Playing songs that combine synths](08-embedded.md#playing-songs-that-combine-synths). Songs that use buses or outputs cannot be built into the binary.

## AY-3-8912 / YM2149

### Writing for the AY-3-8912

```text
#synth ay-3-8912 clock=1773400 pan=abc
A t150 @0 v13 o5 l8 [c e g >c<]2
B %env=1 %env_shape=10 %env_period=600 o3 c1
C @1 %noise=4 v10 l16 [c r r c]4
```

- Up to 3 tracks. Tracks A, B and C become channels A, B and C.
- `@0` = pulse wave, `@1` = noise, `@2` = pulse wave + noise.
- On a track with `%env=1`, the volume becomes the hardware envelope (`v` is ignored). The envelope's shape and period (`%env_shape`, `%env_period`) and the noise period (`%noise`) are **one for the whole synth**, so writing them from any track changes the whole.
- Pitch is made by dividing the clock by an integer, so the slight pitch deviations of real hardware appear. A note too low to produce gives warning W0501.
- Set `clock` to match the machine (ZX Spectrum 128 = 1773400, MSX = 1789772, Amstrad CPC = 1000000, YM2149 of the Atari ST = 2000000).

### Stereo and mute

- With `pan=abc`, A goes to the left, B to the center and C to the right. With `pan=mono` (the default), all channels are in the center. The `pan` option only decides each channel's initial position, and `%pan=0–16` (0 = left, 8 = center, 16 = right) can change it per track. `%pan` can also be used with `basic`.
- You do not need to choose among the 6 arrangements by name. In MML, channels A, B and C are decided by the order the tracks are written, so just write the track you want on the left first.
- `%pan` is an extension not in a real AY, and changing it midway may cause a pop noise. For the list of drawbacks and limits, see [spec.md 8.4](../spec.md#84-pan-pan-and-its-limitations).
- When playing by writing registers directly, change the pan position with `AySynth::set_pan(ch, position)` (held separately from the registers).
- `Command::SetMute` and `Command::SetSolo` work per channel. Even when muted, the shared parts such as noise and envelope keep advancing, so the sound of the other channels does not change.

### Operating the AY directly with registers

The AY itself is `synth::ay::AySynth` of the `pikopiko-runtime` crate (the `ay` feature), which holds its internal state as registers R0–R15. MML notes are expressed as register writes, and like existing data for the ZX Spectrum and others, you can also play by writing registers directly.

```rust
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::Synth;

let mut ay = AySynth::new(AyConfig::ay(), 44_100, 3);  // 1,773,400 Hz, mono
ay.write_register(0, 252);   // period of channel A (low)
ay.write_register(1, 0);     // period of channel A (high 4 bits)
ay.write_register(8, 15);    // volume of channel A: 15
let frame = ay.next(0b111);  // one frame
```

- Writing to R13 restarts the envelope from the beginning, as on real hardware. R14 and R15 (the I/O ports) only hold values.
- Start from `AyConfig::ay()` (`AyConfig::ym()` for YM2149) and chain `with_clock_hz` and `with_pan` to decide the clock and stereo placement. The default clock is `pikopiko_runtime::synth::ay::DEFAULT_CLOCK_HZ` (1,773,400 Hz).

## FM4

An FM synth for 16-bit 2D games (a fictional chip). It has 6 FM channels (tracks A to F), each with 4 operators. The parameter layout, the 8 algorithms and the envelopes follow the usual FM-chip conventions (the OPN family). It has no PSG; to build a hardware-like setup, combine it with ranged `#synth` lines ([Combining synths](#combining-synths-pc)).

```text
#synth fm4 A-F
#synth sn76489 G-J
A t140 @2 o2 l8 [c c >c< c]4
B @1 o4 l4 [e g >c< g]2
G v9 o6 l16 [c e g >c<]8
```

- Built-in tones: `@0` sine, `@1` electric piano, `@2` bass, `@3` brass, `@4` bell, `@5` organ, `@6` strings, `@7` lead.
- Volume `v` (0–15) changes only the carriers (3 dB per step; `v0` is silent).
- Pitch is quantized by an 11-bit F-number and a 3-bit block (clock via `clock=`, default 8000000).
- Parameters: `%pan` (0–16), `%lfo` (LFO speed for the whole synth; 0 = off, 1–8 = about 4–72 Hz), `%ams` (volume wobble depth 0–3; only operators whose AM is 1 wobble), `%pms` (pitch wobble depth 0–7, up to 80 cents), `%bits` (output resolution of the whole synth, 9–14 bits; 9 is coarse like a hardware DAC). On a PC, the track mixer values (`%fader` and so on) work as with the other chip synths.
- The engine is `synth::fm4::Fm4Synth` in `pikopiko-runtime` (`fm4` feature, `no_std`, no heap, integer-only). `load_patch` loads any tone (`Patch`: algorithm, feedback, and AR, DR, SR, RR, SL, TL, KS, ML, DT, AM for each of the 4 operators).
- Make your own patch with `@fm name = …` and use it with `@fm name` in a track. The values are the algorithm, the feedback and, for each of the 4 operators, `AR DR SR RR SL TL KS ML DT AM` (42 values in all; `/` is a separator and may be left out).

```text
#synth fm4
@fm bell = 4 5 / 31 10 0 7 4 30 0 2 3 0 / 31 12 2 6 5 0 0 1 3 0 / 31 10 0 7 4 30 0 7 3 0 / 31 14 3 6 6 0 0 1 3 0
A t120 @fm bell o5 l8 c e g >c
```

- LFO example: `A %lfo=5 %pms=4 @6 o4 c1` (a light vibrato on the strings; `%pms=6` for a clear wobble). `%lfo` is a whole-synth value, so writing it on any track affects every channel.
- SSG-EG: `%ssg1`–`%ssg4` (operators 1–4, 0–15). Values 8–15 turn it on: each time the envelope falls by about 48 dB the shape repeats (8 repeat, 9 fall and stop, 10 up and down, 11 fall then hold loud, 12 inverted repeat, 13 rise then hold loud, 14 inverted up and down, 15 rise then stop silent). 0–7 leave it off. On the carriers of a patch that keeps falling (high SL, fast DR or SR), the volume wobbles quickly. Example: `A @4 %ssg4=10 %ssg2=10 o5 c1`.
- Per-operator pitch offset: `%sd1`–`%sd4` (cents; 2400 = none, 1200 = one octave down, 3600 = one octave up). It replaces the FM "channel 3 special mode" and works on every track. A slightly offset carrier thickens the sound (`%sd2=2407`), and a modulator at an odd pitch gives a metallic sound.
- Tone library: load it with `#include "@fm4/bass"` and call `$fm4_bass` (`@fm4/drums` loads the drums, `@fm4/all` everything). The built-in `@1`–`@7` have the same values as the tones of the same name, so they also serve as examples of `@fm` values.

| File | Tones |
| --- | --- |
| `@fm4/lead` | `fm4_lead`, `fm4_square_lead`, `fm4_organ` |
| `@fm4/pluck` | `fm4_epiano`, `fm4_clav`, `fm4_harp` |
| `@fm4/bell` | `fm4_bell`, `fm4_glock`, `fm4_tubular` |
| `@fm4/bass` | `fm4_bass`, `fm4_sub_bass`, `fm4_slap_bass` |
| `@fm4/brass` | `fm4_brass`, `fm4_syn_brass`, `fm4_horn` |
| `@fm4/strings` | `fm4_strings`, `fm4_slow_strings`, `fm4_solo_strings` |
| `@fm4/guitar` | `fm4_guitar`, `fm4_clean_guitar`, `fm4_mute_guitar` |
| `@fm4/perc` | `fm4_timpani`, `fm4_marimba`, `fm4_cowbell` |
| `@fm4/fx` | `fm4_siren`, `fm4_riser`, `fm4_laser` |
| `@fm4/kick` | `fm4_kick`, `fm4_short_kick`, `fm4_punch_kick` |
| `@fm4/snare` | `fm4_snare`, `fm4_short_snare`, `fm4_low_snare` |
| `@fm4/hat` | `fm4_hat`, `fm4_open_hat`, `fm4_tick_hat` |
| `@fm4/crash` | `fm4_crash`, `fm4_ride`, `fm4_splash` |
| `@fm4/tom` | `fm4_tom`, `fm4_low_tom`, `fm4_drop_tom` |

```text
#synth fm4
#include "@fm4/all"
A t140 $fm4_bass o2 l8 [c c >c< c]4
B $fm4_epiano o4 l4 [e g >c< g]2
C $fm4_kick o1 l4 [a $fm4_snare a $fm4_kick]4
```

- A note played while the previous one is still releasing continues the waveform where it was and reaches full level at the fastest rate instead of jumping (no clicks). A note played from silence always starts the same way.
- A sample song that combines synths is `crates/pikopiko/songs/fm4/demo_16bit_stage.mml` (140 BPM, 32 bars, about 55 seconds; bass, lead, chords and brass on `fm4`, arpeggio and counter-melody on `sn76489`, and drums from the built-in `pcm` kit). The volumes are set with `v` so that the three synths sound about equally loud and do not clip where they overlap.
- Feedback 7 is noisy and sounds like distortion. An `@fm` written in the song with feedback 7 gets warning W0123 (ignore it when you want noise on purpose, as the library snare does). For songs that combine synths and raise the volume, `pikopiko check --peak` also checks for clipping (W0124).

## PCM

A synth that plays recordings (WAV) at 8 bits. 4 channels (tracks A to D). It adds sounds that are hard to make with FM or a PSG, such as 16-bit era drums (hi-hats, kicks that drop in pitch, snares). It sounds the same on a microcontroller (integer playback, no heap).

```text
#synth fm4 A-F
#synth pcm G-H
#sample 0 "@pcm/kick"
#sample 1 "@pcm/snare"
#sample 2 "@pcm/hat"
A t140 @2 o2 l8 [c c >c< c]4
G @0 l4 [c @1 c @0 c @1 c]4
H @2 l8 [c c c c c c c c]4
```

- Built-in drum kit: without any WAV, `#sample 0 "@pcm/kick"` and the like just work. There are 8: `kick`, `snare`, `hat` (closed hi-hat), `open_hat`, `clap`, `tom` (play it at different pitches), `crash` and `rim`. They are synthesized sounds, converted and embedded in the binary in the same way as your own WAV files.
- Load your own recordings with `#sample slot "path" [root key]`, and choose slots 0–7 with `@0`–`@7`. A slot without `#sample` plays nothing (warning W0115).
- When the synth is created, each recording is converted to mono, without DC, at the `rate=` speed (default 16000 Hz, 8000–32000), and to 8 bits. A recording is up to 65535 samples (about 4 seconds at 16 kHz); the rest is cut off.
- `#synth pcm format=adpcm` stores the recordings as 4-bit ADPCM (the IMA method; the default is `format=pcm8`). The bank becomes about half the size (8 KB per second at 16 kHz), which saves flash on a microcontroller. Decoded sound has 16-bit precision, so quiet detail is finer than 8-bit PCM, but high sounds (hi-hats and so on) get slightly rougher from the 4-bit steps. Playback still uses integers only, and the `Player` and the event-stream binary sound the same.
- The key changes the playback speed (the root key (default `o4 c`) plays at the original speed, an octave up at twice the speed). Play drums at the root key to hear them as recorded.
- Volume `v` (0–15) is 2 dB per step; `v0` is silent.
- Loops: write loop points in samples of the original WAV, as in `#sample 0 "pad.wav" 60 loop=4410,8820`, and the loop repeats while the note is held (`loop=4410` loops to the end, `loop=off` does not loop). Without it, a loop written in the WAV (`smpl` chunk) is used. On release it fades out over `%release` (ms).
- Parameters: `%pan` (0–16), `%oneshot` (1 = play to the end (default, for drums), 0 = stop when the note is released), `%interp` (0 = no interpolation between samples (default, coarse 8-bit feel), 1 = linear), `%release` (fade-out length on release, ms, 0–2000; 0 is about 1 ms; applies to looping recordings and `%oneshot=0`). When a note stops, and when a channel is played again, the previous sound fades out in about 1 ms (no clicks).
- The engine is `synth::pcm::PcmSynth` in `pikopiko-runtime` (`pcm` feature, `no_std`, no heap). It borrows the recording table (a byte string). You can build the table with `pikopiko::synth::pcm::bank_for` (from the song's `#synth pcm` settings) or `encode_bank` in the main crate.
- The event-stream binary made by `pikopiko build` (for microcontrollers) includes the recordings. On a microcontroller, lend the recording table from `Sequencer::pcm_bank_of(synth number)` (or `pcm_bank()` with a single `pcm`) to `PcmSynth::new` (no copy). There is one recording table per `pcm` synth, each up to 1 MB. Sound effects play with the recording table of the BGM.
- When combining two `pcm` synths, point each recording at its synth by one of its tracks, as in `#sample 0 "kick.wav" on=G` (without `on=` it goes to every synth).

### Tone library (`#include "@pcm/…"`)

Load the built-in drum kit recordings and the tones that play them with `#include "@pcm/<kind>"`, and call the tones with `$name`. The library files load the recordings with `#sample` themselves, so the song does not need its own `#sample` lines.

- The slots follow the kit order (`kick` 0, `snare` 1, `hat` 2, `open_hat` 3, `clap` 4, `tom` 5, `crash` 6, `rim` 7). Every file loads the same recording into the same slot, so loading several files never clashes.
- A `#sample` for the same slot in the song itself wins, wherever it is written (`#sample 0 "mykick.wav" 33` makes `$pcm_kick` play your own recording).
- The recordings' root key is `o1 a` (33): play `o1 a` to hear them at their recorded speed (the same pitch as the drum libraries of the other synths).
- There are only eight drum recordings, so the library has no melodic kinds. The pitched percussion (`perc`) lowers a recording to stretch its ring.

| Include name | Track | Tones |
| --- | --- | --- |
| `@pcm/kick` | A–D | `pcm_kick`, `pcm_tight_kick`, `pcm_low_kick` |
| `@pcm/snare` | A–D | `pcm_snare`, `pcm_high_snare`, `pcm_clap`, `pcm_rim` |
| `@pcm/hat` | A–D | `pcm_hat`, `pcm_open_hat`, `pcm_pedal_hat` |
| `@pcm/crash` | A–D | `pcm_crash`, `pcm_splash`, `pcm_dark_crash` |
| `@pcm/tom` | A–D | `pcm_tom`, `pcm_high_tom`, `pcm_low_tom` |
| `@pcm/perc` | A–D | `pcm_timpani`, `pcm_gong`, `pcm_metal` |
| `@pcm/drums` | | All the drums (kick, snare, hat, crash, tom) |
| `@pcm/all` | | Everything |

```text
#synth fm4 A-F
#synth pcm G-H
#include "@pcm/drums"
A t140 @2 o2 l8 [c c >c< c]4
G o1 l4 [$pcm_kick a $pcm_snare a $pcm_kick a $pcm_clap a]4
H o1 l8 [$pcm_hat a a a $pcm_open_hat a]8
```

## SN76489

The PSG of the Master System, Mega Drive, Game Gear, BBC Micro and others. It has 3 pulse-wave channels (tracks A–C) and 1 noise channel (track D). You can try the same constraints as the real hardware, as they are.

```text
#synth sn76489
A t140 o4 l8 [c e g >c<]4
D t140 %noise_mode=0 %noise_rate=1 l8 [c r c c]4
```

- The 4th track (D) is always noise and has no pitch (only the volume and rhythm of notes matter). The kind of noise is `%noise_mode` (0 = periodic noise, 1 = white noise), and the speed is `%noise_rate` (0–2 = clock ÷ 512, 1024, 2048, 3 = linked to the pitch of track C). Writing either resets the noise shift register to its initial value.
- Pitch is decided by a 10-bit divider value (1–1023), so higher notes have coarser steps. Low notes (below about 110 Hz) cannot be produced, and a note outside the range gives a diagnostic.
- Volume is a 4-bit attenuation in 2 dB steps. `v15` is the maximum and `v0` is silent.
- Change the clock with `clock=` (NTSC = 3579545 (default), PAL = 3546893, BBC Micro = 4000000). The Game Gear's left-right placement is held with `%pan` (0–16) in place of the real hardware's register.
- The implementation is `synth::sn76489::Sn76489Synth` of `pikopiko-runtime` (the `sn76489` feature, `no_std`, heap-free). With `write_tone`, `write_attenuation` and `write_noise` you can play by writing register-equivalent values directly.

### Tone library (`#include "@psg/…"`)

Load tones with `#include "@psg/<kind>"` and call them with `$name`. Tones that only sound on a particular channel go on the track shown in the table.

| Include name | Track | Tones |
| --- | --- | --- |
| `@psg/lead` | A–C | `psg_lead`, `psg_soft_lead`, `psg_echo_lead` |
| `@psg/pluck` | A–C | `psg_pluck`, `psg_fifth_pluck`, `psg_blip_pluck` |
| `@psg/bell` | A–C | `psg_bell`, `psg_glass_bell`, `psg_chime` |
| `@psg/bass` | A–C | `psg_bass`, `psg_pluck_bass`, `psg_slap_bass` |
| `@psg/strings` | A–C | `psg_strings`, `psg_solo_strings`, `psg_tremolo_strings` |
| `@psg/brass` | A–C | `psg_brass`, `psg_fall_brass`, `psg_swell_brass` |
| `@psg/guitar` | A–C | `psg_guitar`, `psg_power_guitar`, `psg_mute_guitar` |
| `@psg/perc` | A–C | `psg_timpani`, `psg_steel_drum`, `psg_cowbell` |
| `@psg/fx` | A–C | `psg_siren`, `psg_riser`, `psg_alarm` |
| `@psg/kick` | D | `psg_kick`, `psg_short_kick`, `psg_noise_kick` |
| `@psg/snare` | D | `psg_snare`, `psg_short_snare`, `psg_low_snare` |
| `@psg/hat` | D | `psg_hat`, `psg_open_hat`, `psg_tick_hat` |
| `@psg/crash` | D | `psg_crash`, `psg_dark_crash`, `psg_splash` |
| `@psg/tom` | A–C | `psg_tom`, `psg_low_tom`, `psg_drop_tom` |
| `@psg/drums` | | All the drums (kick, snare, hat, crash, tom) |
| `@psg/all` | | Everything |

```text
#synth sn76489
#include "@psg/all"
A t140 $psg_lead v12 o5 l8 [c e g e]4
B $psg_bass v13 o3 l8 [c c g c]4
D $psg_kick v15 l8 [c $psg_hat c $psg_snare c $psg_hat c $psg_kick]4
```

- Drums play on the noise channel, track D (pitch has no effect). Drum tones also set the noise kind and rate (`%noise_mode`, `%noise_rate`), so switching drums leaves nothing of the previous tone behind.
- Notes below o2a do not exist on this chip, so use the basses around o3.
- Like the `basic` and AY / YM libraries, each tone sets the wave and all of `@env`, `@vib`, `@arp` and `@detune`, and leaves the volume (`v`) to the song. When you pass just a library tone name to the measuring tools (`pikopiko tone`, MCP `measure_tone`), they play it on the track in the table. For your own tones, pick the track with `--track D` (MCP: `track`).

## 2A03

The APU of the Famicom / NES (Ricoh 2A03). 2 pulse channels (tracks A and B), 1 triangle channel (track C) and 1 noise channel (track D). DPCM (sample playback) is not included (for samples, use another synth such as the drums of `basic` or `va`).

```text
#synth 2a03
A t150 o4 l8 @2 [c e g >c<]4
B t150 o4 l8 @1 %sweep_shift=3 %sweep_period=1 %sweep_neg=1 [e g >c e<]4
C t150 o3 l4 [c g]4
D t150 %noise_mode=1 %noise_period=9 l8 [c r c c]4
```

- The tone number `@n` is the pulse duty (0 = 12.5%, 1 = 25%, 2 = 50% (default), 3 = 75%). The triangle and noise tracks ignore the tone. With `@duty`, the duty can be switched frame by frame for each note (a Famicom staple).
- The pulse pitch is an 11-bit timer (clock ÷ 16 ÷ (timer + 1)), and the triangle has half that frequency. A pulse with a timer below 8 does not sound, as on real hardware. The triangle cannot change volume, only two levels: `v0`, or `v1` and above. As on real hardware, when a triangle note is stopped it stops at the height in the middle of the wave, and the next note continues from there (no pop at the break between notes).
- Noise (track D) has no pitch. `%noise_period` (0–15, the index of the real hardware's period table) decides the speed, and `%noise_mode` (0 = long period, 1 = short period, a metallic sound) decides the kind.
- Sweep (`%sweep_shift`, `%sweep_period`, `%sweep_neg`) works on pulses. It runs at 120 Hz, `%sweep_neg=0` is the direction where the pitch falls (the real hardware's addition) and `1` is the direction where it rises. When the target exceeds the range, it stops sounding. **The directions of 0 and 1 are opposite to `dmg`** (both as in the real hardware's registers), so check the direction when copying MML from other synths or tools. Even if you move the pitch with vibrato or portamento, the amount moved by the sweep is kept. Real hardware does not sound pulses lower than about 109 Hz even when the sweep is not used (`%sweep_shift=0`), but here it does (so that low pulses do not silently disappear).
- The mixer uses the real chip's nonlinear formula. The more notes overlap, the slightly quieter each one gets, and the triangle and noise come out relatively louder than the pulses (the same balance as real hardware with no DPCM).
- Change the clock with `clock=` (NTSC = 1789773 (default), PAL = 1662607). Left-right placement is not in real hardware, so it is held with `%pan` (0–16).
- The implementation is `synth::apu2a03::Apu2a03Synth` of `pikopiko-runtime` (the `apu2a03` feature, `no_std`, heap-free). With `write_timer`, `write_volume`, `write_duty` and `write_noise` you can write register-equivalent values directly.

### Tone library (`#include "@apu/…"`)

Load tones with `#include "@apu/<kind>"` and call them with `$name`. Tones that only sound on a particular channel go on the track shown in the table.

| Include name | Track | Tones |
| --- | --- | --- |
| `@apu/lead` | A/B | `apu_lead`, `apu_soft_lead`, `apu_echo_lead` |
| `@apu/pluck` | A/B | `apu_pluck`, `apu_fifth_pluck`, `apu_blip_pluck` |
| `@apu/bell` | A/B | `apu_bell`, `apu_glass_bell`, `apu_chime` |
| `@apu/bass` | C | `apu_bass`, `apu_drop_bass`, `apu_short_bass` |
| `@apu/strings` | A/B | `apu_strings`, `apu_solo_strings`, `apu_tremolo_strings` |
| `@apu/brass` | A/B | `apu_brass`, `apu_fall_brass`, `apu_swell_brass` |
| `@apu/guitar` | A/B | `apu_guitar`, `apu_power_guitar`, `apu_mute_guitar` |
| `@apu/perc` | A/B | `apu_timpani`, `apu_steel_drum`, `apu_cowbell` |
| `@apu/fx` | A/B | `apu_siren`, `apu_riser`, `apu_alarm` |
| `@apu/kick` | C | `apu_kick`, `apu_short_kick`, `apu_long_kick` |
| `@apu/snare` | D | `apu_snare`, `apu_short_snare`, `apu_low_snare` |
| `@apu/hat` | D | `apu_hat`, `apu_open_hat`, `apu_tick_hat` |
| `@apu/crash` | D | `apu_crash`, `apu_dark_crash`, `apu_splash` |
| `@apu/tom` | C | `apu_tom`, `apu_low_tom`, `apu_drop_tom` |
| `@apu/drums` | | All the drums (kick, snare, hat, crash, tom) |
| `@apu/all` | | Everything |

```text
#synth 2a03
#include "@apu/all"
A t150 $apu_lead v12 o5 l8 [c e g e]4
C $apu_bass v15 o2 l8 [c c g c]4
D $apu_hat v10 l8 [c c $apu_snare c $apu_hat c]4
```

- Bass, kick and tom are on the triangle, track C (its volume is only on or off, so the shape comes from note length); snare, hi-hat and crash are on the noise channel, track D. Noise tones also set `%noise_mode` and `%noise_period`.
- Like the `basic` and AY / YM libraries, each tone sets the wave and all of `@env`, `@vib`, `@arp` and `@detune`, and leaves the volume (`v`) to the song. When you pass just a library tone name to the measuring tools (`pikopiko tone`, MCP `measure_tone`), they play it on the track in the table. For your own tones, pick the track with `--track D` (MCP: `track`).

## SCC

The wave-memory synth of Konami's MSX cartridge. Each of 5 channels (tracks A–E) has a waveform of 32 samples (signed 8-bit). Waveforms can be made with `@wave`, and the built-in waveforms can also be chosen with `@0`–`@7`.

```text
#synth scc
@wave tri = 0 16 32 48 64 80 96 112 127 112 96 80 64 48 32 16 0 -16 -32 -48 -64 -80 -96 -112 -128 -112 -96 -80 -64 -48 -32 -16
A t140 o4 l8 @wave tri [c e g >c<]4
B t140 o3 l4 @3 [c g]4
```

- `@wave name = value …` takes exactly 32 signed 8-bit values (-128 to 127). Where you write `@wave name` in a track, the channel's wave memory is rewritten. `@n` (a tone) also rewrites the wave memory, so whichever is written later remains. The built-in waveforms are 0 = sine, 1 = triangle, 2 = sawtooth, 3 = pulse (default), 4 = 25% pulse, 5 = 12.5% pulse, 6 = organ, 7 = odd harmonics.
- Pitch is a 12-bit period (clock ÷ 32 ÷ (period + 1)), and volume is 4 bits (`v0`–`v15`, linear).
- On real hardware, the 5th channel shares its waveform with the 4th. By default all 5 channels are independent, and with `%share=1` it is the same as real hardware (track E uses track D's waveform).
- The clock is `clock=` (the default is the MSX's 3579545). Left-right placement is not in real hardware, so it is held with `%pan` (0–16).
- The implementation is `synth::scc::SccSynth` of `pikopiko-runtime` (the `scc` feature, `no_std`, heap-free). Write values directly with `write_period` and `write_volume`, and rewrite the wave memory with `Synth::set_wave`.

### Tone library (`#include "@scc/…"`)

Load tones with `#include "@scc/<kind>"` and call them with `$name`. Tones that only sound on a particular channel go on the track shown in the table.

| Include name | Track | Tones |
| --- | --- | --- |
| `@scc/lead` | A–E | `scc_lead`, `scc_soft_lead`, `scc_echo_lead` |
| `@scc/pluck` | A–E | `scc_pluck`, `scc_fifth_pluck`, `scc_blip_pluck` |
| `@scc/bell` | A–E | `scc_bell`, `scc_glass_bell`, `scc_chime` |
| `@scc/bass` | A–E | `scc_bass`, `scc_pluck_bass`, `scc_soft_bass` |
| `@scc/strings` | A–E | `scc_strings`, `scc_solo_strings`, `scc_tremolo_strings` |
| `@scc/brass` | A–E | `scc_brass`, `scc_horn`, `scc_fall_brass`, `scc_swell_brass` |
| `@scc/guitar` | A–E | `scc_guitar`, `scc_power_guitar`, `scc_mute_guitar` |
| `@scc/perc` | A–E | `scc_timpani`, `scc_steel_drum`, `scc_cowbell` |
| `@scc/fx` | A–E | `scc_siren`, `scc_riser`, `scc_alarm` |
| `@scc/kick` | A–E | `scc_kick`, `scc_short_kick`, `scc_punch_kick` |
| `@scc/tom` | A–E | `scc_tom`, `scc_low_tom`, `scc_drop_tom` |
| `@scc/drums` | | All the drums (kick, tom) |
| `@scc/all` | | Everything |

```text
#synth scc
#include "@scc/all"
A t140 $scc_lead v12 o5 l8 [c e g e]4
B $scc_strings v10 o4 l2 [e g]4
C $scc_bass v13 o2 l8 [c c g c]4
D $scc_kick v15 o1 l4 [a $scc_tom a $scc_kick]4
```

- The tones use the built-in waves (`@0`–`@7`). There is no noise channel, so the only drums are kicks and toms built from pitch drops (pair it with another synth for snares and hi-hats).
- Like the `basic` and AY / YM libraries, each tone sets the wave and all of `@env`, `@vib`, `@arp` and `@detune`, and leaves the volume (`v`) to the song. When you pass just a library tone name to the measuring tools (`pikopiko tone`, MCP `measure_tone`), they play it on the track in the table. For your own tones, pick the track with `--track D` (MCP: `track`).

## Game Boy (dmg)

The APU of the Game Boy (DMG). 2 pulse channels (tracks A and B. A has sweep), 1 wave-memory channel (track C) and 1 noise channel (track D). Aliases `gameboy`, `gb`.

```text
#synth dmg
A t150 o4 l8 @1 %sweep_shift=2 %sweep_period=2 [c e g >c<]4
C t150 o3 l4 @1 [c g]4
D t150 %noise_shift=3 %noise_div=2 %noise_width=1 l8 [c r c c]4
```

- The pulse tone number `@n` is the duty (0 = 12.5%, 1 = 25%, 2 = 50% (default), 3 = 75%). The `@n` of track C chooses a built-in waveform (0–7, in the same order as SCC), and you can also swap in your own waveform with `@wave`. A waveform is 32 **4-bit** values, and of the signed 8-bit values of `@wave` only the upper 4 bits are used.
- The pulse pitch is an 11-bit value X (frequency = 131072 ÷ (2048 − X)). The wave channel has half the pulse's frequency for the same X. Volume is 4 bits. However, track C has 4 levels (`v0` = silent, 1–5 = 25%, 6–10 = 50%, 11–15 = 100%).
- Noise (track D) has no pitch. `%noise_shift` (0–15. 14 and 15 stop the noise, as on real hardware) and `%noise_div` (0–7) decide the speed, and `%noise_width` (0 = 15-bit, 1 = 7-bit, a metallic sound) decides the kind.
- Sweep (`%sweep_shift`, `%sweep_period`, `%sweep_neg`) works on track A. If `%sweep_period` is 1–7, it moves every (value) times at 128 Hz, and 0 means no sweep (the meaning of the value is the same as the real hardware's register; it differs from the "every (value + 1) times" of `2a03`). The default `%sweep_period` is 0, so when using the sweep, write 1 or more together with `%sweep_shift`. `%sweep_neg=0` is the direction where the pitch rises, and `1` where it falls (the same as real hardware). **The directions of 0 and 1 are opposite to `2a03`**, so check the direction when copying. Even if you move the pitch with vibrato or portamento, the amount moved by the sweep is kept.
- The clock is `clock=` (default 4194304). In place of the real hardware's per-channel left-right switch, it holds `%pan` (0–16).
- The implementation is `synth::dmg::DmgSynth` of `pikopiko-runtime` (the `dmg` feature, `no_std`, heap-free).

### Tone library (`#include "@gb/…"`)

Load tones with `#include "@gb/<kind>"` and call them with `$name`. Tones that only sound on a particular channel go on the track shown in the table.

| Include name | Track | Tones |
| --- | --- | --- |
| `@gb/lead` | A/B | `gb_lead`, `gb_soft_lead`, `gb_echo_lead` |
| `@gb/pluck` | A/B | `gb_pluck`, `gb_fifth_pluck`, `gb_blip_pluck` |
| `@gb/bell` | A/B | `gb_bell`, `gb_glass_bell`, `gb_chime` |
| `@gb/bass` | C | `gb_bass`, `gb_saw_bass`, `gb_soft_bass` |
| `@gb/strings` | A/B | `gb_strings`, `gb_solo_strings`, `gb_tremolo_strings` |
| `@gb/brass` | A/B | `gb_brass`, `gb_fall_brass`, `gb_swell_brass` |
| `@gb/guitar` | A/B | `gb_guitar`, `gb_power_guitar`, `gb_mute_guitar` |
| `@gb/perc` | A/B | `gb_timpani`, `gb_steel_drum`, `gb_cowbell` |
| `@gb/fx` | A/B | `gb_siren`, `gb_riser`, `gb_alarm` |
| `@gb/kick` | A/B | `gb_kick`, `gb_short_kick`, `gb_thin_kick` |
| `@gb/snare` | D | `gb_snare`, `gb_short_snare`, `gb_low_snare` |
| `@gb/hat` | D | `gb_hat`, `gb_open_hat`, `gb_tick_hat` |
| `@gb/crash` | D | `gb_crash`, `gb_dark_crash`, `gb_splash` |
| `@gb/tom` | C | `gb_tom`, `gb_low_tom`, `gb_drop_tom` |
| `@gb/drums` | | All the drums (kick, snare, hat, crash, tom) |
| `@gb/all` | | Everything |

```text
#synth dmg
#include "@gb/all"
A t150 $gb_lead v12 o5 l8 [c e g e]4
B $gb_kick v15 o2 l4 [c r c r]4
C $gb_bass v15 o2 l8 [c c g c]4
D $gb_hat v10 l8 [c c $gb_snare c $gb_hat c]4
```

- Bass and tom are on the wave channel, track C (4 volume steps), the kicks use the pulses (tracks A/B), and snare, hi-hat and crash use the noise channel, track D. Noise tones also set `%noise_width`, `%noise_shift` and `%noise_div`.
- When you use a melodic tone on track A, leave the sweep off (`%sweep_shift=0`, the default).
- Like the `basic` and AY / YM libraries, each tone sets the wave and all of `@env`, `@vib`, `@arp` and `@detune`, and leaves the volume (`v`) to the song. When you pass just a library tone name to the measuring tools (`pikopiko tone`, MCP `measure_tone`), they play it on the track in the table. For your own tones, pick the track with `--track D` (MCP: `track`).

## Piezo buzzer (buzzer)

On a microcontroller with no DAC (such as the ESP32-S3), you can make sound by connecting a PWM pulse wave to a piezo buzzer (a **passive** buzzer). The built-in synth `buzzer` (alias `beep`) is the synth for that. It makes no waveform; it only decides "the frequency and tone (duty ratio) to sound now". The microcontroller reflects that in the PWM (the ESP32's LEDC, the RP2040's PWM and so on) frequency and duty ratio. An active buzzer with a built-in oscillator cannot produce pitches, so it cannot be used.

### Writing a song

```mml
#synth buzzer slot=20
A t150 o5 l8 c e g >c< b g e d
B @1 o3 l4 c g a f
```

- A buzzer can sound **only one note at a time**. If 2 or more tracks (up to 4) are sounding, it switches among them in turn every `slot` milliseconds (default 16) and mixes them into one sound (a fast arpeggio). If only one is sounding, it does not switch. A guide is 2–3 tracks of melody and bass (the more there are, the longer the gap before each one sounds again).
- The tones are `@0` = 50% duty ratio (default), `@1` = 25%, `@2` = 12.5%. On a piezo buzzer, changing the duty ratio changes the timbre (harmonics) more than the volume.
- Volumes `v1`–`v15` all sound at the same level (`v0` is silent). `@env` can be used to separate notes (staccato and so on). The volume setting (off, low, high and so on) is decided by the calling side with the circuit or PWM.
- `@vib`, `@detune`, `{ }` and `@arp` work. There is no noise tone and no chord (`'c e g'`).
- When played on a PC (the CLI, `Player`), it plays as the same switching pulse wave as real hardware (a reproduction of a real buzzer).

### Sound effects take priority over the BGM

When a sound effect is played with a sound-effect interrupt ([Sound-effect interrupts, markers and notices](03-playback.md#sound-effect-interrupts-markers-and-notices)), only the channel the sound effect borrowed is sounded while it plays (the BGM is no longer heard). When the sound effect ends, it returns to switching among the BGM's tracks. `Interrupt` tells the synth the borrowed channels with `Synth::set_sfx_mask` when a sound effect starts and when it stops.

To play on a microcontroller, see [Playing on microcontrollers and Wasm](08-embedded.md#playing-the-piezo-buzzer).

## Singing synth (voice)

A synth in which a made-up singer, built from general phonetic values without recordings, sings the melody with lyrics (PC only; the `voice` feature, on by default in the CLI and MCP). Use it for choirs, shouts, and as the modulator of the vocoder.

```text
#synth voice
A t100 @1 o4 l4 c d e f e d c r e f g a g f e r
#lyrics A ka e ru no u ta ga ki ko e te ku ru yo
```

- One singer per track (monophonic, up to 8 singers). Pitch follows the written notes. Lyrics are written with `#lyrics track lyrics` and assigned one syllable per note in order (the form and the available sounds are in [the grammar spec 3.21](../spec.md#321-lyrics)). A note joined with `&` keeps the same syllable and changes the pitch.
- Voiced and p sounds (`だ`, `ぱ`), contracted sounds (`きゃ`, `しゃ`; one note), `ん` (one note; it becomes m, n, ŋ or a nasalized vowel depending on the next sound) and `っ` (takes no note; it stops the end of the previous sound and the next consonant sounds on the beat, so `がっこう` takes three notes) can be sung too. `し`, `ち`, `つ` and `ふ` are sung with their proper sounds (sh, ch, ts, ɸ).
- Tones are built-in voices: `@0` = `plain` (adult male, around `o3`), `@1` = `sweet` (a sweet, soft girl's voice, around `o4`), `@2` = `genki` (a lively girl's shouting voice, around `o4`). In too high a range the level varies by vowel (harmonics land on the mouth resonances). When singing `sweet` around `o5`, `%high=100` (high range correction) evens it out.
- Override voice values with `%name=value` (integers): `tract` (vocal tract length, %), `oq` (vocal fold opening, %), `breath` (per mille), `bright` (%), `jitter` and `shim` (per-cycle wobble, per mille), `vib` (vibrato depth, cents), `vrate` (rate, 0.1 Hz), `vdelay` (delay, ms), `cons` (consonant strength, %), `smooth` (smooth intonation, %), `drift` (cents), `presence` and `ring` (dB), `swell` (%), `air`, `high` (high range correction, %; the default 0 does not correct). Ranges and descriptions are in `pikopiko synths`.
- Volume `v`, `@env`, `@vib`, `{ }` and the track mixer values (`%pan`, `%rev`, `#bus` and so on, as in [Using the mixer with the chip synths](#using-the-mixer-with-the-chip-synths-pc)) work.
- The same voice and song always give the same sound. The singing is computed by the same parts as the library's `pikopiko::voice::render` (which sings a list of syllables). It cannot be played from the microcontroller binary.

## Adding your own synth (Synth)

You can add a synth from the calling crate (a game, say). Prepare a `Synth` (the entity that makes sound) and a `SynthSpec` (a description for checking), and pass them to `CompileOptions::synths` together with the list of synths (`synth::ALL`). Build the `Player` with `Player::with_spec` (for the mixer and kira, pass that `Player` with `play_player` and the like). For pre-rendering, use `render_to_vec_with(&song, sr, (MY_SYNTH.create)(song.primary_synth(), sr, number of tracks))`.

```rust
use pikopiko::synth::{self, ParamInfo, Synth, SynthConfig, SynthSpec, ToneInfo};
use pikopiko::text::{Catalog, Seg};

/// A synth with only pulse waves. One note per channel (= track).
struct MySynth {
    sample_rate: f32,
    ch: Vec<Channel>,
}

#[derive(Clone, Copy, Default)]
struct Channel {
    phase: f32,
    step: f32,
    amp: f32,
    duty: f32,
    key: u8,
    cents_q8: i32,
}

impl Channel {
    fn retune(&mut self, sample_rate: f32) {
        let cents = self.cents_q8 as f32 / 256.0;
        let hz = pikopiko::player::voice::key_to_hz(self.key) as f32 * (cents / 1200.0).exp2();
        self.step = hz / sample_rate;
    }
}

impl Synth for MySynth {
    fn channels(&self) -> usize {
        self.ch.len()
    }
    fn reset(&mut self) {
        // silence all channels, tone and parameters at their defaults (no allocation)
        for c in &mut self.ch {
            *c = Channel {
                duty: 0.5,
                ..Channel::default()
            };
        }
    }
    fn set_tone(&mut self, _ch: usize, _tone: u8) {} // @n (only one tone)
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        // %name=value. param is an index into SynthSpec::params
        if param == 0 {
            self.ch[ch].duty = [0.125, 0.25, 0.5, 0.75][value as usize];
        }
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.key = key;
        c.amp = vel as f32 / 15.0 * 0.2;
        c.retune(sr);
    }
    fn note_off(&mut self, ch: usize) {
        self.ch[ch].amp = 0.0;
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        // change only the volume of the sounding note (the @env envelope)
        self.ch[ch].amp = vel as f32 / 15.0 * 0.2;
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        // the offset of pitch effects (@vib, @detune, @arp, portamento) (cents × 256)
        let sr = self.sample_rate;
        let c = &mut self.ch[ch];
        c.cents_q8 = cents_q8;
        c.retune(sr);
    }
    fn next(&mut self, audible: u32) -> [f32; 2] {
        // channels whose bit in audible is 0 (muted) are not mixed
        let mut s = 0.0;
        for (i, c) in self.ch.iter_mut().enumerate() {
            c.phase = (c.phase + c.step).fract();
            if audible & (1 << i) != 0 {
                s += if c.phase < c.duty { c.amp } else { -c.amp };
            }
        }
        [s, s]
    }
    // Others that may be omitted: set_tempo (processing aligned to the beat), chord_on (chords), param (the current value,
    // for restoring after a sound-effect interrupt), tail_frames (the tail), set_sfx_mask (sound-effect channels)
}

/// Description text (shown in `pikopiko synths` and the MCP `list_synths`). The keys have the form of `synth::text_key`.
/// If you show no text, leave out `with_texts`. Sort the entries by key (otherwise compilation stops).
static TEXTS: [Catalog; 2] = [
    Catalog::new(
        "en",
        &[
            ("synth-mysynth", &[Seg::Lit("My pulse synth")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("Duty cycle")]),
        ],
    ),
    Catalog::new(
        "ja",
        &[
            ("synth-mysynth", &[Seg::Lit("自作の矩形波の音源")]),
            ("synth-mysynth-param-duty", &[Seg::Lit("デューティ比")]),
        ],
    ),
];

static MY_SYNTH: SynthSpec = SynthSpec::new(
    "mysynth",
    4, // the maximum number of tracks (= channels)
    |_cfg: &SynthConfig, sample_rate, channels| {
        let mut s = MySynth {
            sample_rate: sample_rate as f32,
            ch: vec![Channel::default(); channels],
        };
        s.reset();
        Box::new(s)
    },
)
.with_texts(&TEXTS)
.with_tones(&[ToneInfo::new(0)], 0) // the tone list and the default tone
.with_params(&[ParamInfo::new("duty", 0, 3, 2)]) // name, min, max, default. Add .with_scope(Scope::Synth) for synth-wide
.with_key_range(|_| (24, 108));
// Others include with_polyphony (2 or more allows chords 'c e g'; implement chord_on), with_knobs
// (rough knobs), with_tone_files (built-in tone libraries) and with_check_sample (checks `#sample`
// recordings). Items left out keep the defaults of SynthSpec::new

fn play() -> pikopiko::Player {
    // add to the built-in synths and the synths added by features (synth::ALL)
    let mut synths: Vec<&SynthSpec> = synth::ALL.to_vec();
    synths.push(&MY_SYNTH);
    let opts = pikopiko::CompileOptions::default().with_synths(&synths);
    let (song, diags) =
        pikopiko::compile_with("#synth mysynth\nA t150 %duty=1 o5 l8 c e g >c", &opts);
    assert!(diags.is_empty(), "{diags:?}");

    // a custom synth cannot be made with Player::new(), so pass the spec
    pikopiko::Player::with_spec(Arc::new(song.unwrap()), 48_000, &MY_SYNTH)
}
```

All methods of `Synth` are called on the audio thread. Do not allocate memory, lock, do I/O or panic (including in `reset()`).

- `set_pitch` tells the offset of pitch effects (vibrato, detune, arpeggio, portamento) (cents × 256). A synth that cannot change pitch need do nothing.
- `param` is used to read the parameter's value from before the sound effect wrote it, when giving a channel back after a sound-effect interrupt. If not implemented, it returns to the default value. `set_sfx_mask` tells which channels a sound effect has borrowed (used by synths that play sound effects with priority, such as `buzzer`).
- The keys of the description text `texts` are `synth-<name>`, `synth-<name>-tone-<number>`, `synth-<name>-param-<name>` and so on (`synth::text_key`). For a language not in the table, the English (`en`) text is used, and if that is missing too, it is empty. It can also be made from `locales/synths-*.ftl` with `pikopiko-textgen`.
- For the event-sequence binary ([Playing on microcontrollers and Wasm](08-embedded.md)) too, if you implement `pikopiko-runtime`'s `Synth` in `no_std`, the same synth can be played with `Sequencer` (`SynthSpec` is used only for checking and conversion on the PC).
- To **narrow the usable synths** (so a game offers only the ones it uses), pass the list to `with_synths` too. A `#synth` not in the list is E0501. A song without `#synth` plays on `basic` if the list has it, otherwise on **the first synth of the list** (`fm4` for a list that starts with `fm4`). To play, pass the same list to `pikopiko::synth::player_with(&list, song, rate)` (`synth::player` looks in `synth::all()`). A synth that is not found quietly plays as `basic`, so check that compiling and playing use the same list with `synth::missing_synths(&list, &song)` (empty when every synth is found).
- The CLI (`pikopiko`) and the MCP server (`pikopiko-mcp`) use only the fixed list of synths (`synth::ALL`). Synths cannot be added from outside.
- `set_tempo` is called when the `Player` is built, on a seek, and when the tempo (`t`) or the tempo scale (`Command::SetTempoScale`) changes. It is used by synths that align delays and LFOs to the beat.
- `chord_on` is called when a chord `'c e g'4` is played. `keys` is 2 to `polyphony` notes, in the order written. `legato` is `true` when the song joins the chord to the previous note with `&` before it (the `note_off` before it does not come). Without `&`, even a chord that follows with no gap gets a `note_off` first and `legato` is `false`. The default implementation is "if `legato`, `note_off`, then `note_on` for the first note", and chords do not reach a synth whose `polyphony` is 1 (the check gives E0506). Chords cannot be made into an event-sequence binary.
- `tail_frames` is queried once, after `note_off` has been called on all channels at the end of the song. It calls `next` that many times to play the tail, and then `is_finished()` becomes `true`. The tail is included in the length of pre-rendering (`render_to_vec_with` and so on) too. It is not used when a loop playback returns to the loop point.
- `next_block` and `next_block_with` are called to make several frames at once when no event comes in them (`next_block_with` also passes the song's recordings (shots)). The result must be bit-identical to calling `next` (and `mix_input`) the same number of times. The default implementation does exactly that one frame at a time, so you need not write them. They let a synth with many tracks run faster by making each track's frames together.

## Editing a tone by hand (knobs and rewriting)

Entry points for a person to adjust, on a screen such as an editor, the tones of a song a generative AI made. Each returns new text with the MML text rewritten, so the calling side can apply it as one edit (and it can be undone).

- **Where tones live**: `pikopiko::composer::edit::timbres(src, &opts)` returns macro definitions (a `$name = …` that contains no notes but contains `@n` or `%`) and the head of a track (the `@n`, `%` and `$name` before the first note, rest, chord, loop and so on). It also holds the current tone `tone` and `params` (for a track, its own values layered over the values of the macros called at its head) and the called macros `macros`. Definitions read by `#include` are not included.
- **Rewriting values**: `edit::set_timbre_params(src, &target, &[("cutoff", 80)], &opts)`. If the place has the same name, the last one is rewritten, and if not it is added at the end of the place (writing it in a track overrides the value of the macro it calls). A `%cutoff=100,2` that moves over time is not rewritten.
- **Swapping in a candidate**: `edit::replace_timbre(src, &target, preset.body, &opts)`. It removes the `@n`, `%` and `$name` of the place and puts the new content at the first position (things in between such as `o4` and `v12` are kept).
- **Rough knobs**: `SynthSpec::knobs` (`Knob`). A knob holds the parameters it moves and the change per step, and `knob.values(spec, step, &current values)` returns the new values (the step is relative, from -`KNOB_STEPS` to +`KNOB_STEPS`, stopping at the ends of the parameter's range). The display name and description are `knob_label` and `knob_description` (the keys are `synth-<synth>-knob-<name>` and `…-help`). A custom synth can also use the same screen if you pass them with `SynthSpec::with_knobs`.

If the original text or the rewritten result has errors, the diagnostics are returned as `Err` (such as an out-of-range value).

## Replacing the per-track synth (Voice)

There are two ways to replace it.

- Replace the **per-track monophonic synth**: implement the `Voice` trait and use `Player::with_voices()` (this section).
- Add a **whole synth** (one with parts shared among channels): implement the `Synth` trait and `SynthSpec` ([Adding your own synth](#adding-your-own-synth-synth)).

Implement the `Voice` trait and pass `Player::with_voices()` how to build each track.

```rust
struct Sine { phase: f32, step: f32, amp: f32, sr: f32 }

impl pikopiko::Voice for Sine {
    fn set_tone(&mut self, _tone: u8) {}
    fn note_on(&mut self, key: u8, vel: u8) {
        self.step = pikopiko::player::voice::key_to_hz(key) as f32 / self.sr;
        self.amp = vel as f32 / 15.0 * 0.25;
    }
    fn note_off(&mut self) { self.amp = 0.0; }
    fn set_volume(&mut self, vel: u8) { self.amp = vel as f32 / 15.0 * 0.25; }
    fn next(&mut self) -> f32 {
        self.phase = (self.phase + self.step).fract();
        (self.phase * std::f32::consts::TAU).sin() * self.amp
    }
}

let sr = 48_000;
let (player, warnings) = pikopiko::Player::with_voices(song, sr, |track| {
    if track == 0 {
        Box::new(Sine { phase: 0.0, step: 0.0, amp: 0.0, sr: sr as f32 })
    } else {
        Box::new(pikopiko::SynthVoice::new(sr))
    }
});
for w in &warnings {
    eprintln!("{} {}", w.code, w.message());
}
```

`next()` is called on the audio thread once per sample. Do not allocate memory or lock. `note_on()` may be called while a note is sounding (legato with `&`).

If the song uses something the synth cannot play, `with_voices()` also returns warnings (only the first place per track. Playback is possible, and only that part has no effect).

| Code | Contents | What to do |
| --- | --- | --- |
| W0109 | The synth of a track that uses vibrato, detune, arpeggio or portamento ([Pitch effects (vibrato, detune, arpeggio, portamento)](04-mml.md#pitch-effects-vibrato-detune-arpeggio-portamento)) cannot shift pitch | Implement `set_pitch()` (the pitch offset, cents × 256) and return `true` from `supports_pitch()`. The built-in `SynthVoice` supports it |
| W0110 | A chord is used. `Voice` is monophonic, so only the first note sounds | To play chords, play with a synth that can sound several notes at once (such as `va`) (`Player::with_spec`) |

```rust
impl pikopiko::Voice for Sine {
    // … (the same as above)
    fn set_pitch(&mut self, cents_q8: i32) { self.pitch_q8 = cents_q8; } // reflect it in the period of the next note
    fn supports_pitch(&self) -> bool { true }
}
```
