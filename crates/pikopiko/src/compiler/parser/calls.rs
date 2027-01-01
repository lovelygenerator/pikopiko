//! 引数つきマクロ `$名前(仮引数, …) = 本文` の定義の形と、呼び出し `$名前(引数, …)`。
//!
//! 何のためにあるか：形が同じで一部だけ違うフレーズを 1 か所に書く。呼び出しは、引数を当てはめた本文を
//! その場に手で書いたのと同じ意味にする（オクターブなどの状態の残り方・`&`・`@bar` にマクロだけの決まりを
//! 作らない）。
//!
//! 仕組み：本文は字句のまま取っておき（[`Template`]）、呼び出しごとに `$仮引数` を引数の字句に置き換えてから
//! 構文解析する（[`MacroExpansion`]）。文字ではなく字句で置き換えるので、
//! - 位置が残る：引数から来た字句は呼び出しの中、本文の字句は定義の行を指す。
//! - 思わぬ所でつながって別の字句になることがない（`o$n` の `$n` は、くっついた数として読める）。
//!
//! 守っている約束：
//! - 置き換えは 1 回だけ。入れた引数の中の `$名前` は、呼んだ側の意味のまま（仮引数として読み直さない）。
//! - 自分自身を呼ぶ形はここでは展開せず、ふつうの呼び出し（`Node::MacroRef`）にして、曲の展開が E0402 にする。
//! - 入れ子で字句が倍々に増える書き方があるので、深さと字句の合計に上限を置く（[`MAX_CALL_DEPTH`]・
//!   [`MAX_CALL_TOKENS`]）。

use std::collections::HashMap;

use super::*;
use crate::compiler::ast::{MacroExpansion, MacroParam};
use crate::compiler::diagnostic::CallSite;

/// 仮引数の数の上限。
pub(super) const MAX_PARAMS: usize = 8;
/// 引数つきマクロの呼び出しの入れ子の上限。
const MAX_CALL_DEPTH: usize = 32;
/// 1 曲の呼び出しで当てはめた後の字句の数の合計の上限（手で書く曲は多くても数万）。
const MAX_CALL_TOKENS: usize = 1 << 18;

/// 引数つきマクロの定義（構文解析の前の形）。
pub(super) struct Template {
    params: Vec<String>,
    body: Vec<Tok>,
    /// 定義を書いたファイルの方言（本文はこの方言で読む）。
    dialect: Dialect,
    /// 定義の形に誤りがある（知らせ済みなので、呼び出しでは重ねて知らせない）。
    broken: bool,
}

/// 引数つきマクロの定義と、当てはめた結果。読み込んだファイル（`#include`）の分も続けてためる。
#[derive(Default)]
pub(super) struct Calls {
    templates: Vec<Template>,
    by_name: HashMap<String, usize>,
    /// 当てはめて構文解析した本文（`Node::MacroCall` の `index` が指す）。
    pub(super) expansions: Vec<MacroExpansion>,
    /// 同じ呼び出し（位置まで同じ引数）の結果。トラックをまとめて書いた行（`AB $f(c)`）や、何度も
    /// 当てはめる本文の中の呼び出しを、1 回だけ解析する。
    memo: HashMap<(usize, Vec<Vec<Tok>>), u32>,
    /// 今当てはめている定義の並び（自分自身を呼ぶ形を見つける）。
    stack: Vec<usize>,
    /// 当てはめた後の字句の数の合計。
    tokens: usize,
}

impl Calls {
    /// 次のファイルを読み始める。位置（行・列）はファイルごとに数えるので、位置まで見る表は持ち越さない。
    pub(super) fn begin_file(&mut self) {
        self.memo.clear();
    }

    /// 引数つきマクロを足す。本文の対（`[ ]` など）と `${ }` の名前は、呼ばれなくてもここで確かめる。
    pub(super) fn define(
        &mut self,
        name: &str,
        params: &[MacroParam],
        mut broken: bool,
        body: Vec<Tok>,
        dialect: Dialect,
        diags: &mut Vec<Diagnostic>,
    ) {
        let params: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        if !broken {
            if let Some(span) = unbalanced(&body) {
                diags.push(Diagnostic::error(
                    codes::BAD_MACRO_ARGS,
                    span,
                    msg!("E0237-body-unbalanced", name = name),
                ));
                broken = true;
            }
            for t in &body {
                if let T::BraceRef(x) = &t.t {
                    if !params.contains(x) {
                        diags.push(not_a_param(x, t.span));
                    }
                }
            }
        }
        self.by_name.insert(name.to_string(), self.templates.len());
        self.templates.push(Template {
            params,
            body,
            dialect,
            broken,
        });
    }

    /// 読み込んだファイルの字句と結果に、ファイルの番号を付ける。
    pub(super) fn set_source(&mut self, source: u16) {
        for t in &mut self.templates {
            t.body
                .iter_mut()
                .for_each(|tok| tok.span.set_source(source));
        }
        for e in &mut self.expansions {
            e.span.set_source(source);
            e.nodes.iter_mut().for_each(|n| n.set_source(source));
        }
    }
}

/// `${x}` の `x` が仮引数でない。
pub(super) fn not_a_param(name: &str, span: Span) -> Diagnostic {
    Diagnostic::error(
        codes::BAD_MACRO_ARGS,
        span,
        msg!("E0237-not-a-param", name = name),
    )
}

/// `[ ]`・`( )`・`{ }`・`' '` の対が合わない所か、ループの外の `|`。合っていれば `None`。
fn unbalanced(toks: &[Tok]) -> Option<Span> {
    let mut open: Vec<(&T, Span)> = Vec::new();
    for t in toks {
        let pair = match t.t {
            T::LBr | T::LParen | T::LCurly => {
                open.push((&t.t, t.span));
                continue;
            }
            T::Quote if open.last().is_none_or(|(o, _)| **o != T::Quote) => {
                open.push((&t.t, t.span));
                continue;
            }
            T::Bar if matches!(open.last(), Some((T::LBr, _))) => continue,
            T::Bar => return Some(t.span),
            T::RBr => T::LBr,
            T::RParen => T::LParen,
            T::RCurly => T::LCurly,
            T::Quote => T::Quote,
            _ => continue,
        };
        if open.pop().is_none_or(|(o, _)| *o != pair) {
            return Some(t.span);
        }
    }
    open.last().map(|&(_, span)| span)
}

/// 引数を渡す側の方言のゆるい書き方を、どの方言の本文に入れても同じ意味になる形に直す：空白をはさんだ数
/// （`c 4`）には「くっついている」印を付け、省いたループの回数を補う。
fn normalize(arg: &mut Vec<Tok>, dialect: &Dialect) {
    if dialect.spaced_args {
        for i in 1..arg.len() {
            let joins = match arg[i].t {
                T::Num(_) | T::Dot | T::Percent | T::Plus | T::Minus | T::Comma => true,
                T::OrnamentName(_) => true,
                // `]:17` の空白はどの方言でも許さない
                T::Colon => arg[i - 1].t != T::RBr,
                T::Note(_) => arg[i - 1].t == T::RParen,
                _ => false,
            };
            arg[i].glued |= joins;
        }
    }
    if let Some(n) = dialect.default_loop_count {
        let mut i = 0;
        while i < arg.len() {
            let has_count = |t: &Tok| t.glued && matches!(t.t, T::Num(_) | T::Colon);
            if arg[i].t == T::RBr && !arg.get(i + 1).is_some_and(has_count) {
                let count = Tok {
                    t: T::Num(n.into()),
                    glued: true,
                    ..arg[i].clone()
                };
                arg.insert(i + 1, count);
            }
            i += 1;
        }
    }
}

/// 読んだ引数の並び：引数ごとの字句と、閉じる `)` の位置。
struct Args {
    list: Vec<Vec<Tok>>,
    close: Span,
}

impl Parser<'_> {
    /// 誤りのある呼び出し。中身を誤りの項目 1 つにする（マクロを使ったことは残し、「使われていない」の警告を
    /// 重ねて出さない）。
    fn failed_call(&mut self, name: &str, span: Span) -> Node {
        let nodes = vec![Node::Error { span }];
        self.calls.finish_call(name, nodes, span)
    }

    /// `$名前` の後ろを読む。引数つきマクロなら引数を当てはめ、そうでなければふつうの呼び出しにする
    /// （続く `(` は前打音の始まりとして、次の項目で読む）。
    pub(super) fn macro_ref(&mut self, name: &str, span: Span) -> Node {
        let Some(&index) = self.calls.by_name.get(name) else {
            return Node::MacroRef {
                name: name.to_string(),
                span,
            };
        };
        let row = self.row();
        let expected = self.calls.templates[index].params.len();
        let broken = self.calls.templates[index].broken;
        let open = match self.peek() {
            Some(t) if t.t == T::LParen && t.row == row => t,
            _ => {
                if !broken {
                    self.err(
                        codes::MACRO_ARG_COUNT,
                        span,
                        msg!("E0425-missing", name = name, expected = expected),
                    );
                }
                return self.failed_call(name, span);
            }
        };
        self.pos += 1;
        let Some(args) = self.call_args(row) else {
            self.err(
                codes::BAD_MACRO_ARGS,
                span.to(open.span),
                msg!("E0237-unclosed", name = name),
            );
            return self.failed_call(name, span);
        };
        let call = span.to(args.close);
        if broken {
            return self.failed_call(name, call);
        }
        if !open.glued {
            self.diags.push(
                Diagnostic::error(
                    codes::MACRO_ARG_COUNT,
                    span.to(open.span),
                    msg!("E0425-spaced", name = name),
                )
                .with_suggestion(format!("${name}(")),
            );
            return self.failed_call(name, call);
        }
        // `$f()` は引数が 1 つで空なのではなく、引数がない
        let count = match args.list.as_slice() {
            [only] if only.is_empty() => 0,
            list => list.len(),
        };
        if count != expected {
            self.err(
                codes::MACRO_ARG_COUNT,
                call,
                msg!(
                    "E0425-count",
                    name = name,
                    expected = expected,
                    count = count
                ),
            );
            return self.failed_call(name, call);
        }
        for (i, arg) in args.list.iter().enumerate() {
            let error = if arg.is_empty() {
                Some((call, msg!("E0237-arg-empty", name = name, index = i + 1)))
            } else {
                unbalanced(arg)
                    .map(|at| (at, msg!("E0237-arg-unbalanced", name = name, index = i + 1)))
            };
            if let Some((at, message)) = error {
                self.err(codes::BAD_MACRO_ARGS, at, message);
                return self.failed_call(name, call);
            }
        }
        self.instantiate(index, name, args.list, call)
    }

    /// `(` の後ろを同じ行の対になる `)` まで読み、`( )` の外の `,` で分ける。閉じていなければ行の残りを
    /// 読み飛ばして `None`。
    fn call_args(&mut self, row: u32) -> Option<Args> {
        let mut list = vec![Vec::new()];
        let mut depth = 0u32;
        while let Some(tok) = self.peek().filter(|t| t.row == row) {
            self.pos += 1;
            match tok.t {
                T::RParen if depth == 0 => {
                    let dialect = self.dialect;
                    list.iter_mut().for_each(|a| normalize(a, &dialect));
                    return Some(Args {
                        list,
                        close: tok.span,
                    });
                }
                T::Comma if depth == 0 => {
                    list.push(Vec::new());
                    continue;
                }
                T::LParen => depth += 1,
                T::RParen => depth -= 1,
                _ => {}
            }
            if let Some(last) = list.last_mut() {
                last.push(tok.clone());
            }
        }
        None
    }

    /// 本文に引数を当てはめて構文解析し、結果を指すノードを返す。
    fn instantiate(&mut self, index: usize, name: &str, args: Vec<Vec<Tok>>, call: Span) -> Node {
        if self.calls.stack.contains(&index) {
            return Node::MacroRef {
                name: name.to_string(),
                span: call,
            };
        }
        let key = (index, args);
        if let Some(&done) = self.calls.memo.get(&key) {
            return Node::MacroCall {
                name: name.to_string(),
                index: done,
                span: call,
            };
        }
        let Some(toks) = self.calls.substitute(index, &key.1) else {
            self.err(
                codes::TOO_LONG,
                call,
                msg!(
                    "E0404-calls",
                    depth = MAX_CALL_DEPTH,
                    tokens = MAX_CALL_TOKENS
                ),
            );
            return self.failed_call(name, call);
        };
        let dialect = self.calls.templates[index].dialect;
        self.calls.stack.push(index);
        let mut found = Vec::new();
        let nodes = Parser::new(&toks, &dialect, &mut found, self.calls).parse_all();
        self.calls.stack.pop();
        let site = CallSite::new(name, call);
        for mut d in found {
            d.called_from(&site);
            // 引数を変えて何度も呼ぶと、本文の同じ誤りが呼ぶ数だけ出る
            if !self.diags.iter().any(|x| d.is_repeat_of(x)) {
                self.diags.push(d);
            }
        }
        let done = self.calls.expansions.len() as u32;
        self.calls.memo.insert(key, done);
        self.calls.finish_call(name, nodes, call)
    }
}

impl Calls {
    /// 当てはめた中身を足し、それを指すノードを返す。
    fn finish_call(&mut self, name: &str, nodes: Vec<Node>, span: Span) -> Node {
        let index = self.expansions.len() as u32;
        self.expansions.push(MacroExpansion {
            name: name.to_string(),
            nodes,
            span,
        });
        Node::MacroCall {
            name: name.to_string(),
            index,
            span,
        }
    }

    /// 本文の `$仮引数`・`${仮引数}` を引数の字句に置き換える。上限を超えるなら `None`。
    ///
    /// 置き換えた字句は、本文と同じ 1 行にあるものとして扱う（和音などは同じ行で閉じる決まりなので、
    /// 定義と呼び出しの行が違っても 1 つの和音として読めるように）。
    fn substitute(&mut self, index: usize, args: &[Vec<Tok>]) -> Option<Vec<Tok>> {
        let t = &self.templates[index];
        let arg_of = |tok: &Tok| match &tok.t {
            T::Macro(n) | T::BraceRef(n) => t.params.iter().position(|p| p == n),
            _ => None,
        };
        let size: usize = t
            .body
            .iter()
            .map(|tok| arg_of(tok).map_or(1, |i| args[i].len()))
            .sum();
        let total = self.tokens.saturating_add(size);
        if self.stack.len() >= MAX_CALL_DEPTH || total > MAX_CALL_TOKENS {
            return None;
        }
        let mut out = Vec::with_capacity(size);
        for tok in &t.body {
            let Some(i) = arg_of(tok) else {
                out.push(tok.clone());
                continue;
            };
            for (k, a) in args[i].iter().enumerate() {
                out.push(Tok {
                    row: tok.row,
                    glued: if k == 0 { tok.glued } else { a.glued },
                    ..a.clone()
                });
            }
        }
        self.tokens = total;
        Some(out)
    }
}
