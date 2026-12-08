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

## Rules of the Rust API

How to build and read the types when you use the library. So that adding synths and notation does not break your code, many public types can gain fields and variants later (Rust's `#[non_exhaustive]`). Outside the crate, write them as follows.

- **Build settings from `Default::default()` and chain `with_field(value)`.** Struct literals (`CompileOptions { … }`) and `..Default::default()` cannot be used. This covers `CompileOptions`, `PlayOptions`, `ClipOptions`, `SwitchOptions`, `OutputOptions`, `FormatOptions`, `CompleteOptions`, `Dialect`, `VoiceParams`, `Character`, `PikoSoundSettings`, the visualizer `Config` and so on; each field has a `with_…` of the same name. You may also set a field after building (`let mut o = CompileOptions::default(); o.include = Some(&files);`).

  ```rust
  let opts = CompileOptions::default()
      .with_synths(pikopiko::synth::ALL)
      .with_include(Some(&files));
  ```

- **Build chip synth configs from `new()` (or `AyConfig::ay()` / `ym()`) and chain `with_…`.** They are `const fn`, so they work in `const` and `static` on microcontrollers (`BuzzerConfig::new().with_slot_ms(20)`, `Fm4Config::new().with_clock_hz(4_000_000)`).
- **Build types without defaults with `new`:** `SampleAsset::new`, `HoverContext::new`, `UserLibrary::new`, `UserKind::new`, `Catalog::new`, `HttpOptions::new` and so on.
- **Describe a custom synth with `SynthSpec::new(name, max_tracks, create)` and chain `with_…`** ([Adding your own synth](05-synths.md#adding-your-own-synth-synth)). Build the parts with `ToneInfo::new`, `ParamInfo::new`, `SynthPreset::new`, `Knob::new` and `ToneFile::new`, all `const fn`. To base a synth on an existing one, chain from it, as in `pikopiko::synth::BASIC.with_name("mine")`.
- **Write a `_` arm when you `match` an enum.** `EventKind`, `Notice`, `Command`, `SeqNotice`, `TokenKind`, the syntax tree `Node` and the error types (`DecodeError`, `MixerError` and so on) may gain variants in later releases.
- **Result and report types are for reading** (`SongInfo`, `CheckReport`, `Diagnostic`, `SongMeta`, the visualizer `Frame` and so on). In tests, compare fields instead of building a struct literal. The visualizer result types can be built with `Default::default().with_…` for trying out drawing.
- **Errors can be shown in the display language:** every error type implements `pikopiko::text::Localized`; `InLang(&e, "ja")` gives Japanese and `Display` gives English.

## Moving from 0.2

What changed in 0.3.

| 0.2 | 0.3 |
| --- | --- |
| `CompileOptions { synths: &s, ..Default::default() }` | `CompileOptions::default().with_synths(&s)` (the same for the other settings) |
| `Dialect { name: "mine", ..Dialect::PIKOPIKO }` | `Dialect::PIKOPIKO.with_name("mine")` |
| `SynthSpec { name: "mine", max_tracks: 4, create, … }` | `SynthSpec::new("mine", 4, create).with_…` |
| `SynthSpec { name: "poly", polyphony: 8, ..BASIC }` | `BASIC.with_name("poly").with_polyphony(8)` |
| `ToneInfo { id: 0 }`, `ParamInfo { name, min, max, default, scope }` | `ToneInfo::new(0)`, `ParamInfo::new(name, min, max, default)` (add `.with_scope(Scope::Synth)` for synth-wide) |
| `Catalog { lang: "en", entries: &[…] }` | `Catalog::new("en", &[…])` (sort by key; otherwise compilation stops) |
| `AyConfig { variant, clock_hz, pan }`, `BuzzerConfig { slot_ms: 20 }` | `AyConfig::ay().with_clock_hz(…).with_pan(…)`, `BuzzerConfig::new().with_slot_ms(20)` |
| `HoverContext { lang, synths, text }` | `HoverContext::new(lang, synths, text)` |
| `HttpOptions { addr, token, allowed_hosts, max_concurrency }` | `HttpOptions::new(addr, max_concurrency).with_token(token).with_allowed_hosts(hosts)` |
| `song.synth` | `song.primary_synth()` (`song.synths` and `song.track_synths` when a song combines synths) |
| A `match` listing every variant | Add `_ => …` at the end |

For the other changes, see the 0.3.0 section of [CHANGELOG.md](../../../CHANGELOG.md) (the "Breaking" items).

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
