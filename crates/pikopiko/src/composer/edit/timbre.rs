//! 音色の書き換え（音色を手で直す口）。
//!
//! **何のためか**：生成 AI が作った曲の音色を、エディタの画面で人が直す（候補への差し替えと、
//! 大まかなつまみ・パラメータのスライダーで寄せる）。MML のテキストが正本なので、どの操作も
//! 「新しいテキストを返す」形にし、エディタはそれを 1 回の書き換えとして入れる（元に戻せる）。
//! テキストの位置と文法の知識は本体にあるので、書き換えはここで行い、画面は結果を受け取るだけにする。
//!
//! **音色の置き場所**（[`TimbreTarget`]）は 2 つ：
//! - マクロの定義 `$名前 = @1 %cutoff=100 …`。音符を含まず、音色 `@n` か `%` を含むものだけ
//!   （プリセットはこの形で曲の先頭に書かれる）。
//! - トラックの頭。最初の音符・休符・和音・ポルタメント・ループ・ショットより前にある音色 `@n`・
//!   `%名前=値`（時間で動かす `,音長` のないもの）・`$名前`。途中で音色を変える曲でも、頭だけを扱う。
//!
//! 曲の本文にあるものだけを扱う（`#include` で読み込んだ定義は別のファイルなので書き換えない）。
//! 音源ごとのつまみの計算は [`crate::synth::Knob::values`]。

use super::{apply, Edit, LineIndex};
use crate::compiler::ast::{MacroDef, Node};
use crate::{CompileOptions, Diagnostic, Span};

/// 音色の置き場所。`serde` 機能で JSON にできる（`{"macro":"lead"}`・`{"track":"A"}`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum TimbreTarget {
    /// マクロの定義（`$名前 = …` の名前、`$` なし）。
    Macro(String),
    /// トラックの頭（トラック名 `A` など）。
    Track(String),
}

/// 置き場所と、今の音色。`serde` 機能で JSON にできる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Timbre {
    pub target: TimbreTarget,
    /// 今の音色 `@n`（なければ `None`）。トラックは頭で呼ぶマクロの値の上に自分の値を重ねたもの。
    pub tone: Option<u8>,
    /// 今の `%` の値（名前と値。同じ名前は後に書いたものが勝つ。最初に現れた順）。
    /// トラックは頭で呼ぶマクロの値の上に自分の値を重ねたもの。
    pub params: Vec<(String, u32)>,
    /// 置き場所が呼んでいるマクロの名前（`$` なし、書いた順）。プリセットの種類の推定などに使う。
    pub macros: Vec<String>,
}

/// 書き換えられる置き場所の一覧（マクロの定義を書いた順、続いてトラックを最初に現れた順）。
/// 元のテキストに誤りがあっても、読めた範囲で返す。
pub fn timbres(src: &str, opts: &CompileOptions<'_>) -> Vec<Timbre> {
    let (ast, _) = crate::parse_with_options(src, opts);
    let mut out = Vec::new();
    for m in &ast.macros {
        if is_timbre_macro(m) {
            let mut t = empty(TimbreTarget::Macro(m.name.clone()));
            collect(&m.nodes, &ast.macros, &mut t, 0);
            out.push(t);
        }
    }
    for tr in &ast.tracks {
        let mut t = empty(TimbreTarget::Track(tr.name.clone()));
        collect(head(&tr.nodes), &ast.macros, &mut t, 0);
        out.push(t);
    }
    out
}

/// 置き場所 `target` の `%名前=値` を `changes` の値にしたテキストを返す。
///
/// 置き場所に同じ名前（時間で動かす `,音長` のないもの）があれば最後のものを書き換え、なければ
/// 置き場所の音色の最後（なければトラック名の後ろ）に ` %名前=値` を足す。マクロを呼んでいる
/// トラックでは、トラックに書いた値がマクロの値を上書きする。
///
/// 元のテキストか結果に誤りがあれば、その診断を `Err` で返す。置き場所が見つからなければ
/// 空の `Err`。
pub fn set_timbre_params(
    src: &str,
    target: &TimbreTarget,
    changes: &[(&str, u32)],
    opts: &CompileOptions<'_>,
) -> Result<String, Vec<Diagnostic>> {
    let (ast, index) = parse_checked(src, opts)?;
    let place = locate(&ast, target).ok_or_else(Vec::new)?;
    let mut edits = Vec::new();
    let mut appended = String::new();
    for &(name, value) in changes {
        let text = format!("%{name}={value}");
        let found = place.nodes.iter().rev().find_map(|n| match n {
            Node::Param {
                name: n,
                ramp: None,
                span,
                ..
            } if n == name && span.source == 0 => Some(*span),
            _ => None,
        });
        match found {
            Some(span) => edits.push(Edit {
                at: index.range(span),
                text,
            }),
            None => {
                appended.push(' ');
                appended.push_str(&text);
            }
        }
    }
    if !appended.is_empty() {
        let at = place.end(&index);
        edits.push(Edit {
            at: at..at,
            text: appended,
        });
    }
    finish(&index, edits, opts)
}

/// 置き場所 `target` の音色（`@n`・`%`・`$名前`）を `body` に置き換えたテキストを返す（候補への差し替え）。
///
/// 音色の間にある音色でないもの（`o4` `v12` など）は残す：音色の部分を 1 つずつ消し、最初の音色の
/// 位置に `body` を入れる。音色がなければ、トラック名の後ろに入れる。
///
/// 元のテキストか結果に誤りがあれば、その診断を `Err` で返す。置き場所が見つからなければ空の `Err`。
pub fn replace_timbre(
    src: &str,
    target: &TimbreTarget,
    body: &str,
    opts: &CompileOptions<'_>,
) -> Result<String, Vec<Diagnostic>> {
    let (ast, index) = parse_checked(src, opts)?;
    let place = locate(&ast, target).ok_or_else(Vec::new)?;
    let spans: Vec<Span> = place.nodes.iter().filter_map(timbre_span).collect();
    let mut edits = Vec::new();
    if spans.is_empty() {
        let at = place.end(&index);
        edits.push(Edit {
            at: at..at,
            text: format!(" {}", body.trim()),
        });
    } else {
        {
            for (i, span) in spans.iter().enumerate() {
                let r = index.range(*span);
                // 後ろの空白 1 つも消し、空白が重ならないようにする
                let end = if index.chars.get(r.end) == Some(&' ') {
                    r.end + 1
                } else {
                    r.end
                };
                let text = if i == 0 {
                    let mut t = body.trim().to_string();
                    if end > r.end {
                        t.push(' ');
                    }
                    t
                } else {
                    String::new()
                };
                edits.push(Edit {
                    at: r.start..end,
                    text,
                });
            }
        }
        // 最後の音色が行やマクロの終わりにあると、消した後に空白が残る。最後の音色に続けて消した
        // 並びの手前の空白を 1 つ消す（並びが最初の音色からなら、入れた音色の後ろの空白を取る）
        let last = edits.len() - 1;
        if last > 0 && index.range(spans[last]).end == edits[last].at.end {
            let mut c = last;
            while c > 0 && edits[c - 1].at.end == edits[c].at.start {
                c -= 1;
            }
            if c == 0 {
                if edits[0].text.ends_with(' ') {
                    edits[0].text.pop();
                }
            } else if index.chars.get(edits[c].at.start - 1) == Some(&' ') {
                edits[c].at.start -= 1;
            }
        }
    }
    finish(&index, edits, opts)
}

/// 置き場所の、書き換えの対象になるノードと、足す位置の手がかり。
struct Place<'a> {
    nodes: &'a [Node],
    /// 音色がないときに足す位置（トラック名の位置）。
    anchor: Span,
}

impl Place<'_> {
    /// 足す位置：最後の音色の後ろ。なければトラック名（マクロなら最後のノード）の後ろ。
    fn end(&self, index: &LineIndex) -> usize {
        match self.nodes.iter().filter_map(timbre_span).next_back() {
            Some(span) => index.range(span).end,
            None => index.range(self.anchor).end,
        }
    }
}

fn locate<'a>(ast: &'a crate::Ast, target: &TimbreTarget) -> Option<Place<'a>> {
    match target {
        TimbreTarget::Macro(name) => {
            let m = ast.macros.iter().find(|m| &m.name == name)?;
            if !is_timbre_macro(m) {
                return None;
            }
            Some(Place {
                nodes: &m.nodes,
                anchor: m.span,
            })
        }
        TimbreTarget::Track(name) => {
            let t = ast.tracks.iter().find(|t| &t.name == name)?;
            if t.span.source != 0 {
                return None;
            }
            Some(Place {
                nodes: head(&t.nodes),
                anchor: t.span,
            })
        }
    }
}

/// 音色のノード（`@n`・時間で動かさない `%`・`$名前`）で、曲の本文にあるものの位置。
fn timbre_span(n: &Node) -> Option<Span> {
    let span = match n {
        Node::Tone { span, .. }
        | Node::MacroRef { span, .. }
        | Node::Param {
            span, ramp: None, ..
        } => *span,
        _ => return None,
    };
    (span.source == 0).then_some(span)
}

/// トラックの頭：最初の音を出すもの・時間を進めるもの・時間で動かす `%` より前。
fn head(nodes: &[Node]) -> &[Node] {
    let end = nodes
        .iter()
        .position(|n| {
            matches!(
                n,
                Node::Note { .. }
                    | Node::Rest { .. }
                    | Node::Extend { .. }
                    | Node::Tie { .. }
                    | Node::Chord { .. }
                    | Node::Roll { .. }
                    | Node::Ornament { .. }
                    | Node::Portamento { .. }
                    | Node::Loop { .. }
                    | Node::MacroCall { .. }
                    | Node::Shot { .. }
                    | Node::LoopPoint { .. }
                    | Node::Error { .. }
                    | Node::Param { ramp: Some(_), .. }
            )
        })
        .unwrap_or(nodes.len());
    &nodes[..end]
}

/// 音符などを含まず、音色 `@n` か `%` を含む、曲の本文のマクロ。
fn is_timbre_macro(m: &MacroDef) -> bool {
    m.span.source == 0
        && head(&m.nodes).len() == m.nodes.len()
        && m.nodes
            .iter()
            .any(|n| matches!(n, Node::Tone { .. } | Node::Param { .. }))
}

fn empty(target: TimbreTarget) -> Timbre {
    Timbre {
        target,
        tone: None,
        params: Vec::new(),
        macros: Vec::new(),
    }
}

/// `nodes` の音色を `t` に重ねる。呼んでいるマクロは中身を先に重ねる（深さ 8 まで。循環は展開で誤り）。
fn collect(nodes: &[Node], macros: &[MacroDef], t: &mut Timbre, depth: u8) {
    for n in nodes {
        match n {
            Node::Tone { value, .. } => t.tone = Some(*value),
            Node::Param {
                name,
                value,
                ramp: None,
                ..
            } => match t.params.iter_mut().find(|(k, _)| k == name) {
                Some(p) => p.1 = *value,
                None => t.params.push((name.clone(), *value)),
            },
            Node::MacroRef { name, .. } => {
                if depth == 0 {
                    t.macros.push(name.clone());
                }
                if depth < 8 {
                    if let Some(m) = macros.iter().find(|m| &m.name == name) {
                        collect(head(&m.nodes), macros, t, depth + 1);
                    }
                }
            }
            _ => {}
        }
    }
}

fn parse_checked(
    src: &str,
    opts: &CompileOptions<'_>,
) -> Result<(crate::Ast, LineIndex), Vec<Diagnostic>> {
    let (song, diags) = crate::compile_with(src, opts);
    if song.is_none() {
        return Err(diags.into_iter().filter(|d| d.is_error()).collect());
    }
    let (ast, _) = crate::parse_with_options(src, opts);
    Ok((ast, LineIndex::new(src)))
}

fn finish(
    index: &LineIndex,
    edits: Vec<Edit>,
    opts: &CompileOptions<'_>,
) -> Result<String, Vec<Diagnostic>> {
    let text = apply(&index.chars, edits);
    let (song, diags) = crate::compile_with(&text, opts);
    if song.is_none() {
        return Err(diags.into_iter().filter(|d| d.is_error()).collect());
    }
    Ok(text)
}
