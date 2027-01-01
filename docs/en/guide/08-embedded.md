# Playing on microcontrollers and Wasm (event-sequence binary)

For the use "parse on the PC, and the runtime only plays", a song can be converted into a small binary and played by the `no_std`, heap-free runtime. For the details of the format, see [binary-format.md](../binary-format.md).

| Where | Crate used | Contents |
| --- | --- | --- |
| PC (at build time) | `pikopiko` | MML → `Song` → binary (`pikopiko::export::binary::encode`) |
| Runtime | `pikopiko-runtime` | `Sequencer`, which plays the binary; the `Synth` trait; the synths `synth::ay` (AY-3-8912 / YM2149, the `ay` feature), `synth::buzzer` (the `buzzer` feature), `synth::sn76489` (TI SN76489, the `sn76489` feature), `synth::apu2a03` (the Famicom APU, the `apu2a03` feature), `synth::scc` (Konami SCC, the `scc` feature), `synth::dmg` (the Game Boy APU, the `dmg` feature) and `synth::sfx` (the sound-effect synth `SfxSynth` and its synthesis engine, the `sfx` feature) (`#![no_std]`, no `alloc`) |

`ay` and `buzzer` are among the default features. To pick only the synths you use, set `default-features = false` and list the features:

```toml
[dependencies]
pikopiko-runtime = { version = "0.4", default-features = false, features = ["ay"] }
```

When a PC program uses runtime components (`envelope`, `pitch`, `binary` and so on), it can use them as `pikopiko::runtime` without listing `pikopiko-runtime` separately (it is the same version as `pikopiko`).

## Converting on the PC

Convert with the CLI:

```sh
pikopiko build bgm.mml -o bgm.bin
# wrote bgm.bin: 40 bytes (header 11, track A 29. 47 bytes without back references)
```

When you have a size budget, add `--max-size`. If it is exceeded, the binary is still written, the number of excess bytes is printed, and it ends with exit code 1, so putting it in the build procedure lets you notice a budget overrun. The value is in bytes, and with a `k` such as `16k` it is multiplied by 1024. Look at the breakdown (header, envelope table, per track) to decide where to trim. With `--json`, `max_size` is printed too.

```sh
pikopiko build bgm.mml -o bgm.bin --max-size 32
# wrote bgm.bin: 40 bytes (…)
# pikopiko: size exceeds the budget: 40 bytes (budget 32 bytes, 8 bytes over)
```

You can also convert in `build.rs` and embed it in the firmware:

```rust
// build.rs (put pikopiko in [build-dependencies])
fn main() {
    let src = std::fs::read_to_string("music/bgm.mml").unwrap();
    let song = pikopiko::compile(&src).unwrap_or_else(|d| panic!("{d:?}"));
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    let out = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("bgm.bin");
    std::fs::write(out, bytes).unwrap();
    println!("cargo:rerun-if-changed=music/bgm.mml");
}
```

Track mixer values, `#bus` and `#out` (which the chip synths also accept when played on a PC) are not used in the binary; the synth mixes the channels itself. `build` reports W0122 (from the library, `export::binary::ignored_mixer`).

## Playing on the runtime

```rust
#![no_std]
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::binary::Sequencer;

static BGM: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bgm.bin"));

let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
let mut seq: Sequencer<'_, 3> = Sequencer::new(BGM, 22_050).unwrap(); // 3 = the upper limit on the number of tracks it handles
seq.set_looping(true);

// In the audio output interrupt, for example
let mut buf = [[0.0f32; 2]; 64];
seq.render(&mut ay, &mut buf);
```

| Method | Contents |
| --- | --- |
| `Sequencer::new(bytes, sample_rate)` | Checks the byte string and prepares it. `DecodeError` if it is broken |
| `render(&mut synth, out)` | Fills `out`. The first call `reset`s the synth |
| `set_looping(bool)` / `set_loop_limit(Option<u32>)` | Loop playback (returns to the loop point `*`) |
| `set_audible(mask)` / `set_volume(v)` | Channel mute / overall volume |
| `restart()` / `stop()` / `is_finished()` | From the start / stop / whether it ended (`false` while the synth's tail plays after the end of the song) |
| `step(&mut synth)` | Advances by one sample (does not call the synth's `next`). Used for sound-effect interrupts ([Sound-effect interrupts (runtime)](#sound-effect-interrupts-runtime)) |
| `set_paused(bool)` / `is_paused()` | Pause (while stopped, time does not advance and it is silent) |
| `set_tempo_scale(scale × 1000)` | Tempo scale (1000 is unity, 10–100000) |
| `seek(tick)` | Moves to the given position (at the start of the next `render`. The tone, parameters and tempo become the state at the destination) |
| `jump_to_marker(number, JumpAt)` / `cancel_jump()` / `marker_tick(number)` | Moves to a marker (`@mark`, numbered in the order written). `JumpAt::Now`, `Beat`, `Bar`, `End` |
| `set_notify(mask)` / `poll_notice()` | Notices (`SeqNotice`: marker, bar, beat, loop, jump, end). It queues up to 16 |
| `header()` | The synth number, number of tracks, time unit, length, loop point, format version, ticks per quarter note (`ppq`, always 10080), the number of markers (`markers`), the meter (`meter`) and the number of extension-header blocks (`extensions`) |

- With the same byte string and sample rate, the sound is the same, sample for sample, as what the PC's `Player` plays (usable for regression tests).
- The synth's clock and stereo placement are not in the binary. Decide `AyConfig` in the runtime.
- The meaning of the controls is the same as the PC `Player`'s `Command` ([Sound-effect interrupts, markers and notices](03-playback.md#sound-effect-interrupts-markers-and-notices)), and the same operations give the same sound and the same notices. There is one difference: if you move a finished song with `seek` or `jump_to_marker`, `Sequencer` plays from there (`Player` becomes paused).
- A seek rereads the instruction stream from the start, so it takes time proportional to the song length (much faster than making the sound).
- Marker names are not in the binary. Look up the number from the name with `Song::marker_index` on the PC side and make it a constant.
- Range playback and per-track solo are not in `Sequencer` (mute and solo are done with the bits of `set_audible`).
- After the end of the song, it keeps playing until the synth's tail (`Synth::tail_frames`, such as a sound of the sound-effect synth `sfx` that has not finished) ends. The end notice `Finished` comes when the tail has finished (`Notice::Finished` of `Player` comes at the end of the song). With synths that have no tail (the built-in chips), it ends at the end of the song as before.

```rust
use pikopiko_runtime::notice::{JumpAt, NoticeMask, SeqNotice};

seq.set_notify(NoticeMask::DEFAULT | NoticeMask::BAR);
// When the boss fight starts, jump to the second marker (@mark boss) at the start of the next bar
seq.jump_to_marker(1, JumpAt::Bar);
while let Some(n) = seq.poll_notice() {
    match n {
        SeqNotice::Bar(bar) => { /* a bar-synchronized effect */ }
        SeqNotice::Finished => { /* the song ended */ }
        _ => {}
    }
}
```

## Playing songs that combine synths

The binary of a song that combines synths with ranged `#synth` lines ([Synths](05-synths.md#combining-synths-pc)) carries a synth assignment table. Create the synths named in the table, put them in a synth bundle (`Rack`), and pass that to the `Sequencer`.

```rust
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::rack::Rack;
use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
use pikopiko_runtime::synth::sn76489::{Sn76489Synth, Sn76489Config};
use pikopiko_runtime::Synth;

let mut seq: Sequencer<'_, 8> = Sequencer::new(BGM, 22_050).unwrap();
// Create the synths in table order (channel counts from synth_channels). They have different types, so bundle borrowed references here
let mut ay = AySynth::new(AyConfig::ay(), 22_050, seq.synth_channels(0));
let mut psg = Sn76489Synth::new(Sn76489Config::default(), 22_050, seq.synth_channels(1));
let mut rack: Rack<&mut dyn Synth> = Rack::new();
rack.push(&mut ay).unwrap();   // entry 0 (seq.synth_name(0) == Some("ay-3-8912"))
rack.push(&mut psg).unwrap();  // entry 1
seq.route_rack(&mut rack).unwrap();
seq.render(&mut rack, &mut buf);
```

- A binary without the table (a song with one synth) has `header().synths == 0`. Pass a single synth as before.
- When synths with latency (the PC extension synths) are mixed in, pass a buffer of `Rack::delay_needed` frames with `Rack::set_delay_buffer`. The built-in microcontroller synths have no latency and do not need it.
- Synth options (clock and so on) are not in the binary. Decide them when you create the synth.
- Sound effects can interrupt songs that combine synths too. A sound effect borrows the tracks of one synth only: pass `Interrupt::set_scope(mask, first_track)` the bit mask of that synth's tracks (BGM track numbers) and the track that gets the synth-wide parameters back, and give `set_param_info` that synth's parameters. Pass the rack (`&mut rack`) to `Interrupt::render` and `start` ([Sound-effect interrupts (runtime)](#sound-effect-interrupts-runtime)).

## Playing the sound-effect synth sfx

Songs for `#synth sfx` ([Sound-effect synth sfx (retro)](07-sfx.md#sound-effect-synth-sfx-retro)) are played with `synth::sfx::SfxSynth` of `pikopiko-runtime` (the `sfx` feature, `no_std`, heap-free). Each track plays one sound of the synthesis engine, and the tracks are mixed with their pan (`%pan`) and volume (`%vol`, `v`).

```rust
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::synth::sfx::SfxSynth;

static SE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/se.bin"));

let mut seq: Sequencer<'_, 2> = Sequencer::new(SE, 22_050).unwrap();
// 2 = the number of tracks it can hold (this sets the size of the state). The channel count is the binary's track count
let mut sfx: SfxSynth<2> = SfxSynth::new(22_050, usize::from(seq.header().tracks));
seq.render(&mut sfx, &mut buf);
```

- The state takes about 4.6KB per track (it holds two sounds of the synthesis engine per track, to fade the previous sound out over 2 ms): about 4.6KB for 1 track, 9.2KB for 2, 18KB for 4 and 37KB for 8 (measured on a 64-bit PC). On microcontrollers with little RAM, use an `SfxSynth<N>` with only as many tracks as you use.
- With the same byte string and sample rate, the sound is the same, sample for sample, as on the PC `Player` (as long as the PC's overall limiter does not engage; only the PC lowers sounds loud enough for it). The pan uses a table (17 steps) with the same values as the PC track mixer.
- The PC `Player` drops a few milliseconds (the limiter's lookahead) just before returning in a loop, and after a seek or a sound-effect interrupt it sounds that much later. The microcontroller plays without that delay.
- A sound effect that has not finished when the song ends (an explosion and so on) is played to the end as the tail before `Finished` (10 seconds at most).
- The PC track mixer values (`comp`, `rev`, `fader`, `master` and so on) are not used in the binary. `build` reports them with W0122. Pan, volume and the synthesis engine's parameters, which work on microcontrollers too, are not reported.
- It can be used with sound-effect interrupts ([Sound-effect interrupts (runtime)](#sound-effect-interrupts-runtime)) and in songs that combine it with other synths (`Rack`, [Playing songs that combine synths](#playing-songs-that-combine-synths)). Give `set_param_info` the default values of the `sfx` parameters (`pikopiko::synth::sfx::SFX` on the PC).
- With the C interface (`pikopiko-runtime-ffi`), build it with the `sfx` feature and pass `PIKO_RT_SYNTH_SFX` as the `synth` of `piko_rt_init` (`PIKO_RT_SYNTH_AUTO` does not choose it). With it, the state (`piko_rt_state_size`) becomes about 39KB (measured on a 64-bit PC, including 8 tracks of `sfx`), so it is not in the default features.

## Output EQ (runtime)

Applies a band correction to the sound after it has been played out (the `libm` feature). Without changing the song, it imitates the output circuit of real hardware or adapts to a device's speaker. The content is the same as the PC mixer's output EQ ([Output EQ](03-playback.md#output-eq)), with the same kinds of bands and the same prepared corrections.

```rust
use pikopiko_runtime::output::{profile, EqSettings, OutputEq};

// Build the coefficients beforehand (the only place that uses trigonometric functions)
let mut eq = OutputEq::new(EqSettings::new(profile::FAMICOM, 22_050).unwrap());

// Place it after the sound the Sequencer made
seq.render(&mut ay, &mut buf);
eq.process_block(&mut buf);
```

- `no_std` and heap-free. `process` and `process_block` use only multiplications and additions, and can be called inside an audio interrupt.
- The computation is floating point (`f32`). It also runs on microcontrollers without an FPU (such as `thumbv6m`), but each band takes 5 multiplications and 4 additions per sample for each of left and right, so keep the sample rate and the number of bands modest.
- The coefficients are the same on every target (computed with `libm`).

## Size guide

- Notes of the same length in a row take 1 byte per note (when the pitch difference from the previous note is -16 to +15).
- A change of volume or tone, and a short wait, are also 1 byte.
- From the second occurrence of the same sequence, it becomes a back reference (about 3 bytes).
- Using volume envelopes puts the definitions in the header's envelope table (3 bytes per entry plus the number of steps. A `value:frames` step takes 1 byte per 16 frames). The selecting instruction `@env name` is 2 bytes.
- There is only one format, and the header's tables (envelope, vibrato, detune, arpeggio) take 1 byte each with count 0 even when unused. Septuplets, nonuplets, decimal tempos and tick lengths `%n` can also be written in the same format. An accelerando or ritardando (`t140,2`) becomes a tempo instruction per 32nd note, so each one makes the binary larger by 3–4 bytes × the number of divisions.
- The header is about 10 bytes (including 1 byte × 4 for the table counts), and each track adds 1–2 bytes of length.

## Sound-effect interrupts (runtime)

With `pikopiko_runtime::interrupt::Interrupt` in the runtime layer, you can do the same interrupts as `Player` (`no_std`, heap-free). Both the BGM and the sound effects are event-sequence binaries (the beginning of this page). Jumps to markers and notices are done on the BGM's `Sequencer` ([Playing on the runtime](#playing-on-the-runtime)). Even if the BGM returns by looping or seeking, a sounding sound effect does not stop. Pausing the BGM (`set_paused`) stops the sound effects too.

```rust
use pikopiko_runtime::synth::ay::{AySynth, AyConfig};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::{Interrupt, SfxChannels};

let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
let mut bgm: Sequencer<'_, 3> = Sequencer::new(BGM, 22_050).unwrap();
let mut coin: Sequencer<'_, 1> = Sequencer::new(COIN, 22_050).unwrap();
let mut ints = Interrupt::<3, 8>::new(); // 3 channels, remembers up to 8 parameters
// AY parameter defaults and whether each is synth-wide (the same as the PC's SynthSpec. Numbers are %env=0, %env_shape=1, …)
ints.set_param_info(0, 0, false); // env
ints.set_param_info(1, 0, true);  // env_shape
ints.set_param_info(2, 1024, true); // env_period
ints.set_param_info(3, 0, true);  // noise
ints.set_default_tone(0);

// When playing a sound effect (slot 0, borrow C, priority 1, the sound effect's default tone 0)
ints.start(&mut ay, 0, 1, SfxChannels::AUTO, 1, 0).unwrap();
coin.restart();

// In the audio output interrupt, for example (when the sound effect ends, slot 0 stops and C is given back)
let mut buf = [[0.0f32; 2]; 64];
ints.render(&mut ay, &mut bgm, &mut [&mut coin], &mut buf);
```

- `Interrupt::<CH, K>`: `CH` is the upper limit on the number of channels, and `K` is the number of parameters remembered per channel (8 is enough for AY).
- The return value of `ints.start` is the bits of the slots of the sound effects that were replaced (stopped). Stop and give back with `ints.stop(&mut synth, slot)`. `ints.is_active(slot)` tells whether it is sounding.
- With the same byte string and sample rate, the sound is the same, sample for sample, as when registered with `register_sfx` and played on `Player`.

## Playing the piezo buzzer

Use `synth::buzzer` of `pikopiko-runtime` (the `buzzer` feature, `no_std`, heap-free). Advance the event-sequence binary (the beginning of this page) with a `Sequencer` at a low rate (for example 1 kHz, 1 frame = 1 millisecond), and set the PWM again only when the output changes.

```rust
use pikopiko_runtime::synth::buzzer::{BuzzerSynth, BuzzerConfig};
use pikopiko_runtime::binary::Sequencer;

const RATE: u32 = 1_000; // advance with a timer every 1 millisecond
let mut synth = BuzzerSynth::new(BuzzerConfig::new().with_slot_ms(20), RATE, 2); // #synth buzzer slot=20, 2 tracks
let mut seq: Sequencer<'_, 2> = Sequencer::new(SONG, RATE).unwrap();

// In the timer interrupt every 1 millisecond
if seq.step(&mut synth) {
    synth.tick(u32::MAX); // advance the switching by one frame
}
if synth.take_changed() {
    match synth.output() {
        Some(t) => pwm_set(t.freq_hz(), t.duty.permille()), // frequency (Hz) and duty ratio (per mille)
        None => pwm_off(),
    }
}
```

- When using sound-effect interrupts, advance one frame at a time with `ints.render(&mut synth, &mut bgm, &mut [&mut fx], &mut [[0.0; 2]; 1])` (`Synth::next` advances the switching. The returned waveform need not be used). After that, reflect it in the PWM with `take_changed` and `output` as above.
- The `Tone` of `output()` holds the frequency (`freq_mhz` is in 1/1000 Hz, `freq_hz()` is Hz rounded), the tone (`Duty`), the channel sounding and the volume (`velocity`).
- The sounding time is rounded to 1 millisecond (the difference from the sound played on the PC is at most 1 millisecond). Tempo error does not accumulate.
