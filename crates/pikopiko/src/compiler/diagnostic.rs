//! 診断（エラーと警告）。人にもAIにも読める形で、位置と修正候補を持つ。

use core::fmt;
use std::borrow::Cow;

pub mod messages;

/// ソース上の位置。`line` と `col` は1始まり、`col` と `len` は文字（Unicodeスカラー値）単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Span {
    pub line: u32,
    pub col: u32,
    pub len: u32,
    /// どのテキストの位置か。0 は曲の本文、1 以上は `#include` で読み込んだもの・共有の定義
    /// （[`crate::Ast::sources`] の添字 + 1）。JSON では 0 のときキーを出さない。
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub source: u16,
}

#[cfg(feature = "serde")]
fn is_zero(v: &u16) -> bool {
    *v == 0
}

impl Span {
    /// 曲の本文（`source` = 0）の位置。
    pub const fn new(line: u32, col: u32, len: u32) -> Self {
        Span {
            line,
            col,
            len,
            source: 0,
        }
    }

    /// 曲の本文の位置か（`#include` で読み込んだものの位置でない）。
    pub const fn is_main(&self) -> bool {
        self.source == 0
    }

    /// 曲の本文の位置（`source` = 0）なら `source` の中の位置にする。もう印の付いた位置（入れ子の
    /// `#include`）は変えない。
    pub(crate) fn set_source(&mut self, source: u16) {
        if self.source == 0 {
            self.source = source;
        }
    }

    /// `self` の先頭から `end` の末尾までを覆う範囲（同じ行のときだけ意味を持つ）。
    pub fn to(self, end: Span) -> Span {
        if end.line != self.line || end.col + end.len < self.col {
            return self;
        }
        Span {
            line: self.line,
            col: self.col,
            len: end.col + end.len - self.col,
            source: self.source,
        }
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.col)
    }
}

/// 診断の重さ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Severity {
    Error,
    Warning,
}

/// 診断の文の値（[`Diagnostic::args`]）。
///
/// 文そのものは言語ごとの型（テンプレート）から作るので、値は言語によらない形で持つ。
/// 言葉（「エンベロープ」「音長」など）を値にするときは [`DiagArg::Term`] にして、
/// 表示する側がキーで訳を引く。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagArg {
    /// 名前・MML の一部など、訳さない文字列。
    Str(String),
    /// 数。
    Int(i64),
    /// 訳す言葉。`key` で訳を引き（`term-…`、音源の説明なら `synth-…`）、なければ `text`（既定の言語）を使う。
    /// `texts` はキーを引く表（音源の説明ならその音源の [`crate::SynthSpec::texts`]。空ならこのクレートの表）。
    Term {
        key: Cow<'static, str>,
        text: Cow<'static, str>,
        texts: &'static [crate::text::Catalog],
    },
}

impl DiagArg {
    /// 訳す言葉（キーと日本語）。
    pub fn term(key: impl Into<Cow<'static, str>>, text: impl Into<Cow<'static, str>>) -> Self {
        DiagArg::Term {
            key: key.into(),
            text: text.into(),
            texts: &[],
        }
    }

    /// 表 `texts` のキー `key` の言葉（`text` は表の既定の言語の文）。
    pub fn term_in(
        key: impl Into<Cow<'static, str>>,
        texts: &'static [crate::text::Catalog],
    ) -> Self {
        let key = key.into();
        let text = crate::text::find(texts, crate::text::DEFAULT_LANG, &key)
            .map(plain)
            .unwrap_or_default();
        DiagArg::Term {
            key,
            text: Cow::Owned(text),
            texts,
        }
    }

    /// 日本語での表し方。
    pub fn text_ja(&self) -> Cow<'_, str> {
        match self {
            DiagArg::Str(s) => Cow::Borrowed(s),
            DiagArg::Int(n) => Cow::Owned(n.to_string()),
            DiagArg::Term { text, .. } => Cow::Borrowed(text),
        }
    }
}

/// 診断の文の値にできるもの（[`msg!`](crate::msg!) が使う）。
pub trait ToDiagArg {
    fn to_diag_arg(&self) -> DiagArg;
}

macro_rules! to_diag_arg_int {
    ($($t:ty),*) => {$(
        impl ToDiagArg for $t {
            fn to_diag_arg(&self) -> DiagArg {
                DiagArg::Int(*self as i64)
            }
        }
    )*};
}
to_diag_arg_int!(u8, u16, u32, u64, usize, i8, i16, i32, i64);

impl ToDiagArg for str {
    fn to_diag_arg(&self) -> DiagArg {
        DiagArg::Str(self.to_string())
    }
}
impl ToDiagArg for String {
    fn to_diag_arg(&self) -> DiagArg {
        DiagArg::Str(self.clone())
    }
}
impl ToDiagArg for char {
    fn to_diag_arg(&self) -> DiagArg {
        DiagArg::Str(self.to_string())
    }
}
impl ToDiagArg for DiagArg {
    fn to_diag_arg(&self) -> DiagArg {
        self.clone()
    }
}
impl<T: ToDiagArg + ?Sized> ToDiagArg for &T {
    fn to_diag_arg(&self) -> DiagArg {
        (**self).to_diag_arg()
    }
}

/// 訳す言葉（`locales/msg-*.ftl` の `term-<key>`）。`text` には既定の言語の文を入れる。
pub fn term(key: &'static str) -> DiagArg {
    let full = format!("term-{key}");
    let text = lookup(crate::text::DEFAULT_LANG, &full)
        .map(plain)
        .unwrap_or_else(|| {
            debug_assert!(false, "言葉 {full} が msg-*.ftl にない");
            key.to_string()
        });
    DiagArg::Term {
        key: Cow::Owned(full),
        text: Cow::Owned(text),
        texts: &[],
    }
}

/// このクレートの表から、キーの文を引く（`lang` になければ基準の英語）。
pub fn lookup(lang: &str, key: &str) -> Option<&'static [crate::text::Seg]> {
    crate::text::find(crate::text_table::CATALOGS, lang, key)
}

/// 値の場所のない文（言葉・ホバーの文など、値を入れずにそのまま出す文）を文字列にする。値の場所が
/// あれば空にする（使う側は値のない文だけを渡す）。診断の文・`lang` の Fluent の包み・ホバーが共有する。
pub(crate) fn plain(segs: &[crate::text::Seg]) -> String {
    let mut out = String::new();
    let _ = crate::text::write_segs(&mut out, segs, &mut |_, _| Ok(()));
    out
}

/// 値の表し方。言葉（[`DiagArg::Term`]）は `term` で引き、なければ `text`（既定の言語）。
fn show_arg(
    lang: &str,
    v: &DiagArg,
    out: &mut dyn fmt::Write,
    term: &mut dyn FnMut(&str) -> Option<String>,
) -> fmt::Result {
    match v {
        DiagArg::Str(s) => out.write_str(s),
        DiagArg::Int(n) => write!(out, "{n}"),
        DiagArg::Term { key, text, texts } => match term(key) {
            Some(t) => out.write_str(&t),
            None => match crate::text::find(texts, lang, key) {
                Some(segs) => out.write_str(&plain(segs)),
                None => out.write_str(text),
            },
        },
    }
}

/// 文の型 `key` に値を入れて、`lang` の文にする。言葉は `term(キー)` で引く（`None` なら
/// このクレートの表、それにもなければ値の中の文）。型がなければ `None`。
pub fn render_message(
    lang: &str,
    key: &str,
    args: &[(&'static str, DiagArg)],
    term: &mut dyn FnMut(&str) -> Option<String>,
) -> Option<String> {
    let segs = messages::template(lang, key)?;
    let mut out = String::with_capacity(64);
    let mut own = |k: &str| term(k).or_else(|| lookup(lang, k).map(plain));
    let _ = crate::text::write_segs(&mut out, segs, &mut |name, w| match args
        .iter()
        .find(|(n, _)| *n == name)
    {
        Some((_, v)) => show_arg(lang, v, w, &mut own),
        None => write!(w, "{{${name}}}"),
    });
    Some(out)
}

#[cfg(feature = "serde")]
impl serde::Serialize for DiagArg {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            DiagArg::Str(v) => s.serialize_str(v),
            DiagArg::Int(n) => s.serialize_i64(*n),
            DiagArg::Term { key, text, .. } => {
                let mut m = s.serialize_map(Some(2))?;
                m.serialize_entry("term", key)?;
                m.serialize_entry("text", text)?;
                m.end()
            }
        }
    }
}

/// 診断の文：キー（[`messages`] の型の名前）と値。文そのものは持たず、出すときに言語を選んで
/// 組み立てる（[`Diagnostic::message_in`]）。キーのない文（ライブラリの外で作る診断など）だけは
/// `text` に文を持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub key: &'static str,
    pub args: Vec<(&'static str, DiagArg)>,
    /// キーのない文。キーのある文では `None`。
    pub text: Option<String>,
}

impl Message {
    /// キーの型と値の文。型が基準の言語の表にあることは、デバッグのビルドで確かめる。
    pub fn new(key: &'static str, args: Vec<(&'static str, DiagArg)>) -> Self {
        debug_assert!(
            messages::template(crate::text::BASE_LANG, key).is_some(),
            "診断の型 {key} が msg-*.ftl にない"
        );
        Message {
            key,
            args,
            text: None,
        }
    }
}

impl From<String> for Message {
    /// キーのない文（ライブラリの外で作る診断など）。どの言語でもこの文のまま出る。
    fn from(text: String) -> Self {
        Message {
            key: "",
            args: Vec::new(),
            text: Some(text),
        }
    }
}
impl From<&str> for Message {
    fn from(text: &str) -> Self {
        Message::from(text.to_string())
    }
}

/// 診断の文を作る：`msg!("E0301-value", cmd = "v", value = 99, min = 0, max = 15)`。
/// キーは [`messages`] の型の名前で、値の名前は型の `{$名前}` と同じにする。
#[macro_export]
macro_rules! msg {
    ($key:literal $(, $name:ident = $val:expr)* $(,)?) => {
        $crate::compiler::diagnostic::Message::new(
            $key,
            vec![$((stringify!($name), $crate::compiler::diagnostic::ToDiagArg::to_diag_arg(&$val))),*],
        )
    };
}

/// One diagnostic (error or warning) with its code, position and message. A code never changes meaning (see the diagnostic table in the grammar specification).
///
/// 1件の診断。`code` は一度付けたら意味を変えない（`docs/spec.md` の診断コード表を参照）。
///
/// 文（メッセージ）は持たず、`key`（文の型の名前）と `args`（値）から、出すときに言語を選んで
/// 作る：[`Diagnostic::message_in`]（文）、[`Diagnostic::in_lang`]（`Display` と JSON）。
/// [`Diagnostic::message`] と `Display` は言語を指定しないときの言語（英語）。`key` が空の診断
/// （ライブラリの外で作ったもの）は、どの言語でも `text` の文のまま。
///
/// JSON（`serde` 機能）は `code`・`severity`・`span`・`message`・`suggestion`・`file`・`key`・`args`
/// の順。`message` は [`Diagnostic::in_lang`] で選んだ言語（`Diagnostic` をそのまま書くと英語）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub span: Span,
    /// 修正候補（MML の書き方なので、言語によらない）。
    pub suggestion: Option<String>,
    /// `#include` で読み込んだもの・共有の定義の中の診断なら、その名前（曲の本文なら `None`）。
    /// JSON では `None` のときキーを出さない。
    pub file: Option<String>,
    /// 文の型の名前（`E0301-value` など）。JSON では空のときキーを出さない。
    pub key: &'static str,
    /// 文の値（名前と値）。JSON ではオブジェクトにし、空のときキーを出さない。
    pub args: Vec<(&'static str, DiagArg)>,
    /// キーのない診断の文（[`Message::text`]）。キーのある診断では `None`。JSON には出さない
    /// （`message` に入る）。
    pub text: Option<String>,
    /// 引数つきマクロの本文の誤りで、その本文を呼んだ所。本文の誤りは引数によって変わるので、文の後ろに
    /// 添える。JSON では `None` のときキーを出さない。
    pub call: Option<CallSite>,
}

/// Where a macro with arguments was called, for a diagnostic inside its body.
///
/// 引数つきマクロを呼んだ所（[`Diagnostic::call`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct CallSite {
    /// 呼んだマクロの名前。
    pub name: String,
    pub span: Span,
    /// 読み込んだもの（`#include`）の中で呼んだなら、その名前。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub file: Option<String>,
}

impl CallSite {
    pub(crate) fn new(name: &str, span: Span) -> Self {
        CallSite {
            name: name.to_string(),
            span,
            file: None,
        }
    }

    /// 文の後ろに添える注記。
    fn note(&self, lang: &str) -> String {
        let key = match self.file {
            Some(_) => "note-called-from-file",
            None => "note-called-from",
        };
        let Some(segs) = lookup(lang, key) else {
            return String::new();
        };
        let mut out = String::new();
        let _ = crate::text::write_segs(&mut out, segs, &mut |var, w| match var {
            "name" => w.write_str(&self.name),
            "line" => write!(w, "{}", self.span.line),
            _ => w.write_str(self.file.as_deref().unwrap_or("")),
        });
        out
    }
}

impl Diagnostic {
    /// エラー。`message` は [`msg!`](crate::msg!) で作る（文字列も渡せるが、そのときはほかの言語に訳せない）。
    pub fn error(code: &'static str, span: Span, message: impl Into<Message>) -> Self {
        Self::with_message(code, Severity::Error, span, message.into())
    }

    /// 警告。`message` は [`msg!`](crate::msg!) で作る。
    pub fn warning(code: &'static str, span: Span, message: impl Into<Message>) -> Self {
        Self::with_message(code, Severity::Warning, span, message.into())
    }

    fn with_message(code: &'static str, severity: Severity, span: Span, m: Message) -> Self {
        debug_assert!(
            m.key.is_empty() || m.key.starts_with(code),
            "診断 {code} に別のコードの文 {} を付けた",
            m.key
        );
        Diagnostic {
            code,
            severity,
            span,
            suggestion: None,
            file: None,
            key: m.key,
            args: m.args,
            text: m.text,
            call: None,
        }
    }

    pub fn with_suggestion(mut self, s: impl Into<String>) -> Self {
        self.suggestion = Some(s.into());
        self
    }

    /// 引数つきマクロの呼び出し `site` の中で見つかった診断に、呼んだ所を付ける。呼び出しの行そのものを
    /// 指す診断（引数の誤り）には要らない。入れ子の呼び出しでは、いちばん外側（曲に書いた所）が残る。
    pub(crate) fn called_from(&mut self, site: &CallSite) {
        if (self.span.source, self.span.line) != (site.span.source, site.span.line) {
            self.call = Some(site.clone());
        }
    }

    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// 言語を指定しないときの言語（[`crate::text::DEFAULT_LANG`]、英語）の文。画面には
    /// [`Diagnostic::message_in`] で表示の言語の文を出す。
    pub fn message(&self) -> String {
        self.message_in(crate::text::DEFAULT_LANG)
    }

    /// `other` と同じ報告の繰り返しか（ループやマクロの中で同じ所を何度も通ったときに、1 回にまとめる判定）。
    /// コードと位置が同じなら繰り返し。ただし小節の確認（W0113）と小節で書くくり返し（E0426）は、マクロの中の
    /// `@bar`・`]:17` を使ったトラックごとに知らせる（どのトラックでずれたかが要る）ので、文の値（トラックの
    /// 名前など）まで同じときだけ。
    pub fn is_repeat_of(&self, other: &Diagnostic) -> bool {
        self.code == other.code
            && self.span == other.span
            && (!matches!(self.code, codes::NOT_AT_BAR | codes::UNREACHABLE_BAR)
                || self.args == other.args)
    }

    /// `lang` の文。表にない言語は基準の英語。キーのない診断は `text` の文のまま。
    pub fn message_in(&self, lang: &str) -> String {
        self.message_in_with(lang, &mut |_| None)
    }

    /// [`Diagnostic::message_in`] で、言葉（`term-…`・`synth-…` など）の訳を `term` で先に引く。
    pub fn message_in_with(
        &self,
        lang: &str,
        term: &mut dyn FnMut(&str) -> Option<String>,
    ) -> String {
        let rendered = (!self.key.is_empty())
            .then(|| render_message(lang, self.key, &self.args, term))
            .flatten();
        let mut message = match (rendered, &self.text) {
            (Some(s), _) => s,
            (None, Some(t)) => t.clone(),
            (None, None) => self.key.to_string(),
        };
        if let Some(call) = &self.call {
            message.push_str(&call.note(lang));
        }
        message
    }

    /// `lang` の言語で出すための包み。`Display`（`error[E0104] 1:4: …`）と JSON（`serde` 機能）の
    /// `message` がその言語の文になる。
    pub fn in_lang<'a>(&'a self, lang: &'a str) -> InLang<'a> {
        InLang {
            diagnostic: self,
            lang,
            message: None,
        }
    }
}

/// 言語を選んで出す診断（[`Diagnostic::in_lang`]）。
#[derive(Debug, Clone, Copy)]
pub struct InLang<'a> {
    pub diagnostic: &'a Diagnostic,
    pub lang: &'a str,
    /// 使う側が作った文（[`InLang::with_message`]）。`None` なら `lang` の言語で表から作る。
    pub message: Option<&'a str>,
}

impl<'a> InLang<'a> {
    /// 文を `message` にする（使う側の訳で上書きするとき）。修正候補の注記は `lang` の言語のまま。
    pub fn with_message(mut self, message: &'a str) -> Self {
        self.message = Some(message);
        self
    }

    fn text(&self) -> std::borrow::Cow<'a, str> {
        match self.message {
            Some(m) => std::borrow::Cow::Borrowed(m),
            None => std::borrow::Cow::Owned(self.diagnostic.message_in(self.lang)),
        }
    }
}

impl fmt::Display for InLang<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d = self.diagnostic;
        let sev = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        let message = self.text();
        match &d.file {
            Some(file) => write!(f, "{}[{}] {}:{}: {}", sev, d.code, file, d.span, message)?,
            None => write!(f, "{}[{}] {}: {}", sev, d.code, d.span, message)?,
        }
        if let Some(s) = &d.suggestion {
            if let Some(segs) = lookup(self.lang, "note-suggestion") {
                crate::text::write_segs(f, segs, &mut |_, w| w.write_str(s))?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.in_lang(crate::text::DEFAULT_LANG).fmt(f)
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for InLang<'_> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        struct Args<'a>(&'a [(&'static str, DiagArg)]);
        impl serde::Serialize for Args<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let mut m = s.serialize_map(Some(self.0.len()))?;
                for (k, v) in self.0 {
                    m.serialize_entry(k, v)?;
                }
                m.end()
            }
        }
        let d = self.diagnostic;
        let mut m = s.serialize_map(None)?;
        m.serialize_entry("code", d.code)?;
        m.serialize_entry("severity", &d.severity)?;
        m.serialize_entry("span", &d.span)?;
        m.serialize_entry("message", &self.text())?;
        m.serialize_entry("suggestion", &d.suggestion)?;
        if let Some(file) = &d.file {
            m.serialize_entry("file", file)?;
        }
        if !d.key.is_empty() {
            m.serialize_entry("key", d.key)?;
        }
        if !d.args.is_empty() {
            m.serialize_entry("args", &Args(&d.args))?;
        }
        if let Some(call) = &d.call {
            m.serialize_entry("call", call)?;
        }
        m.end()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for Diagnostic {
    /// 言語を指定しないときの言語（英語）の `message` で書く。ほかの言語は [`Diagnostic::in_lang`]。
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.in_lang(crate::text::DEFAULT_LANG).serialize(s)
    }
}

/// 診断コードの一覧。仕様書の表と `tests/integration/spec_examples.rs` で突き合わせる。
pub mod codes {
    pub const UNKNOWN_CHAR: &str = "E0101";
    pub const UPPERCASE_COMMAND: &str = "E0102";
    pub const NUMBER_TOO_LARGE: &str = "E0103";
    pub const HASH_SHARP: &str = "E0104";
    pub const NO_TRACK: &str = "E0201";
    pub const NUMBER_REQUIRED: &str = "E0202";
    pub const LOOP_COUNT_REQUIRED: &str = "E0203";
    pub const EXTEND_WITHOUT_NOTE: &str = "E0204";
    pub const BREAK_OUTSIDE_LOOP: &str = "E0205";
    pub const DUPLICATE_BREAK: &str = "E0206";
    pub const UNCLOSED_LOOP: &str = "E0207";
    pub const UNOPENED_LOOP: &str = "E0208";
    pub const BAD_MACRO_NAME: &str = "E0209";
    pub const BAD_TIE: &str = "E0210";
    pub const STRAY_NUMBER: &str = "E0212";
    pub const DOUBLE_ACCIDENTAL: &str = "E0213";
    pub const TRACK_NAME_SPACE: &str = "E0214";
    pub const UNKNOWN_DIRECTIVE: &str = "E0215";
    pub const UNKNOWN_DIALECT: &str = "E0216";
    pub const DIRECTIVE_NOT_AT_TOP: &str = "E0217";
    pub const DUPLICATE_DIRECTIVE: &str = "E0218";
    pub const BAD_PARAM_SYNTAX: &str = "E0219";
    pub const BAD_ENVELOPE_NAME: &str = "E0220";
    pub const BAD_ENVELOPE_DEF: &str = "E0221";
    pub const OLD_ENVELOPE_SYNTAX: &str = "E0222";
    pub const BAD_EFFECT_DEF: &str = "E0223";
    pub const RESERVED_EFFECT_NAME: &str = "E0224";
    pub const BAD_PORTAMENTO: &str = "E0225";
    pub const BAD_CHORD: &str = "E0226";
    pub const BACKTICK_CHORD: &str = "E0227";
    pub const BAD_DIRECTIVE_VALUE: &str = "E0228";
    pub const BAD_MARKER: &str = "E0229";
    pub const BAD_SHOT: &str = "E0230";
    pub const BAD_BAR_CHECK: &str = "E0231";
    pub const BAD_LAYER: &str = "E0232";
    pub const BAD_ROLL: &str = "E0233";
    pub const BAD_BUS: &str = "E0234";
    pub const BAD_LYRICS: &str = "E0235";
    pub const BAD_ORNAMENT: &str = "E0236";
    pub const BAD_MACRO_ARGS: &str = "E0237";
    pub const DUPLICATE_MARKER: &str = "E0413";
    pub const MARKER_IN_LOOP: &str = "E0414";
    pub const UNDEFINED_SHOT: &str = "E0415";
    pub const DUPLICATE_SHOT: &str = "E0416";
    pub const SHOT_TOO_LONG: &str = "E0417";
    pub const MARKER_MISALIGNED: &str = "E0418";
    pub const UNDEFINED_LAYER: &str = "E0419";
    pub const DUPLICATE_LAYER: &str = "E0420";
    pub const LAYER_HAS_NOTES: &str = "E0421";
    pub const UNDEFINED_BUS: &str = "E0422";
    pub const BUS_CYCLE: &str = "E0423";
    pub const BAD_OUT: &str = "E0424";
    pub const MACRO_ARG_COUNT: &str = "E0425";
    pub const UNREACHABLE_BAR: &str = "E0426";
    pub const INCLUDE_FAILED: &str = "E0601";
    pub const INCLUDE_CYCLE: &str = "E0602";
    pub const BAD_INCLUDED_CONTENT: &str = "E0603";
    pub const BAD_SAMPLE: &str = "E0604";
    pub const BAD_WAVETABLE: &str = "E0605";
    pub const OUT_OF_RANGE: &str = "E0301";
    pub const BAD_LENGTH: &str = "E0302";
    pub const KEY_OUT_OF_RANGE: &str = "E0304";
    pub const OCTAVE_OUT_OF_RANGE: &str = "E0305";
    pub const UNDEFINED_MACRO: &str = "E0401";
    pub const RECURSIVE_MACRO: &str = "E0402";
    pub const DUPLICATE_MACRO: &str = "E0403";
    pub const TOO_LONG: &str = "E0404";
    pub const LOOP_POINT_TWICE: &str = "E0405";
    pub const LOOP_POINT_MISMATCH: &str = "E0406";
    pub const UNDEFINED_ENVELOPE: &str = "E0407";
    pub const DUPLICATE_ENVELOPE: &str = "E0408";
    pub const UNDEFINED_EFFECT: &str = "E0409";
    pub const DUPLICATE_EFFECT: &str = "E0410";
    pub const TEMPO_RAMP_ACROSS_LOOP: &str = "E0411";
    pub const PARAM_RAMP_ACROSS_LOOP: &str = "E0412";
    pub const UNKNOWN_SYNTH: &str = "E0501";
    pub const BAD_SYNTH_OPTION: &str = "E0502";
    pub const TOO_MANY_TRACKS: &str = "E0503";
    pub const UNKNOWN_PARAM: &str = "E0504";
    pub const TONE_UNAVAILABLE: &str = "E0505";
    pub const CHORD_OVER_POLYPHONY: &str = "E0506";
    pub const BAD_SYNTH_RANGE: &str = "E0507";
    pub const SYNTH_CANNOT_SING: &str = "E0508";
    pub const UNUSED_MACRO: &str = "W0101";
    pub const IGNORED_DIRECTIVE: &str = "W0102";
    pub const LOOP_POINT_AT_END: &str = "W0103";
    pub const UNUSED_ENVELOPE: &str = "W0104";
    pub const UNUSED_EFFECT: &str = "W0105";
    pub const PITCH_EFFECT_ON_UNPITCHED: &str = "W0106";
    pub const TRACK_SHORTER_THAN_SONG: &str = "W0107";
    pub const VOLUME_CLAMPED: &str = "W0108";
    pub const VOICE_WITHOUT_PITCH: &str = "W0109";
    pub const VOICE_CHORD: &str = "W0110";
    pub const UNUSED_SHOT: &str = "W0111";
    pub const PARAM_RAMP_OVERWRITTEN: &str = "W0112";
    pub const NOT_AT_BAR: &str = "W0113";
    pub const DUTY_ON_TONE_SYNTH: &str = "W0114";
    pub const EMPTY_SAMPLE_SLOT: &str = "W0115";
    pub const WAVE_WITHOUT_MEMORY: &str = "W0116";
    pub const LAYER_UNSUPPORTED: &str = "W0117";
    pub const UNUSED_LAYER: &str = "W0118";
    pub const LONG_ROLL: &str = "W0119";
    pub const NO_MIXER: &str = "W0120";
    pub const UNUSED_BUS: &str = "W0121";
    pub const BINARY_NO_MIXER: &str = "W0122";
    pub const FM_FEEDBACK_NOISE: &str = "W0123";
    pub const PEAK_CLIPPING: &str = "W0124";
    pub const LYRICS_MISMATCH: &str = "W0125";
    pub const REVERSE_REVERB_WITHOUT_LEAD: &str = "W0126";
    pub const KEY_OUTSIDE_SYNTH: &str = "W0501";

    /// 定義済みのすべてのコード。
    pub const ALL: &[&str] = &[
        UNKNOWN_CHAR,
        UPPERCASE_COMMAND,
        NUMBER_TOO_LARGE,
        HASH_SHARP,
        NO_TRACK,
        NUMBER_REQUIRED,
        LOOP_COUNT_REQUIRED,
        EXTEND_WITHOUT_NOTE,
        BREAK_OUTSIDE_LOOP,
        DUPLICATE_BREAK,
        UNCLOSED_LOOP,
        UNOPENED_LOOP,
        BAD_MACRO_NAME,
        BAD_TIE,
        STRAY_NUMBER,
        DOUBLE_ACCIDENTAL,
        TRACK_NAME_SPACE,
        UNKNOWN_DIRECTIVE,
        UNKNOWN_DIALECT,
        DIRECTIVE_NOT_AT_TOP,
        DUPLICATE_DIRECTIVE,
        BAD_PARAM_SYNTAX,
        BAD_ENVELOPE_NAME,
        BAD_ENVELOPE_DEF,
        OLD_ENVELOPE_SYNTAX,
        BAD_EFFECT_DEF,
        RESERVED_EFFECT_NAME,
        BAD_PORTAMENTO,
        BAD_CHORD,
        BACKTICK_CHORD,
        BAD_DIRECTIVE_VALUE,
        BAD_MARKER,
        BAD_SHOT,
        BAD_BAR_CHECK,
        BAD_LAYER,
        BAD_ROLL,
        BAD_BUS,
        BAD_LYRICS,
        BAD_ORNAMENT,
        BAD_MACRO_ARGS,
        DUPLICATE_MARKER,
        MARKER_IN_LOOP,
        UNDEFINED_SHOT,
        DUPLICATE_SHOT,
        SHOT_TOO_LONG,
        MARKER_MISALIGNED,
        UNDEFINED_LAYER,
        DUPLICATE_LAYER,
        LAYER_HAS_NOTES,
        UNDEFINED_BUS,
        BUS_CYCLE,
        BAD_OUT,
        MACRO_ARG_COUNT,
        UNREACHABLE_BAR,
        INCLUDE_FAILED,
        INCLUDE_CYCLE,
        BAD_INCLUDED_CONTENT,
        BAD_SAMPLE,
        BAD_WAVETABLE,
        OUT_OF_RANGE,
        BAD_LENGTH,
        KEY_OUT_OF_RANGE,
        OCTAVE_OUT_OF_RANGE,
        UNDEFINED_MACRO,
        RECURSIVE_MACRO,
        DUPLICATE_MACRO,
        TOO_LONG,
        LOOP_POINT_TWICE,
        LOOP_POINT_MISMATCH,
        UNDEFINED_ENVELOPE,
        DUPLICATE_ENVELOPE,
        UNDEFINED_EFFECT,
        DUPLICATE_EFFECT,
        TEMPO_RAMP_ACROSS_LOOP,
        PARAM_RAMP_ACROSS_LOOP,
        UNKNOWN_SYNTH,
        BAD_SYNTH_OPTION,
        TOO_MANY_TRACKS,
        UNKNOWN_PARAM,
        TONE_UNAVAILABLE,
        CHORD_OVER_POLYPHONY,
        BAD_SYNTH_RANGE,
        SYNTH_CANNOT_SING,
        UNUSED_MACRO,
        IGNORED_DIRECTIVE,
        LOOP_POINT_AT_END,
        UNUSED_ENVELOPE,
        UNUSED_EFFECT,
        PITCH_EFFECT_ON_UNPITCHED,
        TRACK_SHORTER_THAN_SONG,
        VOLUME_CLAMPED,
        VOICE_WITHOUT_PITCH,
        VOICE_CHORD,
        UNUSED_SHOT,
        PARAM_RAMP_OVERWRITTEN,
        NOT_AT_BAR,
        DUTY_ON_TONE_SYNTH,
        EMPTY_SAMPLE_SLOT,
        WAVE_WITHOUT_MEMORY,
        LAYER_UNSUPPORTED,
        UNUSED_LAYER,
        LONG_ROLL,
        NO_MIXER,
        UNUSED_BUS,
        BINARY_NO_MIXER,
        FM_FEEDBACK_NOISE,
        PEAK_CLIPPING,
        LYRICS_MISMATCH,
        REVERSE_REVERB_WITHOUT_LEAD,
        KEY_OUTSIDE_SYNTH,
    ];
}
