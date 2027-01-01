//! 定義へ移動と、ソースの位置 ↔ 再生位置（tick）の対応。
//!
//! 定義へ移動：`$名前`・`@env 名前` などの名前つきのコマンドと省略記法・ショット `!名前`・送り先のバス
//! `%bus=名前` から、
//! 構文解析の結果（[`crate::Ast`]）にある定義の位置へ。`#include "…"` の行では、読み込む先の
//! パス（[`Definition::Include`]。ファイルを開くのは使う側。コアはファイルを読まない）。
//!
//! 位置と tick：展開した曲（[`crate::Song`]）の音を鳴らすイベントは、生んだソースの位置を持つ。
//! それを並べた表（[`NoteTime`]）から、両方向に引く。マクロ・ループの中の音は、鳴るたびに
//! 1 つずつの [`NoteTime`] になる（同じ位置が何度も鳴る）。

use super::position::Location;
use super::Analysis;
use crate::compiler::commands::{self, NameKind};
use crate::{EventKind, Song, Span};

/// 定義を持つものの種類。
///
/// 種類は今後も増える（`#[non_exhaustive]`）。`match` では残りを受ける腕（`_ =>`）を書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DefKind {
    Macro,
    Envelope,
    Vibrato,
    Detune,
    Arp,
    Duty,
    Wave,
    Wavetable,
    /// `@fm`（FM 音色）。
    Fm,
    Shot,
    /// `@mark`（定義はなく、同じ名前の最初の `@mark` を定義とみなす）。
    Mark,
    /// 曲の中のバス・出口（`%bus=名前` から `#bus`・`#out` の行へ）。
    Bus,
}

impl DefKind {
    /// `@` を除いたコマンドの名前（`env`）か省略記法（`mp`）の種類。`shot` も含む。層（`@layer2` など）は
    /// 定義へ移動の対象にしない（`None`）。
    ///
    /// 色付け（どこまでを 1 つの字句にするか）・定義へ移動（どの定義を探すか）・ホバー（どの説明か）が、
    /// コマンドの表 [`crate::compiler::commands`] からここを通して種類を引く。
    pub(super) fn of_command(cmd: &str) -> Option<DefKind> {
        let c = commands::at_command(cmd).or_else(|| commands::short_command(cmd))?;
        Some(match c.names? {
            NameKind::Envelope => DefKind::Envelope,
            NameKind::Vibrato => DefKind::Vibrato,
            NameKind::Detune => DefKind::Detune,
            NameKind::Arp => DefKind::Arp,
            NameKind::Duty => DefKind::Duty,
            NameKind::Wave => DefKind::Wave,
            NameKind::Wavetable => DefKind::Wavetable,
            NameKind::Fm => DefKind::Fm,
            NameKind::Mark => DefKind::Mark,
            NameKind::Shot => DefKind::Shot,
            NameKind::Layer => return None,
        })
    }

    /// 色付けの字句の文（`$riff`・`@env p`・`mp w`・`!hit,8`・`@shot hit duck` など）から、
    /// 種類と名前。名前のない形（`mpof`・`@vib off`）は `None`。
    pub(super) fn of_token(text: &str) -> Option<(DefKind, &str)> {
        if text.starts_with('$') {
            return Some((DefKind::Macro, macro_name(text)));
        }
        if let Some(name) = text
            .strip_prefix("%bus=")
            .or_else(|| text.strip_prefix("%out="))
        {
            // 番号で送る形（`%bus=3`）は定義がない
            return (!name.starts_with(|c: char| c.is_ascii_digit()))
                .then_some((DefKind::Bus, name));
        }
        if let Some(rest) = text.strip_prefix('!') {
            return Some((DefKind::Shot, rest.split(',').next().unwrap_or("")));
        }
        let (cmd, rest) = split_command(text);
        let kind = DefKind::of_command(cmd)?;
        let name = rest.split_whitespace().next()?;
        (name != "off").then_some((kind, name))
    }

    /// ホバーの説明のキー（`locales/language-*.ftl`）。
    pub(super) fn hover_key(self) -> &'static str {
        match self {
            DefKind::Macro => "hover-macro",
            DefKind::Envelope => "hover-env",
            DefKind::Vibrato => "hover-vib",
            DefKind::Detune => "hover-detune",
            DefKind::Arp => "hover-arp",
            DefKind::Duty => "hover-duty",
            DefKind::Wave => "hover-wave",
            DefKind::Wavetable => "hover-wavetable",
            DefKind::Fm => "hover-fm",
            DefKind::Shot => "hover-shot",
            DefKind::Mark => "hover-mark",
            DefKind::Bus => "hover-directive-bus",
        }
    }
}

/// 字句の文を、コマンドの名前（`@` を除いた小文字の並び）と残りに分ける。
/// `@env p` → (`env`, ` p`)、`mpof` → (`mpof`, ``)。
pub(super) fn split_command(text: &str) -> (&str, &str) {
    let t = text.strip_prefix('@').unwrap_or(text);
    t.split_at(t.find(|c: char| !c.is_ascii_lowercase()).unwrap_or(t.len()))
}

/// `$名前`・`${名前}` の名前。
pub(super) fn macro_name(text: &str) -> &str {
    let name = text.strip_prefix('$').unwrap_or(text);
    name.strip_prefix('{')
        .and_then(|n| n.strip_suffix('}'))
        .unwrap_or(name)
}

/// 定義へ移動の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Definition {
    /// 定義の位置（本文か、`#include` で読み込んだもの）。読み込んだものの名前は
    /// [`Analysis::source_name`] で引く。
    Source { kind: DefKind, location: Location },
    /// `#include "パス"` の読み込む先（書いたパスのまま）。
    Include { path: String },
}

impl Definition {
    /// 定義の位置（`Include` では `None`）。
    pub fn location(&self) -> Option<&Location> {
        match self {
            Definition::Source { location, .. } => Some(location),
            Definition::Include { .. } => None,
        }
    }
}

/// `byte` にあるものの定義。
pub(super) fn definition_at(a: &Analysis, byte: usize) -> Option<Definition> {
    // `#include "…"` の行
    let (line, _) = a.index.line_col(&a.source, byte);
    let text = a.line_text(line);
    if let Some(rest) = text.trim_start().strip_prefix("#include") {
        let rest = rest.trim_start().strip_prefix('"')?;
        let path = &rest[..rest.find('"')?];
        return Some(Definition::Include {
            path: path.to_string(),
        });
    }
    let token = a.token_at(byte)?;
    let (kind, name) = DefKind::of_token(&a.source[token.bytes.clone()])?;
    let ast = &a.ast;
    let span = match kind {
        // 引数つきマクロの本文では、同じ名前のマクロより仮引数が優先
        DefKind::Macro => ast
            .macro_param(token.span.line, name)
            .map(|p| p.span)
            .or_else(|| ast.macros.iter().find(|d| d.name == name).map(|d| d.span)),
        DefKind::Envelope => ast
            .envelopes
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.span),
        DefKind::Vibrato => ast.vibratos.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Detune => ast.detunes.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Arp => ast.arps.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Duty => ast.duties.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Wave => ast.waves.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Wavetable => ast
            .wavetable_defs
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.span),
        DefKind::Fm => ast.fm_defs.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Shot => ast.shots.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Bus => ast.buses.iter().find(|d| d.name == name).map(|d| d.span),
        DefKind::Mark => a.tokens.iter().find_map(|t| {
            let s = &a.source[t.bytes.clone()];
            (DefKind::of_token(s) == Some((DefKind::Mark, name))).then_some(t.span)
        }),
    }?;
    Some(Definition::Source {
        kind,
        location: a.location(span),
    })
}

/// 曲の中の 1 つの音：どのトラックで、いつからいつまで鳴るか、ソースのどこが生んだか。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteTime {
    /// トラックの番号（[`crate::Song::tracks`] の添字）。
    pub track: u8,
    /// トラック名（`A` など）。
    pub track_name: String,
    /// 鳴り始める tick（[`crate::PPQ`] の単位）。
    pub tick: u64,
    /// 離す tick（次の音・休符の始まり、和音のつなぎ、なければ曲の終わり）。
    pub end: u64,
    /// 生んだソースの位置。
    pub span: Span,
}

/// 曲の音を鳴らすイベントを、トラックごとに離す位置まで求めて並べる（tick の順）。
pub(super) fn note_times(song: &Song) -> Vec<NoteTime> {
    let mut out: Vec<NoteTime> = Vec::new();
    // トラックごとの、まだ離していない音（out の添字）
    let mut open: Vec<Vec<usize>> = vec![Vec::new(); song.tracks.len()];
    for e in &song.events {
        let t = e.track as usize;
        if t >= open.len() {
            open.resize(t + 1, Vec::new());
        }
        let starts = matches!(e.kind, EventKind::NoteOn { .. } | EventKind::Chord { .. });
        let stops = starts || matches!(e.kind, EventKind::NoteOff);
        if stops {
            for i in open[t].drain(..) {
                out[i].end = e.tick;
            }
        }
        if starts {
            open[t].push(out.len());
            out.push(NoteTime {
                track: e.track,
                track_name: song.tracks.get(t).cloned().unwrap_or_default(),
                tick: e.tick,
                end: song.length_ticks.max(e.tick),
                span: e.span,
            });
        }
    }
    out
}

/// `span` が `(line, col)` を含むか（同じテキストの中の位置として。`source` は呼ぶ側で見る）。
pub(super) fn span_contains(span: Span, line: u32, col: u32) -> bool {
    span.line == line && col >= span.col && col < span.col + span.len.max(1)
}
