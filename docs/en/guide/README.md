# pikopiko User Guide

For: game developers and tool developers using pikopiko 0.1.
For how to write MML itself, see the [MML grammar specification (spec.md)](../spec.md).

The guide is split by purpose. If you are new, start with "Getting started".

This is the English edition. The Japanese edition ([../../guide/](../../guide/README.md)) is the source of truth, and the English pages follow it page by page. Pages that are not translated yet link to the Japanese page.

| Page | Contents |
| --- | --- |
| [Getting started](01-getting-started.md) | What you can do, installation (crates, features, required Rust), making the first sound |
| [Checking MML and diagnostics](02-diagnostics.md) | How to receive errors and warnings, what a `Diagnostic` holds and its language, the AST, a song summary |
| [Playback and game integration](03-playback.md) | Controlling `Player`, pre-rendering, mixer / cpal / kira / custom output, output EQ, smartphones and Bevy, sound-effect interrupts, markers and notices |
| [Expressing music in MML](04-mml.md) | Volume envelopes, pitch effects, song info, frame length, gate, `#include`, shots (one-shot layers), bar checks (`@bar`), swing, rolls, dialects |
| [Synths](05-synths.md) | Built-in synths (`basic`, AY-3-8912 / YM2149, `buzzer`, `sn76489`, `2a03`, `scc`, `dmg`), the singing synth `voice`, and how to add your own (`Synth`, `Voice`) |
| [The `va` extension synth](06-va.md) | The virtual-analog synth (the `va` feature) |
| [Sound-effect synths](07-sfx.md) | Retro `sfx` and modern `sfx-hd` (the `sfx` and `sfx-hd` features) |
| [Playing on microcontrollers and Wasm](08-embedded.md) | Converting to the event-sequence binary, and playback, interrupts, output EQ and the buzzer with the `no_std` runtime `pikopiko-runtime` |
| [CLI](09-cli.md) | The `pikopiko` command |
| [Using generative AI](10-ai.md) | The MCP server `pikopiko-mcp`, the check-and-fix loop |
| [Notes and FAQ](11-notes-and-faq.md) | Limits, rules of the Rust API, moving from 0.2, FAQ |
| [Finishing a song](13-finishing.md) | Measuring and fixing dynamics, rhythm, loudness between sections, width and peaks, in order of effect |
| [Writing in an editor](12-editors.md) | The language server `pikopiko-lsp` (highlighting, diagnostics, completion, hover, go to definition, position ↔ tick mapping) and the language-service layer `pikopiko::language` |

Related documents:

- [MML grammar specification](../spec.md) ([日本語](../../spec.md))
- [Event-sequence binary format](../binary-format.md)
- [pikopiko-visualizer](../../../crates/pikopiko-visualizer/README.md) (spectrum, meters, loudness, beat positions; drawing is up to the caller)
- [Changelog](../../../CHANGELOG.md)
