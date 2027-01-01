//! MMLのテキストを書き換える補助（作曲支援）。
//!
//! MMLのテキストが正本なので、移調などの操作は「新しいテキストを返す」形にする。
//! 位置は文字（Unicodeスカラー値）単位の通し番号で受け取る。エディタの選択範囲をそのまま渡せる。
//!
//! 音色を手で直す口（音色の置き場所の一覧・`%` の書き換え・候補への差し替え）は
//! [`timbres`]・[`set_timbre_params`]・[`replace_timbre`]（説明は [`TimbreTarget`] と下のモジュール）。
//!
//! ピアノロールなどで音符 1 つを書き換える口（音符の一覧・長さを変える・消す・置く）は
//! [`notes`]・[`set_note_length`]・[`delete_note`]・[`insert_note`]（後ろをずらさない。繰り返し・マクロの中は
//! 理由つきで断る。[`NoteEditError`]）。

use core::ops::Range;

use crate::compiler::ast::{ChordNote, Node, Pitch};
use crate::report::info::PC_NAMES;
use crate::{CompileOptions, Diagnostic, Dialect, Span};

mod format;
pub use format::{format, FormatOptions};
mod definitions;
pub use definitions::{insert_definitions, missing_definitions, preset_lines};
mod notes;
pub use notes::{
    delete_note, insert_note, notes, set_note_length, set_note_pitch, NoteEditError, NoteInfo,
};
mod timbre;
mod walk;
pub use timbre::{replace_timbre, set_timbre_params, timbres, Timbre, TimbreTarget};
pub(crate) use walk::until_counts;
use walk::Walker;

/// [`transpose`] の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transposed {
    /// 移調した後のテキスト。
    pub text: String,
    /// 書き換えた音符の数（ポルタメントは 2 つと数える）。
    pub notes: usize,
    /// 範囲の中にあったが移調していないマクロの呼び出し（`$名前`）。
    /// マクロの中身は定義の行にあるので、呼び出しを選んでも中身は変わらない。
    pub skipped_macro_refs: Vec<Span>,
}

/// `src` のうち、文字位置 `range` に収まる音符を `semitones` 半音だけ移調したテキストを返す。
///
/// - 音名は `+` を使う正規形で書き直す（`d-` を 1 上げると `d`、`e` を 1 上げると `f`）。音長はそのまま。
/// - オクターブをまたぐ音は、`>` と `<` で前後を囲む。隣り合う音符が同じだけまたぐときは
///   まとめて囲む（1 オクターブ上げると `cde` は `>cde<`）。範囲の外のオクターブは変わらない。
/// - ポルタメント `{c e}4` は 2 つの音とも移調する。マクロの定義の行を選べば中身も移調する。
///   マクロの呼び出しは移調せず、[`Transposed::skipped_macro_refs`] で知らせる。
/// - `#dialect` があればその方言で読み、`>` `<` の向き（`octave_reversed`）もそれに合わせる。
/// - `&` でつないだ音の間ではオクターブを変えられない（E0210）ので、つないだ音の片方だけが
///   オクターブの境をまたぐ移調は、E0210 の診断を `Err` で返す。
///
/// 元のテキストに誤りがあるときは、その診断を `Err` で返す（移調しない）。
/// 移調した結果が音域の外に出るなど誤りになるときは、移調後のテキストに対する診断を `Err` で返す。
pub fn transpose(
    src: &str,
    range: Range<usize>,
    semitones: i32,
    opts: &CompileOptions<'_>,
) -> Result<Transposed, Vec<Diagnostic>> {
    transpose_in(src, range, None, semitones, opts)
}

/// Transposes every note of the named tracks by `semitones` (macro definitions are left as they are).
///
/// トラック `tracks`（`A` など）の音符をすべて `semitones` 半音だけ移調したテキストを返す（曲全体の移調で、
/// ドラムのトラックを外したいときなど）。書き方の規則は [`transpose`] と同じ。マクロの定義は移調しない
/// （ほかのトラックも呼ぶかもしれないため）。選んだトラックの中のマクロの呼び出しは
/// [`Transposed::skipped_macro_refs`] で知らせる。曲にないトラック名は何もしない。
/// 1 行に複数のトラック名を並べた行（方言の書き方）は、その行のトラックがまとめて変わる。
pub fn transpose_tracks(
    src: &str,
    tracks: &[&str],
    semitones: i32,
    opts: &CompileOptions<'_>,
) -> Result<Transposed, Vec<Diagnostic>> {
    transpose_in(src, 0..usize::MAX, Some(tracks), semitones, opts)
}

/// [`transpose`]・[`transpose_tracks`] の本体。`tracks` が `Some` なら、そのトラックだけをたどる（マクロの定義はたどらない）。
fn transpose_in(
    src: &str,
    range: Range<usize>,
    tracks: Option<&[&str]>,
    semitones: i32,
    opts: &CompileOptions<'_>,
) -> Result<Transposed, Vec<Diagnostic>> {
    let (song, diags) = crate::compile_with(src, opts);
    if song.is_none() {
        return Err(diags.into_iter().filter(|d| d.is_error()).collect());
    }
    let (ast, _) = crate::parse_with(src, &opts.dialect);
    let dialect = Dialect::builtin(&ast.dialect).unwrap_or(opts.dialect);
    let index = LineIndex::new(src);

    let mut edits: Vec<Edit> = Vec::new();
    let mut notes = 0usize;
    let mut skipped = Vec::new();
    let ctx = Ctx {
        src_chars: &index.chars,
        index: &index,
        range: &range,
        semitones,
        dialect: &dialect,
    };
    if tracks.is_none() {
        for m in &ast.macros {
            ctx.walk(&m.nodes, None, &mut edits, &mut notes, &mut skipped);
        }
    }
    for t in &ast.tracks {
        if tracks.is_some_and(|ts| !ts.contains(&t.name.as_str())) {
            continue;
        }
        ctx.walk(&t.nodes, None, &mut edits, &mut notes, &mut skipped);
    }

    if semitones == 0 {
        return Ok(Transposed {
            text: src.to_string(),
            notes,
            skipped_macro_refs: skipped,
        });
    }
    let text = apply(&index.chars, edits);
    {
        let (song, diags) = crate::compile_with(&text, opts);
        if song.is_none() {
            return Err(diags.into_iter().filter(|d| d.is_error()).collect());
        }
    }
    Ok(Transposed {
        text,
        notes,
        skipped_macro_refs: skipped,
    })
}

/// 鍵盤の音（`key`、MIDI と同じ番号。60 = o4 の c）を、今のオクターブ `octave` の位置に書き込むための
/// 文字列と、書いた後のオクターブを返す。`length` は音長（`None` なら既定音長 `l` に任せる）。
///
/// オクターブが 1 つ違うときは `>` か `<`、2 つ以上違うときは `o` を前に付ける。
/// `>` `<` の向きは方言（`octave_reversed`）に合わせる。音域（オクターブ 0〜9）の外なら `None`。
///
/// ```
/// use pikopiko::{composer::edit::note_text, Dialect};
/// assert_eq!(note_text(60, Some(8), 4, &Dialect::PIKOPIKO), Some(("c8".to_string(), 4)));
/// assert_eq!(note_text(73, None, 4, &Dialect::PIKOPIKO), Some((">c+".to_string(), 5)));
/// assert_eq!(note_text(40, Some(4), 4, &Dialect::PIKOPIKO), Some(("o2e4".to_string(), 2)));
/// ```
pub fn note_text(
    key: u8,
    length: Option<u32>,
    octave: u8,
    dialect: &Dialect,
) -> Option<(String, u8)> {
    let k = key as i32;
    let target = k / 12 - 1;
    if !(0..=9).contains(&target) {
        return None;
    }
    let (up, down) = octave_chars(dialect);
    let mut s = String::new();
    match target - octave as i32 {
        0 => {}
        1 => s.push(up),
        -1 => s.push(down),
        _ => s.push_str(&format!("o{}", target)),
    }
    s.push_str(PC_NAMES[(k % 12) as usize]);
    if let Some(l) = length {
        s.push_str(&l.to_string());
    }
    Some((s, target as u8))
}

/// 文字位置 `cursor` に音符を書き込んだとき、その音符に効くオクターブ。
/// エディタのステップ入力などで、[`note_text`] に渡すオクターブを求めるのに使う。
///
/// `cursor` のある行がトラックの行（行頭が `A`〜`Z`）でなければ `None`。同じトラック名の
/// 前の行から順に、`o` `>` `<`、ポルタメントの中の `>` `<`、ループ（回数か行き先の小節の分。最終周は `|` で抜ける）、
/// マクロの呼び出し（中身の変化）をたどる。カーソルがループの中にあれば 1 周目として数える。
/// 誤りのあるテキストでも、エラー回復した構文木からわかる範囲で求める（既定は 4、0〜9 に収める）。
///
/// ```
/// use pikopiko::{composer::edit::octave_at, CompileOptions};
/// let src = "A o5 c > d\nA e ";
/// let opts = CompileOptions::default();
/// assert_eq!(octave_at(src, src.chars().count(), &opts), Some(6));
/// assert_eq!(octave_at(src, 4, &opts), Some(5)); // `o5 ` の後
/// assert_eq!(octave_at("@env p = 15\nA c", 3, &opts), None);
/// ```
pub fn octave_at(src: &str, cursor: usize, opts: &CompileOptions<'_>) -> Option<u8> {
    let index = LineIndex::new(src);
    let line = index.starts.partition_point(|&s| s <= cursor).max(1) - 1;
    let name = *index.chars.get(index.starts[line])?;
    if !name.is_ascii_uppercase() {
        return None;
    }
    let (ast, _) = crate::parse_with(src, &opts.dialect);
    let mut oct = Octave {
        walker: Walker::new(&ast),
        index: &index,
        cursor,
    };
    if let Some(t) = ast.tracks.iter().find(|t| t.name == name.to_string()) {
        oct.until(&t.nodes);
    }
    Some(oct.walker.octave as u8)
}

/// [`octave_at`] のオクターブの追跡。
struct Octave<'a> {
    walker: Walker<'a>,
    index: &'a LineIndex,
    cursor: usize,
}

impl Octave<'_> {
    /// `nodes` をカーソルの手前までたどる。カーソルに着いたら `true`。
    fn until(&mut self, nodes: &[Node]) -> bool {
        for n in nodes {
            let r = self.index.range(crate::compiler::song::node_span(n));
            if r.start >= self.cursor {
                return true;
            }
            if let Node::Loop { body, .. } = n {
                if self.cursor < self.end(n) {
                    // カーソルがループの中：1 周目として、中の手前までたどる
                    return self.until(body);
                }
            }
            self.walker.node(n);
        }
        false
    }

    /// `n` の終わりの文字位置。ループの位置（`span`）は `[` だけなので、中の最後から
    /// 空白とコメントを飛ばして `]` と回数の後ろまで読む。
    fn end(&self, n: &Node) -> usize {
        let r = self.index.range(crate::compiler::song::node_span(n));
        let Node::Loop { body, .. } = n else {
            return r.end;
        };
        let chars = &self.index.chars;
        let mut i = body.last().map_or(r.end, |b| self.end(b)).max(r.end);
        while i < chars.len() {
            match chars[i] {
                c if c.is_whitespace() => i += 1,
                ';' => {
                    while i < chars.len() && chars[i] != '\n' {
                        i += 1;
                    }
                }
                ']' => {
                    i += 1;
                    // 回数 `]4` か、行き先 `]:17`・小節の数 `]:+8`（classic では `#` も `+` と同じ）
                    if chars.get(i) == Some(&':') {
                        i += 1;
                        if matches!(chars.get(i), Some('+' | '#')) {
                            i += 1;
                        }
                    }
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    return i;
                }
                _ => return i,
            }
        }
        i
    }
}

/// 方言での (オクターブを上げる文字, 下げる文字)。
fn octave_chars(dialect: &Dialect) -> (char, char) {
    if dialect.octave_reversed {
        ('<', '>')
    } else {
        ('>', '<')
    }
}

/// 移調した音名と、オクターブの繰り上がり（負なら繰り下がり）。
fn shift_pitch(p: &Pitch, semitones: i32) -> (&'static str, i32) {
    let n = p.semitone() + semitones;
    (PC_NAMES[n.rem_euclid(12) as usize], n.div_euclid(12))
}

/// テキストの置き換え（文字位置の範囲 → 新しい文字列）。
struct Edit {
    at: Range<usize>,
    text: String,
}

/// 行と列から文字位置を引く表。
struct LineIndex {
    chars: Vec<char>,
    starts: Vec<usize>,
}

impl LineIndex {
    fn new(src: &str) -> Self {
        let chars: Vec<char> = src.chars().collect();
        let mut starts = vec![0];
        for (i, c) in chars.iter().enumerate() {
            if *c == '\n' {
                starts.push(i + 1);
            }
        }
        LineIndex { chars, starts }
    }

    /// `span` の文字位置の範囲。
    fn range(&self, span: Span) -> Range<usize> {
        let start = self.starts[(span.line as usize).saturating_sub(1)] + span.col as usize - 1;
        start..start + span.len as usize
    }
}

struct Ctx<'a> {
    src_chars: &'a [char],
    index: &'a LineIndex,
    range: &'a Range<usize>,
    semitones: i32,
    dialect: &'a Dialect,
}

/// まとめて `>` `<` で囲む音符の並び。
struct Group {
    carry: i32,
    line: u32,
    start: usize,
    end: usize,
}

impl Ctx<'_> {
    fn inside(&self, r: &Range<usize>) -> bool {
        self.range.start <= r.start && r.end <= self.range.end
    }

    /// 音符の先頭の、音名と臨時記号の部分（音長は含まない）。
    fn pitch_part(&self, r: &Range<usize>) -> Range<usize> {
        let mut end = r.start + 1;
        let mut j = end;
        while j < r.end {
            match self.src_chars[j] {
                '+' | '-' | '#' => {
                    j += 1;
                    end = j;
                }
                c if c.is_whitespace() => j += 1,
                _ => break,
            }
        }
        r.start..end
    }

    /// `brk` はループの `|` の位置（`nodes` の何番目の手前か）。最終周はそこで抜けるので、
    /// `>` `<` で囲む範囲をそこで切る。
    fn walk(
        &self,
        nodes: &[Node],
        brk: Option<usize>,
        edits: &mut Vec<Edit>,
        notes: &mut usize,
        skipped: &mut Vec<Span>,
    ) {
        let mut group: Option<Group> = None;
        for (i, node) in nodes.iter().enumerate() {
            if brk == Some(i) {
                self.close(group.take(), edits);
            }
            match node {
                Node::Note { pitch, span, .. } => {
                    let r = self.index.range(*span);
                    if !self.inside(&r) {
                        self.close(group.take(), edits);
                        continue;
                    }
                    *notes += 1;
                    let (name, carry) = shift_pitch(pitch, self.semitones);
                    edits.push(Edit {
                        at: self.pitch_part(&r),
                        text: name.to_string(),
                    });
                    self.join(&mut group, carry, span.line, &r, edits);
                }
                // 装飾音 `(e)d4`・`d4:cut`：本音符の繰り上がりは装飾音全体を `>` `<` で囲んで表す
                // （`)` と本音符の間には何も書けないため）。前打音の高さは囲んだ後のオクターブから書き直す
                Node::Ornament {
                    note, graces, span, ..
                } => {
                    let r = self.index.range(*span);
                    let Node::Note {
                        pitch, span: nspan, ..
                    } = note.as_ref()
                    else {
                        continue;
                    };
                    if !self.inside(&r) {
                        self.close(group.take(), edits);
                        continue;
                    }
                    *notes += 1 + graces.len();
                    let (name, carry) = shift_pitch(pitch, self.semitones);
                    if !graces.is_empty() {
                        edits.push(self.graces(&r, graces, carry));
                    }
                    edits.push(Edit {
                        at: self.pitch_part(&self.index.range(*nspan)),
                        text: name.to_string(),
                    });
                    self.join(&mut group, carry, span.line, &r, edits);
                }
                // 音の高さに関わらないものは、まとめて囲む範囲を切らない
                // `^` と `&` は直前の音符にくっつくので、囲みの終わりをその後ろへ延ばす
                Node::Extend { span, .. } | Node::Tie { span } => {
                    if let Some(g) = &mut group {
                        g.end = self.index.range(*span).end;
                    }
                }
                Node::Rest { .. }
                | Node::DefaultLength { .. }
                | Node::Tempo { .. }
                | Node::Volume { .. }
                | Node::VolumeRel { .. }
                | Node::Transpose { .. }
                | Node::Gate { .. }
                | Node::GateCut { .. }
                | Node::Mark { .. }
                | Node::Swing { .. }
                | Node::BarCheck { .. }
                | Node::Shot { .. }
                | Node::GraceLength { .. }
                | Node::Tone { .. }
                | Node::Param { .. }
                | Node::Envelope { .. }
                | Node::Vibrato { .. }
                | Node::Detune { .. }
                | Node::Arp { .. }
                | Node::Duty { .. }
                | Node::Wave { .. }
                | Node::Fm { .. }
                | Node::Wavetable { .. }
                | Node::Layer { .. } => {}
                Node::Loop { body, break_at, .. } => {
                    self.close(group.take(), edits);
                    self.walk(body, *break_at, edits, notes, skipped);
                }
                // ロール `e1:32` は中の音符・和音だけを動かす（`:32,15` はそのまま）
                Node::Roll { note, .. } => {
                    self.close(group.take(), edits);
                    self.walk(
                        std::slice::from_ref(note.as_ref()),
                        None,
                        edits,
                        notes,
                        skipped,
                    );
                }
                // 引数つきマクロは、渡した音も中身も書き換えずに知らせる（同じ中身を別の引数でも使うため）
                Node::MacroRef { span, .. } | Node::MacroCall { span, .. } => {
                    self.close(group.take(), edits);
                    if self.inside(&self.index.range(*span)) {
                        skipped.push(*span);
                    }
                }
                Node::Portamento {
                    from,
                    to,
                    shift,
                    span,
                    ..
                } => {
                    self.close(group.take(), edits);
                    let r = self.index.range(*span);
                    if self.inside(&r) {
                        *notes += 2;
                        edits.extend(self.portamento(&r, from, to, *shift));
                    }
                }
                Node::Chord {
                    notes: chord, span, ..
                } => {
                    self.close(group.take(), edits);
                    let r = self.index.range(*span);
                    if self.inside(&r) {
                        *notes += chord.len();
                        edits.push(self.chord(&r, chord));
                    }
                }
                Node::Octave { .. }
                | Node::OctaveUp { .. }
                | Node::OctaveDown { .. }
                | Node::LoopPoint { .. }
                | Node::Error { .. } => self.close(group.take(), edits),
            }
        }
        self.close(group, edits);
    }

    /// 音符を囲む範囲 `g` を終え、繰り上がりがあれば前後に `>` `<` を足す。
    fn close(&self, g: Option<Group>, edits: &mut Vec<Edit>) {
        let Some(g) = g.filter(|g| g.carry != 0) else {
            return;
        };
        edits.push(Edit {
            at: g.start..g.start,
            text: self.octaves(g.carry),
        });
        edits.push(Edit {
            at: g.end..g.end,
            text: self.octaves(-g.carry),
        });
    }

    /// 繰り上がりが `carry` の音（範囲 `r`、行 `line`）を、同じ行・同じ繰り上がりなら今の囲みに入れ、
    /// 違えば今の囲みを終えて新しく始める。
    fn join(
        &self,
        group: &mut Option<Group>,
        carry: i32,
        line: u32,
        r: &Range<usize>,
        edits: &mut Vec<Edit>,
    ) {
        match group {
            Some(g) if g.carry == carry && g.line == line => g.end = r.end,
            _ => {
                self.close(group.take(), edits);
                *group = Some(Group {
                    carry,
                    line,
                    start: r.start,
                    end: r.end,
                });
            }
        }
    }

    /// オクターブを `n` だけ動かす文字（正なら上げる文字、負なら下げる文字を `|n|` 個。方言に合わせる）。
    fn octaves(&self, n: i32) -> String {
        let (up, down) = octave_chars(self.dialect);
        let c = if n > 0 { up } else { down };
        c.to_string().repeat(n.unsigned_abs() as usize)
    }

    /// 和音・前打音の中の音の並びを、移調した音名と `>` `<` で書く。`base` は並びの前のオクターブの、
    /// 元の曲からのずれ（外を `>` `<` で囲む数）で、中の高さはそれを打ち消して書く。
    fn note_list(&self, notes: &[ChordNote], base: i32) -> String {
        let mut text = String::new();
        let mut cur = 0i32;
        for (i, n) in notes.iter().enumerate() {
            let (name, carry) = shift_pitch(&n.pitch, self.semitones);
            let want = i32::from(n.octave) + carry - base;
            if i > 0 {
                text.push(' ');
            }
            text.push_str(&self.octaves(want - cur));
            text.push_str(name);
            cur = want;
        }
        text
    }

    /// `'c e g'len` の中を書き直す。和音の中の `>` `<` は和音の後に残らないので、繰り上がりは
    /// すべて和音の中の `>` `<` で表し、和音の外は変えない（音長もそのまま）。
    fn chord(&self, r: &Range<usize>, chord: &[ChordNote]) -> Edit {
        // 閉じる `'` の位置（音長の手前）
        let close = (r.start + 1..r.end)
            .rev()
            .find(|&i| self.src_chars[i] == '\'')
            .unwrap_or(r.end);
        Edit {
            at: r.start..close,
            text: format!("'{}", self.note_list(chord, 0)),
        }
    }

    /// 前打音 `(e >c)` の中を書き直す。`carry` は本音符の繰り上がり（装飾音全体を囲む `>` `<` の数）で、
    /// 前打音の高さはそれを打ち消して書く。前打音の中の `>` `<` は外に残らない（和音と同じ）。
    fn graces(&self, r: &Range<usize>, graces: &[ChordNote], carry: i32) -> Edit {
        let close = (r.start..r.end)
            .find(|&i| self.src_chars[i] == ')')
            .unwrap_or(r.end);
        Edit {
            at: r.start..close,
            text: format!("({}", self.note_list(graces, carry)),
        }
    }

    /// `{from >to}len` を書き直す。1 つ目の音の繰り上がりを前の `>` `<` で、
    /// 2 つ目との差を中の `>` `<` で、2 つ目の繰り上がりを後ろの `>` `<` で打ち消す。
    fn portamento(&self, r: &Range<usize>, from: &Pitch, to: &Pitch, shift: i8) -> Vec<Edit> {
        let (from_name, fc) = shift_pitch(from, self.semitones);
        let (to_name, tc) = shift_pitch(to, self.semitones);
        let inner = shift as i32 + tc - fc;
        // `}` の位置（音長の手前）
        let close = (r.start..r.end)
            .find(|&i| self.src_chars[i] == '}')
            .unwrap_or(r.end);
        let mut inside = String::from("{");
        inside.push_str(from_name);
        inside.push(' ');
        inside.push_str(&self.octaves(inner));
        inside.push_str(to_name);
        vec![
            Edit {
                at: r.start..r.start,
                text: self.octaves(fc),
            },
            Edit {
                at: r.start..close,
                text: inside,
            },
            Edit {
                at: r.end..r.end,
                text: self.octaves(-tc),
            },
        ]
    }
}

/// 置き換えを後ろから当てる。同じ位置への挿入は、足した順に並ぶ。
fn apply(chars: &[char], mut edits: Vec<Edit>) -> String {
    // 位置の昇順に並べ直し（安定ソート）、前から組み立てる
    edits.sort_by_key(|e| (e.at.start, e.at.end > e.at.start));
    let mut out = String::with_capacity(chars.len() + 16);
    let mut pos = 0;
    for e in edits {
        if e.at.start < pos {
            continue;
        }
        out.extend(&chars[pos..e.at.start]);
        out.push_str(&e.text);
        pos = e.at.end;
    }
    out.extend(&chars[pos..]);
    out
}
