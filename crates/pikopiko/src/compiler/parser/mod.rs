//! 字句解析と構文解析。エラーがあっても最後まで読み、すべての診断を返す。

use crate::compiler::ast::{
    Ast, ChordNote, DetuneDef, DetuneStep, EnvelopeDef, EnvelopeStep, FmDef, LayerDef, Length,
    MacroDef, Node, OrnamentKind, Pitch, ShotDef, SynthDirective, Track, TrackRange, UntilBar,
    VibratoDef, WaveDef, WavetableDef,
};
use crate::compiler::diagnostic::{codes, term, DiagArg, Diagnostic, Message, Span};
use crate::compiler::dialect::Dialect;
use crate::compiler::include::{Include, Source};
use crate::compiler::song::MAX_CHORD_NOTES;
use crate::msg;
use crate::synth::SynthSpec;
use crate::{MAX_LENGTH_NUMBER, MAX_TICK_LENGTH, NOTATION_WHOLE, WHOLE_TICKS};
use pikopiko_runtime::defaults::MAX_TEMPO_MILLI;

// 構文解析の部品。字句解析・行ごとの振り分け・定義の読み込み・音符・本文の項目・各定義・`#` の指示に分け、
// 名前はこのファイルの `use` を通して共有する（どれも `parser` の中だけで使う）。
mod calls;
mod directive;
mod effects;
mod envelope;
mod fm;
mod includes;
mod item;
mod lexer;
mod lines;
mod notes;
mod shot;
mod wave;
mod wavetable;

use calls::*;
use directive::*;
use effects::*;
use envelope::*;
use fm::*;
use includes::*;
use lexer::*;
use lines::*;
use shot::*;
use wave::*;
use wavetable::*;

/// 付点が音長を割り切れるか（展開でも使う）。
pub(crate) use shot::dots_ok;

/// MMLを構文解析する。エラーがあっても部分的なASTを返す。
/// `dialect` は既定の方言で、曲の先頭の `#dialect` があればそちらを使う。
/// `#include` は読めない（E0601）。読むときは [`parse_root`] に読み込みの口を渡す。
pub fn parse(src: &str, dialect: &Dialect) -> (Ast, Vec<Diagnostic>) {
    parse_root(src, dialect, &[], None, &[])
}

/// 共有の定義（`prelude`）と `#include` の読み込みの口を渡して構文解析する。
pub fn parse_root(
    src: &str,
    dialect: &Dialect,
    prelude: &[Source<'_>],
    loader: Option<&dyn Include>,
    synths: &[&SynthSpec],
) -> (Ast, Vec<Diagnostic>) {
    let mut inc = Includes {
        loader,
        synths,
        sources: Vec::new(),
        stack: Vec::new(),
    };
    let mut defs = Defs::default();
    let mut diags = Vec::new();
    for p in prelude {
        if inc.sources.iter().any(|s| s == p.name) {
            continue;
        }
        include_text(
            p.name.to_string(),
            p.text,
            dialect,
            &mut inc,
            &mut defs,
            &mut diags,
        );
    }
    let (mut ast, calls, d) = parse_impl(src, dialect, Mode::Main, &mut inc, defs);
    ast.expansions = calls.expansions;
    diags.extend(d);
    ast.sources = inc.sources;
    fill_files(&mut diags, &ast.sources);
    diags.sort_by_key(|d| (d.span.source, d.span.line, d.span.col));
    (ast, diags)
}

/// 診断の `file` を、位置の `source` から埋める。
pub(crate) fn fill_files(diags: &mut [Diagnostic], sources: &[String]) {
    for d in diags {
        if d.file.is_none() && d.span.source > 0 {
            d.file = sources.get(d.span.source as usize - 1).cloned();
        }
        if let Some(call) = &mut d.call {
            if call.file.is_none() && call.span.source > 0 {
                call.file = sources.get(call.span.source as usize - 1).cloned();
            }
        }
    }
}

/// 読み込みの状態。
struct Includes<'a> {
    loader: Option<&'a dyn Include>,
    /// 組み込みの音色集（`#include "@音源/名前"`）を探す音源の一覧（`CompileOptions::synths`）。
    synths: &'a [&'a SynthSpec],
    /// 読み込んだものの名前（読んだ順。添字 + 1 が `Span::source`）。
    sources: Vec<String>,
    /// 今読んでいる入れ子の並び（循環の検出と、入れ子の `#include` の基準に使う）。
    stack: Vec<String>,
}

/// それまでに読んだ定義。読み込んだものの定義を、読み込む側へ引き継ぐ。
#[derive(Default)]
struct Defs {
    macros: Vec<MacroDef>,
    /// 引数つきマクロの定義と、当てはめた結果。
    calls: Calls,
    envelopes: Vec<EnvelopeDef>,
    vibratos: Vec<VibratoDef>,
    detunes: Vec<DetuneDef>,
    arps: Vec<DetuneDef>,
    duties: Vec<EnvelopeDef>,
    waves: Vec<WaveDef>,
    fm_defs: Vec<FmDef>,
    wavetable_defs: Vec<WavetableDef>,
    shots: Vec<ShotDef>,
    layers: Vec<LayerDef>,
    /// 読み込んだものに書いてあった組み込みの録音（`#sample 0 "@pcm/kick"`）。本文の `#sample` が同じ
    /// スロットに書いてあれば、本文のほうを使う（書いた順によらない。`LineReader::finish`）。
    samples: Vec<crate::synth::SampleAsset>,
}

/// 曲の本文か、読み込んだもの（定義だけを書ける）か。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Main,
    Included,
}

/// 曲の本文か読み込んだものを構文解析する。`seed` はそれまでに読んだ定義。
///
/// 行ごとの振り分けと字句の収集は `LineReader`（`lines.rs`）、構文解析は全部の行を読んだあと。
/// 引数つきマクロの定義と当てはめた結果は、読み込む側へ引き継ぐために分けて返す。
fn parse_impl(
    src: &str,
    dialect: &Dialect,
    mode: Mode,
    inc: &mut Includes<'_>,
    seed: Defs,
) -> (Ast, Calls, Vec<Diagnostic>) {
    let mut reader = LineReader::new(*dialect, mode, seed);
    for (ln, raw) in src.lines().enumerate() {
        reader.line(ln as u32 + 1, raw, inc);
    }
    reader.finish()
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    dialect: Dialect,
    diags: &'a mut Vec<Diagnostic>,
    /// 引数つきマクロの定義と、当てはめた結果。
    calls: &'a mut Calls,
}

impl<'a> Parser<'a> {
    fn new(
        toks: &'a [Tok],
        dialect: &Dialect,
        diags: &'a mut Vec<Diagnostic>,
        calls: &'a mut Calls,
    ) -> Self {
        Parser {
            toks,
            pos: 0,
            dialect: *dialect,
            diags,
            calls,
        }
    }

    fn peek(&self) -> Option<&'a Tok> {
        self.toks.get(self.pos)
    }

    /// 直前のトークンにくっついた次のトークン（方言が空白を許すなら空白があってもよい）。
    fn peek_glued(&self) -> Option<&'a Tok> {
        self.peek().filter(|t| t.glued || self.dialect.spaced_args)
    }

    fn err(&mut self, code: &'static str, span: Span, msg: impl Into<Message>) {
        self.diags.push(Diagnostic::error(code, span, msg));
    }

    fn parse_all(&mut self) -> Vec<Node> {
        let (nodes, _) = self.parse_seq(None);
        nodes
    }

    /// `[` の中なら `loop_open` にその位置を渡す。戻り値は (ノード列, `|` の位置)。
    fn parse_seq(&mut self, loop_open: Option<Span>) -> (Vec<Node>, Option<usize>) {
        let mut nodes = Vec::new();
        let mut brk: Option<usize> = None;
        while let Some(tok) = self.peek() {
            match &tok.t {
                T::RBr => {
                    if loop_open.is_some() {
                        return (nodes, brk);
                    }
                    self.pos += 1;
                    self.err(codes::UNOPENED_LOOP, tok.span, msg!("E0208-unopened"));
                    // 続く回数も読み飛ばす
                    if let Some(Tok { t: T::Num(_), .. }) = self.peek_glued() {
                        self.pos += 1;
                    }
                    nodes.push(Node::Error { span: tok.span });
                }
                T::Star => {
                    self.pos += 1;
                    if loop_open.is_some() {
                        self.err(codes::LOOP_POINT_TWICE, tok.span, msg!("E0405-in-loop"));
                    } else {
                        nodes.push(Node::LoopPoint { span: tok.span });
                    }
                }
                T::Bar => {
                    self.pos += 1;
                    if loop_open.is_none() {
                        self.err(codes::BREAK_OUTSIDE_LOOP, tok.span, msg!("E0205-outside"));
                    } else if brk.is_some() {
                        self.err(codes::DUPLICATE_BREAK, tok.span, msg!("E0206-twice"));
                    } else {
                        brk = Some(nodes.len());
                    }
                }
                _ => {
                    if let Some(n) = self.parse_item() {
                        nodes.push(n);
                    }
                }
            }
        }
        if let Some(open) = loop_open {
            self.err(codes::UNCLOSED_LOOP, open, msg!("E0207-unclosed"));
        }
        (nodes, brk)
    }

    /// くっついた数値を読む。なければ `None`。
    fn number(&mut self) -> Option<(u32, Span)> {
        if let Some(Tok {
            t: T::Num(v), span, ..
        }) = self.peek_glued()
        {
            self.pos += 1;
            Some((*v, *span))
        } else {
            None
        }
    }

    fn required_number(&mut self, cmd: &Tok, what: DiagArg) -> Option<(u32, Span)> {
        let r = self.number();
        if r.is_none() {
            self.diags.push(Diagnostic::error(
                codes::NUMBER_REQUIRED,
                cmd.span,
                msg!("E0202-after", cmd = cmd_text(&cmd.t), what = what),
            ));
        }
        r
    }

    /// くっついた `+` / `-` を読む（相対音量・移調の符号）。`(1 か -1, 位置)`。
    fn glued_sign(&mut self) -> Option<(i32, Span)> {
        let (sign, span) = match self.peek_glued() {
            Some(Tok {
                t: T::Plus, span, ..
            }) => (1, *span),
            Some(Tok {
                t: T::Minus, span, ..
            }) => (-1, *span),
            _ => return None,
        };
        self.pos += 1;
        Some((sign, span))
    }

    /// 符号の後ろにくっついた数値を読む。なければ E0202。
    fn signed_tail(&mut self, cmd: &Tok, sign_span: Span, what: DiagArg) -> Option<(u32, Span)> {
        let r = self.number();
        if r.is_none() {
            self.diags.push(Diagnostic::error(
                codes::NUMBER_REQUIRED,
                cmd.span.to(sign_span),
                msg!("E0202-after-sign", cmd = cmd_text(&cmd.t), what = what),
            ));
        }
        r
    }

    fn ranged(&mut self, cmd: &Tok, what: DiagArg, lo: u32, hi: u32) -> Option<(u32, Span)> {
        let (v, sp) = self.required_number(cmd, what)?;
        if v < lo || v > hi {
            self.diags.push(
                Diagnostic::error(
                    codes::OUT_OF_RANGE,
                    cmd.span.to(sp),
                    msg!(
                        "E0301-value",
                        cmd = cmd_text(&cmd.t),
                        value = v,
                        min = lo,
                        max = hi
                    ),
                )
                .with_suggestion(format!(
                    "{}{}",
                    cmd_text(&cmd.t),
                    v.clamp(lo, hi)
                )),
            );
            return None;
        }
        Some((v, sp))
    }

    /// 今読んだばかりの字句の行（[`Tok::row`]）。
    fn row(&self) -> u32 {
        self.toks[self.pos - 1].row
    }

    /// 閉じていない和音。同じ行（`row`）の残りは読み飛ばす（中途半端な続きから誤りを重ねて出さない）。
    fn unclosed_chord(&mut self, open: Span, row: u32) -> Node {
        self.err(codes::BAD_CHORD, open, msg!("E0226-unclosed"));
        while self.peek().is_some_and(|t| t.row == row) {
            self.pos += 1;
        }
        Node::Error { span: open }
    }

    fn unclosed_portamento(&mut self, open: Span) {
        self.err(codes::BAD_PORTAMENTO, open, msg!("E0225-unclosed"));
    }
}
