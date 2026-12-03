//! ウェーブテーブルの定義（`@wavetable 名前 [lofi] = 波形の名前 …`）。
//!
//! 何のためにあるか：`@wave` の 32 点の波形を何枚か並べて 1 つの表にし、`va` のウェーブテーブル
//! （`@13`）で `wt_pos` を動かして波形の間を移れるようにする（8 ビットの波形メモリを持つシンセの
//! 「波形を順に変える」音作り）。ここでは名前と並びを読むだけで、波形の名前は使うときに引く
//! （`@wave` の定義が後ろの行や読み込んだものにあってもよいように）。
//!
//! 書き方の誤りは E0223（並べた数が 2〜[`MAX_WAVETABLE_WAVES`] の外・名前として読めない語）。
//! 名前の前の `lofi` は組み直し方の指定（[`WavetableDef::lofi`]）。

use super::*;
use crate::compiler::ast::MAX_WAVETABLE_WAVES;

/// `@wavetable 名前 [lofi] = 波形の名前 …` の行を読む。`name_at` は名前の始まり。
pub(super) fn wavetable_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<WavetableDef> {
    // 名前の後ろの `lofi` は同じ長さの空白に置き換えて、ほかの定義と同じ頭の読み方に通す
    // （位置は変わらないので、後ろの語の位置もそのまま使える）
    let mut head: Vec<char> = chars.to_vec();
    let mut j = name_at;
    while j < head.len() && is_name_char(head[j]) {
        j += 1;
    }
    let mut k = j;
    while k < head.len() && head[k].is_whitespace() {
        k += 1;
    }
    let lofi = head[k..].starts_with(&['l', 'o', 'f', 'i'])
        && head.get(k + 4).is_none_or(|c| !is_name_char(*c));
    if lofi {
        head[k..k + 4].iter_mut().for_each(|c| *c = ' ');
    }
    let (name, name_span, mut i) = effect_head(&head, start, name_at, line, "@wavetable", diags)?;
    let mut waves: Vec<(String, Span)> = Vec::new();
    let mut ok = true;
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let b = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        let word: String = chars[b..i].iter().collect();
        let span = Span::new(line, b as u32 + 1, (i - b) as u32);
        if !word.chars().all(is_name_char) {
            ok = false;
            diags.push(Diagnostic::error(
                codes::BAD_EFFECT_DEF,
                span,
                msg!("E0223-wavetable-not-name", word = word),
            ));
            continue;
        }
        waves.push((word, span));
    }
    if ok && !(2..=MAX_WAVETABLE_WAVES).contains(&waves.len()) {
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
            msg!(
                "E0223-wavetable-count",
                count = waves.len(),
                min = 2,
                max = MAX_WAVETABLE_WAVES
            ),
        ));
        ok = false;
    }
    // 誤りがあっても名前は登録し、使う側で「定義されていない」を重ねて出さない（`@wave` と同じ）
    if !ok {
        waves.clear();
    }
    Some(WavetableDef {
        name,
        lofi,
        waves,
        span: name_span,
    })
}
