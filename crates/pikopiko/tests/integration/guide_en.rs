//! 取扱説明書の英語版（`docs/en/guide/`）が、日本語版（正本の `docs/guide/`）と同じ作りか。
//!
//! 文の正しさは見ない（人が読んで確かめる）。見張るのは作りだけ：ページの集合、見出しの並び、
//! 表の行数、コードブロックの並び（`mml`・`sh`・`toml` は中身も同じ）、MML の例の診断、
//! リンクの行き先、英語版の本文に日本語が混ざらないこと。まだ訳していないページは
//! `UNTRANSLATED` に書き、英語版からは日本語版のページへリンクする（訳したら一覧から外す）。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use pikopiko::compile_with_diagnostics;

/// まだ英語版がない日本語版のページ（訳したら外す）。
const UNTRANSLATED: &[&str] = &[];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn pages(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} を読めない: {e}", dir.display()))
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md"))
        .collect()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()))
}

/// コードブロック（フェンスの種類と中身）。
struct Block {
    lang: String,
    body: String,
}

/// 本文を、コードブロックの外の行（行番号つき）とコードブロックに分ける。
fn split(text: &str) -> (Vec<(usize, &str)>, Vec<Block>) {
    let mut prose = Vec::new();
    let mut blocks = Vec::new();
    let mut cur: Option<Block> = None;
    for (i, line) in text.lines().enumerate() {
        if let Some(b) = cur.as_mut() {
            if line.trim_start().starts_with("```") {
                blocks.push(cur.take().unwrap());
            } else {
                b.body.push_str(line);
                b.body.push('\n');
            }
        } else if let Some(info) = line.trim_start().strip_prefix("```") {
            let lang = info.split_whitespace().next().unwrap_or("").to_string();
            cur = Some(Block {
                lang,
                body: String::new(),
            });
        } else {
            prose.push((i + 1, line));
        }
    }
    assert!(cur.is_none(), "コードブロックが閉じていない");
    (prose, blocks)
}

/// 見出しの段（`#` の数）。
fn heading_levels(prose: &[(usize, &str)]) -> Vec<usize> {
    prose
        .iter()
        .filter_map(|(_, l)| {
            let n = l.chars().take_while(|&c| c == '#').count();
            (n > 0 && l[n..].starts_with(' ')).then_some(n)
        })
        .collect()
}

/// 表ごとの行数（区切りの行を除く）。
fn table_rows(prose: &[(usize, &str)]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut cur = 0usize;
    for (_, l) in prose {
        if l.trim_start().starts_with('|') {
            if !l.contains("---") {
                cur += 1;
            }
        } else if cur > 0 {
            out.push(cur);
            cur = 0;
        }
    }
    if cur > 0 {
        out.push(cur);
    }
    out
}

/// GitHub の見出しのアンカー（小文字・記号を除く・空白は `-`）。
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

fn anchors(prose: &[(usize, &str)]) -> BTreeSet<String> {
    prose
        .iter()
        .filter_map(|(_, l)| {
            let n = l.chars().take_while(|&c| c == '#').count();
            (n > 0 && l[n..].starts_with(' ')).then(|| slug(&l[n..]))
        })
        .collect()
}

/// 行の中のリンクの行き先（`](…)` の中）。
fn links(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(p) = rest.find("](") {
        rest = &rest[p + 2..];
        if let Some(q) = rest.find(')') {
            out.push(rest[..q].to_string());
            rest = &rest[q..];
        }
    }
    out
}

/// `#` のコメント（行頭か ` # ` の後ろ）を除く。コメントは言語ごとに書くので比べない。
fn strip_comments(body: &str, lang: &str) -> String {
    let mut out = String::new();
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("# ") {
            continue;
        }
        let code = line.split(" # ").next().unwrap_or(line);
        // MML は `;` から行末までがコメント。
        let code = if lang == "mml" {
            code.split(';').next().unwrap_or(code)
        } else {
            code
        };
        let code = code.trim_end();
        // `<名前>` のような置き換える部分は、言語ごとに書くので `<>` にそろえる。
        let mut skip = false;
        for c in code.chars() {
            match c {
                '<' if !skip => {
                    skip = true;
                    out.push('<');
                }
                '>' if skip => {
                    skip = false;
                    out.push('>');
                }
                _ if skip => {}
                _ => out.push(c),
            }
        }
        out.push('\n');
    }
    out
}

fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}' | '\u{3000}'..='\u{303f}')
    })
}

#[test]
fn page_sets_match() {
    let ja = pages(&root().join("guide"));
    let en = pages(&root().join("en/guide"));
    let untranslated: BTreeSet<String> = UNTRANSLATED.iter().map(|s| s.to_string()).collect();
    for u in &untranslated {
        assert!(ja.contains(u), "UNTRANSLATED の {u} が日本語版にない");
        assert!(!en.contains(u), "{u} は訳したので UNTRANSLATED から外す");
    }
    let want: BTreeSet<String> = ja.difference(&untranslated).cloned().collect();
    assert_eq!(
        en, want,
        "英語版のページの集合が日本語版（UNTRANSLATED を除く）と違う"
    );
}

#[test]
fn structure_matches_japanese() {
    for page in pages(&root().join("en/guide")) {
        let ja_text = read(&root().join("guide").join(&page));
        let en_text = read(&root().join("en/guide").join(&page));
        let (ja_prose, ja_blocks) = split(&ja_text);
        let (en_prose, en_blocks) = split(&en_text);

        assert_eq!(
            heading_levels(&en_prose),
            heading_levels(&ja_prose),
            "{page}: 見出しの段の並びが日本語版と違う"
        );
        assert_eq!(
            table_rows(&en_prose),
            table_rows(&ja_prose),
            "{page}: 表の数か行数が日本語版と違う"
        );
        let langs = |b: &[Block]| b.iter().map(|x| x.lang.clone()).collect::<Vec<_>>();
        assert_eq!(
            langs(&en_blocks),
            langs(&ja_blocks),
            "{page}: コードブロックの並びが日本語版と違う"
        );
        for (i, (e, j)) in en_blocks.iter().zip(&ja_blocks).enumerate() {
            if matches!(e.lang.as_str(), "mml" | "sh" | "toml") {
                assert_eq!(
                    strip_comments(&e.body, &e.lang),
                    strip_comments(&j.body, &j.lang),
                    "{page}: {} 番目のコードブロック（{}）が日本語版と違う",
                    i + 1,
                    e.lang
                );
            }
        }
        // MML の例は同じ診断になる（上で中身が同じと確かめているが、診断の形で見張る）。
        for (e, j) in en_blocks.iter().zip(&ja_blocks) {
            if e.lang == "mml" {
                let codes = |s: &str| {
                    compile_with_diagnostics(s)
                        .1
                        .iter()
                        .map(|d| d.code.to_string())
                        .collect::<Vec<_>>()
                };
                assert_eq!(
                    codes(&e.body),
                    codes(&j.body),
                    "{page}: MML の例の診断が違う"
                );
            }
        }
    }
}

#[test]
fn prose_has_no_japanese() {
    for page in pages(&root().join("en/guide")) {
        let text = read(&root().join("en/guide").join(&page));
        let (prose, _) = split(&text);
        for (n, line) in prose {
            // リンクの行き先（日本語版のアンカー）と、`…` の中（用語の例）は許す。
            let mut s = String::new();
            let mut in_code = false;
            let mut chars = line.chars().peekable();
            let mut in_target = false;
            while let Some(c) = chars.next() {
                match c {
                    '`' => in_code = !in_code,
                    ']' if !in_code && chars.peek() == Some(&'(') => in_target = true,
                    ')' if in_target => in_target = false,
                    _ if in_code || in_target => {}
                    _ => s.push(c),
                }
            }
            let s = s.replace("日本語", "");
            assert!(
                !has_japanese(&s),
                "docs/en/guide/{page}:{n}: 英語版の本文に日本語がある: {line}"
            );
        }
    }
}

#[test]
fn links_resolve() {
    let guide_ja = root().join("guide");
    let guide_en = root().join("en/guide");
    for page in pages(&guide_en) {
        let path = guide_en.join(&page);
        let text = read(&path);
        let (prose, _) = split(&text);
        for (n, line) in &prose {
            for target in links(line) {
                if target.starts_with("http://") || target.starts_with("https://") {
                    continue;
                }
                let (file, anchor) = match target.split_once('#') {
                    Some((f, a)) => (f.to_string(), Some(a.to_string())),
                    None => (target.clone(), None),
                };
                let at = format!("docs/en/guide/{page}:{n}: リンク {target}");
                let dest = if file.is_empty() {
                    path.clone()
                } else {
                    path.parent().unwrap().join(&file)
                };
                assert!(dest.exists(), "{at} の行き先がない");
                // 日本語版の取扱説明書のページへのリンクは、まだ訳していないページだけ。
                if let Ok(rel) = dest
                    .canonicalize()
                    .unwrap()
                    .strip_prefix(guide_ja.canonicalize().unwrap())
                {
                    let name = rel.to_string_lossy().into_owned();
                    if name != "README.md" {
                        assert!(
                            UNTRANSLATED.contains(&name.as_str()),
                            "{at} は訳したページなので英語版へリンクする"
                        );
                    }
                }
                if let Some(a) = anchor {
                    if dest.extension().is_some_and(|e| e == "md") {
                        let dest_text = read(&dest);
                        let (p, _) = split(&dest_text);
                        assert!(
                            anchors(&p).contains(&a),
                            "{at} のアンカーが行き先の見出しにない"
                        );
                    }
                }
            }
        }
    }
}
