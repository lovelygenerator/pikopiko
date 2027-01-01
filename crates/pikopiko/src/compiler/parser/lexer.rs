//! 字句解析：MML の文字列を、位置（`Span`）つきの字句（[`Tok`]・[`T`]）の並びにする。
//!
//! 方言（`Dialect`）の違い（大文字小文字、`#` の意味、数と字句の間の空白、`@` コマンドの短縮形
//! `mp`・`ep` など）はここで吸収し、構文解析には同じ形の字句を渡す。読めない文字も字句にして
//! 診断を出し、最後まで読む。

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum T {
    Note(char),
    Plus,
    Minus,
    Rest,
    Num(u32),
    Dot,
    Amp,
    Caret,
    O,
    Gt,
    Lt,
    L,
    Tempo,
    V,
    Q,
    /// `k`：移調。
    K,
    At,
    LBr,
    RBr,
    LCurly,
    RCurly,
    /// `'`：和音の始まりと終わり。
    Quote,
    Bar,
    Star,
    /// `%` の直後に数字：tick で書く音長（`c%120`）。数は続く `Num`。
    Percent,
    /// `,`：加速・減速 `t140,2` の音長の前。
    Comma,
    /// `:`：ロール `e1:32` の分割の前。
    Colon,
    /// `:cut` などの名前つきの装飾（音符の音長の直後。名前は英小文字の並び）。
    OrnamentName(String),
    /// `(`：前打音 `(e)d4` の始まり。
    LParen,
    /// `)`：前打音の終わり。
    RParen,
    /// `@grace`：前打音の長さを変える（続く音長を読む）。
    Grace,
    Macro(String),
    /// `${名前}`：引数つきマクロの本文で、後ろに英数字が続く仮引数（`${x}4`）。
    BraceRef(String),
    /// `%名前=値`。値が名前（`%bus=drums`）なら 3 つ目に入れ、2 つ目は 0。
    Param(String, u32, Option<String>),
    Env(String),
    Vib(String),
    Detune(String),
    Arp(String),
    /// `@duty 名前`（音色のエンベロープを選ぶ。`off` は解除）。
    Duty(String),
    /// `@wave 名前`（波形メモリに波形を書く）。
    Wave(String),
    /// `@fm 名前`（FM 音源の音色）。
    Fm(String),
    /// `@wavetable 名前`（定義したウェーブテーブルを鳴らす）。
    Wavetable(String),
    /// `@mark 名前`（マーカー）。
    Mark(String),
    /// `@layer2 名前` / `@layer3 名前`（層を選ぶ。`None` は `off`）。1 つ目は層の番号（2 か 3）。
    Layer(u8, Option<String>),
    /// `@bar` / `@bar 9`（小節の頭の確認）。番号がなければ「どこかの小節の頭」。
    BarCheck(Option<u32>),
    /// `@swing 8 62`（`None` は `@swing off`）。
    Swing(Option<crate::compiler::ast::Swing>),
    /// `!名前`（ショットを鳴らす）。
    Shot(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Tok {
    pub(super) t: T,
    pub(super) span: Span,
    /// 直前に空白がない（前のトークンとくっついている）。
    pub(super) glued: bool,
    /// 和音・前打音などが「同じ行で閉じているか」を見る行。ふつうは `span.line` と同じで、引数つきマクロに
    /// 当てはめた引数だけは本文の行にする（`span` は書いた所を指すまま）。
    pub(super) row: u32,
}

pub(super) fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// 省略記法で選ぶ音程エフェクト。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fx {
    Vib,
    Detune,
    Arp,
}

/// 省略記法の語（`mp` `mpof` `ep` `epof` `en` `enof`）なら (種類, 解除か, 語の終わり) を返す。
pub(super) fn shorthand(chars: &[char], i: usize) -> Option<(Fx, bool, usize)> {
    let mut j = i;
    while j < chars.len() && chars[j].is_ascii_lowercase() {
        j += 1;
    }
    let w: String = chars[i..j].iter().collect();
    match w.as_str() {
        "mp" => Some((Fx::Vib, false, j)),
        "mpof" => Some((Fx::Vib, true, j)),
        "ep" => Some((Fx::Detune, false, j)),
        "epof" => Some((Fx::Detune, true, j)),
        "en" => Some((Fx::Arp, false, j)),
        "enof" => Some((Fx::Arp, true, j)),
        _ => None,
    }
}

/// `@` の後ろに書けるコマンドの語のうち、名前で定義を選ぶもの（`@env 名前` の形。`@env` `@vib`
/// `@detune` `@arp` `@duty` `@wave` `@wavetable` `@fm`）。表は [`crate::compiler::commands`]。
pub(super) fn is_at_word(w: &str) -> bool {
    crate::compiler::commands::at_command(w)
        .and_then(|c| c.names)
        .is_some_and(|k| k.is_effect())
}

/// 1行の `from` 文字目以降をトークンに分ける。
///
/// 1 文字目で字句の種類を振り分ける。この `match` は「どの文字が何の字句になるか」の一覧として
/// 1 か所に置き、数文字にわたる字句（省略記法・`@` コマンド・`!`・数・`$`・`~`・`%`）は下の
/// `lex_*` 関数で読む。どの関数も (字句, 読んだ文字数) を返し、誤りなら字句を `None` にして
/// 診断を足す（読んだ文字数は進めるので、続く文字から読み直さない）。
pub(super) fn lex(
    chars: &[char],
    from: usize,
    line: u32,
    dialect: &Dialect,
    out: &mut Vec<Tok>,
    diags: &mut Vec<Diagnostic>,
) {
    let mut i = from;
    let mut glued = false;
    while i < chars.len() {
        let c = chars[i];
        let col = i as u32 + 1;
        if c.is_whitespace() {
            glued = false;
            i += 1;
            continue;
        }
        let one = |t: T| (Some(t), 1usize);
        let (t, len) = match c {
            'm' | 'e' if shorthand(chars, i).is_some() => lex_shorthand(chars, i, line, diags),
            'a'..='g' => one(T::Note(c)),
            'r' => one(T::Rest),
            'o' => one(T::O),
            'l' => one(T::L),
            't' => one(T::Tempo),
            'v' => one(T::V),
            'k' => one(T::K),
            'q' => one(T::Q),
            '@' if chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase()) => {
                // `@` + 英小文字はコマンド（数字なら音色）
                lex_at_command(chars, i, line, diags)
            }
            '!' => lex_shot(chars, i, line, diags),
            '@' => one(T::At),
            '+' => one(T::Plus),
            '-' => one(T::Minus),
            '#' if dialect.hash_sharp => one(T::Plus),
            '#' => {
                diags.push(
                    Diagnostic::error(
                        codes::HASH_SHARP,
                        Span::new(line, col, 1),
                        msg!("E0104-sharp"),
                    )
                    .with_suggestion("+"),
                );
                one(T::Plus)
            }
            '.' => one(T::Dot),
            '&' => one(T::Amp),
            '^' => one(T::Caret),
            '>' if dialect.octave_reversed => one(T::Lt),
            '<' if dialect.octave_reversed => one(T::Gt),
            '>' => one(T::Gt),
            '<' => one(T::Lt),
            '[' => one(T::LBr),
            ']' => one(T::RBr),
            '{' => one(T::LCurly),
            '}' => one(T::RCurly),
            '\'' => one(T::Quote),
            '`' => {
                // サクラなどのバッククォートの和音（`` `ceg` ``）。単引用符で書くよう案内し、和音として読み進める
                diags.push(
                    Diagnostic::error(
                        codes::BACKTICK_CHORD,
                        Span::new(line, col, 1),
                        msg!("E0227-backtick"),
                    )
                    .with_suggestion("'"),
                );
                one(T::Quote)
            }
            '|' => one(T::Bar),
            ',' => one(T::Comma),
            // `:cut`（名前つきの装飾）は英小文字が続く。`:32`（ロール）は数字が続く
            ':' if chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase()) => {
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_ascii_lowercase() {
                    j += 1;
                }
                (
                    Some(T::OrnamentName(chars[i + 1..j].iter().collect())),
                    j - i,
                )
            }
            ':' => one(T::Colon),
            '(' => one(T::LParen),
            ')' => one(T::RParen),
            '*' => one(T::Star),
            '0'..='9' => lex_number(chars, i, line, diags),
            '$' => lex_macro_ref(chars, i, line, diags),
            '~' => lex_tilde(chars, i, line, diags),
            '%' if chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()) => one(T::Percent),
            '%' => lex_param(chars, i, line, diags),
            'A'..='Z' if dialect.case_insensitive => {
                let lower = [c.to_ascii_lowercase()];
                let mut tmp = Vec::new();
                lex(&lower, 0, line, dialect, &mut tmp, diags);
                (tmp.pop().map(|t| t.t), 1)
            }
            'A'..='G' | 'R' | 'O' | 'L' | 'T' | 'V' | 'Q' | 'K' => {
                let lower = c.to_ascii_lowercase();
                diags.push(
                    Diagnostic::error(
                        codes::UPPERCASE_COMMAND,
                        Span::new(line, col, 1),
                        msg!("E0102-uppercase", char = c),
                    )
                    .with_suggestion(lower.to_string()),
                );
                // 小文字として扱って解析を続ける。
                let mut tmp = Vec::new();
                let one = [lower];
                lex(&one, 0, line, dialect, &mut tmp, &mut Vec::new());
                (tmp.pop().map(|t| t.t), 1)
            }
            _ => {
                diags.push(Diagnostic::error(
                    codes::UNKNOWN_CHAR,
                    Span::new(line, col, 1),
                    msg!("E0101-char", char = c),
                ));
                (None, 1)
            }
        };
        if let Some(t) = t {
            out.push(Tok {
                t,
                span: Span::new(line, col, len as u32),
                glued,
                row: line,
            });
        }
        glued = true;
        i += len;
    }
}

/// 数文字にわたる字句の結果：(字句（誤りなら `None`）, 読んだ文字数)。
type Lexed = (Option<T>, usize);

/// `from` から空白を読み飛ばし、名前（英数字と `_`）の範囲 `(始まり, 終わり)` を返す。
fn name_after(chars: &[char], from: usize) -> (usize, usize) {
    let mut k = from;
    while k < chars.len() && chars[k].is_whitespace() {
        k += 1;
    }
    let mut m = k;
    while m < chars.len() && is_name_char(chars[m]) {
        m += 1;
    }
    (k, m)
}

/// 省略記法 `mp 名前` `mpof` `ep 名前` `epof`、`en 名前` `enof`。
fn lex_shorthand(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let col = i as u32 + 1;
    let (fx, off, end) = shorthand(chars, i).unwrap_or((Fx::Vib, true, i + 1));
    let name_end;
    let name: String = if off {
        name_end = end;
        "off".into()
    } else {
        let (k, m) = name_after(chars, end);
        name_end = m;
        chars[k..m].iter().collect()
    };
    let len = name_end - i;
    if name.is_empty() {
        let w: String = chars[i..end].iter().collect();
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            Span::new(line, col, len as u32),
            msg!("E0223-name-missing", cmd = w),
        ));
        (None, len)
    } else {
        let t = match fx {
            Fx::Vib => T::Vib(name),
            Fx::Detune => T::Detune(name),
            Fx::Arp => T::Arp(name),
        };
        (Some(t), len)
    }
}

/// `@swing` の引数（`8 62` か `off`）を読む。`j` は `@swing` の直後、`i` は `@` の位置。
fn lex_swing(
    chars: &[char],
    j: usize,
    i: usize,
    line: u32,
    col: u32,
    diags: &mut Vec<Diagnostic>,
) -> Lexed {
    let mut k = j;
    let mut words: Vec<String> = Vec::new();
    // 空白をはさんだ最大 2 語（英数字）
    while words.len() < 2 {
        let mut m = k;
        while m < chars.len() && chars[m] == ' ' {
            m += 1;
        }
        let b = m;
        while m < chars.len() && chars[m].is_ascii_alphanumeric() {
            m += 1;
        }
        if m == b {
            break;
        }
        words.push(chars[b..m].iter().collect());
        k = m;
        if words[0] == "off" {
            break;
        }
    }
    let value = match words.as_slice() {
        [w] if w == "off" => Some(None),
        [u, p] => match (u.parse::<u8>(), p.parse::<u8>()) {
            (Ok(unit), Ok(percent))
                if crate::compiler::ast::Swing::UNITS.contains(&unit)
                    && crate::compiler::ast::Swing::PERCENT.contains(&percent) =>
            {
                Some(Some(crate::compiler::ast::Swing { unit, percent }))
            }
            _ => None,
        },
        _ => None,
    };
    let len = k.max(j) - i;
    match value {
        Some(v) => (Some(T::Swing(v)), len),
        None => {
            diags.push(
                Diagnostic::error(
                    codes::BAD_DIRECTIVE_VALUE,
                    Span::new(line, col, len as u32),
                    msg!("E0228-swing"),
                )
                .with_suggestion("@swing 8 62"),
            );
            (None, len)
        }
    }
}

/// `@` + 英小文字のコマンド：`@mark 名前`（マーカー）、`@bar`（小節の頭の確認）と、`@env`・`@vib`・`@detune`・`@arp` の選択。
fn lex_at_command(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let col = i as u32 + 1;
    let mut j = i + 1;
    while j < chars.len() && chars[j].is_ascii_lowercase() {
        j += 1;
    }
    let word: String = chars[i + 1..j].iter().collect();
    if word == "bar" {
        // `@bar` / `@bar 9`：ここが小節の頭（9 小節目の頭）であることを確かめる。音には影響しない。
        // 番号は空白をはさんで書く。数字が続かなければ番号なし（どこかの小節の頭）
        let mut k = j;
        while k < chars.len() && chars[k].is_whitespace() {
            k += 1;
        }
        let mut m = k;
        while m < chars.len() && chars[m].is_ascii_digit() {
            m += 1;
        }
        if m == k {
            return (Some(T::BarCheck(None)), j - i);
        }
        let digits: String = chars[k..m].iter().collect();
        match digits.parse::<u32>() {
            Ok(n) if n >= 1 => (Some(T::BarCheck(Some(n))), m - i),
            _ => {
                diags.push(Diagnostic::error(
                    codes::BAD_BAR_CHECK,
                    Span::new(line, col, (m - i) as u32),
                    msg!("E0231-number", value = digits),
                ));
                (None, m - i)
            }
        }
    } else if word == "layer" {
        // `@layer2 名前` / `@layer3 名前` / `@layer2 off`：このトラックに重ねる層を選ぶ（層 1 はトラック自身）
        lex_layer(chars, j, i, line, col, diags)
    } else if word == "grace" {
        // `@grace 64` / `@grace %20`：前打音の長さ。続く空白は字句に含め、音長を続けて読めるようにする
        let mut k = j;
        while k < chars.len() && chars[k] == ' ' {
            k += 1;
        }
        (Some(T::Grace), k - i)
    } else if word == "swing" {
        // `@swing 8 62` / `@swing off`：このトラックのスウィングを変える
        lex_swing(chars, j, i, line, col, diags)
    } else if word == "mark" {
        // `@mark 名前`：その位置に名前を付ける（マーカー）
        let (k, m) = name_after(chars, j);
        let valid = m > k && chars[k].is_ascii_lowercase();
        if !valid {
            let len = (m.max(j)) - i;
            diags.push(Diagnostic::error(
                codes::BAD_MARKER,
                Span::new(line, col, len as u32),
                msg!("E0229-name-missing"),
            ));
            (None, len)
        } else {
            (Some(T::Mark(chars[k..m].iter().collect())), m - i)
        }
    } else if is_at_word(&word) {
        let (k, m) = name_after(chars, j);
        if m == k {
            let len = j - i;
            let span = Span::new(line, col, len as u32);
            diags.push(if word == "env" {
                Diagnostic::error(
                    codes::BAD_ENVELOPE_NAME,
                    span,
                    msg!("E0220-env-name-missing"),
                )
            } else {
                Diagnostic::error(
                    codes::BAD_EFFECT_DEF,
                    span,
                    msg!("E0223-name-missing", cmd = format!("@{word}")),
                )
            });
            (None, len)
        } else {
            let name: String = chars[k..m].iter().collect();
            let t = match word.as_str() {
                "env" => T::Env(name),
                "vib" => T::Vib(name),
                "arp" => T::Arp(name),
                "duty" => T::Duty(name),
                "wave" => T::Wave(name),
                "fm" => T::Fm(name),
                "wavetable" => T::Wavetable(name),
                _ => T::Detune(name),
            };
            (Some(t), m - i)
        }
    } else {
        let len = j - i;
        diags.push(Diagnostic::error(
            codes::UNKNOWN_CHAR,
            Span::new(line, col, len as u32),
            msg!("E0101-unknown-at-command", word = word),
        ));
        (None, len)
    }
}

/// `@layer2 名前` の `layer` より後ろ（`j` は `layer` の直後）を読む。層の番号（2 か 3）は空白をはさまずに書く。
fn lex_layer(
    chars: &[char],
    j: usize,
    i: usize,
    line: u32,
    col: u32,
    diags: &mut Vec<Diagnostic>,
) -> Lexed {
    let slot = chars.get(j).and_then(|c| c.to_digit(10));
    let digit_end = if slot.is_some() { j + 1 } else { j };
    if !matches!(slot, Some(2 | 3)) || chars.get(digit_end).is_some_and(|c| c.is_ascii_digit()) {
        let mut e = digit_end;
        while e < chars.len() && chars[e].is_ascii_digit() {
            e += 1;
        }
        let len = e - i;
        diags.push(Diagnostic::error(
            codes::BAD_LAYER,
            Span::new(line, col, len as u32),
            msg!("E0232-slot"),
        ));
        return (None, len);
    }
    let slot = slot.unwrap_or(2) as u8;
    let (k, m) = name_after(chars, digit_end);
    if m == k || !chars[k].is_ascii_lowercase() {
        let len = m.max(digit_end) - i;
        diags.push(Diagnostic::error(
            codes::BAD_LAYER,
            Span::new(line, col, len as u32),
            msg!("E0232-name-missing", slot = slot),
        ));
        return (None, len);
    }
    let name: String = chars[k..m].iter().collect();
    let name = (name != "off").then_some(name);
    (Some(T::Layer(slot, name)), m - i)
}

/// `!名前`：ショットを鳴らす。
fn lex_shot(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let mut m = i + 1;
    while m < chars.len() && is_name_char(chars[m]) {
        m += 1;
    }
    let len = m - i;
    if m > i + 1 && chars[i + 1].is_ascii_lowercase() {
        (Some(T::Shot(chars[i + 1..m].iter().collect())), len)
    } else {
        diags.push(Diagnostic::error(
            codes::BAD_SHOT,
            Span::new(line, i as u32 + 1, len as u32),
            msg!("E0230-trigger-name"),
        ));
        (None, len)
    }
}

/// 数。`u32` を超えたら誤りにし、`u32::MAX` として読み進める。
fn lex_number(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let mut j = i;
    let mut v: u64 = 0;
    let mut overflow = false;
    while j < chars.len() && chars[j].is_ascii_digit() {
        v = v * 10 + chars[j].to_digit(10).unwrap_or(0) as u64;
        if v > u32::MAX as u64 {
            overflow = true;
            v = u32::MAX as u64;
        }
        j += 1;
    }
    let len = j - i;
    if overflow {
        diags.push(Diagnostic::error(
            codes::NUMBER_TOO_LARGE,
            Span::new(line, i as u32 + 1, len as u32),
            msg!("E0103-too-large"),
        ));
    }
    (Some(T::Num(v as u32)), len)
}

/// `$名前`：マクロを使う。`${名前}` は引数つきマクロの本文の仮引数。
fn lex_macro_ref(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    if chars.get(i + 1) == Some(&'{') {
        return lex_brace_ref(chars, i, line, diags);
    }
    let mut j = i + 1;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    let len = j - i;
    if j == i + 1 {
        diags.push(Diagnostic::error(
            codes::BAD_MACRO_NAME,
            Span::new(line, i as u32 + 1, 1),
            msg!("E0209-macro-name-missing"),
        ));
        (None, len)
    } else {
        (Some(T::Macro(chars[i + 1..j].iter().collect())), len)
    }
}

/// `${名前}`。名前がない・`}` で閉じていなければ E0237。
fn lex_brace_ref(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let mut j = i + 2;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    let closed = chars.get(j) == Some(&'}');
    let len = j - i + usize::from(closed);
    if closed && j > i + 2 {
        return (Some(T::BraceRef(chars[i + 2..j].iter().collect())), len);
    }
    diags.push(Diagnostic::error(
        codes::BAD_MACRO_ARGS,
        Span::new(line, i as u32 + 1, len as u32),
        msg!("E0237-brace"),
    ));
    (None, len)
}

/// `~名前`：以前のエンベロープの書き方。誤りにして `@env 名前` を案内し、エンベロープとして読み進める。
fn lex_tilde(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let col = i as u32 + 1;
    let mut j = i + 1;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    let len = j - i;
    if j == i + 1 {
        diags.push(Diagnostic::error(
            codes::BAD_ENVELOPE_NAME,
            Span::new(line, col, 1),
            msg!("E0220-tilde-name-missing"),
        ));
        (None, len)
    } else {
        let name: String = chars[i + 1..j].iter().collect();
        diags.push(
            Diagnostic::error(
                codes::OLD_ENVELOPE_SYNTAX,
                Span::new(line, col, len as u32),
                msg!("E0222-tilde-removed"),
            )
            .with_suggestion(format!("@env {}", name)),
        );
        (Some(T::Env(name)), len)
    }
}

/// `%名前=値`：音源のパラメータ。名前は小文字・数字・`_` と、トラックのミキサーの値を選ぶ `mix.` の `.`。
/// 値は数か、名前（小文字で始まり小文字・数字・`_`。`%bus=drums` のバスの名前。どのパラメータに書けるかは展開で確かめる）。
/// 誤りのときは語の終わりまで読み飛ばし、続く誤りを出さない。
fn lex_param(chars: &[char], i: usize, line: u32, diags: &mut Vec<Diagnostic>) -> Lexed {
    let mut j = i + 1;
    while j < chars.len()
        && (chars[j].is_ascii_lowercase()
            || chars[j].is_ascii_digit()
            || chars[j] == '_'
            || chars[j] == '.')
    {
        j += 1;
    }
    let name: String = chars[i + 1..j].iter().collect();
    let mut value: Option<u64> = None;
    let mut word: Option<String> = None;
    if j < chars.len() && chars[j] == '=' {
        let mut k = j + 1;
        if chars.get(k).is_some_and(|c| c.is_ascii_lowercase()) {
            while k < chars.len()
                && (chars[k].is_ascii_lowercase() || chars[k].is_ascii_digit() || chars[k] == '_')
            {
                k += 1;
            }
            word = Some(chars[j + 1..k].iter().collect());
            value = Some(0);
        } else {
            let mut v: u64 = 0;
            while k < chars.len() && chars[k].is_ascii_digit() {
                v = (v * 10 + chars[k].to_digit(10).unwrap_or(0) as u64).min(u32::MAX as u64 + 1);
                k += 1;
            }
            if k > j + 1 {
                value = Some(v);
            }
        }
        j = k;
    }
    // 名前は小文字で始まり、`.` は `mix.` の後ろに 1 つだけ（`mix.pan`）
    let ok_name = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && match name.split_once('.') {
            None => true,
            Some((head, rest)) => {
                head == "mix"
                    && rest.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                    && !rest.contains('.')
            }
        };
    if value.is_none() || !ok_name {
        // 誤りのときは語の終わりまで読み飛ばし、続く誤りを出さない
        while j < chars.len() && !chars[j].is_whitespace() {
            j += 1;
        }
    }
    let len = j - i;
    match value {
        Some(v) if ok_name && v <= u32::MAX as u64 => (Some(T::Param(name, v as u32, word)), len),
        _ => {
            diags.push(
                Diagnostic::error(
                    codes::BAD_PARAM_SYNTAX,
                    Span::new(line, i as u32 + 1, len as u32),
                    msg!("E0219-param-syntax"),
                )
                .with_suggestion(format!(
                    "%{}=0",
                    if ok_name { name.as_str() } else { "env" }
                )),
            );
            (None, len)
        }
    }
}
