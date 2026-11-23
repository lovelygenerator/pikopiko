# Texts of the language server (pikopiko-lsp). Every language has the same keys (ftl-check checks them on every build).
# Command-line texts (usage and messages on standard error). Diagnostic and hover texts are in the pikopiko core.

lsp-help =
    pikopiko language server (LSP, standard input/output)

    Usage: pikopiko-lsp [--stdio] [--lang <LANG>] [--tones <DIR>]... [--synth-def <FILE>]...

      --stdio        Talk over standard input/output (the default; accepted for editor settings)
      --lang <LANG>  Language of diagnostics and hovers (en / ja)
      --tones <DIR>  A folder of your own tone library, read with #include "@name/kind" (repeatable; PIKOPIKO_TONES)
      --synth-def <FILE>  A definition file of derived synths (TOML, repeatable; PIKOPIKO_SYNTHS)
      -h, --help     Print this help
      -V, --version  Print the version

    Language: --lang, PIKOPIKO_LANG (en / ja), LC_ALL, LC_MESSAGES, LANG, the editor's language, otherwise the OS setting.
lsp-err-unknown-arg = unknown argument `{ $arg }` (see --help)
lsp-err-bad-lang = the --lang value `{ $value }` is not supported (languages: { $langs })
lsp-err-serve = server error: { $error }
lsp-err-tones-read = cannot read the tone library file { $path }: { $error }
lsp-err-tones-toml = { $path } is not valid TOML
lsp-err-tones-field = { $path }: the item `{ $field }` is missing or has the wrong type
lsp-err-tones-name = { $path }: `{ $name }` is not a valid name (lowercase letters, digits and `_` only)
lsp-err-synthdef-read = cannot read the synth definition file { $path }: { $error }
lsp-err-synthdef-toml = { $path } is not valid TOML
lsp-err-synthdef-field = { $path }: the item `{ $field }` is missing or has the wrong type
lsp-err-synthdef-bad-name = { $path }: `{ $name }` is not a valid synth name (starts with a lowercase letter; lowercase letters, digits, `-` and `_`)
lsp-err-synthdef-name-taken = { $path }: the synth name `{ $name }` is already used
lsp-err-synthdef-unknown-base = { $path }: `{ $name }` has an unknown base synth `{ $base }` (only built-in synths can be a base)
lsp-err-synthdef-bad-channels = { $path }: `{ $name }` has { $value } channels (1 to { $max })
lsp-err-synthdef-unknown-tone = { $path }: `{ $name }` lists tone { $tone }, which the base synth does not have
lsp-err-synthdef-unknown-param = { $path }: `{ $name }` lists the parameter `{ $param }`, which the base synth does not have
lsp-err-synthdef-bad-param-range = { $path }: `{ $name }` has a range for `{ $param }` outside the base synth's range (or min <= default <= max does not hold)
lsp-err-synthdef-too-late = { $path }: `{ $name }` cannot be registered after the synth list is in use
lsp-warn-tones-clash = warning: the tone library `{ $name }` has the same name as a built-in one, so the built-in one is read (rename yours)
lsp-err-missing-value = the option `{ $option }` needs a value (see --help)
lsp-warn-tones-reload = warning: could not reload the tone library ({ $path }); keeping the previous one until the file can be read
