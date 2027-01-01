//! 画面の文言と表示の言語（`pikopiko` と `pikopiko-mcp` で共有）。
//!
//! # 何のためにあるか
//!
//! CLI と MCP サーバーの文言は lingokit（Fluent の薄い包み）で持つ。lingokit は
//! `locales/<言語>/*.ftl` をビルドのときに ftl-check で検査して埋め込み（`build.rs`）、
//! clap の使い方・エラーの訳と、MCP のツールの説明の切り替えも受け持つ。一方、本体
//! `pikopiko` の診断・エラー・音源の説明は、マイコンでも使えるように本体の表
//! （`pikopiko::text`）で持っている。[`Texts`] はこの 2 つをつなぎ、画面に出す文を 1 つの口から
//! 引けるようにする。
//!
//! # 守っている約束
//!
//! - 文は次の順に引く：このクレートの `.ftl`（選んだ言語）→ 本体・音源の表（選んだ言語、なければ
//!   英語）→ このクレートの `.ftl`（英語）→ キーそのもの。このクレートの `.ftl` に本体と同じキー
//!   （`diag-<キー>`・`err-…`・`synth-…`・`term-…`・`io-…`）を書くと、そちらが優先される
//!   （上書きの約束は、エディタなどが使う `pikopiko::lang::I18n` と同じ）。
//! - `to_string()`（既定の言語＝英語の文）や外のライブラリの文は画面に出さない。
//! - 表示の言語の決め方は [`requested`]：`--lang`（対応する言語のときだけ）→ `PIKOPIKO_LANG` →
//!   `LC_ALL` → `LC_MESSAGES` → `LANG` → OS の言語設定 → 英語。最後の OS の言語設定は、環境変数で
//!   言語を決めない Windows でも日本語の表示にするため（lingokit の決め方に足している）。
//!   対応しない言語を `--lang` に書いたときは、その誤りの文を `--lang` を除いた決め方の言語で出す
//!   （英語に黙って戻さない。誤りにするのは呼ぶ側の clap の値の検査）。

use lingokit::{FluentArgs, FluentValue, LanguageIdentifier, Localizer};
use pikopiko::compiler::diagnostic::{DiagArg, Diagnostic};
use pikopiko::lang::Arg;
use pikopiko::text::{Localized, TextArg};
use pikopiko::SynthSpec;

use crate::LOCALES;

/// 表示の言語の候補（好ましい順）。`cli_lang` は `--lang` の値。
///
/// 対応しない言語の `--lang` は候補に入れない（その誤りの文を、環境変数・OS の言語で出すため）。
pub fn requested(cli_lang: Option<&str>) -> Vec<LanguageIdentifier> {
    if let Some(tag) = cli_lang.and_then(pikopiko::lang::lookup) {
        if let Ok(id) = tag.parse() {
            return vec![id];
        }
    }
    let mut langs = lingokit::locale::resolve(LOCALES.env_prefix, None);
    if langs.is_empty() {
        if let Some(os) = sys_locale::get_locale().and_then(|s| lingokit::locale::parse_posix(&s)) {
            langs.push(os);
        }
    }
    langs
}

/// `--lang` が無いときの表示の言語（`en`・`ja`）。MCP サーバーの設定の既定値に使う。
pub fn detect_lang() -> &'static str {
    Texts::new(Localizer::new(&LOCALES, &requested(None))).lang()
}

/// clap の `--lang` の値の検査：対応する言語のタグ（`ja-JP`・`en_US.UTF-8` なども通る）なら、
/// その言語（`en`・`ja`）。対応しなければ誤り（clap が使い方の誤りとして知らせ、終了コード 2）。
pub fn parse_lang(v: &str) -> Result<&'static str, String> {
    pikopiko::lang::lookup(v).ok_or_else(supported_list)
}

/// 対応する言語のタグを並べた文（例：`en, ja`）。
pub fn supported_list() -> String {
    pikopiko::lang::LANGUAGES
        .iter()
        .map(|(t, _)| *t)
        .collect::<Vec<_>>()
        .join(", ")
}

/// 画面の文言の口。lingokit の [`Localizer`]（このクレートの `.ftl`）と、本体・音源の表をつなぐ。
///
/// 1 回の実行で 1 つ作り、言語は作るときに決まる。`Send + Sync` なので MCP サーバーでは
/// `Arc` で共有する。
pub struct Texts {
    loc: Localizer,
    tag: &'static str,
}

impl std::fmt::Debug for Texts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Texts").field("lang", &self.tag).finish()
    }
}

impl Texts {
    /// lingokit の `Localizer` から作る。本体の表を引く言語は、`Localizer` が選んだ言語。
    pub fn new(loc: Localizer) -> Self {
        let tag = pikopiko::lang::resolve(loc.lang().language.as_str());
        Texts { loc, tag }
    }

    /// 言語のタグ（`en`・`ja` など）で作る。
    pub fn for_lang(tag: &str) -> Self {
        let id: Vec<LanguageIdentifier> = tag.parse().into_iter().collect();
        Self::new(Localizer::new(&LOCALES, &id))
    }

    /// lingokit の `Localizer`（clap の使い方とエラーの訳に渡す）。
    pub fn localizer(&self) -> &Localizer {
        &self.loc
    }

    /// 選ばれた言語のタグ（`en`・`ja`）。
    pub fn lang(&self) -> &'static str {
        self.tag
    }

    /// キーの文。なければ英語、それもなければキー名。
    pub fn tr(&self, key: &str) -> String {
        self.loc.fmt(key, None)
    }

    /// 値つきのキーの文。
    pub fn tr_args(&self, key: &str, args: &[(&str, Arg)]) -> String {
        self.loc.fmt(key, Some(&fluent_args(args)))
    }

    /// Formats an error's `parts` (the key suffix and its values) with a key prefix.
    ///
    /// ライブラリの誤りの `parts`（キーの後ろの部分と値）を、前置き `prefix` を付けたキーの文にする。
    /// 例：`tr_parts("cli-err-tones-", "read", &vals)` は `cli-err-tones-read` の文。
    pub fn tr_parts(&self, prefix: &str, key: &str, vals: &[(&str, String)]) -> String {
        let args: Vec<(&str, Arg)> = vals
            .iter()
            .map(|(k, v)| (*k, Arg::from(v.as_str())))
            .collect();
        self.tr_args(&format!("{prefix}{key}"), &args)
    }

    /// そのキーが、このクレートの `.ftl` の選ばれた言語に定義されているか（英語への戻りは数えない）。
    pub fn has(&self, key: &str) -> bool {
        self.loc.has_own(key)
    }

    /// このクレートの `.ftl`（選ばれた言語）でのキーの文。なければ `None`（本体・音源の表の文を
    /// 使う）。上書きの口（`pikopiko::report::synth_catalog_with` など）に渡す。
    pub fn override_text(&self, key: &str) -> Option<String> {
        self.own(key, &[])
    }

    fn own(&self, key: &str, args: &[(&str, Arg)]) -> Option<String> {
        if !self.loc.has_own(key) {
            return None;
        }
        self.loc.get(key, Some(&fluent_args(args)))
    }

    /// 言葉（`term-…`・`synth-…`）の文：このクレートの `.ftl` → 表 `texts` → 本体の表 →
    /// `text`（英語）。
    fn term(&self, key: &str, text: &str, texts: &[pikopiko::text::Catalog]) -> String {
        if let Some(s) = self.override_text(key) {
            return s;
        }
        if let Some(segs) = pikopiko::text::find(texts, self.tag, key) {
            return plain(segs);
        }
        if let Some(segs) = pikopiko::compiler::diagnostic::lookup(self.tag, key) {
            return plain(segs);
        }
        text.to_string()
    }

    /// 診断の文を、この言語で。このクレートの `.ftl` に `diag-<キー>` があればそれ、なければ
    /// 本体の表から作る（言葉はこのクレートの `.ftl` で上書きできる）。
    pub fn diagnostic(&self, d: &Diagnostic) -> String {
        let key = format!("diag-{}", d.key);
        if !d.key.is_empty() && self.loc.has_own(&key) {
            let args: Vec<(&str, Arg)> = d
                .args
                .iter()
                .map(|(n, v)| {
                    let a = match v {
                        DiagArg::Str(s) => Arg::Str(s.clone()),
                        DiagArg::Int(n) => Arg::Num(*n as f64),
                        DiagArg::Term { key, text, texts } => Arg::Str(self.term(key, text, texts)),
                    };
                    (*n, a)
                })
                .collect();
            if let Some(s) = self.own(&key, &args) {
                return s;
            }
        }
        d.message_in_with(self.tag, &mut |k| self.override_text(k))
    }

    /// エラーの型の文を、この言語で。このクレートの `.ftl` にキー（`err-…`）があればそれ、なければ
    /// エラーの型の表（`pikopiko::text::InLang`）。
    pub fn error<E: Localized + ?Sized>(&self, e: &E) -> String {
        if self.loc.has_own(e.text_key()) {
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
            if let Some(s) = self.own(e.text_key(), &args) {
                return s;
            }
        }
        pikopiko::text::InLang(e, self.tag).to_string()
    }

    /// 音源の文（キーは `pikopiko::synth::text_key` の形）を、この言語で。このクレートの `.ftl` に
    /// あればそれ、なければ音源の表。
    pub fn synth_text(&self, spec: &SynthSpec, key: &str) -> String {
        self.override_text(key)
            .unwrap_or_else(|| spec.text(key, self.tag).to_string())
    }

    /// 入出力のエラーの文（`pikopiko::lang::io_error`）を、この言語で。このクレートの `.ftl` に
    /// 同じキー（`io-…`）があればそれ。OS の文（OS の言語）は混ぜない。
    pub fn io_error(&self, e: &std::io::Error) -> String {
        let key = pikopiko::lang::io_error_key(e);
        self.own(key, &[("detail", e.to_string().into())])
            .unwrap_or_else(|| pikopiko::lang::io_error(e, self.tag))
    }
}

/// 値の場所のない文。
fn plain(segs: &[pikopiko::text::Seg]) -> String {
    let mut out = String::new();
    let _ = pikopiko::text::write_segs(&mut out, segs, &mut |_, _| Ok(()));
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lang_option_takes_precedence_only_when_supported() {
        assert_eq!(requested(Some("ja-JP"))[0].to_string(), "ja");
        assert_eq!(requested(Some("en_US.UTF-8"))[0].to_string(), "en");
        // 対応しない言語は候補にしない（環境変数・OS の言語で誤りを知らせる）
        assert!(requested(Some("fr"))
            .iter()
            .all(|l| l.language.as_str() != "fr"));
    }

    #[test]
    fn texts_follow_the_language() {
        assert_eq!(Texts::for_lang("ja").lang(), "ja");
        assert_eq!(Texts::for_lang("ja-JP").lang(), "ja");
        assert_eq!(Texts::for_lang("fr").lang(), "en");
        assert_eq!(parse_lang("ja_JP.UTF-8"), Ok("ja"));
        assert!(parse_lang("fr").is_err());
    }
}
