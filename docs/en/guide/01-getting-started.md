# Getting started

## What pikopiko can do

- Parses MML text and returns **all** mistakes at once, with line, column and a suggested fix.
- A `render()` that is safe to call from an audio callback (no allocation, locks or I/O).
- The same input always gives the same sound (deterministic output).
- Stop, pause, seek, tempo scale, loop, per-track mute and solo, range playback. Sound-effect interrupts and markers.
- Pre-rendering: write a whole song into a sample array.
- Built-in synths: the standard `basic` (three pulse waves, triangle, noise), AY-3-8912 / YM2149, and the piezo buzzer `buzzer`. Synths you add with features: TI SN76489 `sn76489`, Famicom `2a03`, Konami SCC `scc`, Game Boy `dmg`, the synth `va`, and the sound-effect synths `sfx` and `sfx-hd`. You can also add your own synth ([Synths](05-synths.md)).
- Switching the dialect (parsing mode) lets it read MML written in a looser style.
- Converts MML on the PC into a small binary that plays on microcontrollers and Wasm with `no_std` and no heap ([Playing on microcontrollers and Wasm](08-embedded.md)).
- The command-line tool `pikopiko` ([CLI](09-cli.md)) and the MCP server `pikopiko-mcp`, with which generative AI can check, fix and render MML ([Using generative AI](10-ai.md)).
- The language server `pikopiko-lsp` for editors, and the language-service layer `pikopiko::language` that an editor of your own can call directly ([Writing in an editor](12-editors.md)).

The core never opens an audio device. The part that sends sound out is handled by the `output` feature of the same crate (mixer and output, [Playing with the mixer (output feature)](03-playback.md#playing-with-the-mixer-output-feature)) or the `kira` feature for kira ([Playing with kira (kira feature)](03-playback.md#playing-with-kira-kira-feature)).

## Installation

Use it from crates.io.

```toml
[dependencies]
pikopiko = "0.4"
# To add features (example: the mixer with cpal output, and the sfx synth)
# pikopiko = { version = "0.4", features = ["output", "sfx"] }
```

There are six crates.

| Crate | Contents |
| --- | --- |
| `pikopiko` | The main crate. MML parsing and expansion, `Player` for playback on the PC, conversion to the event-sequence binary. Output and extension synths are added by features |
| `pikopiko-runtime` | A `no_std`, heap-free runtime. Plays the event-sequence binary on microcontrollers and Wasm ([Playing on microcontrollers and Wasm](08-embedded.md)). `pikopiko` uses it internally too |
| `pikopiko-cli` | The executable `pikopiko` ([CLI](09-cli.md)), `pikopiko-mcp` ([Using generative AI](10-ai.md)) and the language server `pikopiko-lsp` ([Writing in an editor](12-editors.md)) |
| `pikopiko-visualizer` | Calculations for showing sound (spectrum, bass pulse, meters, loudness, beat positions, oscilloscope trigger). It does no drawing; an editor or game draws it in its own look ([README of pikopiko-visualizer](../../../crates/pikopiko-visualizer/README.md)) |
| `pikopiko-wasm` | A layer for using MML translation (with diagnostics) and rendering for an AudioWorklet from JavaScript (WebAssembly) ([README of pikopiko-wasm](../../../crates/pikopiko-wasm/README.md)) |
| `pikopiko-textgen` | A build-time component (builds the tables of translated text). You never use it directly |

Features of `pikopiko` (none are on by default):

| Feature | Contents | Required Rust |
| --- | --- | --- |
| (none) | Parsing, expansion, `Player`, conversion to binary | 1.85 |
| `basic`, `ay`, `buzzer` (on by default) | The built-in synths `basic`, AY-3-8912 / YM2149 and the piezo buzzer. Turn them off with `default-features = false` if you do not use them. A song without `#synth` uses `basic` if the list has it, otherwise the first synth of the list ([Synths](05-synths.md)) | 1.85 |
| `serde` | Adds `Serialize` (and mostly `Deserialize` too) to `Diagnostic`, `Ast`, `Song`, `SongInfo` and others. The JSON reports `pikopiko::report` and WAV export `pikopiko::export::wav` | 1.85 |
| `fluent` | `lang::I18n`, which looks up the UI text of the calling side (an editor, say) with Fluent ([language of diagnostic text](02-diagnostics.md#whats-in-a-diagnostic)) | 1.85 |
| `mixer` | The mixer `pikopiko::mixer` that mixes several songs (to play without an output device: your own output, Wasm, the game loop; see [Playback](03-playback.md#playing-without-an-output-device-your-own-output-wasm-the-game-loop)) | 1.85 |
| `output` | The mixer, plus output to an audio device with cpal `pikopiko::output` (the old name `cpal` is the same; [Playing with the mixer (output feature)](03-playback.md#playing-with-the-mixer-output-feature)) | 1.85 |
| `kira` | An adapter that plays as a kira sound ([Playing with kira (kira feature)](03-playback.md#playing-with-kira-kira-feature)) | 1.86 |
| `va` | The extension synth `va` ([The `va` extension synth](06-va.md)) | 1.85 |
| `sfx`, `sfx-hd` | The sound-effect synths ([Sound-effect synths](07-sfx.md)) | 1.85 |
| `vgm` | VGM export `pikopiko::export::vgm` (AY-3-8912 / YM2149; turns on the `ay` feature too) | 1.85 |
| `sn76489`, `apu2a03`, `scc`, `dmg` | The built-in synths SN76489, Famicom (2A03), Konami SCC and Game Boy ([Synths](05-synths.md)) | 1.85 |

The CLI, MCP server and language server are installed with `cargo install pikopiko-cli` (Rust 1.89 or later. The features of `pikopiko-cli` are `cli` (the executable `pikopiko`), `mcp`, `lsp`, and the synths and output; all are on by default. Dropping the MCP server with `--no-default-features --features audio,va,sfx,sfx-hd` brings it down to 1.88 or later).

## Making the first sound

```rust
use std::sync::Arc;

let mml = "
A t150 @1 o5 l8 e e r e r c e r g4 r4 < g4
B @3 o3 l8 d d r d r d d r g4 r4 < g4
";

let song = pikopiko::compile(mml).expect("the MML has an error");
let mut player = pikopiko::Player::new(Arc::new(song), 48_000);

// Inside the audio callback, hand over the output buffer to be filled
let mut buf = vec![[0.0f32; 2]; 512]; // [left, right] frames
player.render(&mut buf);
```

- `compile()` does "parsing" and "expansion" together and returns a playable `Song`.
- Give `Player::new()` the same sample rate as the output device.
- The buffer given to `render()` is fully overwritten every time. After the song ends, and while paused, it is filled with 0.0.
