//! 音量エンベロープの定義（`@env 名前 = { … }`）：値（0〜15）とフレーム数の並び、ループ `|` と
//! リリース `/` の位置。
//!
//! 値とフレーム数の上限（`ENV_MAX_VALUE`・`ENV_MAX_FRAMES`）はバイナリの 1 バイト（4 ビットずつ）に
//! 合わせる。

use super::*;

/// エンベロープの段の値の最大。
pub(super) const ENV_MAX_VALUE: u32 = 15;

/// エンベロープの1段のフレーム数の最大。
pub(super) const ENV_MAX_FRAMES: u32 = 255;

/// 数字だけの語を読む。数字でない文字があれば `None`、大きすぎれば `u32::MAX`。
pub(super) fn parse_digits(s: &str) -> Option<u32> {
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(
        s.parse::<u64>()
            .map_or(u32::MAX, |v| v.min(u32::MAX as u64) as u32),
    )
}

/// `~名前 = 値 …` か `@env 名前 = 値 …` の行を読む。`start` は行頭の記号の位置、`name_at` は名前の先頭。誤りがあれば診断を積んで `None`。
pub(super) fn envelope_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<EnvelopeDef> {
    let mut j = name_at;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    let name: String = chars[name_at..j].iter().collect();
    let name_span = Span::new(line, start as u32 + 1, (j - start) as u32);
    let mut k = j;
    while k < chars.len() && chars[k].is_whitespace() {
        k += 1;
    }
    if k >= chars.len() || chars[k] != '=' {
        let rest: String = chars[start..].iter().collect();
        diags.push(
            Diagnostic::error(
                codes::BAD_ENVELOPE_DEF,
                Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
                if chars[start] == '@' {
                    msg!("E0221-env-at-line-start")
                } else {
                    msg!("E0221-tilde-at-line-start")
                },
            )
            .with_suggestion(format!("A {}", rest.trim_end())),
        );
        return None;
    }
    if name.is_empty() {
        diags.push(Diagnostic::error(
            codes::BAD_ENVELOPE_NAME,
            name_span,
            msg!("E0220-tilde-name-missing"),
        ));
        return None;
    }

    let mut steps: Vec<EnvelopeStep> = Vec::new();
    let mut loop_at: Option<(usize, Span)> = None;
    let mut release_at: Option<(usize, Span)> = None;
    let mut ok = true;
    let mut i = k + 1;
    let bad = |diags: &mut Vec<Diagnostic>, span: Span, msg: Message| {
        diags.push(Diagnostic::error(codes::BAD_ENVELOPE_DEF, span, msg));
    };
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
        let sp = Span::new(line, b as u32 + 1, (i - b) as u32);
        match word.as_str() {
            "*" => {
                if loop_at.is_some() {
                    ok = false;
                    bad(diags, sp, msg!("E0221-loop-twice"));
                } else if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, msg!("E0221-loop-after-release"));
                } else {
                    loop_at = Some((steps.len(), sp));
                }
            }
            "/" => {
                if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, msg!("E0221-release-twice"));
                } else {
                    release_at = Some((steps.len(), sp));
                }
            }
            _ => {
                let (v, f) = match word.split_once(':') {
                    Some((v, f)) => (v, Some(f)),
                    None => (word.as_str(), None),
                };
                let value = parse_digits(v);
                let frames = match f {
                    Some(f) => parse_digits(f),
                    None => Some(1),
                };
                let (Some(value), Some(frames)) = (value, frames) else {
                    ok = false;
                    let mut d = Diagnostic::error(
                        codes::BAD_ENVELOPE_DEF,
                        sp,
                        msg!("E0221-unreadable", word = word),
                    );
                    let spaced: String = word
                        .replace('*', " * ")
                        .replace('/', " / ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    if spaced != word {
                        d = d.with_suggestion(spaced);
                    }
                    diags.push(d);
                    continue;
                };
                if value > ENV_MAX_VALUE {
                    ok = false;
                    diags.push(
                        Diagnostic::error(
                            codes::OUT_OF_RANGE,
                            sp,
                            msg!("E0301-envelope-value", value = value),
                        )
                        .with_suggestion(match f {
                            Some(f) => format!("15:{}", f),
                            None => "15".into(),
                        }),
                    );
                    continue;
                }
                if !(1..=ENV_MAX_FRAMES).contains(&frames) {
                    ok = false;
                    diags.push(
                        Diagnostic::error(
                            codes::OUT_OF_RANGE,
                            sp,
                            msg!("E0301-frames", frames = frames),
                        )
                        .with_suggestion(format!(
                            "{}:{}",
                            value,
                            frames.clamp(1, ENV_MAX_FRAMES)
                        )),
                    );
                    continue;
                }
                steps.push(EnvelopeStep {
                    value: value as u8,
                    frames: frames as u8,
                });
            }
        }
    }
    // 誤りのある定義も名前だけは登録し、使う側で「定義されていない」を重ねて出さない
    let failed = |name: String| {
        Some(EnvelopeDef {
            name,
            steps: Vec::new(),
            loop_at: None,
            release_at: None,
            span: name_span,
        })
    };
    if !ok {
        return failed(name);
    }
    let whole = Span::new(line, start as u32 + 1, (chars.len() - start) as u32);
    let sustain = release_at.map_or(steps.len(), |(r, _)| r);
    if sustain == 0 {
        bad(
            diags,
            release_at.map_or(whole, |(_, s)| s),
            msg!("E0221-no-hold-values"),
        );
        return failed(name);
    }
    if let Some((l, sp)) = loop_at {
        if l >= sustain {
            bad(diags, sp, msg!("E0221-loop-empty"));
            return failed(name);
        }
    }
    if let Some((r, sp)) = release_at {
        if r >= steps.len() {
            bad(diags, sp, msg!("E0221-release-empty"));
            return failed(name);
        }
    }
    Some(EnvelopeDef {
        name,
        steps,
        loop_at: loop_at.map(|(l, _)| l),
        release_at: release_at.map(|(r, _)| r),
        span: name_span,
    })
}
