//! 書いたノードをたどって、位置（tick）・既定の音長・移調・オクターブだけを数える [`Walker`]。
//!
//! 何のためにあるか：音符の編集（`notes.rs`）・オクターブの問い合わせ（[`super::octave_at`]）・ホバーの回数の表示は、
//! 曲を最後まで展開しなくても「ここまでに時間と状態がどう進んだか」が分かればよい。展開（`compiler::song`）の
//! 簡単な写しで、誤りのあるテキストでも止まらない。編集の結果は書き換えた後の翻訳で確かめるので、ここで
//! 数え違えても誤ったテキストは返さない。

use crate::compiler::ast::{Ast, Length, Node, UntilBar};
use crate::compiler::diagnostic::Span;
use crate::compiler::song::{repeat_target, DEFAULT_LENGTH_TICKS, DEFAULT_OCTAVE, MAX_STEPS};

/// マクロの入れ子をたどる深さの上限（循環で止まらなくならないように）。
const MAX_DEPTH: u8 = 8;

/// トラックの先頭からたどった状態。1 トラックに 1 つ作る。
pub(crate) struct Walker<'a> {
    ast: &'a Ast,
    /// 今の位置（内部の tick）。`known` が偽になってからは当てにならない。
    pub(crate) tick: u64,
    /// 位置を数えられているか（誤りの項目・深すぎるマクロ・着かない `]:17`・`]:+8` を通ると偽になり、戻らない）。
    pub(crate) known: bool,
    pub(crate) transpose: i32,
    /// 今のオクターブ（0〜9 に収める）。
    pub(crate) octave: i32,
    /// 通った `]:17`・`]:+8` の位置と、くり返した回数（通るたびに 1 つ）。
    pub(crate) until_counts: Vec<(Span, u32)>,
    default: u32,
    steps: usize,
}

impl<'a> Walker<'a> {
    pub(crate) fn new(ast: &'a Ast) -> Self {
        Walker {
            ast,
            tick: 0,
            known: true,
            transpose: 0,
            octave: i32::from(DEFAULT_OCTAVE),
            until_counts: Vec::new(),
            default: DEFAULT_LENGTH_TICKS,
            steps: 0,
        }
    }

    /// 音長（内部の tick）。音符の種類が 0 なら既定の音長（展開では誤りになる書き方なので、ここでは
    /// 止めずに数える）。
    fn len(&self, len: &Length) -> u64 {
        len.total_ticks(self.default)
    }

    /// `nodes` を順にたどる。
    pub(crate) fn nodes(&mut self, nodes: &[Node]) {
        self.seq(nodes, 0);
    }

    /// ノード `n` を最後まで鳴らしたところまで進める。
    pub(crate) fn node(&mut self, n: &Node) {
        self.step(n, 0);
    }

    fn seq(&mut self, nodes: &[Node], depth: u8) {
        for n in nodes {
            self.step(n, depth);
        }
    }

    fn step(&mut self, n: &Node, depth: u8) {
        // 展開と同じ量で止める（回数の多い入れ子のくり返しで固まらないように）
        self.steps += 1;
        if self.steps > MAX_STEPS {
            self.known = false;
            return;
        }
        match n {
            Node::Note { len, .. }
            | Node::Rest { len, .. }
            | Node::Extend { len, .. }
            | Node::Chord { len, .. } => self.tick += self.len(len),
            Node::Portamento { len, shift, .. } => {
                self.tick += self.len(len);
                self.octave += i32::from(*shift);
            }
            Node::Roll { note, .. } | Node::Ornament { note, .. } => self.step(note, depth),
            Node::DefaultLength { len, .. } => self.default = self.len(len) as u32,
            Node::Transpose { value, .. } => self.transpose = i32::from(*value),
            Node::Octave { value, .. } => self.octave = i32::from(*value),
            Node::OctaveUp { .. } => self.octave += 1,
            Node::OctaveDown { .. } => self.octave -= 1,
            Node::Loop {
                body,
                break_at,
                count,
                until,
                ..
            } => {
                let (head, tail) = body.split_at(break_at.unwrap_or(body.len()));
                match until {
                    Some(u) => self.until(head, tail, u, depth),
                    None => {
                        for i in 0..*count {
                            self.seq(head, depth);
                            if i + 1 < *count {
                                self.seq(tail, depth);
                            }
                            if self.steps > MAX_STEPS {
                                break;
                            }
                        }
                    }
                }
            }
            Node::MacroRef { name, .. } => {
                let ast = self.ast;
                match ast.macros.iter().find(|m| &m.name == name) {
                    Some(m) if depth < MAX_DEPTH => self.seq(&m.nodes, depth + 1),
                    _ => self.known = false,
                }
            }
            Node::MacroCall { index, .. } => {
                let ast = self.ast;
                match ast.expansions.get(*index as usize) {
                    Some(e) if depth < MAX_DEPTH => self.seq(&e.nodes, depth + 1),
                    _ => self.known = false,
                }
            }
            Node::Error { .. } => self.known = false,
            _ => {}
        }
        self.octave = self.octave.clamp(0, 9);
    }

    /// `[ head | tail ]:17`・`]:+8`（`|` がなければ `tail` は空）。着き方の決まりは展開の `loop_until` と同じ。
    /// 着かないとき・今の位置が分からないときは 1 回だけたどる。
    fn until(&mut self, head: &[Node], tail: &[Node], until: &UntilBar, depth: u8) {
        let target = repeat_target(until, self.tick, self.ast.meter).filter(|_| self.known);
        let Some(target) = target else {
            self.known = false;
            self.seq(head, depth);
            return;
        };
        let mut count = 1;
        loop {
            let from = self.tick;
            self.seq(head, depth);
            if !self.known {
                return;
            }
            if self.tick == target {
                self.until_counts.push((until.span, count));
                return;
            }
            self.seq(tail, depth);
            if self.tick == from || self.tick > target {
                self.known = false;
                return;
            }
            count += 1;
        }
    }
}

/// 曲の `]:17`・`]:+8` ごとの、くり返した回数（位置、回数。マクロの中など何度も通る所は通った順に並ぶ）。
pub(crate) fn until_counts(ast: &Ast) -> Vec<(Span, u32)> {
    ast.tracks
        .iter()
        .flat_map(|t| {
            let mut w = Walker::new(ast);
            w.nodes(&t.nodes);
            w.until_counts
        })
        .collect()
}
