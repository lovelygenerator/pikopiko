//! 波形メモリの波形の定義（`@wave 名前 = 値×32`）。
//!
//! 値は符号つき 8 ビット（-128〜127）で、ちょうど [`WAVE_LEN`](pikopiko_runtime::WAVE_LEN) 個。
//! 数が違う・数でない・範囲外の定義は診断を出すが、名前だけは登録し、使う側で「定義されていない」を
//! 重ねて出さない。

use super::*;

pub(super) fn wave_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<WaveDef> {
    let (name, name_span, mut i) = effect_head(chars, start, name_at, line, "@wave", diags)?;
    let mut words: Vec<(String, Span)> = Vec::new();
    while i < chars.len() {
        if chars[i].is_whitespace() {
            i += 1;
            continue;
        }
        let b = i;
        while i < chars.len() && !chars[i].is_whitespace() {
            i += 1;
        }
        words.push((
            chars[b..i].iter().collect(),
            Span::new(line, b as u32 + 1, (i - b) as u32),
        ));
    }
    let mut values = [0i8; pikopiko_runtime::WAVE_LEN];
    let fail = |values| {
        Some(WaveDef {
            name: name.clone(),
            values,
            span: name_span,
        })
    };
    if words.len() != pikopiko_runtime::WAVE_LEN {
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
            msg!(
                "E0223-wave-count",
                count = words.len(),
                need = pikopiko_runtime::WAVE_LEN
            ),
        ));
        return fail(values);
    }
    let mut ok = true;
    for (slot, (w, sp)) in values.iter_mut().zip(words.iter()) {
        match w.parse::<i64>() {
            Err(_) => {
                ok = false;
                diags.push(Diagnostic::error(
                    codes::BAD_EFFECT_DEF,
                    *sp,
                    msg!("E0223-wave-not-number", word = w),
                ));
            }
            Ok(v) if !(-128..=128 - 1).contains(&v) => {
                ok = false;
                diags.push(
                    Diagnostic::error(
                        codes::OUT_OF_RANGE,
                        *sp,
                        msg!("E0301-wave", value = v, min = -128, max = 127),
                    )
                    .with_suggestion(v.clamp(-128, 127).to_string()),
                );
            }
            Ok(v) => *slot = v as i8,
        }
    }
    if !ok {
        return fail([0i8; pikopiko_runtime::WAVE_LEN]);
    }
    fail(values)
}
