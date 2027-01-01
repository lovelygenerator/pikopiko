//! 音量エンベロープの定義（`@env 名前 = 値 …`）と音色のエンベロープの定義（`@duty 名前 = 値 …`）：
//! 値（0〜15）とフレーム数の並び、繰り返し `*` と余韻 `/` の位置。2 つは段の読み方が同じで、誤りの
//! 文とコードだけが違う（`@env` は E0220・E0221、`@duty` はほかのエフェクトと同じ E0223・E0224）。
//!
//! 段の並びの読み方（`値[:フレーム数]`・`*`・`/` の置き方と、持続部・繰り返し・余韻に段があるかの
//! 確かめ）は `scan_steps` にまとめ、音程エフェクトの `@detune`・`@arp`（`effects.rs`）も使う。
//! 違うのは値の読み方と誤りの文（`StepTexts`）だけ。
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
    let at = chars[start] == '@';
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
                if at {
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
            if at {
                msg!("E0220-env-name-missing")
            } else {
                msg!("E0220-tilde-name-missing")
            },
        ));
        return None;
    }
    let list = level_steps(chars, start, k + 1, line, Level::Volume, diags);
    Some(EnvelopeDef {
        name,
        steps: list.steps,
        loop_at: list.loop_at,
        release_at: list.release_at,
        span: name_span,
    })
}

/// `@duty 名前 = 値 …` の行を読む。段の書き方は `@env` と同じだが、名前の誤り・`off`・行頭の形の
/// 誤りは、ほかのエフェクトの定義（`@vib` など）と同じ E0223・E0224 にする（トラックで名前を
/// 書き忘れたとき・定義がないとき・重複したときも、エフェクトと同じ E0223・E0409・E0410）。
pub(super) fn duty_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<EnvelopeDef> {
    let (name, name_span, from) = effect_head(chars, start, name_at, line, "@duty", diags)?;
    let list = level_steps(chars, start, from, line, Level::Duty, diags);
    Some(EnvelopeDef {
        name,
        steps: list.steps,
        loop_at: list.loop_at,
        release_at: list.release_at,
        span: name_span,
    })
}

/// 段の値が 0〜15 の定義の種類。誤りの文とコードだけが違う。
#[derive(Clone, Copy, PartialEq)]
enum Level {
    /// 音量エンベロープ（`@env`）。並びの誤りは E0221。
    Volume,
    /// 音色のエンベロープ（`@duty`）。並びの誤りはエフェクトと同じ E0223。
    Duty,
}

/// `=` の後ろの段（`値[:フレーム数]`、値は 0〜15）を読む。誤りのある定義も名前だけは登録し、
/// 使う側で「定義されていない」を重ねて出さないので、誤りがあれば段のない並びを返す。
fn level_steps(
    chars: &[char],
    start: usize,
    from: usize,
    line: u32,
    level: Level,
    diags: &mut Vec<Diagnostic>,
) -> StepList<EnvelopeStep> {
    let texts = match level {
        Level::Volume => StepTexts {
            code: codes::BAD_ENVELOPE_DEF,
            loop_twice: msg!("E0221-loop-twice"),
            loop_after_release: msg!("E0221-loop-after-release"),
            release_twice: msg!("E0221-release-twice"),
            no_hold_values: msg!("E0221-no-hold-values"),
            loop_empty: msg!("E0221-loop-empty"),
            release_empty: msg!("E0221-release-empty"),
        },
        Level::Duty => StepTexts {
            code: codes::BAD_EFFECT_DEF,
            loop_twice: msg!("E0223-loop-twice", label = term("duty")),
            loop_after_release: msg!("E0223-loop-after-release"),
            release_twice: msg!("E0223-release-twice", label = term("duty")),
            no_hold_values: msg!("E0223-no-hold-values", label = term("duty")),
            loop_empty: msg!("E0223-loop-empty"),
            release_empty: msg!("E0223-release-empty"),
        },
    };
    let list = scan_steps(chars, start, from, line, &texts, diags, |w, diags| {
        let (Some(value), Some(frames)) = (parse_digits(w.value), w.frames) else {
            let mut d = match level {
                Level::Volume => Diagnostic::error(
                    codes::BAD_ENVELOPE_DEF,
                    w.span,
                    msg!("E0221-unreadable", word = w.word),
                ),
                Level::Duty => Diagnostic::error(
                    codes::BAD_EFFECT_DEF,
                    w.span,
                    msg!(
                        "E0223-unreadable",
                        word = w.word,
                        value_name = term("tone-number")
                    ),
                ),
            };
            let spaced: String = w
                .word
                .replace('*', " * ")
                .replace('/', " / ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            if spaced != w.word {
                d = d.with_suggestion(spaced);
            }
            diags.push(d);
            return None;
        };
        if value > ENV_MAX_VALUE {
            diags.push(
                Diagnostic::error(
                    codes::OUT_OF_RANGE,
                    w.span,
                    match level {
                        Level::Volume => msg!("E0301-envelope-value", value = value),
                        Level::Duty => msg!("E0301-duty-value", value = value),
                    },
                )
                .with_suggestion(match w.frames_text {
                    Some(f) => format!("15:{}", f),
                    None => "15".into(),
                }),
            );
            return None;
        }
        let frames = check_frames(frames, value, w.span, diags)?;
        Some(EnvelopeStep {
            value: value as u8,
            frames,
        })
    });
    list.unwrap_or_default()
}

/// 段の並び（`@env`・`@duty`・`@detune`・`@arp`）の誤りの文。段の読み方は同じで、文とコードだけが
/// 音量エンベロープ（E0221）と音程エフェクト（E0223）で違う。
pub(super) struct StepTexts {
    /// 並びの誤り（`*`・`/` の置き方、読めない段）のコード。値の範囲の誤りはどれも E0301。
    pub(super) code: &'static str,
    /// `*` を 2 回書いた。
    pub(super) loop_twice: Message,
    /// `/` の後に `*` を書いた。
    pub(super) loop_after_release: Message,
    /// `/` を 2 回書いた。
    pub(super) release_twice: Message,
    /// 持続部（`/` の前）に段がない。
    pub(super) no_hold_values: Message,
    /// `*` から持続部の終わりまでに段がない。
    pub(super) loop_empty: Message,
    /// `/` の後に段がない。
    pub(super) release_empty: Message,
}

/// 段の語 1 つ（`値` か `値:フレーム数`）。値の読み方は定義の種類ごとに違うので、[`scan_steps`] が
/// 分けて渡す。
pub(super) struct StepWord<'w> {
    /// 語そのもの。
    pub(super) word: &'w str,
    /// `:` の前（値）。
    pub(super) value: &'w str,
    /// `:` の後ろ（書かなければ `None`）。
    pub(super) frames_text: Option<&'w str>,
    /// フレーム数（書かなければ 1、数字でなければ `None`。範囲は [`check_frames`] で確かめる）。
    pub(super) frames: Option<u32>,
    /// 語の位置。
    pub(super) span: Span,
}

/// 読んだ段の並び。`loop_at`・`release_at` は `steps` の何番目の手前か。
pub(super) struct StepList<T> {
    pub(super) steps: Vec<T>,
    pub(super) loop_at: Option<usize>,
    pub(super) release_at: Option<usize>,
}

impl<T> Default for StepList<T> {
    fn default() -> Self {
        StepList {
            steps: Vec::new(),
            loop_at: None,
            release_at: None,
        }
    }
}

/// 定義行の `=` の後ろ（`from` から行末まで）の段の並びを読む。`*`（繰り返しの始まり）と `/`
/// （余韻の始まり）の置き方はここで確かめ、ほかの語は `step` に渡して 1 段にする（読めない・範囲の
/// 外なら、`step` が診断を積んで `None`）。最後に、持続部・繰り返し・余韻に段があるかを確かめる。
/// 誤りが 1 つでもあれば `None`（全部の語を読んでから。1 行の誤りをまとめて出すため）。`start` は
/// 行頭の記号の位置（段がまったくないときの誤りの位置に使う）。
pub(super) fn scan_steps<T>(
    chars: &[char],
    start: usize,
    from: usize,
    line: u32,
    texts: &StepTexts,
    diags: &mut Vec<Diagnostic>,
    mut step: impl FnMut(StepWord<'_>, &mut Vec<Diagnostic>) -> Option<T>,
) -> Option<StepList<T>> {
    let mut steps: Vec<T> = Vec::new();
    let mut loop_at: Option<(usize, Span)> = None;
    let mut release_at: Option<(usize, Span)> = None;
    let mut ok = true;
    let mut i = from;
    let bad = |diags: &mut Vec<Diagnostic>, span: Span, msg: &Message| {
        diags.push(Diagnostic::error(texts.code, span, msg.clone()));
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
                    bad(diags, sp, &texts.loop_twice);
                } else if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, &texts.loop_after_release);
                } else {
                    loop_at = Some((steps.len(), sp));
                }
            }
            "/" => {
                if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, &texts.release_twice);
                } else {
                    release_at = Some((steps.len(), sp));
                }
            }
            _ => {
                let (value, frames_text) = match word.split_once(':') {
                    Some((v, f)) => (v, Some(f)),
                    None => (word.as_str(), None),
                };
                let w = StepWord {
                    word: &word,
                    value,
                    frames_text,
                    frames: match frames_text {
                        Some(f) => parse_digits(f),
                        None => Some(1),
                    },
                    span: sp,
                };
                match step(w, diags) {
                    Some(s) => steps.push(s),
                    None => ok = false,
                }
            }
        }
    }
    if !ok {
        return None;
    }
    let whole = Span::new(line, start as u32 + 1, (chars.len() - start) as u32);
    let sustain = release_at.map_or(steps.len(), |(r, _)| r);
    if sustain == 0 {
        bad(
            diags,
            release_at.map_or(whole, |(_, s)| s),
            &texts.no_hold_values,
        );
        return None;
    }
    if let Some((l, sp)) = loop_at {
        if l >= sustain {
            bad(diags, sp, &texts.loop_empty);
            return None;
        }
    }
    if let Some((r, sp)) = release_at {
        if r >= steps.len() {
            bad(diags, sp, &texts.release_empty);
            return None;
        }
    }
    Some(StepList {
        steps,
        loop_at: loop_at.map(|(l, _)| l),
        release_at: release_at.map(|(r, _)| r),
    })
}

/// 段のフレーム数が 1〜[`ENV_MAX_FRAMES`] か確かめる。外れたら E0301（`値:直した数` を案内）を積んで
/// `None`。`value` は案内に書く段の値。
pub(super) fn check_frames(
    frames: u32,
    value: impl core::fmt::Display,
    span: Span,
    diags: &mut Vec<Diagnostic>,
) -> Option<u8> {
    if (1..=ENV_MAX_FRAMES).contains(&frames) {
        return Some(frames as u8);
    }
    diags.push(
        Diagnostic::error(
            codes::OUT_OF_RANGE,
            span,
            msg!("E0301-frames", frames = frames),
        )
        .with_suggestion(format!("{}:{}", value, frames.clamp(1, ENV_MAX_FRAMES))),
    );
    None
}
