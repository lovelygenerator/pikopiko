//! `#` で始まる指示（`#synth`・`#title`・`#frame`・`#meter`・`#include` など）を読む。
//!
//! 知っている指示の一覧は `DIRECTIVES`、同じ指示が二度書かれたかなどの状態は `DirectiveState` に持つ。
//! 古い書き方（`#chip`）は診断で新しい書き方を案内する。
//!
//! 入口の [`directive`] は行を語に分け、本文より後に書かれていないかを確かめてから、指示ごとの
//! メソッド（`DirectiveState::dialect` など）に振り分ける。指示を足すときは、振り分けの `match` に
//! 1 行と、そのメソッドを足す。

use super::*;

pub(super) struct DirectiveState<'a> {
    pub(super) body_started: bool,
    pub(super) dialect: &'a mut Dialect,
    pub(super) dialect_set: &'a mut Option<Span>,
    pub(super) synths: &'a mut Vec<SynthDirective>,
    pub(super) meta: &'a mut crate::compiler::song::SongMeta,
    pub(super) meta_set: &'a mut Vec<(&'static str, Span)>,
    pub(super) frame: &'a mut Option<(u8, Span)>,
    pub(super) meter: &'a mut Option<((u8, u8), Span)>,
    pub(super) swing: &'a mut Option<(crate::compiler::ast::Swing, Span)>,
    pub(super) buses: &'a mut Vec<crate::compiler::ast::BusDef>,
    pub(super) diags: &'a mut Vec<Diagnostic>,
}

/// 指令の名前の一覧（診断の文に使う）。
pub(super) const DIRECTIVES: &str =
    "#dialect, #synth, #frame, #meter, #swing, #bus, #out, #lyrics, #include, #title, #composer, #copyright, #artist, #comment";

/// 空白で区切った語と、その位置（列は 1 始まり）。
type Words = Vec<(String, Span)>;

/// 指令の行（`#dialect`、`#synth`）を処理する。
pub(super) fn directive(chars: &[char], start: usize, line: u32, st: &mut DirectiveState<'_>) {
    let mut words = split_words(chars, start, line);
    let (head, head_span) = words.remove(0);
    let mut name = head[1..].to_string();
    // 曲の情報はゆるい方言では大文字小文字を区別しない（`#TITLE` など）
    if st.dialect.case_insensitive {
        let lower = name.to_ascii_lowercase();
        if crate::compiler::song::SongMeta::NAMES.contains(&lower.as_str()) {
            name = lower;
        }
    }
    let name = name.as_str();
    let known = matches!(
        name,
        "dialect" | "synth" | "frame" | "meter" | "swing" | "bus" | "out"
    ) || crate::compiler::song::SongMeta::NAMES.contains(&name);
    if st.body_started && known {
        st.diags.push(Diagnostic::error(
            codes::DIRECTIVE_NOT_AT_TOP,
            head_span,
            msg!("E0217-position", name = name),
        ));
        return;
    }
    match name {
        "dialect" => st.dialect(head_span, &words),
        "synth" => st.synth(head_span, &words),
        "meter" => st.meter(head_span, &words),
        "frame" => st.frame(head_span, &words),
        "swing" => st.swing(head_span, &words),
        "bus" => st.bus(head_span, &words, false),
        "out" => st.bus(head_span, &words, true),
        _ if crate::compiler::song::SongMeta::NAMES.contains(&name) => {
            st.meta(chars, name, head_span)
        }
        "chip" => {
            // 音源を選ぶ指令は `#synth`。以前の名前は、黙って既定の音源で鳴らさないよう
            // どの方言でも誤りにして、書き換え先を候補に出す
            st.diags.push(
                Diagnostic::error(
                    codes::UNKNOWN_DIRECTIVE,
                    head_span,
                    msg!("E0215-renamed", name = name, new = "synth"),
                )
                .with_suggestion("#synth"),
            );
        }
        _ => st.unknown(name, head_span),
    }
}

/// 行を空白で区切った語にする（先頭は `#名前`）。
fn split_words(chars: &[char], start: usize, line: u32) -> Words {
    let mut words: Words = Vec::new();
    let mut i = start;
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
    words
}

impl DirectiveState<'_> {
    /// `#dialect 名前`：以降の行の読み方を変える。
    fn dialect(&mut self, head_span: Span, words: &Words) {
        if let Some(prev) = self.dialect_set {
            self.diags.push(Diagnostic::error(
                codes::DUPLICATE_DIRECTIVE,
                head_span,
                msg!("E0218-dialect", line = prev.line),
            ));
            return;
        }
        let names: Vec<&str> = Dialect::BUILTIN.iter().map(|d| d.name).collect();
        let Some((arg, arg_span)) = words.first() else {
            self.diags.push(
                Diagnostic::error(
                    codes::UNKNOWN_DIALECT,
                    head_span,
                    msg!("E0216-missing", names = names.join(", ")),
                )
                .with_suggestion("#dialect pikopiko"),
            );
            return;
        };
        match Dialect::builtin(arg) {
            Some(d) => {
                *self.dialect = d;
                *self.dialect_set = Some(head_span);
            }
            None => {
                let mut d = Diagnostic::error(
                    codes::UNKNOWN_DIALECT,
                    *arg_span,
                    msg!("E0216-unknown", name = arg, names = names.join(", ")),
                );
                if let Some(n) = crate::nearest(arg, &names) {
                    d = d.with_suggestion(n);
                }
                self.diags.push(d);
            }
        }
    }

    /// `#synth 名前 キー=値 …`：音源とオプション。名前とオプションの検査は展開（`#synth` の決定）で行う。
    fn synth(&mut self, head_span: Span, words: &Words) {
        let Some((arg, arg_span)) = words.first().cloned() else {
            self.diags.push(
                Diagnostic::error(codes::UNKNOWN_SYNTH, head_span, msg!("E0501-missing"))
                    .with_suggestion("#synth basic"),
            );
            return;
        };
        let mut options = Vec::new();
        let mut range = None;
        for (w, sp) in &words[1..] {
            if let Some(r) = parse_track_range(w, *sp) {
                match r {
                    Some(r) if range.is_none() => range = Some(r),
                    Some(_) => self.diags.push(Diagnostic::error(
                        codes::BAD_SYNTH_RANGE,
                        *sp,
                        msg!("E0507-range-twice", range = w.clone()),
                    )),
                    None => self.diags.push(Diagnostic::error(
                        codes::BAD_SYNTH_RANGE,
                        *sp,
                        msg!("E0507-range-order", range = w.clone()),
                    )),
                }
                continue;
            }
            options.push(match w.split_once('=') {
                Some((k, v)) => (k.to_string(), v.to_string(), *sp),
                None => (w.clone(), String::new(), *sp),
            });
        }
        // 範囲のない `#synth` は全部のトラックの音源なので 1 つだけ。範囲つきとも混ぜない
        if let Some(prev) = self.synths.first() {
            if range.is_none() || prev.range.is_none() {
                let message = if range.is_none() && prev.range.is_none() {
                    msg!("E0218-synth")
                } else {
                    msg!("E0507-mixed")
                };
                let code = if range.is_none() && prev.range.is_none() {
                    codes::DUPLICATE_DIRECTIVE
                } else {
                    codes::BAD_SYNTH_RANGE
                };
                self.diags.push(Diagnostic::error(code, head_span, message));
                return;
            }
        }
        if self.synths.len() >= pikopiko_runtime::rack::MAX_SYNTHS {
            self.diags.push(Diagnostic::error(
                codes::BAD_SYNTH_RANGE,
                head_span,
                msg!("E0507-count", max = pikopiko_runtime::rack::MAX_SYNTHS),
            ));
            return;
        }
        if let Some(r) = range {
            if let Some(other) = self
                .synths
                .iter()
                .filter_map(|d| d.range)
                .find(|o| o.first <= r.last && r.first <= o.last)
            {
                self.diags.push(Diagnostic::error(
                    codes::BAD_SYNTH_RANGE,
                    r.span,
                    msg!("E0507-overlap", line = other.span.line),
                ));
                return;
            }
        }
        self.synths.push(SynthDirective {
            name: arg,
            name_span: arg_span,
            options,
            span: head_span,
            range,
        });
    }

    /// `#meter 拍の数/拍の音符`：拍子（拍・小節の通知とマーカーへの移動に使う）。
    fn meter(&mut self, head_span: Span, words: &Words) {
        if let Some((_, prev)) = self.meter {
            self.diags.push(Diagnostic::error(
                codes::DUPLICATE_DIRECTIVE,
                head_span,
                msg!("E0218-meter", line = prev.line),
            ));
            return;
        }
        let value = words.first().and_then(|(w, _)| {
            let (n, d) = w.split_once('/')?;
            let n: u8 = n.parse().ok()?;
            let d: u8 = d.parse().ok()?;
            ((1..=32).contains(&n) && matches!(d, 1 | 2 | 4 | 8 | 16 | 32)).then_some((n, d))
        });
        match value {
            Some(v) if words.len() == 1 => *self.meter = Some((v, head_span)),
            _ => {
                let span = words.first().map(|(_, s)| *s).unwrap_or(head_span);
                self.diags.push(
                    Diagnostic::error(codes::BAD_DIRECTIVE_VALUE, span, msg!("E0228-meter"))
                        .with_suggestion("#meter 3/4"),
                );
            }
        }
    }

    /// `#swing 8 62`：曲全体のスウィング（粒度 8 か 16、前の音の割合 50〜75%）。
    /// トラックごとに `@swing` で変えられる。
    fn swing(&mut self, head_span: Span, words: &Words) {
        if let Some((_, prev)) = self.swing {
            self.diags.push(Diagnostic::error(
                codes::DUPLICATE_DIRECTIVE,
                head_span,
                msg!("E0218-swing", line = prev.line),
            ));
            return;
        }
        let value = match words.as_slice() {
            [(u, _), (p, _)] => match (u.parse::<u8>(), p.parse::<u8>()) {
                (Ok(unit), Ok(percent))
                    if crate::compiler::ast::Swing::UNITS.contains(&unit)
                        && crate::compiler::ast::Swing::PERCENT.contains(&percent) =>
                {
                    Some(crate::compiler::ast::Swing { unit, percent })
                }
                _ => None,
            },
            _ => None,
        };
        match value {
            Some(v) => *self.swing = Some((v, head_span)),
            None => {
                let span = words.first().map(|(_, s)| *s).unwrap_or(head_span);
                self.diags.push(
                    Diagnostic::error(codes::BAD_DIRECTIVE_VALUE, span, msg!("E0228-swing"))
                        .with_suggestion("#swing 8 62"),
                );
            }
        }
    }

    /// `#bus 名前 %値…`：曲の中のバス（音を鳴らさず、`%bus=名前` で送られた音にエフェクトを掛ける）。
    /// `#out 名前 %値…`（`out` が真）は曲の出口：書き方はバスと同じで、使う側（ゲーム全体のミキサー）が
    /// つなげば曲の全体の仕上げ（マスターのエフェクト・リミッター）を通さずに外へ出る。バスと出口は同じ名前の並びを使う（同じ名前は E0234）。
    /// 名前の形・同じ名前・値の形をここで確かめる（値の名前と範囲は、音源が決まる展開で確かめる）。
    fn bus(&mut self, head_span: Span, words: &Words, out: bool) {
        let Some((name, name_span)) = words.first() else {
            let (key, example) = if out {
                (msg!("E0234-out-missing"), "#out drums %comp=60")
            } else {
                (msg!("E0234-missing"), "#bus drums %comp=60")
            };
            self.diags
                .push(Diagnostic::error(codes::BAD_BUS, head_span, key).with_suggestion(example));
            return;
        };
        let ok = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !ok {
            self.diags.push(Diagnostic::error(
                codes::BAD_BUS,
                *name_span,
                msg!("E0234-name", name = name),
            ));
            return;
        }
        if let Some(prev) = self.buses.iter().find(|b| &b.name == name) {
            self.diags.push(Diagnostic::error(
                codes::BAD_BUS,
                *name_span,
                msg!("E0234-duplicate", name = name, line = prev.span.line),
            ));
            return;
        }
        let mut params = Vec::new();
        for (w, span) in &words[1..] {
            match parse_bus_param(w) {
                Some((pname, value, word)) => params.push(crate::compiler::ast::BusParam {
                    name: pname,
                    value,
                    word,
                    span: *span,
                }),
                None => {
                    let key = if out {
                        msg!("E0234-out-value", word = w)
                    } else {
                        msg!("E0234-value", word = w)
                    };
                    self.diags.push(
                        Diagnostic::error(codes::BAD_BUS, *span, key).with_suggestion("%comp=60"),
                    );
                    return;
                }
            }
        }
        self.buses.push(crate::compiler::ast::BusDef {
            name: name.clone(),
            params,
            out,
            span: head_span.to(words.last().map(|(_, s)| *s).unwrap_or(head_span)),
        });
    }

    /// `#frame 50`：エンベロープなどの 1 フレームの長さ（1 秒あたりのフレーム数）。
    fn frame(&mut self, head_span: Span, words: &Words) {
        if let Some((_, prev)) = self.frame {
            self.diags.push(Diagnostic::error(
                codes::DUPLICATE_DIRECTIVE,
                head_span,
                msg!("E0218-frame", line = prev.line),
            ));
            return;
        }
        let rates = pikopiko_runtime::envelope::FRAME_RATES;
        let value = words
            .first()
            .and_then(|(w, _)| w.parse::<u8>().ok())
            .filter(|v| rates.contains(v));
        match value {
            Some(v) if words.len() == 1 => *self.frame = Some((v, head_span)),
            _ => {
                let span = words.first().map(|(_, s)| *s).unwrap_or(head_span);
                self.diags.push(
                    Diagnostic::error(codes::BAD_DIRECTIVE_VALUE, span, msg!("E0228-frame"))
                        .with_suggestion("#frame 50"),
                );
            }
        }
    }

    /// 曲の情報（`#title` など）。値は語に分けず、指令の名前の後ろから行末まで。
    /// `#comment` だけは何度でも書け、改行でつなぐ。
    fn meta(&mut self, chars: &[char], name: &str, head_span: Span) {
        let key = crate::compiler::song::SongMeta::NAMES
            .iter()
            .find(|n| **n == name)
            .copied()
            .unwrap_or("title");
        // 値は指令の名前の後ろから行末まで（前後の空白を除く）
        let head_end = (head_span.col - 1 + head_span.len) as usize;
        let value: String = chars[head_end.min(chars.len())..]
            .iter()
            .collect::<String>()
            .trim()
            .to_string();
        if value.is_empty() {
            self.diags.push(Diagnostic::error(
                codes::BAD_DIRECTIVE_VALUE,
                head_span,
                msg!("E0228-value-missing", key = key),
            ));
            return;
        }
        if key != "comment" {
            if let Some((_, prev)) = self.meta_set.iter().find(|(k, _)| *k == key) {
                self.diags.push(Diagnostic::error(
                    codes::DUPLICATE_DIRECTIVE,
                    head_span,
                    msg!("E0218-twice", key = key, line = prev.line),
                ));
                return;
            }
        }
        self.meta_set.push((key, head_span));
        if let Some(slot) = self.meta.slot(key) {
            match slot {
                Some(prev) => {
                    prev.push('\n');
                    prev.push_str(&value);
                }
                None => *slot = Some(value),
            }
        }
    }

    /// 知らない指令。ゆるい方言ではほかのツール用の指令として警告だけにし、厳密な方言では誤り。
    fn unknown(&mut self, name: &str, head_span: Span) {
        if self.dialect.case_insensitive {
            // ゆるい方言では、ほかのツール用の指令（#TITLE など）を読み飛ばす
            self.diags.push(Diagnostic::warning(
                codes::IGNORED_DIRECTIVE,
                head_span,
                msg!("W0102-unknown", name = name, names = DIRECTIVES),
            ));
        } else {
            self.diags.push(Diagnostic::error(
                codes::UNKNOWN_DIRECTIVE,
                head_span,
                msg!("E0215-unknown", name = name, names = DIRECTIVES),
            ));
        }
    }
}

/// `#bus` の値の語（`%名前=数` か `%名前=名前`）を読む。読めなければ `None`。
fn parse_bus_param(w: &str) -> Option<(String, u32, Option<String>)> {
    let rest = w.strip_prefix('%')?;
    let (name, value) = rest.split_once('=')?;
    let name_ok = name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    if !name_ok || value.is_empty() {
        return None;
    }
    if value.chars().all(|c| c.is_ascii_digit()) {
        return Some((name.to_string(), value.parse().ok()?, None));
    }
    let word_ok = value.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    word_ok.then(|| (name.to_string(), 0, Some(value.to_string())))
}

/// `#synth` の語が範囲（`A-F`・`G`）の形か。形でなければ `None`、形だが後ろの名前が前より前なら
/// `Some(None)`。範囲は英大文字 1 字か、英大文字 2 字を `-` でつないだもの（オプションの名前は英小文字なので
/// 重ならない）。
fn parse_track_range(w: &str, span: Span) -> Option<Option<TrackRange>> {
    let b = w.as_bytes();
    let (first, last) = match b {
        [a] if a.is_ascii_uppercase() => (*a, *a),
        [a, b'-', z] if a.is_ascii_uppercase() && z.is_ascii_uppercase() => (*a, *z),
        _ => return None,
    };
    Some((first <= last).then(|| TrackRange {
        first: first - b'A',
        last: last - b'A',
        span,
    }))
}

/// `#lyrics トラック 歌詞` の行を読む（`head_end` は `#lyrics` の後ろの位置）。トラックは `A`〜`Z` の 1 文字。
/// 歌詞の読み方は `compiler::song::lyrics::parse_text`。誤りは E0235 にして `None`。
pub(super) fn lyrics_directive(
    chars: &[char],
    head_end: usize,
    head_span: Span,
    diags: &mut Vec<Diagnostic>,
) -> Option<crate::compiler::ast::LyricLine> {
    let line = head_span.line;
    let mut i = head_end;
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    let b = i;
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    let name: String = chars[b..i].iter().collect();
    let track = match name.as_bytes() {
        [c @ b'A'..=b'Z'] => c - b'A',
        _ => {
            let span = if name.is_empty() {
                head_span
            } else {
                Span::new(line, b as u32 + 1, (i - b) as u32)
            };
            diags.push(
                Diagnostic::error(codes::BAD_LYRICS, span, msg!("E0235-track", name = name))
                    .with_suggestion("#lyrics A かえるのうた"),
            );
            return None;
        }
    };
    match crate::compiler::song::lyrics::parse_text(chars, i, line) {
        Ok(syllables) if syllables.is_empty() => {
            diags.push(Diagnostic::error(
                codes::BAD_LYRICS,
                head_span,
                msg!("E0235-empty"),
            ));
            None
        }
        Ok(syllables) => Some(crate::compiler::ast::LyricLine {
            track,
            syllables,
            span: head_span,
        }),
        Err(d) => {
            diags.push(*d);
            None
        }
    }
}
