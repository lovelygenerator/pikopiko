# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow [Semantic Versioning](https://semver.org/). Until 1.0, a minor version may contain incompatible changes.

## [Unreleased]

## [0.1.0]

The first public release. The grammar version is 0.12 (`docs/spec.md`). The main features are as follows (for usage, see the user guide `docs/guide/`).

- MML parsing and expansion (loops, macros, `#include`, dialects), and diagnostics with positions and suggested fixes (English and Japanese)
- The player `Player` (`render()` allocates no memory), sound-effect interrupts, markers, and shots `@shot`
- Built-in synths: `basic`, AY-3-8912 / YM2149, `buzzer`, SN76489, 2A03, SCC and Game Boy (chosen by feature). Built-in tone libraries (such as `#include "@va/bass"`)
- Extension synths: the synth `va` and the sound-effect synths `sfx` and `sfx-hd`
- The microcontroller runtime `pikopiko-runtime` (`no_std`, no heap) and the event-sequence binary (`docs/binary-format.md`)
- The mixer for games, `pikopiko::player::mixer` (clips of songs and sound effects, buses, switching at the head of a bar, look-ahead, and following the output device), and a kira adapter
- Export: WAV, VGM (CLI), and measuring tones with numbers, `report::tone` (loudness, envelope, bands, movement over time, clicks and, on request, aliasing), including comparison with a reference WAV (`pikopiko tone --ref`, `measure_tone`'s `reference`)
- The CLI `pikopiko-cli` and the MCP server `pikopiko-mcp` for generative AI (displayed in English and Japanese)
- The synth `va` is a full virtual-analog synth: oscillators and envelopes, filters (ladder, drive), effects (reverbs including a hall, delays, stutter, frequency shifter, gate, exciter, granular and more), modulation (LFOs, a modulation matrix, step modulation, multi-stage envelopes, also with polyphony), a sampler and a polyphonic mode
- Tools for editors and AI: the language server `pikopiko-lsp` (diagnostics, completion, hover, go to definition), your own tone libraries and derived synths (`--tones`, `--synth-def`), `pikopiko fmt`, and a remote MCP server over HTTP (`mcp-http` feature)
- `pikopiko-wasm`, for using MML translation and playback from JavaScript (WebAssembly), plus English documents (the grammar, the user guide and the binary format)
- The visualizer calculations `pikopiko-visualizer` (spectrum, meters, loudness, beat positions and so on. Drawing is left to the user)

[Unreleased]: https://github.com/lovelygenerator/pikopiko/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/lovelygenerator/pikopiko/releases/tag/v0.1.0
