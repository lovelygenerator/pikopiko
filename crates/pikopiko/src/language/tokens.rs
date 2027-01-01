//! 色付けの字句解析：ソースを区間に分けて、色分けの種類（[`TokenKind`]）を付ける。
//!
//! エディタなどの使う側が色を付けるための字句解析の正本。厳密な解析ではない（解析は
//! [`crate::parse`] の仕事）：書きかけで文法が壊れていても、止まらず、パニックせず、わかる範囲で
//! 色を付ける。空白・コメントの位置まで要るので、構文解析の字句解析とは別に持つ。
//!
//! 守っている約束：
//!
//! - 返す区間は先頭から順に並び、重ならない。色を付けない部分はトークンを返さない。
//! - 行ごとに閉じている（行をまたぐトークンはない）。あとで変わった行だけを解析し直す形に
//!   変えても、結果が変わらないように。
//! - すべてのコマンドは ASCII なので、区間はいつも文字の境界に載る。
//! - 種類は列挙の末尾に足す（番号で並べるクライアントがあるため）。

use core::ops::Range;

use super::position::LineIndex;
use crate::compiler::commands::{self, NameKind, AT_COMMANDS};
use crate::Span;

/// 字句の種類。言語サーバーはセマンティックトークンの種類に対応させて送る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum TokenKind {
    /// `;` から行末。
    Comment,
    /// `#dialect` `#synth` など、指令の名前。
    Directive,
    /// 行頭の大文字のトラック名。
    Track,
    /// 音符（臨時記号・音長・付点まで）。
    Note,
    /// 休符（音長・付点まで）。
    Rest,
    /// `o` `l` `t` `v` `q` `k` `@`（値まで）、`<` `>`、ポルタメントの `{` `}`・和音の `'`
    /// （閉じる側は音長まで）、名前を取らない `@` コマンドの名前（`@bar`・`@swing` など）。
    Command,
    /// `%名前=値` と、指令の `キー=値`。
    Param,
    /// `$名前`、引数つきマクロの仮引数（定義の `(x, y)` の中の名前と、本文の `$x` `${x}`）。
    Macro,
    /// 名前を取る `@` コマンドとその名前（`@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@fm` `@mark`）、
    /// 省略記法（`mp 名前` `mpof` `ep 名前` `epof` `en 名前` `enof`）。
    Envelope,
    /// `[` `]n` `]:n` `|` `*`。
    Loop,
    /// `^` `&`。
    Tie,
    /// エンベロープの値・`^%30` などの tick の音長など、ほかの数字。
    Number,
    /// ショット `!名前`（`,音量` まで）と、行頭の定義 `@shot 名前`（`duck` まで）。
    Shot,
}

impl TokenKind {
    /// すべての種類（列挙の順）。言語サーバーの対応表と、テストで使う。
    pub const ALL: &'static [TokenKind] = &[
        TokenKind::Comment,
        TokenKind::Directive,
        TokenKind::Track,
        TokenKind::Note,
        TokenKind::Rest,
        TokenKind::Command,
        TokenKind::Param,
        TokenKind::Macro,
        TokenKind::Envelope,
        TokenKind::Loop,
        TokenKind::Tie,
        TokenKind::Number,
        TokenKind::Shot,
    ];
}

/// 色を付ける区間 1 つ。`serde` 機能で JSON にできる（`bytes` は `{"start":…,"end":…}`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Token {
    pub kind: TokenKind,
    /// ソースの中のバイト範囲。
    pub bytes: Range<usize>,
    /// 同じ区間の行・列・長さ（文字単位、`source` は 0）。
    pub span: Span,
}

/// ソースを字句に分ける。色を付ける部分だけを、先頭から順に、重ならずに返す。
pub fn tokens(source: &str) -> Vec<Token> {
    let index = LineIndex::new(source);
    tokens_with(source, &index)
}

/// [`tokens`] の、行の表をすでに持っているときの形。
pub fn tokens_with(source: &str, index: &LineIndex) -> Vec<Token> {
    let mut raw = Vec::new();
    let mut start = 0;
    for line_text in source.split_inclusive('\n') {
        // 行末の \n と \r は含めない
        let body = line_text.trim_end_matches(['\n', '\r']);
        line(&mut raw, body.as_bytes(), start);
        start += line_text.len();
    }
    raw.into_iter()
        .map(|(bytes, kind)| Token {
            kind,
            span: index.span_of(source, bytes.clone()),
            bytes,
        })
        .collect()
}

type Raw = Vec<(Range<usize>, TokenKind)>;

fn line(out: &mut Raw, b: &[u8], base: usize) {
    let end = b.iter().position(|&c| c == b';').unwrap_or(b.len());
    code_tokens(out, &b[..end], base);
    // コメントは行の最後なので、コードの字句のあとに足せば順番が保たれる
    if end < b.len() {
        out.push((base + end..base + b.len(), TokenKind::Comment));
    }
}

/// コメントを除いた 1 行分。
fn code_tokens(out: &mut Raw, code: &[u8], base: usize) {
    let mut push = |r: Range<usize>, k: TokenKind| out.push((base + r.start..base + r.end, k));
    let mut i = code.iter().take_while(|c| c.is_ascii_whitespace()).count();
    if i == code.len() {
        return;
    }

    // 指令：`#名前` のあとの `キー=値` を引数として色分けする
    if code[i] == b'#' {
        let word = word_end(code, i);
        push(i..word, TokenKind::Directive);
        i = word;
        while i < code.len() {
            if code[i].is_ascii_whitespace() {
                i += 1;
                continue;
            }
            let w = word_end(code, i);
            if code[i..w].contains(&b'=') {
                push(i..w, TokenKind::Param);
            }
            i = w;
        }
        return;
    }

    // ショットの定義 `@shot 名前 [duck] = 音源 MML`：`=` の前を 1 つのトークンにし、音源の名前は
    // 色を付けずに飛ばす（音符と読み違えないように）。右の MML はほかの行と同じに色分けする。
    if code[i..].starts_with(b"@shot") && code.get(i + 5).is_none_or(|c| !c.is_ascii_lowercase()) {
        let eq = code[i..].iter().position(|&c| c == b'=').map(|p| i + p);
        let head_end = eq.unwrap_or(code.len());
        let mut end = head_end;
        while end > i && code[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        push(i..end, TokenKind::Shot);
        let Some(eq) = eq else { return };
        i = eq + 1;
        while i < code.len() && code[i].is_ascii_whitespace() {
            i += 1;
        }
        i = word_end(code, i);
    } else {
        // 引数つきマクロの定義の頭 `$名前(x, y) =`：仮引数を音符と読み違えないように、`=` まで先に色分けする
        if let Some(close) = macro_params_end(code, i) {
            let open = ident_end(code, i + 1);
            push(i..open, TokenKind::Macro);
            push(open..open + 1, TokenKind::Command);
            i = open + 1;
            while i < close {
                let end = ident_end(code, i);
                if end > i {
                    push(i..end, TokenKind::Macro);
                }
                i = end.max(i + 1);
            }
            push(close..close + 1, TokenKind::Command);
            i = close + 1;
        }
        // 行頭の大文字の並び + 空白（または行末）はトラック名
        let upper = code[i..]
            .iter()
            .take_while(|c| c.is_ascii_uppercase())
            .count();
        if upper > 0 {
            let after = i + upper;
            if after == code.len() || code[after].is_ascii_whitespace() {
                push(i..after, TokenKind::Track);
                i = after;
            }
        }
    }

    while i < code.len() {
        let c = code[i];
        let (len, kind) = match c.to_ascii_lowercase() {
            b'm' | b'e' if shorthand_len(code, i).is_some() => {
                // 省略記法 `mp 名前` `mpof` `ep 名前` `epof` `en 名前` `enof`
                (
                    shorthand_len(code, i).unwrap_or(1),
                    Some(TokenKind::Envelope),
                )
            }
            b'a'..=b'g' => {
                let mut j = i + 1;
                if j < code.len() && matches!(code[j], b'+' | b'-') {
                    j += 1;
                }
                (length(code, j) - i, Some(TokenKind::Note))
            }
            b'r' => (length(code, i + 1) - i, Some(TokenKind::Rest)),
            b'@' if code.get(i + 1).is_some_and(|c| c.is_ascii_lowercase()) => {
                // 名前を取る `@` コマンドは `名前` までを 1 つの語として色分けする
                let mut j = i + 1;
                while j < code.len() && code[j].is_ascii_lowercase() {
                    j += 1;
                }
                if is_named(&code[i + 1..j]) {
                    let mut k = j;
                    while k < code.len() && code[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    let end = ident_end(code, k);
                    if end > k {
                        (end - i, Some(TokenKind::Envelope))
                    } else {
                        (j - i, Some(TokenKind::Command))
                    }
                } else {
                    (j - i, Some(TokenKind::Command))
                }
            }
            b'!' => {
                // ショット `!名前` と `!名前,音量`
                let mut j = ident_end(code, i + 1);
                if j > i + 1
                    && j + 1 < code.len()
                    && code[j] == b','
                    && code[j + 1].is_ascii_digit()
                {
                    j += 1;
                    while j < code.len() && code[j].is_ascii_digit() {
                        j += 1;
                    }
                }
                if j > i + 1 {
                    (j - i, Some(TokenKind::Shot))
                } else {
                    (1, None)
                }
            }
            b'o' | b'l' | b't' | b'v' | b'q' | b'k' | b'@' => {
                // 値は数字と、`l` の付点。`v+2` `v-2`（相対音量）と `k-3`（移調）は符号も含める。
                // `l%90`（tick の音長）、`t128.5`（小数のテンポ）、`t140,2`（加速・減速）も含める
                let mut j = i + 1;
                let lower = c.to_ascii_lowercase();
                if lower == b'l' || lower == b'q' {
                    // `q%30`（tick で切り詰めるゲート）も `l%90` と同じ形
                    j = length(code, j);
                }
                if matches!(lower, b'v' | b'k')
                    && j + 1 < code.len()
                    && matches!(code[j], b'+' | b'-')
                    && code[j + 1].is_ascii_digit()
                {
                    j += 1;
                }
                while j < code.len() && (code[j].is_ascii_digit() || code[j] == b'.') {
                    j += 1;
                }
                if lower == b't' && j + 1 < code.len() && code[j] == b',' {
                    j = length(code, j + 1);
                }
                (j - i, Some(TokenKind::Command))
            }
            b'<' | b'>' | b'{' | b'(' | b')' => (1, Some(TokenKind::Command)),
            // ポルタメント `{c e}4`：閉じる `}` に音長が付く
            b'}' => (length(code, i + 1) - i, Some(TokenKind::Command)),
            // 和音 `'c e g'4`：閉じる `'` に音長が付く（開く `'` の後ろは音符なので 1 文字）
            b'\'' => (length(code, i + 1) - i, Some(TokenKind::Command)),
            // 名前つきの装飾 `d4:cut`：`:` と名前を 1 つの語にする
            b':' if code.get(i + 1).is_some_and(|c| c.is_ascii_lowercase()) => {
                let mut j = i + 1;
                while j < code.len() && code[j].is_ascii_lowercase() {
                    j += 1;
                }
                (j - i, Some(TokenKind::Command))
            }
            // ロール `e1:32,15`：`:` に打つ長さと `,目標` が付く
            b':' => {
                let mut j = length(code, i + 1);
                if j + 1 < code.len() && code[j] == b',' && code[j + 1].is_ascii_digit() {
                    j += 1;
                    while j < code.len() && code[j].is_ascii_digit() {
                        j += 1;
                    }
                }
                (j - i, Some(TokenKind::Command))
            }
            b'^' | b'&' => (1, Some(TokenKind::Tie)),
            b'[' | b'|' | b'*' => (1, Some(TokenKind::Loop)),
            b']' => {
                // 回数 `]4` か、行き先の小節 `]:17`・小節の数 `]:+8`
                let mut j = i + 1;
                let bar = |c: &u8| c.is_ascii_digit() || *c == b'$';
                let plus = usize::from(code.get(j + 1) == Some(&b'+'));
                if code.get(j) == Some(&b':') && code.get(j + 1 + plus).is_some_and(bar) {
                    j += 1 + plus;
                }
                while j < code.len() && code[j].is_ascii_digit() {
                    j += 1;
                }
                (j - i, Some(TokenKind::Loop))
            }
            // `^%30` などの tick の音長は、音長の数字と同じ色
            b'%' if code.get(i + 1).is_some_and(|c| c.is_ascii_digit()) => {
                (length(code, i) - i, Some(TokenKind::Number))
            }
            b'%' => (word_end(code, i) - i, Some(TokenKind::Param)),
            // 引数つきマクロの本文の仮引数 `${x}`
            b'$' if code.get(i + 1) == Some(&b'{') => {
                let end = ident_end(code, i + 2);
                let closed = code.get(end) == Some(&b'}');
                (end + usize::from(closed) - i, Some(TokenKind::Macro))
            }
            b'$' => (ident_end(code, i + 1) - i, Some(TokenKind::Macro)),
            b'0'..=b'9' => {
                let mut j = i + 1;
                while j < code.len() && code[j].is_ascii_digit() {
                    j += 1;
                }
                (j - i, Some(TokenKind::Number))
            }
            _ => (1, None),
        };
        if let Some(k) = kind {
            push(i..i + len, k);
        }
        i += len.max(1);
    }
}

/// `i` から始まる行が引数つきマクロの定義 `$名前(…) =` なら、`)` の位置。
fn macro_params_end(code: &[u8], i: usize) -> Option<usize> {
    let open = ident_end(code, i + 1);
    if code[i] != b'$' || open == i + 1 || code.get(open) != Some(&b'(') {
        return None;
    }
    let close = open + code[open..].iter().position(|&c| c == b')')?;
    let after = code[close + 1..].iter().find(|c| !c.is_ascii_whitespace());
    (after == Some(&b'=')).then_some(close)
}

/// 音長（数字と付点、または `%` と tick 数）のあとの位置。
fn length(code: &[u8], mut j: usize) -> usize {
    if j + 1 < code.len() && code[j] == b'%' && code[j + 1].is_ascii_digit() {
        j += 1;
    }
    while j < code.len() && (code[j].is_ascii_digit() || code[j] == b'.') {
        j += 1;
    }
    j
}

/// 空白までの語の終わり。
fn word_end(code: &[u8], mut j: usize) -> usize {
    while j < code.len() && !code[j].is_ascii_whitespace() {
        j += 1;
    }
    j
}

/// 名前（英数字と `_`）の終わり。
fn ident_end(code: &[u8], mut j: usize) -> usize {
    while j < code.len() && (code[j].is_ascii_alphanumeric() || code[j] == b'_') {
        j += 1;
    }
    j
}

/// 省略記法（`mp 名前` `mpof` `ep 名前` `epof` `en 名前` `enof`）の長さ。省略記法でなければ `None`。
fn shorthand_len(code: &[u8], i: usize) -> Option<usize> {
    let mut j = i;
    while j < code.len() && code[j].is_ascii_lowercase() {
        j += 1;
    }
    let word = &code[i..j];
    let short = |w: &[u8]| {
        AT_COMMANDS
            .iter()
            .any(|c| c.short.is_some_and(|s| s.as_bytes() == w))
    };
    if word.strip_suffix(b"of").is_some_and(short) {
        return Some(j - i);
    }
    if !short(word) {
        return None;
    }
    let mut k = j;
    while k < code.len() && code[k].is_ascii_whitespace() {
        k += 1;
    }
    let end = ident_end(code, k);
    Some(if end > k { end - i } else { j - i })
}

/// トラック行で名前を取る `@` コマンドか（`@` を除いた名前）。`@env p` を 1 つの字句にする。層
/// （`@layer2` など）は含めない。
fn is_named(cmd: &[u8]) -> bool {
    core::str::from_utf8(cmd)
        .ok()
        .and_then(commands::at_command)
        .is_some_and(|c| c.in_track && c.names.is_some_and(|k| k != NameKind::Layer))
}
