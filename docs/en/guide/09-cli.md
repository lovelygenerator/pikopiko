# CLI

```sh
cargo install pikopiko-cli   # Rust 1.89 or later. Installs pikopiko and pikopiko-mcp
```

| Command | Description |
| --- | --- |
| `pikopiko check song.mml [--json] [--peak]` | Checks the grammar. With `--peak` it also renders the song and warns about sections that clip or are about to clip (W0124; when the peak of a section is above -0.3 dB; takes as long as the rendering) |
| `pikopiko info song.mml [--json]` | Playing time, estimated key, and per-track note count, range and tones. With `--json`, also the chord estimated on each beat `chords` and the energy per bar `energy` (0–100) |
| `pikopiko render song.mml -o out.wav [--rate 44100] [--loops N] [--eq EQ]` | Writes a 16-bit stereo WAV. `--loops` renders up to N returns to the loop point, and `--eq` applies an output EQ before writing (table below). `--fade SECS` (0.1–60) fades out the end. `--lufs LUFS` (-40 to -5) measures the integrated loudness of the written sound (BS.1770, gated) and applies the gain that brings it to the target (to even out the volume of each song. It is not a limiter, so if the peak would exceed -1 dBFS it reports that instead of raising to the target. The same gain is applied to stems). `--stems DIR` also writes a WAV per track (`songname_track.wav`). Stems also pass through the master effects, so adding them up does not equal the whole (`stems` of the MCP `render_mml` makes and names them the same way. [Using generative AI](10-ai.md)). `--report` splits the song into sections (at each `@mark`, or every 8 bars if there are none) and prints a table of volume (`Loud dB`), peak, share of low and high bands and stereo width, plus notices such as volume differences between sections (`--json` for JSON). It measures the written sound (after EQ, fade and `--lufs`). With several tracks it also prints a per-track table (`RMS dB`, volume, peak, bands and width), measured by playing each track alone the same way as `--stems`, so you can see the balance between tracks (a hint for fixing `%gain`; it never rewrites `%gain`. `tracks` in JSON). At the end it prints the mix of the whole song (loudness, true peak, width, loudness between sections) and the places worth listening to, such as tracks whose notes all have the same velocity or thin tones that keep ringing (`mix` in JSON. [Finishing a song](13-finishing.md)). The stem of a track that is sent to a bus also goes through the effects of that bus, and the stem of a bus is the sum of the tracks sent to it. If the `-o` name ends in `.vgm` or `.vgz`, it writes VGM instead of WAV ([VGM](#vgm)) |
| `pikopiko fmt song.mml [--write] [--check] [--width N] [--normalize]` | Tidies whitespace and blank lines; `--normalize` rewrites the shorthand `mp`, `ep`, `en` (and their cancel) into the `@vib`, `@detune`, `@arp` forms; long track lines (default 100 characters) are wrapped. The sound of the song does not change (it checks that the formatted song is the same). By default it prints to standard output; `--write` overwrites the file; `--check` exits with code 1 if formatting is needed. A song with errors is not formatted |
| `pikopiko transpose song.mml --by N [--tracks A,B] [--write]` | Transposes the notes by `N` semitones (-48 to 48; negative is down). Note names are rewritten in the `+` form, and notes that cross an octave are wrapped in `>` `<` (lengths stay). Without `--tracks`, every track and the macro definitions move; with `--tracks`, only those tracks move (macro definitions stay, and macro calls inside those tracks are reported with a warning), and a track name not in the song is an error. By default it prints to standard output; `--write` overwrites the file. Nothing is transposed if a note would leave the range |
| `pikopiko play song.mml --watch [--watch-interval MS]` | A continuation of `play`: watches the file and the files it `#include`s or `#sample`s (default 250 ms), and on save reloads and restarts playback keeping the position. If there is an error it prints the diagnostics and keeps playing the previous version. It cannot be used with standard input (stop with Ctrl-C) |
| `pikopiko spec` | Prints the grammar specification (spec.md) |
| `pikopiko synths [--json]` | The available synths, with their tones, parameters, options, presets, rough knobs and library tones |
| `pikopiko library [@va/bass] [--instrument piano] [--json]` | Prints the tones of the built-in tone library together with their include lines (`#include "@va/bass"`). Narrow it down with `@va` or `@va/bass`; `--instrument` shows only the variations of one instrument ([Tone library](06-va.md#tone-library-include-va)) |
| `library --check <folder>` | Checks a folder of your own tone library (duplicate names, parse errors, descriptions, targets, tones too similar. Exit code 1 if there are errors) ([Your own tone library](06-va.md#your-own-tone-library)) |
| `--tones <folder>` (common to `check`, `render`, `play`, `library` and others. Repeatable. Environment variable `PIKOPIKO_TONES`) | Adds a folder of your own tone library so it can be read with `#include "@name/kind"` ([Your own tone library](06-va.md#your-own-tone-library)) |
| `--synth-def <file>` (can be given to any subcommand. Repeatable. Environment variable `PIKOPIKO_SYNTHS`) | Adds the derived synths of a definition file (TOML) so they can be used with `#synth name`. It is a template that narrows the base synth's channel count, tones and parameter ranges; the sound is the same as the base ([Synths from a definition file](06-va.md#synths-from-a-definition-file)) |
| `pikopiko dx7 patch.syx [--list] [--voice N] [--name NAME]` | Turns a Yamaha DX7 patch (SysEx) into a tone for `va` `@15` (a macro line). It is an approximate import; measure the volume with `tone` and fix it ([6 va](06-va.md)) |
| `pikopiko tone pad timbre.txt [--synth va] [-o out.wav] [--alias] [--track D] [--octave 1] [--ref ref.wav] [--json]` | Plays one tone with the audition phrase for its kind and measures it, printing the items that are off target and the `%gain` value that brings it to the target volume (not printed for synths without `%gain`). Movement over time and clicks are printed too, and `--alias` also measures aliasing. `--track` picks the track to play on (A by default; D for the noise of the chip synths) and `--octave` shifts the audition phrase (-4 to 4); a library tone given by name uses its own track and octave. `--ref` compares with a reference sound (WAV; `--ref-from`, `--ref-to`, `--ref-release`, `--ref-note`). Definition lines can precede the tone in the file, and a tone from the library needs only `$name`. `-o` also writes the sound played for measuring (an MP3 if `.mp3`. [Measuring a tone with numbers](06-va.md#measuring-a-tone-with-numbers)) |
| `pikopiko build song.mml -o song.bin [--json] [--max-size 4k] [--inline hex\|base64\|rust]` | Converts to the event-sequence binary and prints a breakdown of its size. Exit code 1 if `--max-size` is exceeded. `--inline` also prints the binary as text to standard output (`rust` gives `pub static SONG: [u8; N]`. With `--json` it goes into the `inline` field) ([Playing on microcontrollers and Wasm (event-sequence binary)](08-embedded.md)) |
| `pikopiko play song.mml [--track A] [--from 1:30] [--loop \| --loops N] [--buffer 256] [--device NAME] [--rate HZ]` | Plays on the default device (another one with `--device`, chosen by name, id or part of the name). `--track` plays only that track, `--from` is the start position (`90`, `1:30`, `1:30.5`), `--loop` loops until Ctrl-C, `--buffer` is the output buffer size (in frames, [Using it on smartphones and Bevy](03-playback.md#using-it-on-smartphones-and-bevy)), `--rate` is the sample rate to play at (8000–192000; by default the device's rate) |
| `pikopiko play --list-devices` | Lists the output devices (`*` on the default one, with the default rate, channel count and id). It does not read a song |

`--eq` applies, to the sound before it is written, the same correction as the output EQ applied on the game's playback side ([Output EQ](03-playback.md#output-eq)). It is for checking how the song sounds after a correction for a device, without changing the song. Join the items with `,`; they are applied in the order written (up to 6 bands in total).

| Item | Meaning |
| --- | --- |
| `famicom` / `small-speaker` / `subsonic` | Prepared corrections (the Famicom output circuit / cut below 150 Hz, which a small speaker cannot play / cut below 30 Hz) |
| `flat` | No correction (use it alone) |
| `lowcut1:HZ` / `highcut1:HZ` | 1st-order high-pass / low-pass (6 dB per octave) |
| `lowcut:HZ[:Q]` / `highcut:HZ[:Q]` | 2nd-order high-pass / low-pass (12 dB. Q defaults to 0.707) |
| `lowshelf:HZ:DB` / `highshelf:HZ:DB` | Raise or lower the low or high range as a whole |
| `peak:HZ:DB[:Q]` | A peak or dip centered on `HZ` (Q defaults to 1) |

### VGM

`pikopiko render song.mml -o song.vgm` turns a song for `ay-3-8912` or `ym2149` into VGM (a record of chip register writes and waits). Use it to listen with an emulator or player close to the real hardware, or to pass the song to other tools.

- The song's loop point (`*`) becomes the VGM loop. Song information (`#title`, `#composer`, `#artist`, `#comment`) goes into the GD3 tag (`#copyright` is added to the notes).
- With a `.vgz` name (or `--vgm-gzip`) it is compressed with gzip.
- Stereo placement (`pan`) and the song volume are not included (they are not registers). A song for a synth with no registers, such as `basic`, `buzzer` or `va`, is an error. Sound-effect interrupts are not included.
- The MCP `render_mml` also writes the same VGM if you pass `vgm` or `vgz` as the argument `format` (it writes to the server's folder and returns `path`, `bytes`, `format` and `duration_secs` in `render`. No sound is made, so there is no `stats` or `sections`, and `sample_rate`, `loops`, `eq`, `fade`, `lufs` and `include_audio` are not used, and `stems` cannot be used with it).
- In the library it is `pikopiko::export::vgm::encode_vgm` (the `vgm` feature). It is included in the CLI's default build.

Examples: `pikopiko render song.mml -o phone.wav --eq small-speaker`, `--eq subsonic,highshelf:8000:-3`. Numbers outside the range are clamped to the range, as in the library. Exit code 2 if an item cannot be read or there are too many bands.

- A file name of `-` reads from standard input.
- The extension synth `va` ([The `va` extension synth](06-va.md)) and the sound-effect synths `sfx` ([Sound-effect synth sfx (retro)](07-sfx.md#sound-effect-synth-sfx-retro)) and `sfx-hd` ([Sound-effect synth sfx-hd (modern)](07-sfx.md#sound-effect-synth-sfx-hd-modern)) are available in the default build (the `va`, `sfx` and `sfx-hd` features, on by default). MP3 for audition sounds (`tone -o x.mp3`, `format` of the MCP `measure_tone`) is the `mp3` feature (on by default). To drop them, use `--no-default-features --features audio` and add only what you need (example: `--features audio,sfx`).
- `--dialect <name>` sets the default dialect (`check`, `info`, `render`, `build`, `play`). A `#dialect` inside the song takes priority.
- You can use only the options listed for a command in the table above (adding another command's option is a usage error). `-o` (`--output`) is required for `render` and `build`.
- `pikopiko --help` shows the overall usage, and `pikopiko <command> --help` (or `pikopiko help <command>`) shows that command's usage, in the display language. `--version` (`-V`) shows the version.
- `--lang <language>` (`en`, `ja`) chooses the display language. It works with every command and may be written anywhere in the arguments (the `--lang=en` form too).
- `#include "…"` in a song reads from the folder where the song file is (from the current folder for standard input `-`. 22.4).
- Exit codes: 0 = success, 1 = the MML has errors, 2 = a usage or I/O error.
- **Display language**: English and Japanese. It is decided in this order: the `--lang` option, the environment variable `PIKOPIKO_LANG` (`ja`, `en`, `ja-JP` and so on), the environment variables `LC_ALL`, `LC_MESSAGES` and `LANG` (`ja_JP.UTF-8` and so on), then the OS language setting; if no supported language is found it is English. However, writing an unsupported language in `--lang` is a usage error (exit code 2). The usage text (`--help`) and the text of usage errors (an unknown option, a missing required argument and so on) are also in the display language (symbols such as `[OPTIONS]` in the usage line stay in English). Diagnostic messages, including the concrete values (out-of-range value, range, names and so on), are given in that language along with suggested fixes. The output of `spec` follows the language (in Japanese `docs/spec.md`, in other languages the English edition `docs/en/spec.md`). The descriptions of synths, tones, parameters and presets in `synths` follow the language too. In `--json` output as well, `message` and the synth descriptions are text in the display language (the JSON key names and order, and the suggested fixes, do not depend on the language. A diagnostic also carries a language-independent `key` (the kind of message) and `args` (the values that go into the message), so use these when handling it in a program).

Display example of `check` (Japanese display, `--lang ja`):

```text
error[E0104]: シャープは `+` で書く（`#` は使えない）
  --> song.mml:1:15
   | A t140 @1 l8 c#de
   |               ^
   = 修正候補: +
```

English display (`--lang en` or `PIKOPIKO_LANG=en`):

```text
error[E0104]: Write sharps with `+` (`#` is not allowed)
  --> song.mml:1:15
   | A t140 @1 l8 c#de
   |               ^
   = suggestion: +

1 error, 0 warnings
```

Example output of `check --json`:

```json
{
  "ok": false,
  "errors": 1,
  "warnings": 0,
  "diagnostics": [
    {
      "code": "E0104",
      "severity": "error",
      "span": { "line": 1, "col": 15, "len": 1 },
      "message": "シャープは `+` で書く（`#` は使えない）",
      "suggestion": "+",
      "key": "E0104-sharp"
    }
  ]
}
```

(Here `message` is in Japanese because the display language is Japanese; in English it is `Write sharps with `+` (`#` is not allowed)`.)

`key` is the kind of message (the code followed by the kind. Example: `E0301-value`), and `args` is the values that go into the message (omitted when there are none). Neither depends on the language, so you can use them to build the message in another language. For example, the diagnostic for `A v99` looks like this.

```json
{
  "code": "E0301",
  "severity": "error",
  "span": { "line": 1, "col": 3, "len": 3 },
  "message": "`v` の値 99 は範囲外（0〜15）",
  "suggestion": "v15",
  "key": "E0301-value",
  "args": { "cmd": "v", "value": 99, "min": 0, "max": 15 }
}
```

In English it becomes `Value 99 of `v` is out of range (0–15)`. A diagnostic in the body of a macro with arguments also has `call` (the `name` and `span` of the call). Besides a string or an integer, a value in `args` can take the form `{ "term": "term-volume", "text": "音量" }`, which stands for a word (`term` is the translation key, and `text` is the Japanese).
