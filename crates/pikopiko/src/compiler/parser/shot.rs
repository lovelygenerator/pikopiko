//! ショットの定義（`@shot 名前 = { … }`）の頭の部分と、定義の本文をそのままの文字列で取り出す処理。
//!
//! ショットの中身は曲を作るときに別に翻訳するので、ここでは名前と範囲だけを読む。

use super::*;

/// `@shot 名前 [duck] = 音源 …` の頭を読む。`word_end` は `@shot` の直後。
/// (名前, duck, 音源, 音源の位置, 定義の位置, 中身の MML の始まり) を返す。
pub(super) fn shot_head(
    chars: &[char],
    start: usize,
    word_end: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<(String, bool, String, Span, Span, usize)> {
    let skip = |mut k: usize| {
        while k < chars.len() && chars[k].is_whitespace() {
            k += 1;
        }
        k
    };
    let k = skip(word_end);
    let mut m = k;
    while m < chars.len() && is_name_char(chars[m]) {
        m += 1;
    }
    if m == k || !chars[k].is_ascii_lowercase() {
        diags.push(Diagnostic::error(
            codes::BAD_SHOT,
            Span::new(line, start as u32 + 1, (m.max(word_end) - start) as u32),
            msg!("E0230-name-missing"),
        ));
        return None;
    }
    let name: String = chars[k..m].iter().collect();
    let span = Span::new(line, start as u32 + 1, (m - start) as u32);
    let mut p = skip(m);
    let mut duck = false;
    let mut w = p;
    while w < chars.len() && chars[w].is_ascii_lowercase() {
        w += 1;
    }
    if chars[p..w].iter().collect::<String>() == "duck" {
        duck = true;
        p = skip(w);
    }
    if chars.get(p) != Some(&'=') {
        diags.push(Diagnostic::error(
            codes::BAD_SHOT,
            span,
            msg!("E0230-eq-missing", name = name),
        ));
        return None;
    }
    let s = skip(p + 1);
    let mut e = s;
    while e < chars.len() && (chars[e].is_ascii_alphanumeric() || chars[e] == '-') {
        e += 1;
    }
    if e == s || !chars[s].is_ascii_lowercase() {
        diags.push(Diagnostic::error(
            codes::BAD_SHOT,
            span,
            msg!("E0230-synth-missing", name = name),
        ));
        return None;
    }
    let synth: String = chars[s..e].iter().collect();
    let synth_span = Span::new(line, s as u32 + 1, (e - s) as u32);
    Some((name, duck, synth, synth_span, span, e))
}

/// 基準tick数に付点を `dots` 個つけても整数で表せるか。
pub(crate) fn dots_ok(base: u32, dots: u8) -> bool {
    dots < 31 && base % (1u32 << dots) == 0
}

pub(super) fn cmd_text(t: &T) -> String {
    match t {
        T::Note(c) => c.to_string(),
        T::Plus => "+".into(),
        T::Minus => "-".into(),
        T::Rest => "r".into(),
        T::Num(v) => v.to_string(),
        T::Dot => ".".into(),
        T::Amp => "&".into(),
        T::Caret => "^".into(),
        T::O => "o".into(),
        T::Gt => ">".into(),
        T::Lt => "<".into(),
        T::L => "l".into(),
        T::Tempo => "t".into(),
        T::V => "v".into(),
        T::K => "k".into(),
        T::Q => "q".into(),
        T::At => "@".into(),
        T::LBr => "[".into(),
        T::RBr => "]".into(),
        T::LCurly => "{".into(),
        T::RCurly => "}".into(),
        T::Quote => "'".into(),
        T::Bar => "|".into(),
        T::Star => "*".into(),
        T::Percent => "%".into(),
        T::Comma => ",".into(),
        T::Colon => ":".into(),
        T::OrnamentName(n) => format!(":{}", n),
        T::LParen => "(".into(),
        T::RParen => ")".into(),
        T::Grace => "@grace".into(),
        T::Macro(n) => format!("${}", n),
        T::BraceRef(n) => format!("${{{}}}", n),
        T::Param(n, _, Some(w)) => format!("%{}={}", n, w),
        T::Param(n, v, None) => format!("%{}={}", n, v),
        T::Env(n) => format!("@env {}", n),
        T::Vib(n) => format!("@vib {}", n),
        T::Detune(n) => format!("@detune {}", n),
        T::Arp(n) => format!("@arp {}", n),
        T::Duty(n) => format!("@duty {}", n),
        T::Wave(n) => format!("@wave {}", n),
        T::Fm(n) => format!("@fm {}", n),
        T::Wavetable(n) => format!("@wavetable {}", n),
        T::Mark(n) => format!("@mark {}", n),
        T::Layer(slot, n) => format!("@layer{} {}", slot, n.as_deref().unwrap_or("off")),
        T::Swing(None) => "@swing off".into(),
        T::Swing(Some(s)) => format!("@swing {} {}", s.unit, s.percent),
        T::BarCheck(None) => "@bar".into(),
        T::BarCheck(Some(n)) => format!("@bar {}", n),
        T::Shot(n) => format!("!{}", n),
    }
}
