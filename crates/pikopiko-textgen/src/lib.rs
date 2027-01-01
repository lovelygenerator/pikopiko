//! # pikopiko-textgen
//!
//! ## Overview (English)
//!
//! A build-script helper for the pikopiko crates: it reads a crate's `locales/<kind>-<lang>.ftl`
//! files (a small subset of Fluent) and writes static, `no_std`-friendly tables of keys and texts to
//! `OUT_DIR`. The documentation below is written in Japanese.
//!
//! pikopiko の各クレートの `build.rs` から使う部品。クレートの `locales/<種類>-<言語>.ftl` を読み、
//! キーと文の静的な表（`pikopiko_runtime::text::Catalog` の並び `CATALOGS`）を Rust のコードにして
//! `OUT_DIR` に書き出す。表は `no_std`・ヒープなしのコードでもそのまま使える。
//!
//! 使える書き方（Fluent の一部）：
//!
//! - `キー = 文`（キーは英数字と `-` `_`）。`#` で始まる行と空行は読み飛ばす。
//! - 複数行の文：次の行から字下げした行を続ける（共通の字下げを除き、改行でつなぐ）。`キー =` の後ろを
//!   空にして、次の行から書き始めてもよい。間の空行は文の中の空行になる。
//! - 値の場所 `{ $名前 }`。
//! - 文字列の式 `{ "…" }`（文字としての `{` `}` を書くため。`\"` と `\\` が使える）。
//!
//! 選択式（`->`）、属性（`.名前`）、ほかのメッセージ・タームの参照、関数は使えない。見つけたら、
//! ファイルと行を示してビルドを止める。どの言語も同じキーを持つことも確かめる。

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// 文の部品。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// そのまま出す文字列。
    Lit(String),
    /// 値の場所（`{ $名前 }` の名前）。
    Var(String),
}

/// 1 つの言語の文（キーで並べる）。
pub type Messages = BTreeMap<String, Vec<Part>>;

/// `dir`（クレートの根からの相対パス）の `*.ftl` を読み、表を `OUT_DIR/<out>` に書く。
/// ファイル名の最後の `-` の後ろが言語（`errors-ja.ftl` なら `ja`）。
///
/// # Panics
///
/// 読めない・使えない書き方がある・言語によってキーが違うとき（ビルドを止める）。
pub fn generate(dir: &str, out: &str) {
    generate_kind(dir, "", out);
}

/// [`generate`] で、`<kind>-<言語>.ftl` だけを読む（`kind` が空なら全部）。同じフォルダーに
/// この部品で読めない書き方の `.ftl`（画面の文言など）があるときに使う。
pub fn generate_kind(dir: &str, kind: &str, out: &str) {
    generate_where(dir, out, &of_kind(kind));
}

/// [`generate`] で、種類（ファイル名から `-<言語>` を除いた部分。`synths-va-en.ftl` なら
/// `synths-va`）が `kinds` のどれかと同じファイルだけを読む。機能で入れる部分の文を別の表に
/// するときに使う（[`generate_except`] と組にする）。
pub fn generate_only(dir: &str, kinds: &[&str], out: &str) {
    generate_where(dir, out, &|stem| kinds.contains(&kind_of(stem)));
}

/// [`generate`] で、種類が `kinds` のどれとも違うファイルだけを読む。
pub fn generate_except(dir: &str, kinds: &[&str], out: &str) {
    generate_where(dir, out, &|stem| !kinds.contains(&kind_of(stem)));
}

/// ファイル名（拡張子なし）から `-<言語>` を除いた部分。
fn kind_of(stem: &str) -> &str {
    stem.rsplit_once('-').map_or(stem, |(k, _)| k)
}

fn generate_where(dir: &str, out: &str, keep: &dyn Fn(&str) -> bool) {
    let root = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set");
    let dir = Path::new(&root).join(dir);
    println!("cargo:rerun-if-changed={}", dir.display());
    let files = ftl_files_where(&dir, keep);
    for f in &files {
        println!("cargo:rerun-if-changed={}", f.display());
    }
    let langs = read_files(&dir, files).unwrap_or_else(|e| panic!("{e}"));
    let code = render(&langs).unwrap_or_else(|e| panic!("{e}"));
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR is not set");
    std::fs::write(Path::new(&out_dir).join(out), code).expect("cannot write the table");
}

fn ftl_files(dir: &Path, kind: &str) -> Vec<PathBuf> {
    ftl_files_where(dir, &of_kind(kind))
}

/// ファイル名（拡張子なし）が `<kind>-…` か（`kind` が空なら全部）。[`generate_kind`] と
/// [`read_kind`] が同じ選び方をするように 1 つにしてある。
fn of_kind(kind: &str) -> impl Fn(&str) -> bool + '_ {
    let prefix = format!("{kind}-");
    move |stem| kind.is_empty() || stem.starts_with(&prefix)
}

/// `dir` の `*.ftl` のうち、ファイル名（拡張子なし）が `keep` に合うもの（名前の順）。
fn ftl_files_where(dir: &Path, keep: &dyn Fn(&str) -> bool) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|it| {
            it.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "ftl"))
                .filter(|p| p.file_stem().is_some_and(|n| keep(&n.to_string_lossy())))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// `dir` の `*.ftl` を言語ごとにまとめて読む。
pub fn read_dir(dir: &Path) -> Result<BTreeMap<String, Messages>, String> {
    read_kind(dir, "")
}

/// `dir` の `<kind>-<言語>.ftl`（`kind` が空なら全部の `*.ftl`）を言語ごとにまとめて読む。
pub fn read_kind(dir: &Path, kind: &str) -> Result<BTreeMap<String, Messages>, String> {
    read_files(dir, ftl_files(dir, kind))
}

fn read_files(dir: &Path, files: Vec<PathBuf>) -> Result<BTreeMap<String, Messages>, String> {
    if files.is_empty() {
        return Err(format!("no .ftl files in {}", dir.display()));
    }
    let mut langs: BTreeMap<String, Messages> = BTreeMap::new();
    for f in files {
        let stem = f.file_stem().unwrap().to_string_lossy().into_owned();
        let lang = stem
            .rsplit_once('-')
            .map(|(_, l)| l.to_string())
            .ok_or_else(|| {
                format!(
                    "{}: the file name has no language (such as -ja)",
                    f.display()
                )
            })?;
        let src = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        let msgs = parse(&src).map_err(|e| format!("{}:{e}", f.display()))?;
        let all = langs.entry(lang.clone()).or_default();
        for (k, v) in msgs {
            if all.insert(k.clone(), v).is_some() {
                return Err(format!(
                    "{}: key `{k}` is duplicated in {lang}",
                    f.display()
                ));
            }
        }
    }
    check_same_keys(&langs)?;
    Ok(langs)
}

/// どの言語も同じキーを持つ。
pub fn check_same_keys(langs: &BTreeMap<String, Messages>) -> Result<(), String> {
    let mut it = langs.iter();
    let Some((base_lang, base)) = it.next() else {
        return Ok(());
    };
    for (lang, msgs) in it {
        for k in base.keys() {
            if !msgs.contains_key(k) {
                return Err(format!(
                    "`{k}` is missing in {lang} (present in {base_lang})"
                ));
            }
        }
        for k in msgs.keys() {
            if !base.contains_key(k) {
                return Err(format!(
                    "`{k}` is missing in {base_lang} (present in {lang})"
                ));
            }
        }
    }
    Ok(())
}

/// `.ftl` の中身を読む。誤りは `行番号: 理由`。
pub fn parse(src: &str) -> Result<Messages, String> {
    let mut out = Messages::new();
    let lines: Vec<&str> = src.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        let n = i + 1;
        i += 1;
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with([' ', '\t']) {
            return Err(format!("{n}: indented line without a key"));
        }
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| format!("{n}: not in the form `key = text`"))?;
        let key = key.trim();
        let ok = !key.is_empty()
            && key.starts_with(|c: char| c.is_ascii_alphabetic())
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !ok {
            return Err(format!(
                "{n}: invalid key `{key}` (use ASCII letters, digits, - and _, starting with a letter)"
            ));
        }
        // 続きの行（字下げした行。間の空行も含め、最後の字下げした行まで）
        let mut end = i;
        let mut j = i;
        while j < lines.len() && (lines[j].trim().is_empty() || lines[j].starts_with([' ', '\t'])) {
            if !lines[j].trim().is_empty() {
                end = j + 1;
            }
            j += 1;
        }
        let cont = &lines[i..end];
        i = end;
        let indent = cont
            .iter()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.len() - l.trim_start().len())
            .min()
            .unwrap_or(0);
        let mut text_lines: Vec<String> = Vec::new();
        let first = value.trim();
        if !first.is_empty() {
            text_lines.push(first.to_string());
        }
        for l in cont {
            let body = if l.trim().is_empty() {
                ""
            } else {
                &l[indent..]
            };
            if !body.is_empty() && body.starts_with(['[', '*', '.']) {
                return Err(format!(
                    "{}: a continuation line of `{key}` starts with `[`, `*` or `.` (write {{\"[\"}} and so on for the character)",
                    n
                ));
            }
            text_lines.push(body.trim_end().to_string());
        }
        let text = text_lines.join("\n");
        let parts = parse_value(&text).map_err(|e| format!("{n}: `{key}`: {e}"))?;
        if parts.is_empty() {
            return Err(format!("{n}: the text of `{key}` is empty"));
        }
        if out.insert(key.to_string(), parts).is_some() {
            return Err(format!("{n}: key `{key}` is duplicated"));
        }
    }
    Ok(out)
}

fn parse_value(v: &str) -> Result<Vec<Part>, String> {
    let mut parts: Vec<Part> = Vec::new();
    let mut lit = String::new();
    let mut chars = v.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                let mut inner = String::new();
                let mut in_str = false;
                let mut closed = false;
                while let Some(d) = chars.next() {
                    if in_str {
                        inner.push(d);
                        if d == '\\' {
                            if let Some(e) = chars.next() {
                                inner.push(e);
                            }
                        } else if d == '"' {
                            in_str = false;
                        }
                    } else if d == '"' {
                        in_str = true;
                        inner.push(d);
                    } else if d == '}' {
                        closed = true;
                        break;
                    } else {
                        inner.push(d);
                    }
                }
                if !closed {
                    return Err("`{` is not closed".into());
                }
                let inner = inner.trim();
                if let Some(name) = inner.strip_prefix('$') {
                    let ok = !name.is_empty()
                        && name
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                    if !ok {
                        return Err(format!(
                            "unsupported expression `{{ {inner} }}` (a value is written `{{ $name }}`)"
                        ));
                    }
                    if !lit.is_empty() {
                        parts.push(Part::Lit(std::mem::take(&mut lit)));
                    }
                    parts.push(Part::Var(name.to_string()));
                } else if let Some(s) = inner.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
                    let mut it = s.chars();
                    while let Some(d) = it.next() {
                        if d == '\\' {
                            match it.next() {
                                Some(e @ ('"' | '\\')) => lit.push(e),
                                _ => return Err(format!("unsupported escape in `{{ {inner} }}`")),
                            }
                        } else {
                            lit.push(d);
                        }
                    }
                } else {
                    return Err(format!(
                        "unsupported expression `{{ {inner} }}` (only `{{ $name }}` and `{{ \"text\" }}` are allowed)"
                    ));
                }
            }
            '}' => {
                return Err("`}` without a matching `{` (write `{\"}\"}` for the character)".into())
            }
            _ => lit.push(c),
        }
    }
    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    Ok(parts)
}

/// 表を Rust のコードにする。`Catalog` と `Seg` は使う側で `use` しておく。
pub fn render(langs: &BTreeMap<String, Messages>) -> Result<String, String> {
    let mut s = String::from(
        "// pikopiko-textgen が locales/*.ftl から作った表。手で直さない。\n\
         /// 言語ごとの文の表（キーで並べてある）。\n\
         pub static CATALOGS: &[Catalog] = &[\n",
    );
    for (lang, msgs) in langs {
        let _ = writeln!(s, "    Catalog::new(\n        {lang:?},\n        &[");
        for (key, parts) in msgs {
            let _ = write!(s, "            ({key:?}, &[");
            for (i, p) in parts.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                match p {
                    Part::Lit(t) => {
                        let _ = write!(s, "Seg::Lit({t:?})");
                    }
                    Part::Var(n) => {
                        let _ = write!(s, "Seg::Var({n:?})");
                    }
                }
            }
            s.push_str("]),\n");
        }
        s.push_str("        ],\n    ),\n");
    }
    s.push_str("];\n");
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 種類はファイル名から `-<言語>` を除いた部分で、`generate_only`・`generate_except` は
    /// 種類がちょうど同じものだけを選ぶ（`synths` は `synths-va` を含まない）。
    #[test]
    fn kinds_select_exactly() {
        assert_eq!(kind_of("synths-va-en"), "synths-va");
        assert_eq!(kind_of("errors-ja"), "errors");
        let dir = std::env::temp_dir().join(format!("textgen-kinds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "synths-en.ftl",
            "synths-va-en.ftl",
            "errors-va-en.ftl",
            "msg-en.ftl",
        ] {
            std::fs::write(dir.join(f), "k = v\n").unwrap();
        }
        let names = |keep: &dyn Fn(&str) -> bool| -> Vec<String> {
            ftl_files_where(&dir, keep)
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        let only = ["synths-va", "errors-va"];
        assert_eq!(
            names(&|s| only.contains(&kind_of(s))),
            ["errors-va-en.ftl", "synths-va-en.ftl"]
        );
        assert_eq!(
            names(&|s| !only.contains(&kind_of(s))),
            ["msg-en.ftl", "synths-en.ftl"]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn values_and_escapes() {
        let m = parse("# c\n\nk-a = あ { $x } い {\"{\"}c{\"}\"}\nk_b = 1\n").unwrap();
        assert_eq!(
            m["k-a"],
            vec![
                Part::Lit("あ ".into()),
                Part::Var("x".into()),
                Part::Lit(" い {c}".into()),
            ]
        );
        assert_eq!(m["k_b"], vec![Part::Lit("1".into())]);
    }

    #[test]
    fn unsupported_forms_are_errors() {
        for src in [
            "k = { $n ->\n   *[other] x\n}",
            "  字下げだけ",
            "k = { -term }",
            "k = { NUMBER($n) }",
            "k = a } b",
            "k = { $n",
            "k =",
            "1k = x",
            "k = a\nk = b",
        ] {
            assert!(parse(src).is_err(), "{src}");
        }
    }

    #[test]
    fn multiline_values_are_joined_with_newlines() {
        let m = parse("k =\n    一行目\n      字下げ\n\n    三行目\nj = a\n    b\n").unwrap();
        assert_eq!(m["k"], vec![Part::Lit("一行目\n  字下げ\n\n三行目".into())]);
        assert_eq!(m["j"], vec![Part::Lit("a\nb".into())]);
    }

    #[test]
    fn languages_must_have_the_same_keys() {
        let mut langs = BTreeMap::new();
        langs.insert("en".to_string(), parse("a = A\nb = B").unwrap());
        langs.insert("ja".to_string(), parse("a = あ").unwrap());
        assert!(check_same_keys(&langs).unwrap_err().contains("`b`"));
        langs.insert("ja".to_string(), parse("a = あ\nb = い").unwrap());
        assert!(check_same_keys(&langs).is_ok());
    }

    #[test]
    fn renders_sorted_tables() {
        let mut langs = BTreeMap::new();
        langs.insert("ja".to_string(), parse("z = ぜ\na = あ { $n }").unwrap());
        let code = render(&langs).unwrap();
        let a = code.find("(\"a\"").unwrap();
        let z = code.find("(\"z\"").unwrap();
        assert!(a < z);
        assert!(code.contains("Seg::Var(\"n\")"));
    }
}
