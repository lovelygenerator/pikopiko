//! 利用者の音色集：自作の音色を、組み込みの音色集（`#include "@va/bass"`）と同じ名前の形
//! （`#include "@mytones/bass"`）で読めるようにする部品。
//!
//! 何のためにあるか：曲ごとに `#include "相対パス"` で音色のファイルを指すと、曲の置き場所が変わるたびに
//! 書き直しになり、一覧や補完にも出ない。音色集をフォルダー 1 つにまとめて名前を付けておけば、どの曲からも
//! 同じ名前で読め、CLI・MCP・エディタが組み込みと同じ形で一覧できる。
//!
//! 役割の分け方：コアはファイルの形式（TOML など）を知らない。フォルダーを読んで [`UserLibrary`] を作る
//! ところ（`pikopiko-tones.toml` の読み込み）は使う側（CLI など）が持ち、ここは作られた音色集を
//! `#include` に結びつける部分だけを持つ（コアに依存を増やさないため）。
//!
//! 約束：
//! - 組み込みの音色集と同じ名前は組み込みが優先される（[`UserLibrary::clashes`] で重なりを調べて知らせる）。
//! - 音色集の MML は標準の方言で読む（読み込む曲の方言に関わらない）。
//! - 読み込みの口にはならず、ほかのもの（ファイル・`#sample`・一覧）は中に包んだ口に任せる（[`WithLibraries`]）。
//!
//! ```
//! use pikopiko::synth::tones::user::{UserKind, UserLibrary, WithLibraries};
//! use pikopiko::{compile_with, CompileOptions};
//!
//! let lib = UserLibrary::new(
//!     "mytones".into(),
//!     "basic".into(),
//!     "0.1.0".into(),
//!     vec![],
//!     vec![UserKind::new(
//!         "bass".into(),
//!         vec![],
//!         "@env thump = 15 10 6 0\n$thump = @0 @env thump\n".into(),
//!     )],
//! );
//! let libs = [lib];
//! let loader = WithLibraries::new(None, &libs);
//! let opts = CompileOptions::default()
//!     .with_synths(pikopiko::synth::ALL)
//!     .with_include(Some(&loader));
//! let (song, diags) = compile_with("#include \"@mytones/bass\"\nA $thump c", &opts);
//! assert!(song.is_some(), "{diags:?}");
//! ```

use crate::compiler::diagnostic::Message;
use crate::compiler::include::{Include, Included};
use crate::msg;
use crate::synth::SynthSpec;

/// 利用者の音色集の中の 1 つのファイル（`@名前/種類` の `種類`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UserKind {
    /// 種類の名前（`bass`）。英小文字・数字・`_`。
    pub name: String,
    /// 説明（言語, 文）。
    pub description: Vec<(String, String)>,
    /// 本文（MML。定義だけを書く）。
    pub text: String,
}

impl UserKind {
    /// 種類の名前・説明（言語, 文）の並び・本文（MML）から作る。
    pub fn new(name: String, description: Vec<(String, String)>, text: String) -> Self {
        Self {
            name,
            description,
            text,
        }
    }
}

/// 利用者の音色集の中の音色 1 つ（行頭の `$名前 = 中身`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UserTone {
    /// 入っているファイルの種類（`bass`）。
    pub kind: String,
    /// マクロの名前（`$` の後ろ）。
    pub name: String,
    /// 中身（`@n %…`）。
    pub body: String,
}

impl UserKind {
    /// このファイルに定義した音色（行頭の `$名前 = 中身`）を書いた順に返す。
    pub fn tones(&self) -> Vec<UserTone> {
        self.text
            .lines()
            .filter_map(|line| {
                let rest = line.trim_start().strip_prefix('$')?;
                let (name, body) = rest.split_once('=')?;
                Some(UserTone {
                    kind: self.name.clone(),
                    name: name.trim().to_string(),
                    body: body.split(';').next().unwrap_or("").trim().to_string(),
                })
            })
            .collect()
    }
}

/// 利用者の音色集 1 つ（フォルダー 1 つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UserLibrary {
    /// 読むときの名前（`#include "@mytones/…"` の `mytones`）。
    pub name: String,
    /// 対象の音源の名前（`va` など）。
    pub synth: String,
    /// 音色集の版。
    pub version: String,
    /// 説明（言語, 文）。
    pub description: Vec<(String, String)>,
    /// ファイル（種類ごと）。
    pub kinds: Vec<UserKind>,
}

impl UserLibrary {
    /// 名前・音源・版・説明（言語, 文）の並び・種類の並びから作る。
    pub fn new(
        name: String,
        synth: String,
        version: String,
        description: Vec<(String, String)>,
        kinds: Vec<UserKind>,
    ) -> Self {
        Self {
            name,
            synth,
            version,
            description,
            kinds,
        }
    }
}

/// 説明の一覧から言語 `lang` の文を選ぶ。なければ英語、それもなければ最初のもの、何もなければ空。
pub fn pick_description<'a>(list: &'a [(String, String)], lang: &str) -> &'a str {
    list.iter()
        .find(|(l, _)| l == lang)
        .or_else(|| list.iter().find(|(l, _)| l == "en"))
        .or_else(|| list.first())
        .map(|(_, t)| t.as_str())
        .unwrap_or("")
}

impl UserLibrary {
    /// 種類 `name` のファイル。
    pub fn kind(&self, name: &str) -> Option<&UserKind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    /// 全部の音色（ファイルの順、ファイルの中は書いた順）。
    pub fn tones(&self) -> Vec<UserTone> {
        self.kinds.iter().flat_map(UserKind::tones).collect()
    }

    /// 組み込みの音色集の名前（音源の名前・別名・`library_prefix`）と重なっているか。重なったら組み込みが
    /// 優先され、この音色集は `#include` で読めない（使う側が警告する）。
    pub fn clashes(&self, synths: &[&SynthSpec]) -> bool {
        synths.iter().any(|s| {
            !s.tone_files.is_empty() && (s.matches(&self.name) || s.library_prefix() == self.name)
        })
    }
}

/// 利用者の音色集を、`#include "@名前/種類"` で読める読み込みの口にする。ファイルなどの読み込みは
/// 中に包んだ口（`inner`。なければ読めない環境）に任せる。
pub struct WithLibraries<'a> {
    inner: Option<&'a dyn Include>,
    libs: &'a [UserLibrary],
}

impl<'a> WithLibraries<'a> {
    pub fn new(inner: Option<&'a dyn Include>, libs: &'a [UserLibrary]) -> Self {
        WithLibraries { inner, libs }
    }
}

impl Include for WithLibraries<'_> {
    fn load(&self, path: &str, from: Option<&str>) -> Result<Included, Message> {
        match self.inner {
            Some(i) => i.load(path, from),
            None => Err(msg!("E0601-unavailable", path = path)),
        }
    }

    fn load_bytes(&self, path: &str) -> Result<std::sync::Arc<[u8]>, Message> {
        match self.inner {
            Some(i) => i.load_bytes(path),
            None => Err(msg!("E0601-sample-unavailable", path = path)),
        }
    }

    fn list(&self, dir: &str) -> Vec<String> {
        self.inner.map(|i| i.list(dir)).unwrap_or_default()
    }

    fn libraries(&self) -> Vec<(String, Vec<String>)> {
        self.libs
            .iter()
            .flat_map(|l| {
                l.kinds.iter().map(move |k| {
                    (
                        format!("@{}/{}", l.name, k.name),
                        k.tones().into_iter().map(|t| t.name).collect(),
                    )
                })
            })
            .collect()
    }

    fn load_library(&self, name: &str) -> Option<Result<Included, Message>> {
        let (lib_name, file) = name.split_once('/').unwrap_or((name, ""));
        let lib = self.libs.iter().find(|l| l.name == lib_name)?;
        let path = format!("@{name}");
        Some(match lib.kind(file) {
            Some(k) => Ok(Included {
                name: path,
                text: k.text.clone(),
            }),
            None => {
                let names: Vec<String> = lib
                    .kinds
                    .iter()
                    .map(|k| format!("@{}/{}", lib.name, k.name))
                    .collect();
                Err(msg!(
                    "E0601-library-file",
                    path = path,
                    names = names.join(", ")
                ))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lib() -> UserLibrary {
        UserLibrary {
            name: "mine".into(),
            synth: "basic".into(),
            version: "1".into(),
            description: vec![
                ("ja".into(), "日本語".into()),
                ("en".into(), "English".into()),
            ],
            kinds: vec![UserKind {
                name: "bass".into(),
                description: vec![],
                text: "; comment\n$a = @0 v10 ; trailing\n$b = @1\n".into(),
            }],
        }
    }

    #[test]
    fn tones_are_read_from_dollar_lines() {
        let t = lib().tones();
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].name.as_str(), t[0].body.as_str()), ("a", "@0 v10"));
        assert_eq!(t[1].kind, "bass");
    }

    #[test]
    fn description_falls_back_to_english_then_first() {
        let l = lib();
        assert_eq!(pick_description(&l.description, "ja"), "日本語");
        assert_eq!(pick_description(&l.description, "fr"), "English");
        let only_ja = vec![("ja".to_string(), "だけ".to_string())];
        assert_eq!(pick_description(&only_ja, "en"), "だけ");
        assert_eq!(pick_description(&[], "en"), "");
    }

    #[test]
    fn unknown_library_is_left_to_the_builtin_error() {
        let libs = [lib()];
        let w = WithLibraries::new(None, &libs);
        assert!(w.load_library("other/bass").is_none());
        assert!(w.load_library("mine/bass").unwrap().is_ok());
        assert!(w.load_library("mine/none").unwrap().is_err());
    }
}
