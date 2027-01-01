# Playback and game integration

## Playback (Player)

### Controlling it (Command)

To control playback, pass a `Command` to `handle()`. `handle()` does not allocate memory either, so it may be called on the audio thread.

| Command | Action |
| --- | --- |
| `Play` | Play. From pause it continues, and after the end it starts from the start of the range |
| `Pause` | Pause (keeps the position) |
| `Stop` | Stop and return to the start of the range (it becomes paused) |
| `SetVolume(f32)` | Overall volume. 1.0 is unity |
| `SetTempoScale(f32)` | Tempo scale (0.01–100.0). 2.0 is double speed |
| `SetLooping(bool)` | When it reaches the end, return to the loop point `*` (or to the start of the range if there is none) |
| `SetLoopLimit(Option<u32>)` | Upper limit on the number of loop returns (`None` for unlimited) |
| `Seek(tick)` | Move to the given tick |
| `SetMute { track, muted }` | Mute a track |
| `SetSolo(Some(track))` / `SetSolo(None)` | Play only one track / cancel |
| `SetRange { start, end }` | Play only a range of ticks (`end: None` for to the end). Setting it moves to `start` |
| `SetTranspose(semitones)` | Transposition during playback (−24 to 24). It affects notes that start after it is sent, and sounding notes stay as they are. It has no effect on noise-only tones (such as AY `@1`), and notes that would go outside the synth's range are folded inward in whole octaves (notice `Transposed`). On `va`, noise, clap, hat, snare and cymbal are excluded. It adds to the `k` in the song. On microcontrollers the same sound comes from `Sequencer::set_transpose` (range playback is `Sequencer::set_range`) |

`track` is the number of the track name (`A` = 0, `B` = 1, … not the order written), the same as the synth's channel number. A name skipped in the middle is also counted as an empty track. The correspondence with names is in `song.tracks` (`vec!["A", "B", ...]`).

A tick is a quarter note = 10080 (`pikopiko::PPQ`. Septuplets and nonuplets can be expressed as integers). For example, the start of bar 3 in 4/4 is `10080 * 4 * 2 = 80640`. The tick note length `c%120` written in MML (spec.md 3.1) is a notational tick with a whole note = 1920, and the internal tick is 21 times that (`pikopiko::NOTATION_SCALE`).

### Reading the state

| Method | Contents |
| --- | --- |
| `is_finished()` | It has played to the end (it stays false during loop playback) |
| `is_paused()` | Paused |
| `loops_done()` | Number of loop returns |
| `position()` | The current tick |
| `sounding_spans()` | The source positions of the notes sounding now (for an editor's playback cursor, say) |
| `song()` | The `Arc<Song>` being played |

### Behavior on seek

- Sounding notes stop for the moment. A note that begins before the seek target and continues past it is not sounded; sound resumes from the next note.
- The tone and tempo return to their values at the seek target.

## Pre-rendering (sound effects, WAV)

Sound effects and jingles are easier to handle if you turn them into sample arrays at load time.

```rust
let se = pikopiko::compile("A t240 @0 o6 l32 c e g >c")?;
let samples: Vec<[f32; 2]> = pikopiko::render_to_vec(&se, 48_000);
// samples.len() is exactly the song length (four 32nd notes at t240 = 0.125 s = 6000 frames)
```

The loop setting is ignored, and it writes out to the end of the song once. To make a WAV file, you can use the CLI's `pikopiko render`.

## Embedding in a game engine

### Thread layout

1. **At load time (game thread)**: build a `Song` with `compile()` and put it in an `Arc<Song>`. Parsing allocates memory, so do not do it on the audio thread.
2. **Audio thread**: hold the `Player` and call `render()` in the callback.
3. **Control**: send `Command`s from the game thread through a lock-free ring buffer (such as `rtrb`), and `handle()` them at the start of the callback.

`Player` is `Send`, so after building it you can move it to the audio thread. `Player::new()` itself allocates memory, so build it outside the callback.

### Playing with the mixer (output feature)

`pikopiko::mixer` of the `output` feature opens the default output device and runs a mixer that mixes several songs and sound effects. The handling of the audio thread (the promises in [Thread layout](#thread-layout)) is taken care of inside the crate. It also has buses, clips, lookahead and song switching for playing a game's BGM and sound effects on a single output ([Game BGM and sound effects](#game-bgm-and-sound-effects)). If the default output device changes (headphones plugged or unplugged, say), it reopens and keeps playing.

```toml
[dependencies]
pikopiko = { version = "0.4", features = ["output"] }
```

On Linux you need the ALSA development files (on Debian / Ubuntu, `sudo apt install libasound2-dev`).

```rust
use std::sync::Arc;
use pikopiko::Command;

let mut out = pikopiko::output::Output::open_default()?;   // open the default device

// Build the songs at load time
let bgm = Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap());
let jump = Arc::new(pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap());

let bgm_id = out.play_looped(bgm)?;     // keeps playing, returning to the loop point `*`
out.play(jump.clone())?;                // plays once and is removed automatically when done

out.send(bgm_id, Command::SetTempoScale(1.2))?;  // control a song that is playing
out.stop(bgm_id)?;                               // stop and remove

// Switch BGM with fades (use std::time::Duration;. title and stage are songs built like bgm)
let title_id = out.play_looped(title)?;
// …
out.fade_out_and_stop(title_id, Duration::from_secs(2))?;                   // lower over 2 s and remove
let stage_id = out.play_looped_with_fade_in(stage, Duration::from_secs(2))?; // raise from silence over 2 s
out.fade_to(stage_id, 0.5, Duration::from_millis(500))?;                    // half volume during dialogue
```

| Method | Contents |
| --- | --- |
| `Output::open_default()` | Opens the default output device. Dropping the `Output` stops the sound |
| `Output::open(&OutputOptions::default().with_buffer_frames(Some(256)))` | Opens with a specified output buffer size ([Using it on smartphones and Bevy](#using-it-on-smartphones-and-bevy)). `buffer_frames()` returns the size asked for. With `with_follow_default_device(false)` it does not follow changes of the default device (it reopens only when the device becomes unusable). `with_sample_rate(Some(44100))` sets the sample rate to play at (by default the device's rate) |
| `output::devices()` / `Output::open_device("name or id", &opts)` | Lists the output devices (name, id, whether it is the default, default rate and channel count) / opens the device chosen by name or id. A chosen device does not follow changes of the default device; if it becomes unusable it keeps retrying until it comes back |
| `device_changes()` | The number of times the output device was reopened (when the default device changed or became unusable) |
| `is_connected()` / `take_error()` | Whether sound is going to the output device now / the error when reopening failed (it retries automatically until it can open, so how to tell the user is up to the caller) |
| `play(song)` | Play once. Removed automatically when done |
| `play_looped(song)` | Loop playback (until stopped) |
| `play_player(player)` | Play a configured `Player` (solo, range, loop limit, custom synth and so on) |
| `play_with(player, PlayOptions::default().with_bus(…).with_fade_in(…).with_lookahead(…))` | Play choosing bus, fade-in and lookahead ([Game BGM and sound effects](#game-bgm-and-sound-effects)) |
| `play_clip(&clip, ClipOptions::default().with_volume(…).with_rate(…).with_pan(…).with_bus(…).with_looping(…))` | Play a prepared sound (clip). `stop_clip(id, fade)`, `set_clip_volume(id, v, fade)` |
| `set_bus_volume(bus, v, fade)` / `pause_bus(bus, fade)` / `resume_bus(bus, fade)` / `stop_bus(bus, fade)` | Control the songs and clips of a bus together |
| `switch(from, player, SwitchOptions::default().with_fade(…).with_at(…).with_lookahead(…))` | Crossfade from one song to another. With `with_at(SwitchAt::NextBar)`, from the start of the next bar |
| `set_lookahead(id, d)` / `lookahead(id)` / `lookahead_underruns(id)` | Change the lookahead length / the length buffered now (the delay until a control is heard) / the number of times the buffered sound ran out |
| `send(id, command)` | Send a `Command` to a song that is playing |
| `route_out(id, "name", Some(bus))` | Send an output of the song (`#out name` in MML) to a bus. `None` returns it to the song's master ([Sending song outputs to buses](#sending-song-outputs-to-buses)) |
| `stop(id)` / `stop_all()` | Stop and remove |
| `fade_to(id, volume, duration)` | Change a song's own volume linearly over `duration` (immediately for `Duration::ZERO`). It multiplies with, and is separate from, `Command::SetVolume` |
| `fade_out_and_stop(id, duration)` | Lower to silence, then stop and remove (end of BGM, switching songs) |
| `play_looped_with_fade_in(song, duration)` / `play_player_with_fade_in(player, duration)` | Start playing while rising from silence |
| `set_master_volume(v)` | Overall volume |
| `set_master_limiter(on)` | Whether to apply the final limiter (on by default; see the note below) |
| `set_output_eq(settings)` | Output EQ ([Output EQ](#output-eq)) |
| `is_playing(id)` / `active_count()` | Whether it is playing / the number playing |
| `sample_rate()` / `channels()` | The device's settings |

- Up to 32 songs can play at once (`pikopiko::mixer::MAX_SOUNDS`). Beyond that, `MixerError::TooManySounds`. Clips are separate, up to 64 (`MAX_CLIPS`).
- `play` and `play_looped` play with the synth the song chose (including synths added by features such as `va`).
- No method blocks. If the command queue is full, `MixerError::QueueFull` is returned.
- Build the `Player` you pass to `play_player` with `out.sample_rate()`.
- A fade changes the volume linearly one frame at a time for each song (no allocation on the audio thread). If another fade is sent in the middle of a fade, it starts again from the volume at that moment.
- After all songs and clips are mixed, a look-ahead limiter (ceiling 0.95) is applied once. The songs' own limiters are removed (lowering each song and then adding them would exceed the ceiling again, and the look-ahead delays would add up). The sound comes out late by the limiter's look-ahead (`pikopiko::mixer::limiter_latency_frames`, 2 ms at 48 kHz). If the destination (a game engine, say) has its own limiter, turn it off with `set_master_limiter(false)` (it then only fits the sound within ±1). A `Player` that plays a single song, rendering, and kira still apply the song's limiter as before.

### Game BGM and sound effects

In a game, BGM (an MML song) and sound effects are mixed in the same mixer and the same output. Opening two outputs means the two clocks drift, the ducking times do not match, and device switching must be followed twice, so combine them into one.

```rust
use std::time::Duration;
use pikopiko::mixer::{BusId, Clip, ClipOptions, PlayOptions, SwitchAt, SwitchOptions};
use pikopiko::output::Output;

// Give meaning to the bus numbers (8 buses, 0 is the default)
const MUSIC: BusId = BusId(1);
const SFX: BusId = BusId(2);

let mut out = Output::open_default()?;
let rate = out.sample_rate();

// Sound effects: render them to sound at load time (clips); playing just reads and adds
let shot = Clip::render(&pikopiko::compile("#synth sfx-hd\n…").unwrap(), rate);
out.play_clip(&shot, ClipOptions::default().with_bus(SFX).with_rate(1.12).with_pan(-0.3).with_volume(0.8))?;

// BGM: play with lookahead (less likely to break up even for a heavy synth)
let mut p = pikopiko::synth::player(stage.clone(), rate);
p.handle(pikopiko::Command::SetLooping(true));
let bgm = out.play_with(p, PlayOptions::default().with_bus(MUSIC).with_lookahead(Duration::from_millis(200)))?;

// Ducking: lower only the BGM bus (takes effect at once)
out.set_bus_volume(MUSIC, 0.5, Duration::from_millis(300))?;
// Pause: stop the BGM and keep the position
out.pause_bus(MUSIC, Duration::from_millis(100))?;
out.resume_bus(MUSIC, Duration::from_millis(100))?;

// To the boss song, with a 1-second crossfade at the start of the next bar
let mut boss_p = pikopiko::synth::player(boss.clone(), rate);
boss_p.handle(pikopiko::Command::SetLooping(true));
let boss_id = out.switch(
    bgm,
    boss_p,
    SwitchOptions::default()
        .with_fade(Duration::from_secs(1))
        .with_at(SwitchAt::NextBar)
        .with_lookahead(Duration::from_millis(200)),
)?;
```

A **clip** (`Clip`) is a prepared stereo sound. Make it from an MML song with `Clip::render(&song, rate)`, or from your own sound with `Clip::new(frames, rate)`. Playing does not generate sound; it only applies volume, playback speed (pitch changes too) and placement (equal power like `%pan` of `va`; the width is panned with the balance method) and adds it, so it is light. The delay is only the output buffer. A copy does not copy the content (`Arc`). Up to 64 sound at once, and when full, playing one fades the oldest clip of the same bus out in 2 ms and replaces it.

You can also **play a sound effect as MML** (when you want to change the tone on the spot). If you play it with `play_with` without lookahead, the delay is the same as a clip's and a `Command` takes effect at once. The load of making the sound depends on the synth, so it suits `sfx`, `sfx-hd` and the built-in synths. Layering several songs on a heavy synth can make processing fall behind, so make frequently played sounds into clips. The song slots (32) are shared with the BGM.

**Voice limits and restarts**: for sound effects played as MML, `PlayOptions` can take over the management that a typical game audio engine does. You do not need to keep a table of ids and clean it up every frame.

```rust
use pikopiko::mixer::{GroupId, PlayOptions};

const STEPS: GroupId = GroupId(1);   // give the group number a meaning (no names, like buses)
let opts = PlayOptions::default()
    .with_bus(SFX)
    .with_group(STEPS, 4)            // up to 4 footstep voices; past that, stop the oldest
    .with_restart(JUMP_KEY);         // if a sound with the same key is playing, stop it and start over
out.play_with(pikopiko::synth::player(jump.clone(), rate), opts)?;
```

- The limit (`with_group(group, count)`) counts the songs playing in the same group. 0 means no limit. Songs that are being stopped (fading out) are not counted.
- The restart key (`with_restart(key)`) stops songs with the same key in the same group (songs with no group count as one group). You choose the key values (the sound-effect number and so on). To use a name, call `with_restart_name("jump")` (the 64-bit FNV-1a of the name; the same value as `restart_key("jump")`, and it never changes between versions or platforms).
- Stopping fades out over 5 ms (to avoid a click; change it with `with_steal_fade`, 0 stops at once). A song uses a song slot until it has faded out, so keep the sum of the group limits below 32.

There are 8 **buses** (`MAX_BUSES`). For both songs and clips, you choose one bus when playing (the default is `BusId::MAIN`). A bus's volume multiplies with the per-song, per-clip and overall volumes. A paused bus, once fully lowered, stops advancing its songs and clips, and they continue from where they were on resume.

**Lookahead** (`PlayOptions::lookahead`) is a mechanism that makes a song a little ahead on another thread and buffers it. The audio thread only reads the buffered sound, so the buffered amount can absorb the rare heavy moments of a heavy synth (such as `va`).

- The length is decided per song (the default 0 means no lookahead. The maximum is 2 seconds (`MAX_LOOKAHEAD`). The minimum is the longer of 50 ms (`MIN_LOOKAHEAD`) and twice the output delay, and shorter values are raised to that, because if it is too short the refilling cannot keep up, the buffer runs out and the song falls behind. A guide is 100–200 ms). Whether to look ahead is decided when playback starts, and only the length can be changed afterwards (`set_lookahead`).
- A `Command` (tempo, seek, mute and so on) to a song with lookahead is heard late by the buffered amount. The current delay can be read with `lookahead(id)`. Send it early to allow for the delay, or for a song that must not be delayed, play it with a short lookahead (or none).
- Per-song volume, fades and bus operations are applied when mixing, so they are not delayed (ducking and pause take effect at once).
- The playback position (`position`) and notices (`poll_notice`) follow the sound being heard now, even with lookahead. The beat clock does not drift. The sounding state (`track_activity`) cannot be read for a song with lookahead (0 tracks).
- If the buffered sound runs out, only that song is silent for that time. The count can be read with `lookahead_underruns(id)`, so lengthen it if it grows.
- A lookahead thread is started in the mixer the first time a song with lookahead is played.

- A working example: `cargo run -p pikopiko --release --example mixer_game --features output,va` (plays a `va` BGM with lookahead, and lets you try sound-effect clips, ducking, pause, switching at the next bar and tempo changes interactively. If you switch the default output device while it plays, it reopens and keeps playing).

#### Sending song outputs to buses

To handle part of a song (only the drums, only the voice and so on) on a game-side bus, write an **output** (`#out name`) in the song and connect it to a bus with `route_out` on the playing side. The song only names the output; the game decides which bus it goes to.

```text
#synth va
#out drums %comp=60
A t140 @5 %out=drums o2 l4 c c c c
B t140 @6 %out=drums r4 c r4 c
C t140 @1 o4 l2 e g
```

```rust
const DRUMS: BusId = BusId(3);
let id = out.play_looped(song.clone())?;
out.route_out(id, "drums", Some(DRUMS))?;          // right after starting: plays on DRUMS from the first sound
out.pause_bus(DRUMS, Duration::from_millis(100))?; // stop only the drums (the song keeps going)
out.route_out(id, "drums", None)?;                 // back to the song's master
```

- An output is written like `#bus`, and tracks send to it with `%out=name` (section 3.20 of the grammar). When it is not connected, it sounds the same as `#bus`.
- The sound of a connected output goes to the bus without the song's final stage (the master effects). The song's master volume (`%master`) and the per-song volume (`fade_to`) still apply. Sends to reverb and the like play on the song's bus.
- An output sent to a paused bus is silent, but the song keeps going on its own bus (stopping only the output does not shift the song's position).
- For a song with lookahead, the output splits off only after the buffered time (until then it plays on the song's bus). Connecting right after starting avoids the delay.
- A song can have up to 8 outputs. A name the song does not have is `MixerError::NoSuchOut`. To use only a `Player` without the mixer, use `Player::route_out(index, true)` and `Player::render_outs(main, outs)` (the index comes from `Song::out_index("name")`).

**Song switching** (`switch`) crossfades from the song that is playing to the next one. The next song plays on the same bus as the previous song. With `SwitchAt::NextBar`, it starts playing at the start of the next bar of the previous song (by the meter `#meter`, counted from the start of the song). The decision is made on the audio thread, so it is not affected by game frame delays. The end of a song and the position where a loop returns are also regarded as boundaries. Between songs with lookahead, it may be off by about 512 frames.

### Playing without an output device (your own output, Wasm, the game loop)

When the game engine has its own audio output, when the browser (Wasm) pulls sound from an AudioWorklet, or when the game loop makes the sound, use just the mixer, which opens no device. It needs only the `mixer` feature (without the `output` feature it does not depend on cpal either), and it builds for `wasm32-unknown-unknown`.

```toml
pikopiko = { version = "…", default-features = false, features = ["mixer", "fm4", "sfx"] }
```

```rust
let (mut handle, mut mixer) = pikopiko::mixer::mixer(48_000);
// handle: kept by the side that plays. play / play_with / send / stop, buses and voice limits are the same as Output
// mixer:  kept by the side that pulls the sound, called with the length you want
mixer.process_interleaved(out_buffer, channels);  // or process_stereo(&mut [[f32; 2]])
```

- `Mixer::process_*` neither allocates nor frees memory. A song that has finished is handed back to the `handle` side and freed when you call a `handle` method (or `collect_garbage()`).
- **With a single thread**, you may keep `handle` and `mixer` in the same place (keep both in the game state; every frame, play with `handle`, then pull one frame of sound from `mixer`: 800 frames at 60 fps and 48 kHz). If there is an audio thread, move only `mixer` there.
- Lookahead (`with_lookahead`) starts a thread, so do not use it where there are no threads (Wasm in the browser and so on).
- `Output`, which plays on an output device, derefs to `MixerHandle`. If you write the code that plays sounds to take `&mut MixerHandle`, the same code works on the desktop (`&mut *output`) and on the web (`&mut handle`), with the same mixing, final limiter and voice limits.

```rust
use pikopiko::mixer::{MixerHandle, PlayOptions};

fn play_sfx(h: &mut MixerHandle, song: &std::sync::Arc<pikopiko::Song>, key: u64) {
    let p = pikopiko::synth::player(song.clone(), h.sample_rate());
    let _ = h.play_with(p, PlayOptions::default().with_restart(key));
}

play_sfx(&mut *output, &jump, 1);  // desktop (output feature)
play_sfx(&mut handle, &jump, 1);   // web or your own output (mixer feature)
```

### Playing from your own wasm with an AudioWorklet

This is the layout for building pikopiko into your own wasm together with a game runtime. If you only play MML from JavaScript, use the prebuilt layer `pikopiko-wasm` and its `js/pikopiko-worklet.js` (an example that translates and plays inside the AudioWorklet).

Keep the game and the mixer on the main thread (or a Worker), and let the AudioWorklet only receive the sound and play it 128 frames at a time. The worklet is another thread, so you cannot keep the mixer's `handle` and `mixer` apart there (that needs a threaded wasm build with shared memory). Keep the sound you make in the queue `FrameRing` (described at the end of this section) and hand it to the worklet with `postMessage` or a `SharedArrayBuffer`. Both were checked in Chrome, Firefox and Safari's WebKit: four seconds of playback without a dropout (in Firefox, the very first run dropped one block right at the start; keep more waiting if that matters).

The Rust side (`mixer` feature, exposed to JS with `wasm-bindgen`):

```rust
use pikopiko::mixer::{mixer, FrameRing, Mixer, MixerHandle};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Game { handle: MixerHandle, mixer: Mixer, ring: FrameRing }

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(sample_rate: u32) -> Game {
        let (handle, mixer) = mixer(sample_rate);
        Game { handle, mixer, ring: FrameRing::new(8_192) }
    }
    /// Call every game frame: play sounds with handle, then keep `lead` frames waiting
    pub fn tick(&mut self, lead: usize) {
        self.handle.collect_garbage();
        self.ring.top_up(&mut self.mixer, lead);
    }
    /// Take the waiting sound as left/right (missing frames are silence; returns how many were taken)
    pub fn pop(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        self.ring.pop_planar(left, right)
    }
    pub fn buffered(&self) -> usize { self.ring.len() }
}
```

**The `postMessage` form** (no special setup): the worklet queues the blocks it receives and plays them, and asks for the missing amount when it runs low. The main thread takes the asked amount from the queue and sends it (the sound was already made in the game loop, so the answer goes out at once).

```js
// queue-worklet.js
const LOW = 1024, HIGH = 2048; // when fewer than LOW frames remain, ask for up to HIGH (about 21 ms / 43 ms at 48 kHz)
class Queue extends AudioWorkletProcessor {
  constructor() {
    super();
    this.q = []; this.off = 0; this.queued = 0; this.asked = false;
    this.port.onmessage = (e) => {
      this.q.push([e.data.l, e.data.r]); this.queued += e.data.l.length; this.asked = false;
    };
  }
  process(_in, outputs) {
    const [L, R] = outputs[0];
    let i = 0;
    while (i < L.length && this.q.length) {
      const [l, r] = this.q[0];
      const n = Math.min(L.length - i, l.length - this.off);
      L.set(l.subarray(this.off, this.off + n), i);
      R.set(r.subarray(this.off, this.off + n), i);
      i += n; this.off += n; this.queued -= n;
      if (this.off === l.length) { this.q.shift(); this.off = 0; }
    }
    L.fill(0, i); R.fill(0, i); // silence when short (a dropout)
    if (this.queued < LOW && !this.asked) {
      this.port.postMessage({ need: HIGH - this.queued });
      this.asked = true;
    }
    return true;
  }
}
registerProcessor("queue", Queue);
```

```js
// main thread
const ctx = new AudioContext();
const game = new Game(ctx.sampleRate);
await ctx.audioWorklet.addModule("queue-worklet.js");
const node = new AudioWorkletNode(ctx, "queue", { outputChannelCount: [2] });
node.port.onmessage = (e) => {
  const l = new Float32Array(e.data.need), r = new Float32Array(e.data.need);
  game.pop(l, r);
  node.port.postMessage({ l, r }, [l.buffer, r.buffer]); // transfer without copying
};
node.connect(ctx.destination);
function frame() { /* advance the game, play sound effects */ game.tick(2048); requestAnimationFrame(frame); }
requestAnimationFrame(frame);
// call ctx.resume() from a user gesture (a click etc.)
```

**The `SharedArrayBuffer` form** (no messages; the main thread writes and the worklet reads): serve the page with `Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy: require-corp` (it works only while `crossOriginIsolated` is true).

```js
// sab-worklet.js
class Sab extends AudioWorkletProcessor {
  constructor(opts) {
    super();
    const { sab, capacity } = opts.processorOptions;
    this.idx = new Uint32Array(sab, 0, 2); // [written, read]; both only grow, the difference is what is waiting
    this.l = new Float32Array(sab, 8, capacity);
    this.r = new Float32Array(sab, 8 + 4 * capacity, capacity);
    this.cap = capacity;
  }
  process(_in, outputs) {
    const [L, R] = outputs[0];
    const w = Atomics.load(this.idx, 0), rd = Atomics.load(this.idx, 1);
    const n = Math.min(L.length, (w - rd) >>> 0);
    for (let i = 0; i < n; i++) { const k = (rd + i) % this.cap; L[i] = this.l[k]; R[i] = this.r[k]; }
    L.fill(0, n); R.fill(0, n);
    Atomics.store(this.idx, 1, (rd + n) >>> 0);
    return true;
  }
}
registerProcessor("sab", Sab);
```

```js
// main thread
const CAP = 8192, LEAD = 2048;
const sab = new SharedArrayBuffer(8 + 8 * CAP);
const idx = new Uint32Array(sab, 0, 2);
const L = new Float32Array(sab, 8, CAP), R = new Float32Array(sab, 8 + 4 * CAP, CAP);
await ctx.audioWorklet.addModule("sab-worklet.js");
const node = new AudioWorkletNode(ctx, "sab", {
  outputChannelCount: [2], processorOptions: { sab, capacity: CAP },
});
node.connect(ctx.destination);
const tl = new Float32Array(CAP), tr = new Float32Array(CAP);
function frame() {
  game.tick(LEAD);
  const w = Atomics.load(idx, 0), rd = Atomics.load(idx, 1);
  const n = Math.min(LEAD - Math.min((w - rd) >>> 0, LEAD), game.buffered());
  if (n > 0) {
    game.pop(tl.subarray(0, n), tr.subarray(0, n));
    for (let i = 0; i < n; i++) { const k = (w + i) % CAP; L[k] = tl[i]; R[k] = tr[i]; }
    Atomics.store(idx, 0, (w + n) >>> 0);
  }
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
```

- `pikopiko::mixer::FrameRing` allocates once when made (`FrameRing::new(frames)`); `top_up`, `fill_from`, `push`, `pop_planar` and `pop_interleaved` do not allocate. When it runs short it fills the rest with silence and returns how many frames it took (so you can count dropouts). It has no cross-thread sharing (the JS side crosses threads).
- The amount you keep waiting (`2048` above) is the delay before sound is heard. Keep it longer than the main thread ever stalls and the sound does not break up (2,048 frames is about 43 ms at 48 kHz). `requestAnimationFrame` stops when the tab is in the background, so to keep playing, also call `tick` from `setInterval` or a Worker.
- To throw away old sound after a pause, call `FrameRing::clear` (and drop what the worklet has queued).
- Inside an AudioWorklet there is no dynamic `import()`, `fetch`, `TextDecoder` or `TextEncoder`. To load wasm-bindgen glue inside a worklet, use a static `import` and put a `TextDecoder` stand-in before the glue (`js/pikopiko-text-shim.js` in `pikopiko-wasm`). Make the wasm into a `WebAssembly.Module` on the main thread and send it. The two forms above run no wasm in the worklet, so these limits do not apply to them.

### Output EQ

Without changing the song (MML), it adjusts the sound's frequency bands to the device it plays on. It corresponds to the tone controls (bass and treble) of a playback device. It is applied after all songs are mixed, in the order "mix the songs → EQ → overall volume → limiter → fit within ±1". The default does nothing.

```rust
use pikopiko::runtime::output::{profile, Band, EqSettings};

// Choose a commonly used correction
let eq = EqSettings::new(profile::SMALL_SPEAKER, out.sample_rate()).unwrap();
out.set_output_eq(eq)?;

// Line up bands yourself (up to 6, passed through in the order written)
let eq = EqSettings::new(
    &[
        Band::LowCut { hz: 40.0, q: 0.707 },
        Band::HighShelf { hz: 8_000.0, gain_db: -3.0 },
    ],
    out.sample_rate(),
)
.unwrap();
out.set_output_eq(eq)?;

// Remove it
out.set_output_eq(EqSettings::flat(out.sample_rate()))?;
```

| Prepared corrections (`profile`) | Contents |
| --- | --- |
| `SMALL_SPEAKER` | Cuts below 150 Hz. It does not spend headroom on bass that the speakers of smartphones and handheld consoles cannot play, reducing clipping and buzzing |
| `SUBSONIC` | Cuts only below 30 Hz (inaudible ultra-low sound) |
| `FAMICOM` | Imitates the Famicom console's output circuit (1st-order high-passes at about 90 Hz and about 440 Hz, and a 1st-order low-pass at about 14 kHz) |

| Band (`Band`) | Contents |
| --- | --- |
| `LowCut1 { hz }` / `LowCut { hz, q }` | Cuts low sounds (1st order is 6 dB per octave, 2nd order 12 dB. `hz` is the -3 dB point) |
| `HighCut1 { hz }` / `HighCut { hz, q }` | Cuts high sounds |
| `LowShelf { hz, gain_db }` / `HighShelf { hz, gain_db }` | Raises or lowers low or high sounds as a whole (at `hz` the change is half) |
| `Peak { hz, gain_db, q }` | Makes a peak or dip centered on `hz` |

- The frequency is clamped to 10 Hz up to 0.45 times the sample rate, Q to 0.1–18, and the gain to ±24 dB. A band containing NaN does nothing. With more than 6 bands, `EqSettings::new` returns `None`.
- `EqSettings` is built with the output's sample rate (otherwise `MixerError::SampleRateMismatch`). The coefficients are computed in `EqSettings::new`, so on the audio thread it only swaps and allocates nothing.
- The sound gets louder by as much as the EQ boosts (it does not prevent clipping). When boosting, lower the overall volume.
- If the coefficients change greatly when swapped, a small pop may be heard. Swap at an inconspicuous point such as a break between songs.
- With `EqSettings::gain_db_at(hz)` you can check the shape of a setting (the change at that frequency) without playing.
- When playing with kira, use `PikoSoundData::set_output_eq` and `PikoSoundHandle::set_output_eq` ([Playing with kira](#playing-with-kira-kira-feature)).
- When you handle output yourself, such as playing a `Player` directly, enable the `output-eq` feature and put `pikopiko::runtime::output::OutputEq` at the end of your output (used the same way as [Playing on microcontrollers and Wasm](08-embedded.md#output-eq-runtime)). The `mixer`, `output` and `kira` features enable `output-eq` themselves.
- To check the sound after correction in an exported WAV, use the CLI's `render --eq` or the `eq` of the MCP `render_mml` ([CLI](09-cli.md)).

### BGM loops

Write a loop point `*` in the song ([spec.md 3.6](../spec.md#36-loop-point)), and enable looping on the playback side.

```text
A t140 o4 l8 c e g >c< * [d f a >d<]2 [e g b >e<]2
B o3 l2 c * d e f e
```

- With `play_looped` or `Command::SetLooping(true)`, when it reaches the end it returns to the position of `*` (to the start if there is no `*`).
- With `Command::SetLoopLimit(Some(n))` you can put an upper limit on the number of returns. `Player::loops_done()` tells how many times it has returned.
- For auditioning or WAV export, `render_to_vec_looped(&song, sample_rate, n)` (the intro plus the loop part n+1 times).
- The end of the song is the end of the longest track, and all tracks return to `*` together. A shorter track stays silent until the return, so for a song with a loop point this gives warning W0107 (the message shows the rest to add to align them). Unless you shortened it on purpose, align them with rests.

### Playing with kira (kira feature)

If your game already uses [kira](https://crates.io/crates/kira), you can play a pikopiko song as a kira sound. Mixing, fades, track volumes and effects are left to kira.

```toml
[dependencies]
pikopiko = { version = "0.4", features = ["kira"] }
kira = "0.12"   # the same version as pikopiko's kira feature (also usable as pikopiko::player::kira::kira)
```

```rust
use std::sync::Arc;
use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Decibels, Tween};
use pikopiko::player::kira::{static_sound_data, PikoSoundData};

let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default())?;

// BGM: play while generating in real time
let bgm = Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap());
let mut handle = manager.play(PikoSoundData::new(bgm).looping(true))?;

// Sound effect: pre-render at load time into StaticSoundData
let jump = static_sound_data(&pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap(), 48_000);
manager.play(jump.clone())?;
manager.play(jump.reverse(true))?;            // kira's features can be used as they are

handle.set_tempo_scale(1.2).unwrap();         // a pikopiko control
handle.set_mute(2, true).unwrap();            // mute a part
handle.set_volume(Decibels(-6.0), Tween::default());   // a kira control
handle.stop(Tween { duration: std::time::Duration::from_secs(2), ..Tween::default() });
```

| `PikoSoundData` | Contents |
| --- | --- |
| `new(song)` | Runs a `Player` at 48000 Hz with the song's built-in synth |
| `with_sample_rate(song, rate)` | The `Player`'s rate. Matching kira's output means no interpolation |
| `from_player(player)` | Plays a configured `Player` (custom synth, seek, solo and so on) |
| `.looping(bool)` / `.loop_limit(Option<u32>)` | Whether to return to the loop point `*` / the upper limit on returns |
| `.volume(value)` / `.panning(value)` / `.fade_in_tween(tween)` | kira's volume, panning (a `Value`, so modulators can be used) and fade-in |
| `set_output_eq(EqSettings)` / `sample_rate()` | Output EQ ([Output EQ](#output-eq). Build it at the rate of `sample_rate()`) |

| `PikoSoundHandle` | Contents |
| --- | --- |
| `pause(tween)` / `resume(tween)` / `stop(tween)` | Pause, resume and stop with fades (the same as kira. A sound that is `stop`ped is removed) |
| `set_volume(value, tween)` / `set_panning(value, tween)` | Volume and panning |
| `seek(tick)` / `set_tempo_scale(scale)` / `set_looping(bool)` / `set_loop_limit(n)` | Position, tempo scale, looping |
| `set_mute(track, bool)` / `set_solo(track)` / `set_range(start, end)` | Switching parts, range playback |
| `send(Command)` | Sends other `pikopiko::Command`s as they are |
| `set_output_eq(EqSettings)` / `sample_rate()` | Swaps the output EQ (only the last setting sent arrives) |
| `state()` / `position()` / `loops_done()` | Playback state (kira's `PlaybackState`), position (tick), number of loops |

- pikopiko's controls (`send` and its shortcuts) are sent through a queue of length 64. If it is full, `Err(Command)` is returned.
- When the song plays to the end or the fade of `stop` finishes, kira removes the sound. During loop playback it does not end.
- When the rate of the `Player` differs from that of kira's output, it is matched by linear interpolation. When they are the same there is no interpolation, and the sound is the same as the mixer (`pikopiko::mixer`) and `render_to_vec`.
- It allocates no memory inside `process`. Operations on the handle do not block either.
- The output EQ is applied to the `Player`'s output (at the `Player`'s rate), before interpolation, volume and panning. It uses the same coefficients as the mixer and runtime, so the prepared corrections (such as `FAMICOM`) sound the same. A setting built at a rate different from the `Player`'s is not accepted (it returns `false`). Because it looks 2 frames ahead for interpolation, a swap takes effect 2 frames late. You may also adjust with a kira track's EQ (`EqFilterBuilder`).
- The source positions during playback (`sounding_spans`), starting at a kira clock time (`StartTime`) and `playback_rate` are not supported. Change the speed with `set_tempo_scale`.
- A working example: `cargo run -p pikopiko --example kira_play --features kira,output` (BGM, sound effects, tempo change, mute, pause and fade-out).

| Which to use | |
| --- | --- |
| The `output` feature (`pikopiko::mixer`, `pikopiko::output`) | You want the fewest dependencies. You want to mix BGM and sound effects with pikopiko alone. You want the source positions during playback (an editor, say) |
| The `kira` feature (`pikopiko::player::kira`) | You already use kira. You want to handle fades, tracks, effects and spatial audio with kira |

### Using it on smartphones and Bevy

A sound effect should sound the moment a button is pressed, so keep the audio delay small. The delay is roughly "output buffer size ÷ sample rate".

```rust
use pikopiko::output::{Output, OutputOptions};

// Ask for 256 frames (about 5 ms at 48 kHz). The same as OutputOptions::LOW_LATENCY
let mut out = Output::open(&OutputOptions::default().with_buffer_frames(Some(256)))?;
println!("{:?}", out.buffer_frames()); // Some(256). If outside the device's range, the value clamped to the range
```

- `None` (the default) is the OS's default size, which can be large (tens of ms) on Android and others. If it is too small, processing cannot keep up and the sound breaks up, so choose, between 128 and 512 frames, a value that does not break up on the real device. If the device reports the range it accepts, the request is clamped into it (`pikopiko::output::buffer_size`). The OS may also choose a different size.
- You can also try it in the CLI with `pikopiko play song.mml --buffer 256`.
- On Android and iOS, cpal plays through each OS's audio API (AAudio on Android). Follow cpal's documentation for how to build. Check the delay, load and how it sounds on a real device (CI does not check them).
- For sound effects, `compile` them at load time and keep an `Arc<Song>`, and when playing just call `out.play(sfx.clone())` (do not parse on the spot). For sound effects with the `sfx` and `sfx-hd` synths, see [Sound-effect synths (sfx and sfx-hd)](07-sfx.md).

**Using it with Bevy**: do not use Bevy's audio (`bevy_audio`); hold a `pikopiko::output::Output` (the `output` feature) as a resource. `Output` cannot be touched from several threads at once (it is not `Sync`), so make it a `NonSend` resource.

```rust
use std::sync::Arc;
use bevy::prelude::*;
use pikopiko::output::{Output, OutputOptions};

#[derive(Resource)]
struct Sounds { jump: Arc<pikopiko::Song>, bgm: Arc<pikopiko::Song> }

fn setup_audio(world: &mut World) {
    let out = Output::open(&OutputOptions::LOW_LATENCY).expect("cannot open the audio output");
    world.insert_non_send_resource(out);
    world.insert_resource(Sounds {
        jump: Arc::new(pikopiko::compile("A t240 @1 o5 l32 c e g >c").unwrap()),
        bgm: Arc::new(pikopiko::compile(include_str!("bgm.mml")).unwrap()),
    });
}

fn start_bgm(mut out: NonSendMut<Output>, sounds: Res<Sounds>) {
    let _ = out.play_looped(sounds.bgm.clone());
}

fn jump_sound(keys: Res<ButtonInput<KeyCode>>, mut out: NonSendMut<Output>, sounds: Res<Sounds>) {
    if keys.just_pressed(KeyCode::Space) {
        let _ = out.play(sounds.jump.clone());
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_systems(Startup, (setup_audio, start_bgm).chain())
        .add_systems(Update, jump_sound)
        .run();
}
```

- Used together with the audio of Bevy's `DefaultPlugins`, two devices are opened. If you play with pikopiko alone, remove the `bevy_audio` feature (`bevy = { version = "…", default-features = false, features = [...] }`).
- For a game that plays with kira, use the `kira` feature of [Playing with kira (kira feature)](#playing-with-kira-kira-feature) (the delay follows kira's settings).
- How this example is written (`ButtonInput` and so on) changes with the Bevy version. On the pikopiko side it uses only `Output::open`, `play`, `play_looped` and `send`, which do not depend on the Bevy version.
- For a game that plays BGM and many sound effects, make the sound effects clips and split BGM and sound effects into buses ([Game BGM and sound effects](#game-bgm-and-sound-effects)).

## Sound-effect interrupts, markers and notices

### Sound-effect interrupts

On a real synth (AY has 3 channels), a sound effect **borrows** a BGM channel to sound, and gives it back to the BGM when done. `Player` does exactly this. The BGM keeps advancing while the channel is borrowed, and when done, the BGM's tone, parameters and the note that was sounding are restored on that channel (a sustained note is re-sounded on the spot).

```rust
use std::sync::Arc;
use pikopiko::{compile, Command, Player, SfxChannels};

let bgm = Arc::new(compile("#synth ay\nA t140 l8 * c e g >c<\nB o3 l2 c g\nC l4 e g e g").unwrap());
let mut player = Player::new(bgm, 48_000);
player.handle(Command::SetLooping(true));

// Register sound effects (songs for the same synth as the BGM. Up to 4 tracks. Memory is allocated here)
let coin = player.register_sfx(&compile("#synth ay\nA t240 @0 o6 l16 b >e2").unwrap()).unwrap();
let boom = player.register_sfx(&compile("#synth ay\nA t200 @1 %noise=20 o3 l8 c c c").unwrap()).unwrap();

// Play (no allocation. It can be sent to the audio thread as a Command)
player.handle(Command::PlaySfx { sfx: coin, channels: SfxChannels::AUTO, priority: 1, looping: false });
player.play_sfx(boom, SfxChannels::new(&[1]), 5, false).unwrap(); // borrows B
```

- **Channels to borrow**: with `SfxChannels::AUTO` it takes from the back channels (C for a one-track sound effect on 3 channels). With `SfxChannels::new(&[1, 2])`, track 0 of the sound effect goes to B and track 1 to C.
- **Priority**: if another sound effect is using the channel you want to borrow, it is replaced only when the priority is the same or higher. If lower, it is not played and gives `SfxError::Busy` (notice `SfxRejected`). Playing the same sound effect again restarts it from the beginning. Up to 4 sound effects can play at once.
- **When a sound effect starts**: the sound on the borrowed channel is stopped, the pitch offset is set to 0, the tone to the default tone of the sound effect's song, and the track-level parameters the BGM wrote (`%env`, `%pan` and so on) to their values from before the BGM wrote them. The BGM's tone and settings are not carried over.
- **When giving back**: parameters that only the sound effect wrote return to their values from before the sound effect wrote them (even if the sound effect sets `%pan=0` on C of `#synth ay pan=abc`, it returns to the right when given back). The previous value is read with `Synth::param`. If a custom synth does not implement `param`, it returns to the parameter's default.
- **Synth-wide parameters** (AY's `%env_shape`, `%env_period` and `%noise`): what the sound effect wrote stays at the sound effect's value even if the BGM writes while it plays. When giving back, it returns to the BGM's value (or to the value from before the sound effect if the BGM wrote none).
- **`looping: true`**: returns to the sound effect song's loop point (the start if none) and keeps playing until `Command::StopSfx(id)`.
- While paused, sound effects stop too. Sound effects keep sounding even after the BGM ends, and while they sound `is_finished()` is `false`. If the BGM seeks or loops while a sound effect sounds, the sound effect is not interrupted.
- Mute, solo and tempo scale affect only the BGM. A sound effect plays at the tempo of its own song.
- A sound effect is turned into an event-sequence binary internally and played. A song that cannot be made into a binary, such as one with chords, cannot be registered (`SfxError::Encode`). A song for a different synth cannot be registered either (`SfxError::SynthMismatch`).
- **Music that combines synths** (ranged `#synth`; see [Combining synths](05-synths.md#combining-synths-pc)): write the sound effect for one of the synths in the combination (a `#synth` with no range), and it borrows only that synth's tracks (with Mega Drive-style music, one FM channel goes quiet while the effect plays). `SfxChannels::AUTO` borrows from that synth's last tracks; when you choose by number, use the music's track numbers (0 = A), and only that synth's tracks can be chosen (others give `SfxError::BadChannels`). Keep all the effects registered on one `Player` on the same synth. When the music combines the same synth twice, choose which one to borrow with `register_sfx_on(&sfx, synth_number)` (numbered in the order of the `#synth` lines, from 0).
- If you only want to layer a sound effect over the BGM separately (on a PC, with no need for the channel-count limit), just play it as a separate song with the mixer ([Playing with the mixer (output feature)](#playing-with-the-mixer-output-feature)) or kira ([Playing with kira (kira feature)](#playing-with-kira-kira-feature)).

### Markers and meter

```text
#meter 4/4
A t140 l4 @mark intro c e g e @mark verse c d e f g1 @mark boss [c e g >c<]4
B o3 l1 c c g g c c c c
```

- `@mark name` gives the position in the track a name (spec.md 3.15). It does not affect the sound. A track can have only one of the same name, and it cannot be written inside a loop `[ ]` or a macro.
- You may write the same name at the same position in several tracks (it remains one marker). If the positions are shifted it is E0418, so it can also be used to check that the starts of sections are aligned ([Bar checks](04-mml.md#bar-checks-bar)).
- `#meter 3/4` decides the meter (default 4/4). Bars are counted from the start of the song. It is used for jumps and notices aligned to beats and bars.
- `song.markers` (name and tick), `song.marker_index("boss")`, `song.meter`. They also appear in `pikopiko info` (`markers` and `meter` with `--json`) and in the MCP `describe_mml`.

### Jumps and notices

```rust
use pikopiko::{Command, JumpAt, Notice, NoticeMask};

// When the boss fight starts, jump to boss at the start of the next bar
let boss = player.song().marker_index("boss").unwrap();
player.handle(Command::JumpToMarker { marker: boss, at: JumpAt::Bar });

// Shake the screen on the beat (beat and bar notices are not sent by default)
player.handle(Command::SetNotify(NoticeMask::DEFAULT | NoticeMask::BEAT));

// Read every game frame
while let Some(n) = player.poll_notice() {
    match n {
        Notice::Beat { bar, beat } => { /* a beat */ }
        Notice::Marker { index } => { /* passed a marker */ }
        Notice::SfxFinished(id) => { /* a sound effect finished */ }
        _ => {}
    }
}
```

| `JumpAt` | When it moves |
| --- | --- |
| `Now` | At once |
| `Beat` | At the start of the next beat |
| `Bar` | At the start of the next bar |
| `End` | At the end of the song (instead of returning by a loop) |

| `Notice` | Contents | Sent by default |
| --- | --- | --- |
| `Marker { index }` | Passed a marker (`song.markers[index]`) | Yes |
| `Bar(n)` / `Beat { bar, beat }` | The start of a bar or beat (0-based) | No (`NoticeMask::BAR`, `BEAT`) |
| `Looped(n)` | Returned by a loop (total count) | Yes |
| `Jumped { marker }` | Moved to a marker | Yes |
| `Transposed { track }` | A note that went outside the range because of transposition during playback (`SetTranspose`) was folded (only the first time each time the transposition changes) | No (`NoticeMask::TRANSPOSE`) |
| `Finished` | The BGM ended | Yes |
| `SfxFinished(id)` / `SfxRejected(id)` | A sound effect finished / could not be played | Yes |

- A pending jump can be cancelled with `Command::CancelJump`. Sending it again replaces it with the new one. A jump is kept within the playback range (`SetRange`).
- Notices go into a queue of 64 inside the `Player`, and when it overflows the oldest are dropped. They carry no sample-accurate time (only the order they happened in within that block).
- **Mixer** (`pikopiko::mixer`): register a sound effect with `Player::register_sfx` before `play_player`, and play it with `handle.play_sfx(id, sfx, SfxChannels::AUTO, priority)`. Notices are read with `handle.poll_notice()` (with the song's number, `(SoundId, Notice)`).
- **kira** (`pikopiko::player::kira`): register with `PikoSoundData::register_sfx` and play with `handle.play_sfx(sfx, channels, priority)`. Notices are read with `handle.poll_notice()`.

For the same interrupts on the microcontroller / Wasm runtime, see [Sound-effect interrupts (runtime)](08-embedded.md#sound-effect-interrupts-runtime).
