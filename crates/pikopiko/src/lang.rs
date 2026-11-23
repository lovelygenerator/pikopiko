//! 画面の言語の決め方と、画面の文言の口。
//!
//! - 言語は [`LANGUAGES`]（先頭の英語が基準）。タグ（`ja-JP`、`en_US.UTF-8` など）からは
//!   [`resolve`]、環境変数と OS の言語設定からは [`pick`] で選ぶ。OS の言語設定を読むのは使う側
//!   （`sys-locale` など）。
//! - 診断・エラー・音源の説明の文は、それを作るクレートが表で持つ（このクレートと各音源の
//!   `locales/*.ftl`）。画面には、選んだ言語を渡して作る（`Diagnostic::message_in(lang)`、
//!   `text::InLang(&e, lang)`）。`Display`（`to_string()`）は言語を指定しないときの言語（英語）の
//!   文なので、画面には使わない。
//! - 外のライブラリのエラー（入出力など）は、種類ごとの自前の文にする（[`io_error`]）。
//! - `fluent` 機能の [`I18n`]：使う側（CLI・MCP サーバー・エディタなど）が自分の画面の文言を
//!   [Fluent](https://projectfluent.org/) の `.ftl` で持ち、同じ口から引く。使う側の `.ftl` に
//!   このクレートや音源の文と同じキーを書くと、そちらが優先される（上書き・言語の追加）。

/// 選べる言語（タグ、その言語での名前）。先頭が基準（表にない文の戻り先）。言語を足すときは、
/// 各クレートの `locales/` に `.ftl` を足して、ここに 1 行足す。
pub const LANGUAGES: &[(&str, &str)] = &[("en", "English"), ("ja", "日本語")];

/// 言語タグ（`ja-JP`、`en_US.UTF-8`、`ja_JP` など）から、対応する言語を選ぶ。合うものがなければ
/// 基準の `en`。
///
/// ```
/// assert_eq!(pikopiko::lang::resolve("ja_JP.UTF-8"), "ja");
/// assert_eq!(pikopiko::lang::resolve("fr-FR"), "en");
/// ```
pub fn resolve(tag: &str) -> &'static str {
    lookup(tag).unwrap_or(LANGUAGES[0].0)
}

/// 言語タグから対応する言語を探す。[`resolve`] と同じ読み方で、合うものがなければ `None`。
///
/// 利用者がはっきり指定した言語（コマンドラインの `--lang` など）が対応していないことを、
/// 英語に黙って戻さずに知らせるために使う。環境変数や OS の言語設定のように「合わなければ
/// 英語」でよいところは [`resolve`]・[`pick`] を使う。
///
/// ```
/// assert_eq!(pikopiko::lang::lookup("ja-JP"), Some("ja"));
/// assert_eq!(pikopiko::lang::lookup("fr"), None);
/// ```
pub fn lookup(tag: &str) -> Option<&'static str> {
    let base = tag.split('.').next().unwrap_or(tag);
    let lang = base
        .split(['-', '_', '@'])
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    LANGUAGES.iter().map(|(t, _)| *t).find(|t| *t == lang)
}

/// 設定ファイルを持たないプログラム（CLI、MCP サーバー）の言語の決め方：`env`（環境変数
/// `PIKOPIKO_LANG` の値。空でなければ）、`os`（OS の言語設定）の順。対応する言語がなければ英語。
///
/// ```
/// use pikopiko::lang::pick;
/// assert_eq!(pick(Some("ja"), Some("en-US")), "ja");
/// assert_eq!(pick(Some(" "), Some("ja-JP")), "ja");
/// assert_eq!(pick(None, None), "en");
/// ```
pub fn pick(env: Option<&str>, os: Option<&str>) -> &'static str {
    let tag = env
        .filter(|s| !s.trim().is_empty())
        .or(os)
        .unwrap_or_default();
    resolve(tag)
}

/// 入出力のエラーの文。よくある種類（見つからない、権限がないなど）は `lang` の文にし、
/// OS やライブラリの文（OS の言語で書かれる）を混ぜない。ほかの種類は、決まった文の後に
/// 括弧で元の文を添える。
///
/// ```
/// let e = std::io::Error::from(std::io::ErrorKind::NotFound);
/// assert_eq!(pikopiko::lang::io_error(&e, "ja"), "ファイルが見つからない");
/// assert_eq!(pikopiko::lang::io_error(&e, "en"), "file not found");
/// ```
pub fn io_error(e: &std::io::Error, lang: &str) -> String {
    let key = io_error_key(e);
    let Some(segs) = crate::text::find(crate::text_table::CATALOGS, lang, key) else {
        return e.to_string();
    };
    let detail = e.to_string();
    let mut out = String::new();
    let _ = crate::text::write_segs(&mut out, segs, &mut |_, w| w.write_str(&detail));
    out
}

/// 入出力のエラーの種類の文のキー（`io-…`）。
pub fn io_error_key(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "io-not-found",
        K::PermissionDenied => "io-permission-denied",
        K::AlreadyExists => "io-already-exists",
        K::InvalidData => "io-invalid-data",
        K::UnexpectedEof => "io-unexpected-eof",
        K::BrokenPipe => "io-broken-pipe",
        K::OutOfMemory => "io-out-of-memory",
        K::Unsupported => "io-unsupported",
        _ => "io-other",
    }
}

/// 文に入れる値。
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    Str(String),
    Num(f64),
}

impl std::fmt::Display for Arg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Arg::Str(s) => f.write_str(s),
            Arg::Num(n) => write!(f, "{n}"),
        }
    }
}

impl From<&str> for Arg {
    fn from(s: &str) -> Self {
        Arg::Str(s.to_string())
    }
}
impl From<String> for Arg {
    fn from(s: String) -> Self {
        Arg::Str(s)
    }
}
impl From<f64> for Arg {
    fn from(n: f64) -> Self {
        Arg::Num(n)
    }
}
impl From<u64> for Arg {
    fn from(n: u64) -> Self {
        Arg::Num(n as f64)
    }
}
impl From<u32> for Arg {
    fn from(n: u32) -> Self {
        Arg::Num(f64::from(n))
    }
}
impl From<usize> for Arg {
    fn from(n: usize) -> Self {
        Arg::Num(n as f64)
    }
}
impl From<i64> for Arg {
    fn from(n: i64) -> Self {
        Arg::Num(n as f64)
    }
}

#[cfg(feature = "fluent")]
pub use fluent::I18n;

#[cfg(feature = "fluent")]
mod fluent {
    use super::{Arg, LANGUAGES};
    use crate::compiler::diagnostic::{DiagArg, Diagnostic};
    use crate::text::{Catalog, Localized, Seg, TextArg};
    use crate::SynthSpec;
    use fluent_bundle::concurrent::FluentBundle;
    use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
    use unic_langid::LanguageIdentifier;

    type Bundle = FluentBundle<FluentResource>;

    /// 値の場所のない文。
    fn plain(segs: &[Seg]) -> String {
        let mut out = String::new();
        let _ = crate::text::write_segs(&mut out, segs, &mut |_, _| Ok(()));
        out
    }

    fn bundle(tag: &str, resources: &[(&str, &[&str])]) -> Bundle {
        let id: LanguageIdentifier = tag.parse().expect("言語タグが不正");
        let mut b = FluentBundle::new_concurrent(vec![id]);
        // 値の前後に見えない制御文字を入れない（画面とテストの文字列を一致させる）
        b.set_use_isolating(false);
        for src in resources
            .iter()
            .filter(|(t, _)| *t == tag)
            .flat_map(|(_, s)| s.iter())
        {
            let res = FluentResource::try_new((*src).to_string()).expect("ftl の構文が不正");
            b.add_resource(res).expect("ftl のキーが重複している");
        }
        b
    }

    fn fluent_args(args: &[(&str, Arg)]) -> FluentArgs<'static> {
        let mut fa = FluentArgs::new();
        for (name, v) in args {
            match v {
                Arg::Str(s) => fa.set(name.to_string(), FluentValue::from(s.clone())),
                Arg::Num(n) => fa.set(name.to_string(), FluentValue::from(*n)),
            }
        }
        fa
    }

    /// 1 つの言語の画面の文言（Fluent、`fluent` 機能）。
    ///
    /// 使う側の `.ftl`（ビルドのときに `include_str!` で埋め込んだもの）を渡して作る。文は次の順に
    /// 引く：使う側の `.ftl`（選んだ言語）→ このクレート・音源の表（選んだ言語、なければ英語）→
    /// 使う側の `.ftl`（英語）→ キーそのもの。診断・エラー・音源の説明は、使う側の `.ftl` に同じ
    /// キー（`diag-<キー>`・`err-…`・`synth-…`・`term-…`・`io-…`）を書くと上書き・追加できる。
    ///
    /// ```
    /// const APP: &[(&str, &[&str])] = &[
    ///     ("en", &["app-hello = Hello, { $name }"]),
    ///     ("ja", &["app-hello = こんにちは、{ $name }"]),
    /// ];
    /// let t = pikopiko::lang::I18n::new("ja", APP);
    /// assert_eq!(t.tr_args("app-hello", &[("name", "pikopiko".into())]), "こんにちは、pikopiko");
    /// ```
    ///
    /// # Panics
    ///
    /// `.ftl` の構文が不正なとき、または使う側の `.ftl` どうしでキーが重なるとき。
    pub struct I18n {
        tag: &'static str,
        current: Bundle,
        fallback: Bundle,
    }

    impl std::fmt::Debug for I18n {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("I18n").field("lang", &self.tag).finish()
        }
    }

    impl I18n {
        /// 言語タグを [`super::resolve`] で選んで作る。`resources` は（言語タグ、その言語の `.ftl` の
        /// 中身）の並びで、[`LANGUAGES`] にない言語のものは使わない。
        pub fn new(tag: &str, resources: &[(&str, &[&str])]) -> Self {
            let tag = super::resolve(tag);
            I18n {
                tag,
                current: bundle(tag, resources),
                fallback: bundle(LANGUAGES[0].0, resources),
            }
        }

        /// 選ばれた言語のタグ（`en`、`ja`）。
        pub fn lang(&self) -> &'static str {
            self.tag
        }

        fn format(b: &Bundle, key: &str, args: &[(&str, Arg)]) -> Option<(String, usize)> {
            let pattern = b.get_message(key)?.value()?;
            let fa = fluent_args(args);
            let mut errors = Vec::new();
            let s = b
                .format_pattern(pattern, Some(&fa), &mut errors)
                .into_owned();
            Some((s, errors.len()))
        }

        /// キーの文。なければ英語、それもなければキー名。
        pub fn tr(&self, key: &str) -> String {
            self.tr_args(key, &[])
        }

        /// 値つきのキーの文。
        pub fn tr_args(&self, key: &str, args: &[(&str, Arg)]) -> String {
            self.try_tr_args(key, args)
                .map(|(s, _)| s)
                .unwrap_or_else(|| key.to_string())
        }

        /// 値つきのキーの文と、組み立てのときの誤り（値が足りないなど）の数。キーがなければ `None`。
        pub fn try_tr_args(&self, key: &str, args: &[(&str, Arg)]) -> Option<(String, usize)> {
            Self::format(&self.current, key, args)
                .or_else(|| Self::format(&self.fallback, key, args))
        }

        /// そのキーが、使う側の `.ftl` の選ばれた言語に定義されているか（英語への戻りは数えない）。
        pub fn has(&self, key: &str) -> bool {
            self.current.has_message(key)
        }

        /// 使う側の `.ftl`（選ばれた言語）でのキーの文。なければ `None`（このクレート・音源の
        /// 表の文を使う）。上書きの口（[`crate::report::synth_catalog_with`] など）に渡す。
        pub fn override_text(&self, key: &str) -> Option<String> {
            Self::format(&self.current, key, &[]).map(|(s, _)| s)
        }

        /// 言葉（`term-…`・`synth-…`）の文：使う側の `.ftl` → 表 `texts` → このクレートの表 →
        /// `text`（英語）。
        fn term(&self, key: &str, text: &str, texts: &[Catalog]) -> String {
            if let Some(s) = self.override_text(key) {
                return s;
            }
            if let Some(segs) = crate::text::find(texts, self.tag, key) {
                return plain(segs);
            }
            if let Some(segs) = crate::compiler::diagnostic::lookup(self.tag, key) {
                return plain(segs);
            }
            text.to_string()
        }

        /// 診断の文を、この言語で。使う側の `.ftl` に `diag-<キー>` があればそれ、なければ
        /// このクレートの表から作る（言葉は使う側の `.ftl` で上書きできる）。
        pub fn diagnostic(&self, d: &Diagnostic) -> String {
            if !d.key.is_empty() {
                let key = format!("diag-{}", d.key);
                if self.current.has_message(&key) {
                    let args: Vec<(&str, Arg)> = d
                        .args
                        .iter()
                        .map(|(n, v)| {
                            let a = match v {
                                DiagArg::Str(s) => Arg::Str(s.clone()),
                                DiagArg::Int(n) => Arg::Num(*n as f64),
                                DiagArg::Term { key, text, texts } => {
                                    Arg::Str(self.term(key, text, texts))
                                }
                            };
                            (*n, a)
                        })
                        .collect();
                    if let Some((s, _)) = Self::format(&self.current, &key, &args) {
                        return s;
                    }
                }
            }
            d.message_in_with(self.tag, &mut |k| self.override_text(k))
        }

        /// エラーの型の文を、この言語で。使う側の `.ftl` にキー（`err-…`）があればそれ、なければ
        /// エラーの型の表（[`crate::text::InLang`]）。
        pub fn error<E: Localized + ?Sized>(&self, e: &E) -> String {
            if self.current.has_message(e.text_key()) {
                let mut args: Vec<(&str, Arg)> = Vec::new();
                e.text_args(&mut |name, v| {
                    args.push((
                        name,
                        match v {
                            TextArg::Str(s) => Arg::Str(s.to_string()),
                            TextArg::Int(n) => Arg::Num(n as f64),
                        },
                    ))
                });
                if let Some((s, _)) = Self::format(&self.current, e.text_key(), &args) {
                    return s;
                }
            }
            crate::text::InLang(e, self.tag).to_string()
        }

        /// 音源の文（キーは `synth::text_key` の形）を、この言語で。使う側の `.ftl` にあればそれ、
        /// なければ音源の表。
        pub fn synth_text(&self, spec: &SynthSpec, key: &str) -> String {
            self.override_text(key)
                .unwrap_or_else(|| spec.text(key, self.tag).to_string())
        }

        /// 入出力のエラーの文（[`super::io_error`]）を、この言語で。使う側の `.ftl` に同じキー
        /// （`io-…`）があればそれ。
        pub fn io_error(&self, e: &std::io::Error) -> String {
            let key = super::io_error_key(e);
            match Self::format(&self.current, key, &[("detail", e.to_string().into())]) {
                Some((s, _)) => s,
                None => super::io_error(e, self.tag),
            }
        }
    }
}
