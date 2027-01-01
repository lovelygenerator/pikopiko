# Writing in an editor (language server and language service)

There are two ways to give an editor for MML highlighting, diagnostics, completion, hover, go to definition, formatting, and "the mapping between source positions and playback positions (ticks)".

- For outside editors (VS Code, Zed, Neovim and so on), connect the language server `pikopiko-lsp`.
- For the calling side, such as an editor of your own, call the core's language-service layer `pikopiko::language` directly inside the same process (it does not talk to a language server, so there is no delay and it is easy to test).

The content of both is the same (the language server only converts the language-service layer into the LSP form and sends it), so the coloring and explanations are the same wherever you see them.

## The language server `pikopiko-lsp`

It is installed together with `pikopiko` and `pikopiko-mcp` by `cargo install pikopiko-cli` (the `lsp` feature of `pikopiko-cli`, on by default). It talks over standard input and output.

```text
pikopiko-lsp [--stdio] [--lang <language>] [--tones <folder>]... [--synth-def <file>]...
```

- `--stdio` is the same whether you write it or not (you may write it to match the editor's settings).
- `--lang` is the language of the diagnostic and hover text (`en`, `ja`). If absent, it is decided in this order: `PIKOPIKO_LANG`, `LC_ALL`, `LC_MESSAGES`, `LANG`, the editor's language (`locale` in initialization), the OS setting.
- `--tones` is a folder of your own tone library (repeatable, environment variable `PIKOPIKO_TONES`). It takes effect in the diagnostics and completion for `#include "@name/kind"` ([Your own tone library](06-va.md#your-own-tone-library)). `--synth-def` is a definition file of derived synths (repeatable, environment variable `PIKOPIKO_SYNTHS`). If either cannot be read at startup, it prints a message and exits with code 2. While running, the tone library is watched for changes (modification time and size, checked on input and requests); when a file changes it is read again and the diagnostics of the open documents are published again. While a file is half-written and cannot be read, the previous tone library stays in use and a message goes to standard error. `--synth-def` is read only once at startup, so after changing it, restart the language server from the editor.
- Exit codes: 0 = normal exit, 2 = a usage error, 1 = an error while running.

What it handles:

| LSP | Contents |
| --- | --- |
| Diagnostics (`textDocument/publishDiagnostics`) | The result of checking when a document is opened or changed. A diagnostic inside a file read by `#include` is shown at the start of the document with the file's position attached |
| Semantic tokens (`textDocument/semanticTokens/full`) | Highlighting (table below) |
| Completion (`textDocument/completion`) | `@` commands, defined names, the tone libraries and files for `#include`, shots for `!`, parameters for `%` (mixer values after `%mix.` and on `#bus`/`#out` lines), bus and output names after `%bus=` and so on |
| Hover (`textDocument/hover`) | Explanations and value ranges of commands, parameters (mixer values for `%mix.name` and on `#bus`/`#out` lines), macros, tones and directives (including `#bus` and `#out`), the place of a definition, and for a note, where it sounds |
| Go to definition (`textDocument/definition`) | The definition of a name such as `$macro` or `@env`, a shorthand, a `!shot`, an `@mark` or `%bus=name` (the `#bus`/`#out` line). On an `#include "…"` line, the file it reads |
| Formatting (`textDocument/formatting`) | The same tidying as `pikopiko fmt` (width 100 characters; the sound does not change). Returns one edit that replaces the whole text. Empty if already tidy; while there are errors it does not format (`null`) |
| `pikopiko/notesAt` (custom) | Arguments `{ textDocument, position }`. The sounds `[{ track, trackName, tick, end, range }]` that the note at that position makes (a note inside a macro or loop gives one per time it sounds) |
| `pikopiko/soundingAt` (custom) | Arguments `{ textDocument, tick }`. The notes sounding at that tick and the range `range` of the body text that produced them |

- Documents are synchronized in full (the whole is checked again every time it changes). `#include` reads from the folder where that document's file is (it cannot read for an unsaved document).
- A tick is in units of a quarter note = `pikopiko::PPQ` (10080). While there are errors, `pikopiko/notesAt` and `pikopiko/soundingAt` return empty.
- Columns are counted in UTF-8 if the editor supports UTF-8, otherwise in UTF-16 (the LSP default).

### Kinds of highlighting

| Kind | Target | Standard type | Custom type |
| --- | --- | --- | --- |
| Comment | From `;` to the end of the line | `comment` | — |
| Directive | The name of a directive such as `#dialect` or `#synth` | `keyword` | — |
| Track | The uppercase track name at the start of a line | `namespace` | — |
| Note | A note (including accidental, length and dot) | `string` | `note` |
| Rest | A rest (including length and dot) | `string` | `rest` |
| Command | `o` `l` `t` `v` `q` `k` `@` (up to the value), `<` `>`, portamento `{` `}` and chord `'`, `@bar`, `@swing` and so on | `function` | — |
| Parameter | `%name=value`, and the `key=value` of directives | `property` | — |
| Macro | `$name`, parameters of macros with arguments (inside `(x, y)` of the definition, and `$x` `${x}` in the body) | `macro` | — |
| Envelope | `@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@mark` and their names, the shorthands `mp` `ep` `en` | `type` | `envelope` |
| Loop | `[` `]n` `]:n` `]:+n` `\|` `*` | `operator` | `loop` |
| Tie | `^` `&` | `operator` | `tie` |
| Number | Other numbers, such as envelope values and tick lengths | `number` | — |
| Shot | `!name` (up to `,volume`), and the definition `@shot name` at the start of a line | `event` | `shot` |

A custom type is used only if it is among the types the editor announced in initialization (`tokenTypes`); otherwise the standard type is sent (so colors appear even in an editor that does not know the custom types).

### Editor setup examples

Connect documents with the extension `.mml` to the executable `pikopiko-lsp`.

Neovim (`vim.lsp.config`):

```lua
vim.filetype.add({ extension = { mml = "mml" } })
vim.lsp.config("pikopiko", { cmd = { "pikopiko-lsp" }, filetypes = { "mml" } })
vim.lsp.enable("pikopiko")
```

Helix (`languages.toml`):

```toml
[language-server.pikopiko]
command = "pikopiko-lsp"

[[language]]
name = "mml"
scope = "source.mml"
file-types = ["mml"]
comment-token = ";"
language-servers = ["pikopiko"]
```

For VS Code and Zed, start `pikopiko-lsp` with an extension that connects a language server (such as an extension for a generic LSP client).

## The language-service layer `pikopiko::language`

It is included in the core `pikopiko` (no feature is needed). `Analysis::new` builds the tokens, diagnostics, definitions, song and note timing from one source, and holds them together with the source's version (the calling side's change number). Rebuild and carry it around on every edit.

```rust
use pikopiko::language::{Analysis, HoverContext};
use pikopiko::CompileOptions;

let src = "$riff = c d\nA o4 $riff e4";
let opts = CompileOptions::default();
let a = Analysis::new(src, 1, &opts);

// Highlighting (a byte range, and a Span of line, column and length (in characters))
for t in a.tokens() {
    let _ = (t.kind, &src[t.bytes.clone()], t.span);
}

// Diagnostics
assert!(a.diagnostics().is_empty());

// Completion (the cursor is a byte position. The range to replace is given in both bytes and characters)
let c = a.complete(src.len(), &opts, false);
let _ = (c.replace, c.replace_chars, c.items);

// Hover (to override the text, pass a function that looks up your UI .ftl)
let over = |_: &str| None;
let ctx = HoverContext::new("ja", pikopiko::synth::BUILTIN, &over);
let h = a.hover(src.find("o4").unwrap(), &ctx).unwrap();
assert!(h.markdown.contains("オクターブ"));

// Go to definition
let def = a.definition(src.rfind("$riff").unwrap()).unwrap();
assert_eq!(def.location().unwrap().span.line, 1);

// Position → when it sounds, tick → what is sounding
let e = &a.notes_at(src.find("e4").unwrap())[0];
let _ = (e.track_name.as_str(), e.tick, e.end);
let _ = a.sounding_at(e.tick);
```

- A position is a `Location`: the core's `Span` (line and column start at 1 and count characters; a `source` of 1 or more means it was read by `#include`), and the byte range in the body. The name of an included source is `Analysis::source_name`.
- Conversion between byte positions, lines, columns and character positions is done by `LineIndex`, `char_to_byte` and `byte_to_char`.
- Hover text is built in the display language. If you write the same keys (`hover-…`, and `synth-…` for synth descriptions) in your UI `.ftl`, you can override it: pass `HoverContext::text` a function that calls `pikopiko::lang::I18n::override_text`.
- The lexical analysis for highlighting is closed within each line, so it does not stop even if the grammar is broken by half-written text. New kinds will continue to be added at the end of the enumeration.

### Editing one note (piano roll)

When a piano roll or similar places, deletes, stretches or moves a note up or down, use the functions in `pikopiko::composer::edit` to rewrite only that note (or rest) in the written text. Because the track line is not rewritten as a whole, repeats, macros, ties and the volume and tone settings between notes stay as they are. Each returns the new text, so the editor applies it as one edit (which can be undone).

```rust
use pikopiko::composer::edit::{
    delete_note, insert_note, notes, set_note_length, set_note_pitch, NoteEditError,
};
use pikopiko::{CompileOptions, PPQ};

let src = "A o4 l8 c d4 r2 [e f]2";
let opts = CompileOptions::default();
let list = notes(src, &opts);                 // track, tick, length, key, position, editable
let d = &list[1];
assert_eq!((d.tick, d.key, d.editable), (PPQ as u64 / 2, 62, true));

// stretch: shortens the rest after it (later notes do not move)
assert_eq!(set_note_length(src, d.span, PPQ as u64 * 2, &opts).unwrap(), "A o4 l8 c d2 r4 [e f]2");
// change only the key: length and time stay; crossing an octave is restored after the note
assert_eq!(set_note_pitch(src, d.span, 74, &opts).unwrap(), "A o4 l8 c >d4< r2 [e f]2");
// delete: becomes a rest of the same length
assert_eq!(delete_note(src, d.span, &opts).unwrap(), "A o4 l8 c r4 r2 [e f]2");
// place: splits the rest at that time; the octave is restored around the note
assert_eq!(
    insert_note(src, "A", PPQ as u64 * 3 / 2, 72, PPQ as u64 / 2, &opts).unwrap(),
    "A o4 l8 c d4 >c8< r4. [e f]2"
);
// notes inside a repeat are refused (changing one would change every pass)
assert_eq!(delete_note(src, list[2].span, &opts), Err(NoteEditError::InLoop));
```

- Times and lengths are internal ticks (in `PPQ` units), keys are MIDI numbers (60 = c in o4), and positions are `Span`s (the `span` from `notes`, the same as the language service's `NoteTime::span`).
- **Later notes do not move**: a deleted note becomes a rest of the same length, stretching takes from the rest right after the note, and shortening adds a rest after it. Without a long enough rest you get `NoteEditError::NoRest`. The result is compiled again to check that the times and keys of the other notes did not change (otherwise `Unresolved`).
- **Refused** (`NoteEditError`): notes inside a repeat (`InLoop`), a macro (`InMacro`) or an included file (`Included`), parts of a chord, portamento or roll (`Grouped`), the length of a note tied with `&` or extended with `^`, and the key of a note tied with `&` (`Tied`). Whether to expand and rewrite the whole thing is up to the caller. The reasons have English and Japanese texts (`pikopiko::text::InLang`).
- Lengths are written as note lengths such as `4` or `8.` when possible, otherwise in notation ticks (`%120`).
- The list can be turned into JSON with the `serde` feature. From JavaScript, use `notes(src, options)` and `editNote(src, op, options)` (`op` is JSON) in `pikopiko-wasm`.

### Connecting to components that take LSP types

For editor components and the like that take `lsp-types` types, you can use `pikopiko-cli`'s conversion entry point `pikopiko_cli::lsp::convert` (if you install `pikopiko-cli` with `default-features = false, features = ["lsp"]`, the command-line, MCP and audio output components are not included).

- Positions and ranges: `convert::position`, `convert::byte`, `convert::range`, `convert::span_range` (the column unit is `Encoding::Utf16` or `Utf8`)
- Highlighting: `convert::TokenLegend` (the legend) and `convert::semantic_tokens`
- Diagnostic severity and completion kinds: `convert::severity` and `convert::completion_kind`

The `lsp-types` version used is re-exported as `pikopiko_cli::lsp::lsp_types` (currently 0.97). For a component that uses a different version of `lsp-types`, convert from the language-service layer's types yourself.
