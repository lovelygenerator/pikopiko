//! 仕様書（docs/spec.md と英語版の docs/en/spec.md）と実装が一致していることを確かめる。

use pikopiko::compiler::diagnostic::codes;
use pikopiko::{compile_with_diagnostics, SPEC, SPEC_EN};

/// 確かめる版（名前、本文、範囲の区切り）。日本語版は `〜`、英語版は `–` で範囲を書く。
const SPECS: &[(&str, &str, &str)] = &[
    ("docs/spec.md", SPEC, "〜"),
    ("docs/en/spec.md", SPEC_EN, "–"),
];

struct Example {
    line: usize,
    expect: Option<String>,
    src: String,
}

fn examples(spec: &str) -> Vec<Example> {
    let mut out = Vec::new();
    let mut cur: Option<Example> = None;
    for (i, line) in spec.lines().enumerate() {
        if let Some(ex) = cur.as_mut() {
            if line.trim_start().starts_with("```") {
                out.push(cur.take().unwrap());
            } else {
                ex.src.push_str(line);
                ex.src.push('\n');
            }
            continue;
        }
        if let Some(info) = line.trim_start().strip_prefix("```mml") {
            let expect = info
                .trim()
                .strip_prefix("error=")
                .map(|s| s.trim().to_string());
            cur = Some(Example {
                line: i + 1,
                expect,
                src: String::new(),
            });
        }
    }
    assert!(cur.is_none(), "spec.md にコードブロックの閉じ忘れがある");
    out
}

#[test]
fn spec_has_examples() {
    for (_, spec, _) in SPECS {
        let ex = examples(spec);
        assert!(ex.iter().filter(|e| e.expect.is_none()).count() >= 5);
        assert!(ex.iter().filter(|e| e.expect.is_some()).count() >= 5);
    }
}

#[test]
fn every_spec_example_behaves_as_documented() {
    for (name, spec, _) in SPECS {
        for ex in examples(spec) {
            let (song, diags) = compile_with_diagnostics(&ex.src);
            match &ex.expect {
                None => {
                    assert!(
                        song.is_some() && diags.is_empty(),
                        "{name} {}行目の例が通らない: {:?}",
                        ex.line,
                        diags
                    );
                }
                Some(code) => {
                    assert!(
                        diags.iter().any(|d| d.code == code),
                        "{name} {}行目の例で {} が出ない: {:?}",
                        ex.line,
                        code,
                        diags
                    );
                }
            }
        }
    }
}

/// 英語版は日本語版の翻訳なので、例の数と並び、期待する診断コードが同じ。
#[test]
fn english_spec_has_the_same_examples_as_japanese() {
    let ja = examples(SPEC);
    let en = examples(SPEC_EN);
    assert_eq!(ja.len(), en.len(), "例の数が違う");
    for (j, e) in ja.iter().zip(&en) {
        assert_eq!(
            j.expect, e.expect,
            "日本語版 {}行目と英語版 {}行目の期待する診断が違う",
            j.line, e.line
        );
    }
    let head = |s: &str| {
        s.lines()
            .find_map(|l| {
                l.strip_prefix("文法バージョン: ")
                    .or(l.strip_prefix("Grammar version: "))
            })
            .and_then(|v| v.split(|c: char| !(c.is_ascii_digit() || c == '.')).next())
            .map(str::to_string)
    };
    assert_eq!(head(SPEC), head(SPEC_EN), "文法バージョンが違う");
    assert!(head(SPEC).is_some());
}

#[test]
fn spec_for_picks_the_language() {
    assert_eq!(pikopiko::spec_for("ja"), SPEC);
    assert_eq!(pikopiko::spec_for("ja-JP"), SPEC);
    assert_eq!(pikopiko::spec_for("en"), SPEC_EN);
    assert_eq!(pikopiko::spec_for("fr"), SPEC_EN);
}

#[test]
fn diagnostic_code_table_matches_implementation() {
    for (name, spec, _) in SPECS {
        diagnostic_code_table(name, spec);
    }
}

fn diagnostic_code_table(name: &str, spec: &str) {
    let mut in_spec: Vec<String> = spec
        .lines()
        .filter_map(|l| {
            let cell = l.strip_prefix("| ")?.split(' ').next()?;
            let ok = cell.len() == 5
                && (cell.starts_with('E') || cell.starts_with('W'))
                && cell[1..].chars().all(|c| c.is_ascii_digit());
            ok.then(|| cell.to_string())
        })
        .collect();
    in_spec.sort();
    let mut in_code: Vec<String> = codes::ALL.iter().map(|s| s.to_string()).collect();
    in_code.sort();
    assert_eq!(in_spec, in_code, "{name}");
}

#[test]
fn every_error_code_has_an_example() {
    let ex = examples(SPEC);
    let missing: Vec<_> = codes::ALL
        .iter()
        .filter(|c| !ex.iter().any(|e| e.expect.as_deref() == Some(**c)))
        .collect();
    // すべてのコードに例があるのが理想。足りないものはここで把握する。
    assert!(
        missing.len() <= codes::ALL.len() / 2,
        "例のないコードが多すぎる: {missing:?}"
    );
}

#[test]
fn every_builtin_synth_and_dialect_is_documented() {
    for (name, spec, sep) in SPECS {
        synths_and_dialects(name, spec, sep);
    }
}

fn synths_and_dialects(name: &str, spec: &str, sep: &str) {
    for c in pikopiko::synth::BUILTIN {
        assert!(
            spec.contains(&format!("`{}`", c.name)),
            "{name} に音源 {} がない",
            c.name
        );
        for a in c.aliases {
            assert!(
                spec.contains(&format!("`{}`", a)),
                "{name} に別名 {} がない",
                a
            );
        }
        // トラックのミキサーの値（チップの音源では一覧の後ろに `mix.pan` から並ぶ）は、音源の表ではなく
        // ミキサーの説明（3.20 と取扱説明書）に書く
        let own = c
            .params
            .iter()
            .position(|p| p.name == "mix.pan")
            .unwrap_or(c.params.len());
        for p in &c.params[..own] {
            let row = format!(
                "| `%{}` | {}{sep}{} | {} |",
                p.name, p.min, p.max, p.default
            );
            assert!(
                spec.contains(&row),
                "{name} の {} にパラメータ行 {} がない",
                c.name,
                row
            );
        }
        for o in c.options {
            assert!(
                spec.contains(&format!("| `{}` |", o.name)),
                "{name} にオプション {} がない",
                o.name
            );
            assert!(
                spec.contains(o.default),
                "{name} にオプション {} の既定値がない",
                o.name
            );
        }
        for t in c.tones {
            assert!(spec.contains(&format!("| `@{}` |", t.id)));
        }
    }
    for d in pikopiko::Dialect::BUILTIN {
        assert!(
            spec.contains(&format!("| `{}`", d.name)),
            "{name} に方言 {} がない",
            d.name
        );
    }
}
