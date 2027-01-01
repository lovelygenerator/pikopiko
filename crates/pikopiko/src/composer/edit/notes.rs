//! 音符 1 つの書き換え（ピアノロールなどのエディタ向け）。
//!
//! **何のためか**：ピアノロールで音符を置く・消す・伸ばすたびに、トラックの行を丸ごと書き直すと、繰り返し・マクロ・
//! タイ・音符の間の音量や音色の指定が展開されて消える。ここでは書いたテキストのうち、その音符（か休符）の部分だけを
//! 書き換える。音色の書き換え（[`super::set_timbre_params`]）と同じく「新しいテキストを返す」形にし、エディタはそれを
//! 1 回の書き換えとして入れる（元に戻せる）。
//!
//! **約束**：
//! - **後ろをずらさない**。消した音符は同じ長さの休符にする。伸ばすときは後ろの休符を縮め、縮めるときは後ろに休符を足す。
//!   置くときは、その時刻を含む休符を割る。どの操作も、ほかの音符の鳴り始めの tick と高さを変えない
//!   （書き換えた後に翻訳し直して確かめ、変わるなら [`NoteEditError::Unresolved`] で断る）。
//! - **繰り返し・マクロ・読み込んだファイルの中は書き換えない**（その中の音符は 1 か所を直すと全部の回に効くため）。
//!   理由を [`NoteEditError`] で返し、展開して全体を書き直すかは使う側が選ぶ。`&` でつないだ音符・`^` で伸ばした音符の
//!   長さも、つなぎの意味が変わるので書き換えない。
//! - 位置は [`Span`]（[`notes`] の [`NoteInfo::span`]、言語サービスの `NoteTime::span` と同じ）、時刻と長さは内部の tick
//!   （[`crate::PPQ`] の単位。全音符 = [`crate::WHOLE_TICKS`]）、高さは MIDI と同じ番号（60 = o4 の c）。
//! - 長さは `4`・`8.` のような音長で書けるならそれで、書けなければ表記上の tick（`%120`）で書く。どちらでも書けない
//!   長さ（[`crate::NOTATION_SCALE`] で割り切れない tick）は [`NoteEditError::BadLength`]。

use super::walk::Walker;
use super::{apply, note_text, Edit, LineIndex};
use crate::compiler::ast::Node;
use crate::{CompileOptions, Diagnostic, Dialect, EventKind, Span, NOTATION_SCALE, WHOLE_TICKS};

/// An editable view of one note of a song (see [`notes`]).
///
/// 曲の音符 1 つ（[`notes`] が返す）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct NoteInfo {
    /// トラックの番号（[`crate::Song::tracks`] の添字）。
    pub track: u8,
    /// トラック名（`A` など）。
    pub track_name: String,
    /// 鳴り始める tick（[`crate::PPQ`] の単位）。
    pub tick: u64,
    /// 鳴っている長さ（tick）。離すまで（`q` で縮めた後の長さ。次の音で離すならそこまで）。
    pub ticks: u64,
    /// 高さ（MIDI と同じ番号。移調 `k` の後の音）。
    pub key: u8,
    /// 生んだソースの位置。
    pub span: Span,
    /// [`set_note_length`]・[`delete_note`] で書き換えられるか（トラックの行に直接書いた、本文の音符）。
    /// 繰り返し・マクロ・読み込んだファイルの中の音符は `false`。
    pub editable: bool,
}

/// Why a note edit was refused.
///
/// 音符の書き換えを断った理由。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum NoteEditError {
    /// 元のテキストか書き換えた結果に誤りがある（誤りの診断）。
    Invalid(Vec<Diagnostic>),
    /// その位置に音符がない（トラック名がないときも）。
    NotFound,
    /// 音符が繰り返し `[ ]` の中にある（1 か所を直すと全部の回に効く）。
    InLoop,
    /// 音符がマクロの定義の中にある（呼ぶ全部の場所に効く）。
    InMacro,
    /// 音符が `#include` で読み込んだファイルの中にある。
    Included,
    /// 音符が和音・ポルタメント・ロールの一部（1 音だけを書き換えられない）。
    Grouped,
    /// 音符が `&` でつながっている、か `^` で伸ばしてある（長さの書き換えでつなぎの意味が変わる）。
    Tied,
    /// 置く・伸ばす場所に、足りる長さの休符がない（後ろをずらさないため、休符の分だけ使える）。
    NoRest,
    /// 長さが 0、か音長でも表記上の tick でも書けない。
    BadLength,
    /// 高さが書ける範囲（オクターブ 0〜9）の外。
    OutOfRange,
    /// 時刻を書いたテキストの位置に結び付けられない、か書き換えるとほかの音符の時刻が変わる
    /// （スウィング・移調などで書いた位置と鳴る位置がずれるとき）。
    Unresolved,
}

impl crate::text::Localized for NoteEditError {
    fn text_key(&self) -> &'static str {
        match self {
            NoteEditError::Invalid(_) => "err-note-edit-invalid",
            NoteEditError::NotFound => "err-note-edit-not-found",
            NoteEditError::InLoop => "err-note-edit-in-loop",
            NoteEditError::InMacro => "err-note-edit-in-macro",
            NoteEditError::Included => "err-note-edit-included",
            NoteEditError::Grouped => "err-note-edit-grouped",
            NoteEditError::Tied => "err-note-edit-tied",
            NoteEditError::NoRest => "err-note-edit-no-rest",
            NoteEditError::BadLength => "err-note-edit-bad-length",
            NoteEditError::OutOfRange => "err-note-edit-out-of-range",
            NoteEditError::Unresolved => "err-note-edit-unresolved",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        if let NoteEditError::Invalid(d) = self {
            f("count", crate::text::TextArg::Int(d.len() as i64));
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl core::fmt::Display for NoteEditError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for NoteEditError {}

/// Lists the notes of a song with their tick, length, key and source position, for piano-roll editors.
///
/// 曲の音符の一覧（tick の順）。和音は含めない（[`EventKind::NoteOn`] の音だけ）。元のテキストに誤りがあれば空。
/// `serde` 機能で JSON にできる。
pub fn notes(src: &str, opts: &CompileOptions<'_>) -> Vec<NoteInfo> {
    let (song, _) = crate::compile_with(src, opts);
    let Some(song) = song else {
        return Vec::new();
    };
    let (ast, _) = crate::parse_with_options(src, opts);
    let mut out: Vec<NoteInfo> = Vec::new();
    let mut open: Vec<Option<usize>> = vec![None; song.tracks.len()];
    for e in &song.events {
        let t = e.track as usize;
        if t >= open.len() {
            open.resize(t + 1, None);
        }
        let starts = matches!(
            e.kind,
            EventKind::NoteOn { .. } | EventKind::Chord { .. } | EventKind::Portamento { .. }
        );
        if starts || matches!(e.kind, EventKind::NoteOff) {
            if let Some(i) = open[t].take() {
                out[i].ticks = e.tick - out[i].tick;
            }
        }
        if let EventKind::NoteOn { key, .. } = e.kind {
            open[t] = Some(out.len());
            let track_name = song.tracks.get(t).cloned().unwrap_or_default();
            let editable = find_note(&ast, &track_name, e.span).is_ok();
            out.push(NoteInfo {
                track: e.track,
                track_name,
                tick: e.tick,
                ticks: song.length_ticks.saturating_sub(e.tick),
                key,
                span: e.span,
                editable,
            });
        }
    }
    out
}

/// Changes the written length of one note to `ticks`, without moving the notes after it.
///
/// 音符 `note`（[`NoteInfo::span`]）の長さを `ticks`（内部の tick）にしたテキストを返す。後ろはずらさない：
/// 縮めた分は直後に休符を足し、伸ばした分は直後の休符（続けて書いた休符）から取る（足りなければ [`NoteEditError::NoRest`]）。
pub fn set_note_length(
    src: &str,
    note: Span,
    ticks: u64,
    opts: &CompileOptions<'_>,
) -> Result<String, NoteEditError> {
    let ctx = Ctx::new(src, opts)?;
    let (track, i) = ctx.locate(note)?;
    let nodes = &ctx.ast.tracks[track].nodes;
    if matches!(
        nodes.get(i + 1),
        Some(Node::Tie { .. } | Node::Extend { .. })
    ) || (i > 0 && matches!(nodes[i - 1], Node::Tie { .. }))
    {
        return Err(NoteEditError::Tied);
    }
    let times = ctx.walk(track)?;
    let (_, old) = times[i].ok_or(NoteEditError::Unresolved)?;
    let len = length_text(ticks).ok_or(NoteEditError::BadLength)?;
    let r = ctx.index.range(note);
    let pitch_end = r.start + pitch_chars(&ctx.index.chars[r.clone()]);
    let mut edits = vec![Edit {
        at: pitch_end..r.end,
        text: len,
    }];
    if ticks < old {
        let rest = length_text(old - ticks).ok_or(NoteEditError::BadLength)?;
        edits[0].text.push_str(&format!(" r{rest}"));
    } else if ticks > old {
        // 直後に続けて書いた休符から、伸ばした分を取る
        let mut need = ticks - old;
        let mut k = i + 1;
        while need > 0 {
            let Some(Node::Rest { span, .. }) = nodes.get(k) else {
                return Err(NoteEditError::NoRest);
            };
            if matches!(nodes.get(k + 1), Some(Node::Extend { .. })) {
                return Err(NoteEditError::NoRest);
            }
            let (_, rest) = times[k].ok_or(NoteEditError::Unresolved)?;
            let take = rest.min(need);
            need -= take;
            let mut rr = ctx.index.range(*span);
            let text = if take == rest {
                // 休符を消すときは、前の空白も 1 つ消して空白が重ならないようにする
                if rr.start > 0 && ctx.index.chars[rr.start - 1] == ' ' {
                    rr.start -= 1;
                }
                String::new()
            } else {
                format!(
                    "r{}",
                    length_text(rest - take).ok_or(NoteEditError::BadLength)?
                )
            };
            edits.push(Edit { at: rr, text });
            k += 1;
        }
    }
    ctx.finish(edits, Expect::Same)
}

/// Changes the pitch of one note to `key`, keeping its length and the notes around it.
///
/// 音符 `note`（[`NoteInfo::span`]）の高さを `key`（MIDI と同じ番号、移調 `k` の後の音）にしたテキストを返す。
/// 長さ・時刻・ほかの音符は変えない（ピアノロールで音符を上下に動かす操作）。音名と臨時記号の部分だけを書き換え、
/// オクターブが変わるときは音符の前に `>`・`<`・`o` を足し、後ろの音に影響しないよう音符（`^` で伸ばした分も含む）の
/// 後ろで戻す。移調 `k` は書く高さから引く。`&` でつないだ音符は [`NoteEditError::Tied`]（つないだ相手と高さが
/// 食い違うため）。
pub fn set_note_pitch(
    src: &str,
    note: Span,
    key: u8,
    opts: &CompileOptions<'_>,
) -> Result<String, NoteEditError> {
    let ctx = Ctx::new(src, opts)?;
    let (track, i) = ctx.locate(note)?;
    let nodes = &ctx.ast.tracks[track].nodes;
    if matches!(nodes.get(i + 1), Some(Node::Tie { .. }))
        || (i > 0 && matches!(nodes[i - 1], Node::Tie { .. }))
    {
        return Err(NoteEditError::Tied);
    }
    let old = ctx.note_at(note).ok_or(NoteEditError::NotFound)?;
    if old.2 == key {
        return Ok(src.to_string());
    }
    let r = ctx.index.range(note);
    let pitch_end = r.start + pitch_chars(&ctx.index.chars[r.clone()]);
    // 移調 `k` を引いた、書く高さ
    let written = i32::from(key) - ctx.transpose_at(track, i);
    let written = u8::try_from(written).map_err(|_| NoteEditError::OutOfRange)?;
    let octave = super::octave_at(src, r.start, opts).unwrap_or(4);
    let (text, after) =
        note_text(written, None, octave, &ctx.dialect).ok_or(NoteEditError::OutOfRange)?;
    let mut edits = vec![Edit {
        at: r.start..pitch_end,
        text,
    }];
    // オクターブを戻す（`^` で伸ばした分の後ろで）
    let back = match i32::from(after) - i32::from(octave) {
        0 => None,
        1 => Some(super::octave_chars(&ctx.dialect).1.to_string()),
        -1 => Some(super::octave_chars(&ctx.dialect).0.to_string()),
        _ => Some(format!(" o{octave}")),
    };
    if let Some(back) = back {
        let mut end = r.end;
        let mut k = i + 1;
        while let Some(Node::Extend { span, .. }) = nodes.get(k) {
            end = ctx.index.range(*span).end;
            k += 1;
        }
        edits.push(Edit {
            at: end..end,
            text: back,
        });
    }
    ctx.finish(
        edits,
        Expect::Changed {
            from: old,
            to: (old.0, old.1, key),
        },
    )
}

/// Replaces one note with a rest of the same length (the notes after it do not move).
///
/// 音符 `note`（[`NoteInfo::span`]）を同じ長さの休符にしたテキストを返す（後ろはずらさない）。
/// `&` でつないだ音符は [`NoteEditError::Tied`]（`^` で伸ばした音符は、休符も `^` で伸ばせるので消せる）。
pub fn delete_note(
    src: &str,
    note: Span,
    opts: &CompileOptions<'_>,
) -> Result<String, NoteEditError> {
    let ctx = Ctx::new(src, opts)?;
    let (track, i) = ctx.locate(note)?;
    let nodes = &ctx.ast.tracks[track].nodes;
    if matches!(nodes.get(i + 1), Some(Node::Tie { .. }))
        || (i > 0 && matches!(nodes[i - 1], Node::Tie { .. }))
    {
        return Err(NoteEditError::Tied);
    }
    let r = ctx.index.range(note);
    let pitch_end = r.start + pitch_chars(&ctx.index.chars[r.clone()]);
    let target = ctx.note_at(note).ok_or(NoteEditError::NotFound)?;
    ctx.finish(
        vec![Edit {
            at: r.start..pitch_end,
            text: "r".to_string(),
        }],
        Expect::Removed(target),
    )
}

/// Places a note in track `track` at `tick`, splitting the rest written there (the notes after it do not move).
///
/// トラック `track`（`A` など）の `tick` に、高さ `key`・長さ `ticks` の音符を置いたテキストを返す。その時刻から
/// `ticks` の間を含む休符（トラックの行に直接書いたもの）を割って入れる（後ろはずらさない）。休符がなければ
/// [`NoteEditError::NoRest`]。オクターブは置く位置の前後で変わらないよう、必要なら `>`・`<`・`o` で戻す。
pub fn insert_note(
    src: &str,
    track: &str,
    tick: u64,
    key: u8,
    ticks: u64,
    opts: &CompileOptions<'_>,
) -> Result<String, NoteEditError> {
    let ctx = Ctx::new(src, opts)?;
    let t = ctx
        .ast
        .tracks
        .iter()
        .position(|x| x.name == track)
        .ok_or(NoteEditError::NotFound)?;
    if ctx.ast.tracks[t].span.source != 0 {
        return Err(NoteEditError::Included);
    }
    let len = length_text(ticks).ok_or(NoteEditError::BadLength)?;
    let times = ctx.walk(t)?;
    let nodes = &ctx.ast.tracks[t].nodes;
    let (k, span, start, rest) = nodes
        .iter()
        .enumerate()
        .find_map(|(k, n)| match (n, times[k]) {
            (Node::Rest { span, .. }, Some((s, l)))
                if span.source == 0
                    && s <= tick
                    && tick + ticks <= s + l
                    && !matches!(nodes.get(k + 1), Some(Node::Extend { .. })) =>
            {
                Some((k, *span, s, l))
            }
            _ => None,
        })
        .ok_or(NoteEditError::NoRest)?;
    let r = ctx.index.range(span);
    // 移調 `k` を引いた、書く高さ
    let written = i32::from(key) - ctx.transpose_at(t, k);
    let written = u8::try_from(written).map_err(|_| NoteEditError::OutOfRange)?;
    let octave = super::octave_at(src, r.start, opts).unwrap_or(4);
    let (mut text, after) =
        note_text(written, None, octave, &ctx.dialect).ok_or(NoteEditError::OutOfRange)?;
    text.push_str(&len);
    // オクターブを戻す
    match i32::from(after) - i32::from(octave) {
        0 => {}
        1 => text.push(super::octave_chars(&ctx.dialect).1),
        -1 => text.push(super::octave_chars(&ctx.dialect).0),
        _ => text.push_str(&format!(" o{octave}")),
    }
    let mut parts = Vec::new();
    if tick > start {
        parts.push(format!(
            "r{}",
            length_text(tick - start).ok_or(NoteEditError::BadLength)?
        ));
    }
    parts.push(text);
    let tail = start + rest - tick - ticks;
    if tail > 0 {
        parts.push(format!(
            "r{}",
            length_text(tail).ok_or(NoteEditError::BadLength)?
        ));
    }
    let added = (t as u8, tick, key);
    ctx.finish(
        vec![Edit {
            at: r,
            text: parts.join(" "),
        }],
        Expect::Added(added),
    )
}

/// 内部の tick `t` を音長の文字（`4`・`8.`）にする。書けなければ表記上の tick（`%120`）、それも無理なら `None`。
fn length_text(t: u64) -> Option<String> {
    if t == 0 {
        return None;
    }
    for dots in 0..=2u8 {
        for v in 1..=128u32 {
            if WHOLE_TICKS % v != 0 {
                continue;
            }
            let base = WHOLE_TICKS / v;
            if !crate::compiler::parser::dots_ok(base, dots) {
                continue;
            }
            let mut x = u64::from(base);
            for d in 1..=dots {
                x += u64::from(base >> d);
            }
            if x == t {
                return Some(format!("{v}{}", ".".repeat(usize::from(dots))));
            }
        }
    }
    let scale = u64::from(NOTATION_SCALE);
    (t % scale == 0).then(|| format!("%{}", t / scale))
}

/// 音符の文字のうち、音名と臨時記号の文字数（後ろは音長）。
fn pitch_chars(text: &[char]) -> usize {
    let mut n = usize::from(!text.is_empty());
    while n < text.len() && matches!(text[n], '+' | '-' | '#') {
        n += 1;
    }
    n
}

/// 音符 `span` を、トラックの行に直接書いた音符の中から探す（トラックの番号と、ノードの添字）。
/// なければ、どこにあるかで理由を返す。
fn find_note(ast: &crate::Ast, track: &str, span: Span) -> Result<(usize, usize), NoteEditError> {
    if span.source != 0 {
        return Err(NoteEditError::Included);
    }
    for (t, tr) in ast.tracks.iter().enumerate() {
        if !track.is_empty() && tr.name != track {
            continue;
        }
        for (i, n) in tr.nodes.iter().enumerate() {
            if let Node::Note { span: s, .. } = n {
                if *s == span {
                    return Ok((t, i));
                }
            }
        }
        if contains(&tr.nodes, span, false) {
            return Err(where_nested(&tr.nodes, span));
        }
    }
    let bodies = ast.macros.iter().map(|m| &m.nodes);
    let calls = ast.expansions.iter().map(|e| &e.nodes);
    if bodies.chain(calls).any(|nodes| contains(nodes, span, true)) {
        return Err(NoteEditError::InMacro);
    }
    Err(NoteEditError::NotFound)
}

/// `nodes`（入れ子も）に `span` の音符があるか。`top` なら直下の音符も数える。
fn contains(nodes: &[Node], span: Span, top: bool) -> bool {
    nodes.iter().any(|n| match n {
        Node::Note { span: s, .. } => top && *s == span,
        Node::Loop { body, .. } => contains(body, span, true),
        Node::Roll { note, span: s, .. } | Node::Ornament { note, span: s, .. } => {
            *s == span || contains(core::slice::from_ref(note.as_ref()), span, true)
        }
        Node::Chord { span: s, notes, .. } => *s == span || notes.iter().any(|c| c.span == span),
        Node::Portamento { span: s, .. } => *s == span,
        _ => false,
    })
}

/// 入れ子の音符がどこにあるか（繰り返しの中か、和音などの一部か）。
fn where_nested(nodes: &[Node], span: Span) -> NoteEditError {
    for n in nodes {
        match n {
            Node::Loop { body, .. } if contains(body, span, true) => return NoteEditError::InLoop,
            Node::Roll { .. }
            | Node::Ornament { .. }
            | Node::Chord { .. }
            | Node::Portamento { .. }
                if contains(core::slice::from_ref(n), span, false) =>
            {
                return NoteEditError::Grouped
            }
            _ => {}
        }
    }
    NoteEditError::NotFound
}

/// 書き換えた後に確かめること（ほかの音符の鳴り始めと高さが変わらないこと）。
enum Expect {
    /// 音符の並びが同じ（長さだけ変える）。
    Same,
    /// この音（トラック・tick・高さ）だけがなくなる。
    Removed((u8, u64, u8)),
    /// この音だけが増える。
    Added((u8, u64, u8)),
    /// この音（`from`）だけが、別の高さ（`to`）になる。
    Changed {
        from: (u8, u64, u8),
        to: (u8, u64, u8),
    },
}

struct Ctx<'a> {
    opts: &'a CompileOptions<'a>,
    ast: crate::Ast,
    index: LineIndex,
    dialect: Dialect,
    /// 元の曲の音符（トラック・tick・高さ・位置）。
    before: Vec<(u8, u64, u8, Span)>,
}

impl<'a> Ctx<'a> {
    fn new(src: &str, opts: &'a CompileOptions<'a>) -> Result<Self, NoteEditError> {
        let (song, diags) = crate::compile_with(src, opts);
        let Some(song) = song else {
            return Err(NoteEditError::Invalid(
                diags.into_iter().filter(|d| d.is_error()).collect(),
            ));
        };
        let (ast, _) = crate::parse_with_options(src, opts);
        let dialect = Dialect::builtin(&ast.dialect).unwrap_or(opts.dialect);
        Ok(Ctx {
            opts,
            ast,
            index: LineIndex::new(src),
            dialect,
            before: note_ons(&song),
        })
    }

    fn locate(&self, note: Span) -> Result<(usize, usize), NoteEditError> {
        find_note(&self.ast, "", note)
    }

    fn note_at(&self, span: Span) -> Option<(u8, u64, u8)> {
        self.before
            .iter()
            .find(|n| n.3 == span)
            .map(|&(t, tick, key, _)| (t, tick, key))
    }

    /// トラック `t` の行に直接書いたノードごとの、始まりの tick と長さ（時間を進めないノードは `None`）。
    /// 繰り返し・マクロは中身の長さを数える。数えられないもの（深すぎるマクロ）があれば、それより後ろは `None`。
    fn walk(&self, t: usize) -> Result<Vec<Option<(u64, u64)>>, NoteEditError> {
        let mut w = Walker::new(&self.ast);
        Ok(self.ast.tracks[t]
            .nodes
            .iter()
            .map(|n| {
                let start = w.tick;
                w.node(n);
                (w.known && w.tick > start).then(|| (start, w.tick - start))
            })
            .collect())
    }

    /// トラック `t` のノード `k` の位置での移調 `k`（行に直接書いた・呼んだマクロ・繰り返しの中を順にたどる）。
    fn transpose_at(&self, t: usize, k: usize) -> i32 {
        let mut w = Walker::new(&self.ast);
        w.nodes(&self.ast.tracks[t].nodes[..k]);
        w.transpose
    }

    fn finish(&self, edits: Vec<Edit>, expect: Expect) -> Result<String, NoteEditError> {
        let text = apply(&self.index.chars, edits);
        let (song, diags) = crate::compile_with(&text, self.opts);
        let Some(song) = song else {
            return Err(NoteEditError::Invalid(
                diags.into_iter().filter(|d| d.is_error()).collect(),
            ));
        };
        let mut want: Vec<(u8, u64, u8)> = self.before.iter().map(|n| (n.0, n.1, n.2)).collect();
        match expect {
            Expect::Same => {}
            Expect::Removed(n) => {
                let i = want
                    .iter()
                    .position(|w| *w == n)
                    .ok_or(NoteEditError::Unresolved)?;
                want.remove(i);
            }
            Expect::Added(n) => want.push(n),
            Expect::Changed { from, to } => {
                let i = want
                    .iter()
                    .position(|w| *w == from)
                    .ok_or(NoteEditError::Unresolved)?;
                want[i] = to;
            }
        }
        let mut got: Vec<(u8, u64, u8)> = note_ons(&song).iter().map(|n| (n.0, n.1, n.2)).collect();
        want.sort_unstable();
        got.sort_unstable();
        if want != got {
            return Err(NoteEditError::Unresolved);
        }
        Ok(text)
    }
}

/// 曲の `NoteOn` の音（トラック・tick・高さ・位置）。
fn note_ons(song: &crate::Song) -> Vec<(u8, u64, u8, Span)> {
    song.events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::NoteOn { key, .. } => Some((e.track, e.tick, key, e.span)),
            _ => None,
        })
        .collect()
}
