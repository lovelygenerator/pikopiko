# Sound-effect synths (sfx and sfx-hd)

## Sound-effect synth sfx (retro)

`sfx` is a synth for making game sound effects (coin, laser, explosion, power-up, damage, jump, select sounds). In the sfxr / bfxr lineage, one sound is decided not by a sequence of notes but by one set of parameters (waveform, envelope, pitch sweep and acceleration, vibrato, arpeggio, duty sweep, repeat, filters, flanger).

It is made of two layers.

- **The synthesis engine** (`SfxParams`, `Voice`, `render_mono`, `generate`, `mutate`): it knows nothing of MML. It computes with **integers only** and uses no heap, so it also runs on `no_std` microcontrollers (`--no-default-features`). With the same parameters and sample rate, it gives the same sound on every machine.
- **The synth** (the `synth` feature, on by default): the MML synth selectable with `#synth sfx`. Like `va`, it has no notation of its own; you write the tone with `@n` and parameters with `%name=value`.

### Making it available

| Use | Method |
| --- | --- |
| Library | Enable the `sfx` feature of `pikopiko` and use `pikopiko::synth::compile` / `player` / `render`. For the synthesis engine alone (microcontrollers and so on), the `sfx` feature of `pikopiko-runtime` (`pikopiko_runtime::synth::sfx`. `no_std`, heap-free. With the `alloc` feature, `render_vec` and `to_text`). To play a song converted to an event-sequence binary on a microcontroller, `SfxSynth` of the same feature ([Playing the sound-effect synth sfx](08-embedded.md#playing-the-sound-effect-synth-sfx)) |
| CLI | Available in the default build (the `sfx` feature is on by default). `#synth sfx` can be handled in `check`, `info`, `render`, `play` and `synths` |
| MCP | Available in the default build. It can be handled in `check_mml`, `describe_mml`, `render_mml` and `list_synths` |

Writing `#synth sfx` in a build with the feature removed gives E0501 (no such synth).

```rust
use std::sync::Arc;

// With MML
let src = "#synth sfx\nA @0 o4 c4 @1 %freq=96 c4 @2 o3 c2";
let (song, diags) = pikopiko::synth::compile(src);   // parse with settings that can pick the built-in synths and the extension synths added by features
assert!(diags.is_empty());
let song = Arc::new(song.unwrap());
let mut player = pikopiko::synth::player(song.clone(), 48_000);
let pcm = pikopiko::synth::render(&song, 48_000, 0);  // write out until the last sound effect finishes

// With the Rust API (no MML)
use pikopiko::synth::sfx::{generate, mutate, render_mono, Category, SfxParams};
let p = generate(Category::Laser, 42);            // a laser with seed 42 (the same seed gives the same sound)
let q = mutate(&p, 7, 30);                        // change it a little (amount 30%)
let mut buf = [0i16; 48_000];                     // no heap: mono i16
let n = render_mono(&q, 48_000, &mut buf);
let text = q.to_text();                           // "@1 %freq=… …" (can be pasted into MML as it is)
assert_eq!(SfxParams::parse(&text).unwrap(), q);  // reading it back gives the same values
```

When you use your own `CompileOptions`, pass `pikopiko::synth::ALL` to `synths` (the same as for [The `va` extension synth](06-va.md)).

### Notation

```text
#synth sfx
A @0 o4 c4                    ; coin
B @1 %freq=96 %flange=20 r4 c4   ; laser (higher, thickened with the flanger)
C @2 o3 r2 c2                 ; explosion (one octave lower)
```

- **One note plays the sound effect once from the start** (a one-shot). The note's length decides only the time it is played, and the sound effect sounds to the end even for a short note. A sound effect still sounding at the end of the song is also written out until it finishes (`Synth::tail_frames`, up to 10 seconds).
- **The pitch shifts with the note's pitch**: `o4 c` is the pitch of `%freq`. `o5 c` is one octave higher, and `o4 g` is 7 semitones higher. `@vib`, `@detune`, `{ }` ([Pitch effects (vibrato, detune, arpeggio, portamento)](04-mml.md#pitch-effects-vibrato-detune-arpeggio-portamento)) and `k` also work.
- **Writing `@n` returns all parameters to that category's preset.** Write fine adjustments with `%` after `@n` (`@1 %freq=80`). `%` takes effect from the next note played.
- When you play again on the same track, the previous sound is squeezed out in 2 ms (no pop noise). To layer sounds, use separate tracks. There are up to 8 tracks.
- Volume can be changed with `v` (0–15) and `@env`. Chords cannot be written (`polyphony` 1).
- When played on a PC, pan and the overall limiter are applied by the same track mixer as `va` (a part shared by all synths). The track and effect parameters of `va` (`trim`, `fader`, `comp`, `eq…`, `rev`, `dly`, `cho`, `bus` and so on; see the tables in [the va chapter](06-va.md)) can also be written as they are. `vol` is applied by the synthesis engine so that it also works on microcontrollers. `@shot` sounds are also added before the overall limiter, and tracks that set `duck` dip when a shot plays. `rrev` (reverse reverb; needs `rrev_lead` of `#synth va`) and `reso` (string resonance; sound of the `va` string tones) do nothing in the sound-effect synths. Buses and outputs in the song (`#bus`, `#out name %value…`, `%bus=name`) and mixer values (`%mix.name`) can also be written (3.20 of the grammar).

| Tone | Category |
| --- | --- |
| `@0` | Coin / picking up an item (default) |
| `@1` | Laser / shooting a bullet |
| `@2` | Explosion |
| `@3` | Power-up |
| `@4` | Damage / being hit |
| `@5` | Jump |
| `@6` | Select sound |
| `@7` | A plain sound (a short square wave. A starting point for making your own) |

Parameters (all per track. The defaults depend on the `@n` preset). Signed quantities such as sweeps are written as 0–200 with 100 meaning "none".

| Parameter | Range | Contents |
| --- | --- | --- |
| `wave` | 0–4 | Waveform. 0 = pulse, 1 = sawtooth, 2 = sine, 3 = noise, 4 = triangle |
| `freq` | 0–127 | Starting pitch (a note number. The pitch when played with `o4 c`. 60 = o4 c, 69 = o4 a) |
| `slide` | 0–200 | Pitch sweep. 100 = none. For a difference d from 100, d³/1000 semitones/second (±100 gives ±1000 semitones/second) |
| `dslide` | 0–200 | Acceleration of the sweep. 100 = none. d³/100 semitones/second² |
| `min_freq` | 0–127 | Stops when the pitch falls below this note number. 0 = never stops |
| `vib_depth` | 0–100 | Vibrato depth (in 10-cent units) |
| `vib_speed` | 0–100 | Vibrato speed (in 0.5 Hz units) |
| `arp` | 0–96 | The amount to jump after `arp_time`. 48 = none, the difference from 48 is the number of semitones |
| `arp_time` | 0–255 | Time until the jump (in 10 ms units). 0 = no jump |
| `attack` | 0–300 | Attack time (in 10 ms units) |
| `sustain` | 0–300 | Time the volume is held (in 10 ms units) |
| `punch` | 0–100 | Amount (%) the volume is raised at the start of `sustain` |
| `decay` | 1–300 | Time for the volume to fall to 0 (in 10 ms units) |
| `duty` | 1–99 | Pulse duty ratio (%). 50 = square wave |
| `duty_sweep` | 0–200 | Duty ratio sweep. 100 = none, difference × 4 %/second |
| `repeat` | 0–255 | Interval at which pitch, arpeggio and duty return to the start (in 10 ms units). 0 = no return |
| `lpf` | 0–100 | Low-pass frequency (30 Hz × 2^(value/10)). 100 = not applied |
| `lpf_sweep` | 0–200 | Low-pass sweep. 100 = none, difference × 1/second (in units of `lpf`) |
| `lpf_res` | 0–100 | Low-pass resonance |
| `hpf` | 0–100 | High-pass frequency (30 Hz × 2^(value/10)). 0 = not applied |
| `hpf_sweep` | 0–200 | High-pass sweep. 100 = none |
| `flange` | 0–100 | Flanger delay (in 0.1 ms units). 0 = not applied |
| `flange_sweep` | 0–200 | Sweep of the flanger delay. 100 = none, difference × 0.05 ms/second |
| `vol` | 0–100 | Volume (%). Applied by the synthesis engine (also works on microcontrollers) |
| `pan` | 0–16 | Pan position. 0 = left, 8 = center, 16 = right (the track mixer's pan) |
| `alias` | 0–1 | 1 = stop computing the oscillator 4 times per sample and averaging, and use the previous sound (high notes get aliasing grit). 0 = less aliasing |
| `master` | 0–200 | Overall level (a track mixer value. The default 200 keeps the same level as before the track mixer) |

The ranges and defaults of the other track mixer parameters (`trim`, `fader`, `comp`, `eq…`, `rev`, `dly`, `cho`, `bus` and so on) are the same as the tables in [the va chapter](06-va.md).

### Presets and random generation

Besides `@n`, frequently used sounds are provided as presets for macros (`pikopiko::synth::sfx::presets`. Used the same way as [Presets](06-va.md#presets)). `pikopiko synths` and the MCP `list_synths` list the names, kinds, descriptions and macro lines.

Presets can also be read as a built-in tone library. Writing `#include "@sfx/<category>"` (`pickup`, `shoot`, `explosion`, `powerup`, `hit`, `jump`, `ui`, or `@sfx/all` for everything) at the top of a song loads that category's presets as macros, and you can call `$name` in a track without copying the macro lines.

```mml
#synth sfx
#include "@sfx/shoot"
A $laser_heavy o4 c4 $shot o5 c4
```

| Kind | Names |
| --- | --- |
| Pick up (`pickup`) | `coin`, `coin_double`, `item_get`, `heart` |
| Shoot (`shoot`) | `laser`, `laser_heavy`, `shot`, `laser_rapid` |
| Explosion (`explosion`) | `explosion`, `explosion_big`, `explosion_small`, `explosion_far` |
| Power-up (`powerup`) | `powerup`, `levelup`, `powerup_fast`, `powerdown` |
| Damage (`hit`) | `hit`, `hit_noise`, `hit_heavy`, `hit_soft` |
| Jump (`jump`) | `jump`, `jump_high`, `jump_low`, `jump_double` |
| UI (`ui`) | `select`, `confirm`, `cancel`, `cursor`, `error_buzz` |

```text
#synth sfx
$laser_heavy = @1 %wave=1 %freq=92 %slide=58 %min_freq=30 %sustain=20 %decay=30 %flange=25 %flange_sweep=70
A $laser_heavy %vol=40 o4 c4 d4 e4
```

**Random generation**: `generate(category, seed)` makes a sound effect's parameters from a seed using a fixed recipe for each category (the equivalent of sfxr's "category buttons"). `mutate(parameters, seed, amount)` changes it only a little. When a knob screen holds only the list of values (in the order of `values()`), build the parameters with `SfxParams::from_values(&values)` (values out of range are clamped; `None` if the count differs). The default values of each tone (category) are in `tones[].params` of the synth description JSON (`pikopiko synths --json`, `report::synth_catalog`). Both give the same result for the same arguments, so for a sound you like, note the seed, or paste the text of `to_text()` into MML to keep it.

- For auditioning, there is an example that writes the category, preset and random-generation sounds to WAV: `cargo run -p pikopiko --example sfx_export --features sfx -- output-folder [seed]` (it also prints the random-generation text).
- The text is in the form "the `@n` with the smallest difference + the `%` of the differences" (`write_text_auto`). To choose the base `@n` yourself, use `write_text(Category::Laser, &mut s)`.

### Notes

- The synthesis engine computes with integers only (the same policy as the built-in synths). With the same parameters and sample rate, the sample sequence is the same even on different machines (`crates/pikopiko/tests/integration/sfx_determinism.rs`). The synth on a PC passes that sound through the track mixer (floating point, the same on every machine thanks to `libm`). The PC render `pikopiko::synth::sfx::render` (stereo) is the same as the synth played at `v15`, and below the limiter it is almost the same as the engine-only sound (`render_mono`, `render_vec`).
- Pitch, duty, arpeggio and vibrato move per sample. The filter coefficients are recomputed every 16 samples. The low-pass frequency caps at about 1/8 of the sample rate (above that it is close to not applying it with `lpf=100`).
- The flanger delay is up to 1024 samples (it caps at about 10 ms at 96 kHz).
- It allocates no memory inside `render()` (`crates/pikopiko/tests/sfx_realtime.rs`). The synthesis engine's `render_mono` uses no heap either.
- Sound effects are basically rendered to sound beforehand and played ([Pre-rendering (sound effects, WAV)](03-playback.md#pre-rendering-sound-effects-wav)). Held as mono i16, it is about 88 KB per second (at 44.1 kHz).
- Converted to an event-sequence binary, it plays with the same sound on microcontrollers too, with `SfxSynth` of `pikopiko-runtime` (the `sfx` feature) ([Playing the sound-effect synth sfx](08-embedded.md#playing-the-sound-effect-synth-sfx)). The PC track mixer values are not used in the binary (W0122).

## Sound-effect synth sfx-hd (modern)

`sfx-hd` is a synth for making thick, layered, modern-style sound effects (laser, blaster, explosion, impact, item, UI sounds, whoosh, charge, electric shock). One sound (a patch) is the sum of **4 layers**, and each layer has its own source, volume envelope, pitch sweep, filter (with a frequency sweep) and delay. Distortion, reverb and a limiter are applied to the whole.

Like `sfx` ([Sound-effect synth sfx (retro)](#sound-effect-synth-sfx-retro)), it is made of two layers.

- **The synthesis engine** (`HdParams`, `Voice`, `render`, `render_mono`, `generate`, `mutate`): it knows nothing of MML. It computes in floating point, and trigonometric and exponential functions are computed with `libm`, so with the same parameters and sample rate it gives the same sound across machines.
- **The synth**: the MML synth selectable with `#synth sfx-hd`. You write the tone (category) with `@n` and parameters with `%name=value`.

### Making it available

| Use | Method |
| --- | --- |
| Library | Enable the `sfx-hd` feature of `pikopiko` and use `pikopiko::synth::compile` / `player` / `render`. For the synthesis engine alone, `pikopiko::synth::sfx_hd::render` (stereo) and `render_mono` |
| CLI | Available in the default build (the `sfx-hd` feature is on by default) |
| MCP | Available in the default build |

```rust
// With MML
let src = "#synth sfx-hd\nA @0 o4 c4 @2 o3 c2";
let (song, diags) = pikopiko::synth::compile(src);
assert!(diags.is_empty());
let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0); // write out until the tail

// With the Rust API
use pikopiko::synth::sfx_hd::{generate, mutate, render, Category, HdParams};
let p = mutate(&generate(Category::Blaster, 42), 7, 30);
let stereo = render(&p, 48_000);                 // up to distortion, pan, reverb and limiter (the same sound as the synth at v15)
let text = p.to_text();                          // "@1 %l1_decay=… …" (can be pasted into MML as it is)
assert_eq!(HdParams::parse(&text).unwrap(), p);
```

### Notation

```text
#synth sfx-hd
A @1 o4 c8 c8 c4                ; blaster
B @2 o3 r2 c2                   ; explosion (one octave lower)
C @0 %l1_pend=52 %drive=50 r4 c4  ; a thicker laser
```

- One note plays the sound effect once from the start (a one-shot). `o4 c` is the reference, and the note's pitch shifts **the pitch and the filter frequency** together (a higher note makes a brighter sound). A sound effect and the reverb tail still sounding at the end of the song are written out until they finish (up to 10 seconds).
- Writing `@n` returns all parameters to that category's preset. Write `%` after `@n`.
- There are up to 8 tracks. Distortion, volume, pan, reverb and the limiter are applied by the same track mixer as `va` (a part shared by all synths). The track and effect parameters of `va` (`trim`, `fader`, `comp`, `eq…`, `dly`, `cho`, `bus` and so on; see the tables in [the va chapter](06-va.md)) can also be written as they are. The overall output goes through the look-ahead limiter. `@shot` sounds are also added before the limiter, and tracks that set `duck` dip when a shot plays (`rrev` and `reso` do nothing). `v`, `@env`, `@vib`, `@detune` and `{ }` also work.

| Tone | Category |
| --- | --- |
| `@0` | Laser (default) |
| `@1` | Blaster / gunshot |
| `@2` | Explosion |
| `@3` | Impact / being hit |
| `@4` | Picking up an item |
| `@5` | UI click |
| `@6` | UI confirm |
| `@7` | Whoosh |
| `@8` | Charge |
| `@9` | Electric shock |

**Layer parameters**: the `N` in `lN_` is the layer number (1–4). For example `%l2_decay=400`. The defaults are the values of the "silent blank state", and the actual values depend on the `@n` preset.

| Parameter | Range | Default | Contents |
| --- | --- | --- | --- |
| `lN_src` | 0–6 | 0 | Source. 0 = none, 1 = sine, 2 = triangle, 3 = sawtooth, 4 = pulse, 5 = noise, 6 = metallic (six pulse waves stacked at odd ratios) |
| `lN_level` | 0–100 | 80 | Volume (%) |
| `lN_pitch` | 0–127 | 60 | Starting pitch (a note number. When played with o4 c. Not used for noise) |
| `lN_pend` | 0–127 | 60 | Ending pitch (a note number). It approaches it from pitch over ptime |
| `lN_ptime` | 1–2000 | 100 | Time for the pitch to reach pend (ms). It moves quickly at first and slowly later |
| `lN_attack` | 0–1000 | 0 | Attack time (ms) |
| `lN_decay` | 1–5000 | 300 | Time to fall to -60 dB after the attack (ms) |
| `lN_delay` | 0–1000 | 0 | Delay before it starts sounding (ms) |
| `lN_ftype` | 0–2 | 0 | Filter type. 0 = low-pass, 1 = high-pass, 2 = band-pass |
| `lN_cut` | 0–135 | 135 | Starting filter frequency (on the same scale as note numbers. 69 = 440 Hz, 135 = about 20 kHz). It moves with the note's pitch |
| `lN_cend` | 0–135 | 135 | Ending filter frequency. It moves linearly from cut between attack and decay |
| `lN_res` | 0–100 | 0 | Filter resonance |

**Overall parameters**:

| Parameter | Range | Default | Contents |
| --- | --- | --- | --- |
| `drive` | 0–100 | 0 | Strength of the distortion. An alias that writes the track mixer's distortion `tdrive`. So that distortion does not make the sound quieter, `fader` becomes `vol` × (1 + `drive` / 60) (at most 200) |
| `rev` | 0–100 | 0 | Amount sent to the track mixer's reverb (%) |
| `rev_size` | 0–100 | 50 | Size of the reverb (length of the reverberation). There is one reverb for the whole synth, so the last value written wins |
| `length` | 10–400 | 100 | A factor (%) applied to all times (ptime, attack, decay, delay) |
| `vol` | 0–100 | 70 | Volume (%). An alias that writes the track mixer's `fader` (with the make-up for `drive`. Writing `vol` or `drive` rewrites `fader`) |
| `pan` | 0–16 | 8 | Pan position. 0 = left, 8 = center, 16 = right |
| `master` | 0–200 | 200 | Overall level (a track mixer value. In `sfx-hd` the default is 200 so the level is the same as before the track mixer) |

The ranges and defaults of the other track mixer parameters (`trim`, `fader`, `comp`, `eq…`, `dly`, `cho`, `bus` and so on) are the same as the tables in [the va chapter](06-va.md).

### Presets and random generation

Presets for macros (`pikopiko::synth::sfx_hd::presets`). The names start with `hd_` so that they do not collide even when listed in the same song as the `sfx` presets. They can also be read as a built-in tone library: writing `#include "@sfx-hd/<category>"` (`shoot`, `explosion`, `hit`, `pickup`, `ui`, `move`, `powerup`, or `@sfx-hd/all` for everything) at the top of a song loads that category's presets as macros, and you can call `$hd_…` in a track.

| Kind | Names |
| --- | --- |
| Shoot (`shoot`) | `hd_laser`, `hd_laser_heavy`, `hd_blaster`, `hd_shotgun` |
| Explosion (`explosion`) | `hd_explosion`, `hd_explosion_big`, `hd_explosion_small` |
| Hit (`hit`) | `hd_impact`, `hd_hit_metal`, `hd_zap` |
| Pick up (`pickup`) | `hd_pickup`, `hd_coin`, `hd_ding` |
| UI (`ui`) | `hd_click`, `hd_confirm`, `hd_cancel`, `hd_error` |
| Move (`move`) | `hd_whoosh`, `hd_dash`, `hd_swipe` |
| Power-up (`powerup`) | `hd_charge`, `hd_boost`, `hd_levelup` |

```text
#synth sfx-hd
$hd_explosion_big = @2 %length=160 %l2_pend=24 %drive=60 %rev=50 %rev_size=90
A $hd_explosion_big o3 c1
```

- `generate(category, seed)` starts from the category's preset and, keeping the layer structure, moves the overall pitch, length (`length`), per-layer volume, decay, filter and strength within a range. `mutate(parameters, seed, amount)` changes a little everything except the layer sources, filter types and pan. Both give the same result for the same arguments.
- For auditioning: `cargo run -p pikopiko --example sfx_hd_export --features sfx-hd -- output-folder [seed]`.

### Notes

- It computes in floating point (`libm`). With the same parameters and sample rate, the sample sequence is the same even on different machines (`crates/pikopiko/tests/integration/sfx_hd_determinism.rs`).
- In real time it is heavier than `sfx` (4 layers × filters, the track mixer). On smartphones and in games, the basic approach is to render it to sound beforehand at load time with `render` and play that ([Pre-rendering (sound effects, WAV)](03-playback.md#pre-rendering-sound-effects-wav)).
- A layer's attack is at least 1 ms (to prevent the pop of a waveform starting abruptly in the middle). The metallic source (`src=6`) stacks pulse waves that are not band-limited, so use it together with a high-pass or band-pass.
- It allocates no memory inside `render()` (`crates/pikopiko/tests/sfx_hd_realtime.rs`). The track mixer's delay buffers are allocated when the synth is made.
- It is not in the runtime layer for the event-sequence binary ([Playing on microcontrollers and Wasm (event-sequence binary)](08-embedded.md)) (it cannot be played on microcontrollers).
