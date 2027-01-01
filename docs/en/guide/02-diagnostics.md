# Checking MML and diagnostics

## Receiving all errors at once

```rust
match pikopiko::compile("A c# v99\ncdef") {
    Ok(song) => { /* can be played */ }
    Err(diags) => {
        for d in &diags {
            // e.g. error[E0104] 1:4: Write sharps with `+` (`#` is not allowed) (suggestion: +)
            eprintln!("{d}");
        }
    }
}
```

`compile()` does not stop at the first error; it returns **all** the mistakes.

`Display` (`{d}`, `to_string()`) and `message()` give text in the language used when none is specified (English). The same goes for `Display` of the error types. To show text on screen, build it with the display language passed in (for the text of a diagnostic, `d.message_in("ja")`; for the `error[E0104] 1:4: …` form, `d.in_lang("ja")`; for an error type, `pikopiko::text::InLang(&e, "ja")`).

## Receiving warnings too

`compile()` discards warnings when it succeeds. To see warnings as well (an unused macro, say), use `compile_with_diagnostics()`.

```rust
let (song, diags) = pikopiko::compile_with_diagnostics(src);
// song: Some if there were no errors
// diags: all errors and warnings (in line and column order)
```

## What's in a `Diagnostic`

| Field | Contents |
| --- | --- |
| `code` | A code such as `"E0301"`. Its meaning never changes, so tools may branch on it |
| `severity` | `Severity::Error` or `Severity::Warning` |
| `span` | The position. `line` and `col` start at 1, and `col` and `len` count **characters** (not bytes) |
| `suggestion` | A suggested fix string (it may be absent). Replacing the range of `span` with this string often fixes the problem. It is MML syntax, so it does not depend on the language |
| `key`, `args` | The kind of message (such as `"E0301-value"`) and the values that go into it. Independent of the language |
| `call` | For an error in the body of a macro with arguments, where that macro was called (`name`, `span`, and `file` when inside an included file). The message ends with the same information |

The message text is not a field; it is built when you output it, by choosing a language: `message_in(lang)` (`"ja"` and so on). `message()` is the language used when none is specified (English). The `message` in the JSON of the `serde` feature works the same way: writing `d.in_lang("ja")` gives Japanese, and writing the `Diagnostic` as it is gives English (the report `pikopiko::report::CheckReport` is chosen with `in_lang(lang)`).

To make the UI text of your own program (an editor, say) multilingual too, you can use `pikopiko::lang::I18n` of the `fluent` feature (not on by default). Write your UI text in [Fluent](https://projectfluent.org/) `.ftl` files and pass it to `I18n::new(lang, resources)`; the same entry point then turns diagnostics (`i18n.diagnostic(d)`), errors (`i18n.error(&e)`), synth descriptions (`i18n.synth_text(spec, key)`) and I/O errors (`i18n.io_error(&e)`) into text in that language. If your `.ftl` has the same key as the library (such as `diag-E0301-value`), it is shown in place of the library's text (to change the wording, or to add a language the library lacks). To decide the language, use `pikopiko::lang::pick` (environment variables and the OS language setting) and `resolve`.

For the list of codes, see [chapter 5 of spec.md](../spec.md#5-diagnostic-codes).

## When you only want the AST

For syntax display in an editor and the like, use `parse()`. Even with errors, it returns the `Ast` as far as it could read.

```rust
let (ast, diags) = pikopiko::parse(src);
for track in &ast.tracks {
    println!("track {}: {} elements", track.name, track.nodes.len());
}
```

`parse()` looks at syntax only. Checks such as undefined macros and out-of-range notes are done by `compile()`.

## Looking up a song summary

```rust
let info = pikopiko::describe(&song);
println!("{:.1} s, {} tracks", info.duration_secs, info.tracks.len());
for t in &info.tracks {
    println!("{}: notes {} range {:?} to {:?} tones {:?}",
        t.name, t.note_count, t.lowest_note, t.highest_note, t.tones);
}
```

| Field | Contents |
| --- | --- |
| `duration_secs` | Playing time (including tempo changes, at tempo scale 1.0) |
| `length_ticks` / `ppq` | Length in ticks and the number of ticks per quarter note |
| `tempos` | The tempos used (BPM, in order of appearance). A decimal tempo (`t128.5`) is shown as a decimal. For an accelerando or ritardando (`t140,2`) the intermediate steps are not listed, only the last step (where it arrives) |
| `tracks[].note_count` | Number of notes (notes joined with `&` or `^` count as one) |
| `tracks[].lowest_note` / `highest_note` | Note names in the `"o4c"` form (`lowest_key` / `highest_key` are MIDI numbers) |
| `tracks[].tones` | The tones that actually sounded |
| `tracks[].envelopes` | The names of the volume envelopes used on notes (in order of use) |
| `synth` | The name of the synth used |
| `meta` | Song information (`#title` and so on, [Song information](04-mml.md#song-information)). The same as `Song::meta`. In JSON the key is left out if none was written |
| `key` | The estimated key (`name`: `"A minor"` and so on, `tonic`: an MML note name such as `"a"`, `mode`: `major` / `minor`, `confidence`: certainty from -1 to 1). `None` if there are no pitched notes |

`describe` uses the descriptions of the built-in synths. For a song using an extension synth, pass the list of synths with `pikopiko::describe_with(&song, synths)` and drum and noise tones are left out of the key estimate (the CLI and MCP do this).
