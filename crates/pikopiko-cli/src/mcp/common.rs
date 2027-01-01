//! ツールに共通の部品。
//!
//! どのツールも「MML を検査する → 仕事をする → 検査の報告に結果を足して返す」の形なので、
//! 検査（`compile`）・報告の JSON（`report_json`）・仕事ができなかったときの結果（`failed`）・
//! 引数の誤り（`tool_error`）をここにまとめ、返す JSON の形をツールの間でそろえる。
//! AI が読む文は `tool_text` で `locales/<言語>/mcp.ftl` から作り、外のライブラリの文（英語）は出さない。
//! base64・16 進数・FNV-1a は依存を増やさないための小さな実装。

use super::*;

// ---- 共通の部品 ------------------------------------------------------------

/// 引数の誤りなど、「ツールを呼んだがうまくいかなかった」結果。AIが読んで直せるように文で返す。
pub(super) fn tool_error(message: impl Into<String>) -> CallToolResult {
    CallToolResult::structured_error(json!({ "ok": false, "error": message.into() }))
}

/// `mcp-*.ftl` のキーの文を、値（どれも文字列にして渡す）を入れて組み立てる。
pub(super) fn tool_text(i18n: &crate::text::Texts, key: &str, args: &[(&str, String)]) -> String {
    let args: Vec<(&str, pikopiko::lang::Arg)> =
        args.iter().map(|(k, v)| (*k, v.clone().into())).collect();
    i18n.tr_args(key, &args)
}

pub(super) fn resolve_dialect(
    name: Option<&str>,
    i18n: &crate::text::Texts,
) -> Result<Dialect, CallToolResult> {
    match name {
        None => Ok(Dialect::PIKOPIKO),
        Some(n) => Dialect::builtin(n).ok_or_else(|| {
            let names = Dialect::BUILTIN
                .iter()
                .map(|d| d.name)
                .collect::<Vec<_>>()
                .join(", ");
            tool_error(tool_text(
                i18n,
                "mcp-tool-unknown-dialect",
                &[("name", n.to_string()), ("names", names)],
            ))
        }),
    }
}

/// MCP の読み込みの口に包む前の、共有の定義（`includes`）。録音は [`Config::sample_dir`] の中から
/// [`pikopiko::compiler::include::SampleFolder`] で読む。
pub(super) fn include_sources(
    includes: Option<&std::collections::BTreeMap<String, String>>,
) -> pikopiko::compiler::include::Sources {
    pikopiko::compiler::include::Sources::new(
        includes
            .into_iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.clone())),
    )
}

/// 検査まで済ませた MML。
pub(super) struct Compiled {
    pub(super) song: Option<Song>,
    pub(super) check: CheckReport,
}

pub(super) fn compile(
    mml: &str,
    dialect: Option<&str>,
    includes: Option<&std::collections::BTreeMap<String, String>>,
    config: &Config,
    i18n: &crate::text::Texts,
) -> Result<Compiled, CallToolResult> {
    // 共有の定義も含めた大きさで数える
    let total = mml.len() + includes.map_or(0, |m| m.iter().map(|(k, v)| k.len() + v.len()).sum());
    if total > MAX_SOURCE_BYTES {
        return Err(tool_error(tool_text(
            i18n,
            "mcp-tool-too-large",
            &[
                ("total", total.to_string()),
                ("max", MAX_SOURCE_BYTES.to_string()),
            ],
        )));
    }
    let (song, diags) = with_compile_options(dialect, includes, config, i18n, |opts| {
        pikopiko::compile_with(mml, opts)
    })?;
    Ok(Compiled {
        song,
        check: check_report(diags, i18n),
    })
}

/// ツールの翻訳の設定を組み立てて `f` に渡し、その結果を返す。方言が知らない名前ならツールのエラー。
///
/// 何のためにあるか：検査（[`compile`]）と、曲を書き換えるツール（`format_mml`・`transpose_mml`・
/// `edit_timbre`）が書き換えた曲を読み直すときは、同じ読み込みでなければならない（違うと、検査は通るのに
/// 読み直しだけが失敗する）。読み込みは、共有の定義（`includes`）→ 録音のフォルダー（[`Config::sample_dir`]
/// の `#sample`・`#wavetable`）→ 利用者の音色集（[`Config::tones`]）の順に包む。
///
/// 包みは前の包みを借りるので、設定を値として返せない。そのため設定を使う仕事を `f` で受け取る。
pub(super) fn with_compile_options<R>(
    dialect: Option<&str>,
    includes: Option<&std::collections::BTreeMap<String, String>>,
    config: &Config,
    i18n: &crate::text::Texts,
    f: impl FnOnce(&CompileOptions<'_>) -> R,
) -> Result<R, CallToolResult> {
    let dialect = resolve_dialect(dialect, i18n)?;
    let sources = include_sources(includes);
    let folder =
        pikopiko::compiler::include::SampleFolder::new(&sources, config.sample_dir.as_deref());
    let loader = pikopiko::synth::tones::user::WithLibraries::new(Some(&folder), &config.tones);
    let opts = CompileOptions::default()
        .with_dialect(dialect)
        .with_synths(pikopiko::synth::all())
        .with_include(Some(&loader));
    Ok(f(&opts))
}

/// 診断の報告。診断の文はツールの言語に合わせる（キーと値は JSON の `key`・`args` に残る）。
pub(super) fn check_report(
    diags: Vec<pikopiko::Diagnostic>,
    i18n: &crate::text::Texts,
) -> CheckReport {
    CheckReport::new(diags)
        .in_lang(i18n.lang())
        .with_messages(|d| i18n.diagnostic(d))
}

impl PikoServer {
    /// [`with_compile_options`] をこのサーバーの設定と言語で。
    pub(super) fn with_compile_options<R>(
        &self,
        dialect: Option<&str>,
        includes: Option<&std::collections::BTreeMap<String, String>>,
        f: impl FnOnce(&CompileOptions<'_>) -> R,
    ) -> Result<R, CallToolResult> {
        with_compile_options(dialect, includes, &self.config, &self.i18n, f)
    }

    /// 診断の報告（[`check_report`]）をこのサーバーの言語で。
    pub(super) fn check_report(&self, diags: Vec<pikopiko::Diagnostic>) -> CheckReport {
        check_report(diags, &self.i18n)
    }

    /// MML を検査し、曲にできたら曲と検査の報告を返す（引数は `compile` と同じ）。MML にエラーが
    /// あれば、`what`（できなかった仕事の文のキー `mcp-tool-what-…`）の仕事ができなかった結果
    /// （診断つき）を返す。曲を使うツール（`describe`・`build`・`render`・`edit_timbre`）の入口。
    pub(super) fn compile_song(
        &self,
        mml: &str,
        dialect: Option<&str>,
        includes: Option<&std::collections::BTreeMap<String, String>>,
        what: &str,
    ) -> Result<(Song, CheckReport), CallToolResult> {
        let c = compile(mml, dialect, includes, &self.config, &self.i18n)?;
        match c.song {
            Some(song) => Ok((song, c.check)),
            None => Err(failed(&c.check, what, &self.i18n)),
        }
    }
}

/// 検査の報告に、ツール固有の項目を足した JSON。
pub(super) fn report_json(check: &CheckReport, extra: Vec<(&str, Value)>) -> Value {
    let mut m = match serde_json::to_value(check) {
        Ok(Value::Object(m)) => m,
        _ => Map::new(),
    };
    for (k, v) in extra {
        m.insert(k.to_string(), v);
    }
    Value::Object(m)
}

/// MML にエラーがあって、ツールの仕事ができなかったときの結果（診断つき）。
/// `what` は、できなかった仕事の文のキー（`mcp-tool-what-…`）。
pub(super) fn failed(check: &CheckReport, what: &str, i18n: &crate::text::Texts) -> CallToolResult {
    let message = tool_text(
        i18n,
        "mcp-tool-failed",
        &[
            ("what", i18n.tr(what)),
            ("errors", check.errors.to_string()),
        ],
    );
    CallToolResult::structured_error(report_json(check, vec![("error", Value::String(message))]))
}

pub(super) use crate::inline::base64;

/// FNV-1a（ファイル名を入力から決めるための簡単なハッシュ）。
pub(super) fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in parts {
        for &b in *p {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h ^= 0xff; // 区切り
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// `render_mml` で `name` を省いたときのファイル名（拡張子なし）：入力から決まる `render-<16 進>`。
///
/// 同じ入力なら同じ名前になる（書き直しても増えない）。ハッシュに入れるのは、MML・方言・`head`・
/// 共有の定義（名前と本文）・`tail` の順。`head` と `tail` は書き出し方ごとの値（WAV ならサンプルレートと
/// ループの回数、渡したときだけの EQ・フェード・ラウドネス。VGM なら拡張子）で、並びを変えると今までの
/// 名前が変わる。
pub(super) fn default_render_name(args: &RenderArgs, head: &[&[u8]], tail: &[&[u8]]) -> String {
    let mut parts: Vec<&[u8]> = vec![
        args.mml.as_bytes(),
        args.dialect.as_deref().unwrap_or("").as_bytes(),
    ];
    parts.extend_from_slice(head);
    for (k, v) in args.includes.iter().flatten() {
        parts.push(k.as_bytes());
        parts.push(v.as_bytes());
    }
    parts.extend_from_slice(tail);
    format!("render-{:016x}", fnv1a(&parts))
}

impl PikoServer {
    /// 書き出したファイル（`path` は [`Config::out_dir`] の中）を書き、絶対パスを返す。フォルダーがなければ
    /// 作る。書けなければツールのエラー（入出力のエラーは表示の言語の文）。
    ///
    /// Windows で `\\?\C:\…` の形にならないよう、canonicalize ではなく絶対パスにする。
    pub(super) fn write_output(
        &self,
        path: std::path::PathBuf,
        bytes: &[u8],
    ) -> Result<std::path::PathBuf, CallToolResult> {
        if let Err(e) = std::fs::create_dir_all(&self.config.out_dir)
            .and_then(|()| std::fs::write(&path, bytes))
        {
            return Err(tool_error(self.tr(
                "mcp-tool-write-failed",
                &[
                    ("path", path.display().to_string()),
                    ("error", self.i18n.io_error(&e)),
                ],
            )));
        }
        Ok(std::path::absolute(&path).unwrap_or(path))
    }
}

pub(super) fn valid_file_name(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
