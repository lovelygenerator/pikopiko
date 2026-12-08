//! 音源のプリセットが使う定義の行を、曲に足りない分だけ足す。
//!
//! **何のためか**：プリセット（[`SynthPreset`]）の中には、`@wavetable 名前`・`@layer2 名前` のように定義の行
//! （[`SynthPreset::defs`]）がないと鳴らないものがある。エディタがプリセットを入れるとき・音色を
//! プリセットに差し替えるときに、曲にない定義だけを足し、同じ定義を重ねない。
//!
//! **約束**：
//! - 定義があるかは名前で決める（`@wave 名前`・`@wavetable 名前`・`@layer 名前`）。同じ名前の別の定義が曲にあれば、
//!   利用者の定義を優先して足さない。
//! - 足す位置は最初のトラックの行の前（ないなら最後）。定義は行頭ならどこに書いてもよいが、
//!   トラックより前に置くと読みやすい。

use crate::compiler::ast::Ast;
use crate::synth::SynthPreset;

/// 定義の行 `@コマンド 名前 … = …` の、コマンドと名前。
fn key(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix('@')?;
    let (head, _) = rest.split_once('=')?;
    let mut w = head.split_whitespace();
    Some((w.next()?, w.next()?))
}

/// 曲 `ast` にすでにある定義か。
fn defined(ast: &Ast, line: &str) -> bool {
    match key(line) {
        Some(("wave", n)) => ast.waves.iter().any(|d| d.name == n),
        Some(("wavetable", n)) => ast.wavetable_defs.iter().any(|d| d.name == n),
        Some(("fm", n)) => ast.fm_defs.iter().any(|d| d.name == n),
        Some(("layer", n)) => ast.layers.iter().any(|d| d.name == n),
        _ => false,
    }
}

/// 定義の行 `defs` のうち、曲 `src` にまだないもの（並びはそのまま）。
pub fn missing_definitions<'a>(src: &str, defs: &[&'a str]) -> Vec<&'a str> {
    let (ast, _) = crate::parse(src);
    defs.iter().copied().filter(|d| !defined(&ast, d)).collect()
}

/// プリセット `p` を使うために曲 `src` に書く行：まだない定義の行と、まだないならマクロの行
/// （`$名前 = …`）。エディタは返った行をまとめて 1 か所に入れる。
pub fn preset_lines(src: &str, p: &SynthPreset) -> Vec<String> {
    let (ast, _) = crate::parse(src);
    let mut out: Vec<String> = p
        .defs
        .iter()
        .filter(|d| !defined(&ast, d))
        .map(|d| d.to_string())
        .collect();
    if !ast.macros.iter().any(|m| m.name == p.name) {
        out.push(p.macro_line());
    }
    out
}

/// 曲 `src` に、まだない定義の行 `defs` を足したテキスト（最初のトラックの行の前。トラックが
/// なければ最後）。足すものがなければ `src` のまま。
pub fn insert_definitions(src: &str, defs: &[&str]) -> String {
    let (ast, _) = crate::parse(src);
    let add: Vec<&str> = defs.iter().copied().filter(|d| !defined(&ast, d)).collect();
    if add.is_empty() {
        return src.to_string();
    }
    let block: String = add.iter().map(|d| format!("{d}\n")).collect();
    let first = ast
        .tracks
        .iter()
        .filter(|t| t.span.is_main())
        .map(|t| t.span.line)
        .min();
    match first {
        Some(line) => {
            // 行 `line`（1 から）の頭の位置
            let at = src
                .split_inclusive('\n')
                .take(line.saturating_sub(1) as usize)
                .map(str::len)
                .sum::<usize>();
            format!("{}{block}{}", &src[..at], &src[at..])
        }
        None => {
            let sep = if src.is_empty() || src.ends_with('\n') {
                ""
            } else {
                "\n"
            };
            format!("{src}{sep}{block}")
        }
    }
}
