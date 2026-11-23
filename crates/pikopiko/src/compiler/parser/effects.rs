//! 音程エフェクトの定義：ビブラート（`@vib`）、デチューン（`@detune`）、アルペジオ（`@arp`）。
//!
//! 共通の頭（名前と `=`、同じ名前の定義の重なり）は `effect_head`・`dup_effect`、段の並びは
//! `steps_def`（`StepKind` でデチューン（セント）とアルペジオ（半音）を分ける）。

use super::*;

pub(super) fn dup_effect(cmd: &str, name: &str, span: Span, prev_line: u32) -> Diagnostic {
    Diagnostic::error(
        codes::DUPLICATE_EFFECT,
        span,
        msg!("E0410-duplicate", cmd = cmd, name = name, line = prev_line),
    )
}

/// `@vib` / `@detune` / `@arp` の定義行の頭（`名前 =`）を読む。`=` の位置の次を返す。
/// 誤りがあれば診断を積んで `None`。
pub(super) fn effect_head(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    cmd: &str,
    diags: &mut Vec<Diagnostic>,
) -> Option<(String, Span, usize)> {
    let mut j = name_at;
    while j < chars.len() && is_name_char(chars[j]) {
        j += 1;
    }
    let name: String = chars[name_at..j].iter().collect();
    let name_span = Span::new(line, start as u32 + 1, (j - start) as u32);
    if name.is_empty() {
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            name_span,
            msg!("E0223-name-missing", cmd = cmd),
        ));
        return None;
    }
    let mut k = j;
    while k < chars.len() && chars[k].is_whitespace() {
        k += 1;
    }
    if k >= chars.len() || chars[k] != '=' {
        let rest: String = chars[start..].iter().collect();
        diags.push(
            Diagnostic::error(
                codes::BAD_EFFECT_DEF,
                Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
                msg!("E0223-at-line-start", cmd = cmd),
            )
            .with_suggestion(format!("A {}", rest.trim_end())),
        );
        return None;
    }
    if name == "off" {
        diags.push(Diagnostic::error(
            codes::RESERVED_EFFECT_NAME,
            name_span,
            msg!("E0224-reserved"),
        ));
        return None;
    }
    Some((name, name_span, k + 1))
}

/// `@vib 名前 = 遅れ 速さ 深さ` の行を読む。
pub(super) fn vibrato_def(
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<VibratoDef> {
    let (name, name_span, mut i) = effect_head(chars, start, name_at, line, "@vib", diags)?;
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
    let whole = Span::new(line, start as u32 + 1, (chars.len() - start) as u32);
    if words.len() != 3 {
        diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            whole,
            msg!("E0223-vib-count"),
        ));
        return Some(VibratoDef {
            name,
            delay: 0,
            speed: 1,
            depth: 0,
            span: name_span,
        });
    }
    // (名前, 最小, 最大)
    let fields = [
        (term("delay"), 0u32, 255u32),
        (term("speed"), 1, 200),
        (term("depth"), 0, 200),
    ];
    let mut vals = [0u32; 3];
    let mut ok = true;
    for (n, ((label, lo, hi), (w, sp))) in fields.iter().zip(words.iter()).enumerate() {
        match parse_digits(w) {
            None => {
                ok = false;
                diags.push(Diagnostic::error(
                    codes::BAD_EFFECT_DEF,
                    *sp,
                    msg!("E0223-vib-not-number", word = w, label = label),
                ));
            }
            Some(v) if v < *lo || v > *hi => {
                ok = false;
                diags.push(
                    Diagnostic::error(
                        codes::OUT_OF_RANGE,
                        *sp,
                        msg!("E0301-vib", label = label, value = v, min = lo, max = hi),
                    )
                    .with_suggestion(v.clamp(*lo, *hi).to_string()),
                );
            }
            Some(v) => vals[n] = v,
        }
    }
    if !ok {
        // 誤りのある定義も名前だけは登録し、使う側で「定義されていない」を重ねて出さない
        return Some(VibratoDef {
            name,
            delay: 0,
            speed: 1,
            depth: 0,
            span: name_span,
        });
    }
    Some(VibratoDef {
        name,
        delay: vals[0] as u8,
        speed: vals[1] as u8,
        depth: vals[2] as u8,
        span: name_span,
    })
}

/// デチューンの値の範囲（セント、±4 オクターブ）。
pub(super) const DETUNE_MAX_CENTS: i32 = 4800;

/// アルペジオの値の範囲（半音）。
pub(super) const ARP_MAX_SEMITONES: i32 = 48;

/// 段の並びで書く音程エフェクトの種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepKind {
    /// `@detune`：値はセント。
    Detune,
    /// `@arp`：値は半音（`DetuneStep::cents` には × 100 して入れる）。
    Arp,
}

impl StepKind {
    pub(super) fn cmd(self) -> &'static str {
        match self {
            StepKind::Detune => "@detune",
            StepKind::Arp => "@arp",
        }
    }
    pub(super) fn label(self) -> DiagArg {
        match self {
            StepKind::Detune => term("detune"),
            StepKind::Arp => term("arpeggio"),
        }
    }
    /// 段の値の呼び名。
    pub(super) fn value(self) -> DiagArg {
        match self {
            StepKind::Detune => term("cent-value"),
            StepKind::Arp => term("semitone-value"),
        }
    }
    pub(super) fn max(self) -> i32 {
        match self {
            StepKind::Detune => DETUNE_MAX_CENTS,
            StepKind::Arp => ARP_MAX_SEMITONES,
        }
    }
    pub(super) fn unit(self) -> DiagArg {
        match self {
            StepKind::Detune => term("cents"),
            StepKind::Arp => term("semitones"),
        }
    }
    /// 書いた値を `DetuneStep::cents` の値にする。
    pub(super) fn cents(self, v: i32) -> i16 {
        match self {
            StepKind::Detune => v as i16,
            StepKind::Arp => (v * 100) as i16,
        }
    }
}

/// `@detune 名前 = セント値 …` / `@arp 名前 = 半音値 …` の行を読む。段は `値` か `値:フレーム数`、
/// ほかに `*`（繰り返し）と `/`（余韻）が書ける。
pub(super) fn steps_def(
    kind: StepKind,
    chars: &[char],
    start: usize,
    name_at: usize,
    line: u32,
    diags: &mut Vec<Diagnostic>,
) -> Option<DetuneDef> {
    let (name, name_span, mut i) = effect_head(chars, start, name_at, line, kind.cmd(), diags)?;
    let label = kind.label();
    let mut steps: Vec<DetuneStep> = Vec::new();
    let mut loop_at: Option<(usize, Span)> = None;
    let mut release_at: Option<(usize, Span)> = None;
    let mut ok = true;
    let bad = |diags: &mut Vec<Diagnostic>, span: Span, msg: Message| {
        diags.push(Diagnostic::error(codes::BAD_EFFECT_DEF, span, msg));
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
                    bad(diags, sp, msg!("E0223-loop-twice", label = label));
                } else if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, msg!("E0223-loop-after-release"));
                } else {
                    loop_at = Some((steps.len(), sp));
                }
            }
            "/" => {
                if release_at.is_some() {
                    ok = false;
                    bad(diags, sp, msg!("E0223-release-twice", label = label));
                } else {
                    release_at = Some((steps.len(), sp));
                }
            }
            _ => {
                let (v, f) = match word.split_once(':') {
                    Some((v, f)) => (v, Some(f)),
                    None => (word.as_str(), None),
                };
                let (neg, digits) = match v.strip_prefix('-') {
                    Some(d) => (true, d),
                    None => (false, v),
                };
                let cents = parse_digits(digits).map(|d| {
                    let d = d.min(100_000) as i32;
                    if neg {
                        -d
                    } else {
                        d
                    }
                });
                let frames = match f {
                    Some(f) => parse_digits(f),
                    None => Some(1),
                };
                let (Some(cents), Some(frames)) = (cents, frames) else {
                    ok = false;
                    bad(
                        diags,
                        sp,
                        msg!("E0223-unreadable", word = word, value_name = kind.value()),
                    );
                    continue;
                };
                let max = kind.max();
                if cents.abs() > max {
                    ok = false;
                    diags.push(
                        Diagnostic::error(
                            codes::OUT_OF_RANGE,
                            sp,
                            msg!(
                                "E0301-steps",
                                label = label,
                                value = cents,
                                max = max,
                                unit = kind.unit()
                            ),
                        )
                        .with_suggestion(match f {
                            Some(f) => format!("{}:{}", cents.clamp(-max, max), f),
                            None => cents.clamp(-max, max).to_string(),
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
                            cents,
                            frames.clamp(1, ENV_MAX_FRAMES)
                        )),
                    );
                    continue;
                }
                steps.push(DetuneStep {
                    cents: kind.cents(cents),
                    frames: frames as u8,
                });
            }
        }
    }
    let failed = |name: String| {
        Some(DetuneDef {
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
            msg!("E0223-no-hold-values", label = label),
        );
        return failed(name);
    }
    if let Some((l, sp)) = loop_at {
        if l >= sustain {
            bad(diags, sp, msg!("E0223-loop-empty"));
            return failed(name);
        }
    }
    if let Some((r, sp)) = release_at {
        if r >= steps.len() {
            bad(diags, sp, msg!("E0223-release-empty"));
            return failed(name);
        }
    }
    Some(DetuneDef {
        name,
        steps,
        loop_at: loop_at.map(|(l, _)| l),
        release_at: release_at.map(|(r, _)| r),
        span: name_span,
    })
}
