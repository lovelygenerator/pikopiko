//! FM 音源の音色の定義（`@fm 名前 = ALG FB / AR DR SR RR SL TL KS ML DT AM / …`）。
//!
//! 値は [`PATCH_LEN`](pikopiko_runtime::PATCH_LEN) 個（アルゴリズム・帰還と、オペレーター 1〜4 の
//! 10 個ずつ）。並びと範囲は FM 音源の音色表の一般的なもの。`/` は読みやすくするための区切りで、
//! 数の間のどこにあってもなくてもよい（数えない）。数が違う・数でない・範囲外の定義は診断を出すが、
//! 名前だけは登録し、使う側で「定義されていない」を重ねて出さない。

use super::*;

/// 値ごとの名前と上限（並びの位置で決まる。0・1 がアルゴリズムと帰還、続いてオペレーターの 10 個 × 4）。
/// 表の正本は `pikopiko_runtime` の [`patch_field`](pikopiko_runtime::patch_field)（音源がバイト列を範囲に
/// 収める処理と同じ表）なので、ここでは書き写さない。`i` は検査済みの数（[`PATCH_LEN`](pikopiko_runtime::PATCH_LEN)
/// 個）の中の位置。
fn field(i: usize) -> (&'static str, u8) {
    pikopiko_runtime::patch_field(i).unwrap_or(("", 0))
}

pub(super) fn fm_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<FmDef> {
    const LEN: usize = pikopiko_runtime::PATCH_LEN;
    let (name, name_span, mut i) = effect_head(chars, start, name_at, line, "@fm", diags)?;
    // 空白と `/` で区切った語
    let mut words: Vec<(String, Span)> = Vec::new();
    let sep = |c: char| c.is_whitespace() || c == '/';
    while i < chars.len() {
        if sep(chars[i]) {
            i += 1;
            continue;
        }
        let b = i;
        while i < chars.len() && !sep(chars[i]) {
            i += 1;
        }
        words.push((
            chars[b..i].iter().collect(),
            Span::new(line, b as u32 + 1, (i - b) as u32),
        ));
    }
    let def = |values| {
        Some(FmDef {
            name: name.clone(),
            values,
            span: name_span,
        })
    };
    if words.len() != LEN {
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
            msg!("E0223-fm-count", count = words.len(), need = LEN),
        ));
        return def([0; LEN]);
    }
    let mut values = [0u8; LEN];
    let mut ok = true;
    for (k, (slot, (w, sp))) in values.iter_mut().zip(words.iter()).enumerate() {
        let (what, max) = field(k);
        match w.parse::<i64>() {
            Err(_) => {
                ok = false;
                diags.push(Diagnostic::error(
                    codes::BAD_EFFECT_DEF,
                    *sp,
                    msg!("E0223-fm-not-number", word = w),
                ));
            }
            Ok(v) if !(0..=i64::from(max)).contains(&v) => {
                ok = false;
                diags.push(
                    Diagnostic::error(
                        codes::OUT_OF_RANGE,
                        *sp,
                        msg!("E0301-fm", field = what, value = v, min = 0, max = max),
                    )
                    .with_suggestion(v.clamp(0, i64::from(max)).to_string()),
                );
            }
            Ok(v) => *slot = v as u8,
        }
    }
    if !ok {
        return def([0; LEN]);
    }
    def(values)
}
