//! 音符まわりの構文：音長（`length`・`tick_length`・付点）、テンポの小数（`tempo_fraction`）、
//! 臨時記号（`accidental`）、ポルタメント `{ }`（`portamento`）、和音 `' '`（`chord`）、
//! ロールの後置 `:分割,目標`（`roll_suffix`）。
//!
//! `Parser` のメソッドのうち、1 つの音を読むための部品をまとめる。音長は内部の tick
//! （`NOTATION_SCALE` 倍）にして返し、範囲外は丸めずに診断にする。

use super::*;

impl<'a> Parser<'a> {
    /// 音符・和音の直後の `:分割` / `:分割,目標`（ロール）を読む。`:` がなければ `node` をそのまま返す。
    ///
    /// 分割は音長と同じ形（数と付点、または `%` と tick 数）で読み、割り切れるかどうかは
    /// `l` の既定の音長が決まる翻訳のときに確かめる（ここでは形だけ）。誤りがあっても元の音符は
    /// 残し、ロールにしないで読み進める（1 つの誤りから時間のずれを重ねて出さない）。
    pub(super) fn roll_suffix(&mut self, mut node: Node) -> Node {
        let Some(Tok {
            t: T::Colon,
            span: colon,
            ..
        }) = self.peek_glued()
        else {
            return node;
        };
        let colon = *colon;
        self.pos += 1;
        if !matches!(
            self.peek_glued().map(|t| &t.t),
            Some(T::Num(_) | T::Percent)
        ) {
            self.err(codes::BAD_ROLL, colon, msg!("E0233-division"));
            return node;
        }
        let (div, mut end) = self.length(colon);
        let mut target = None;
        if let Some(Tok {
            t: T::Comma,
            span: comma,
            ..
        }) = self.peek_glued()
        {
            let comma = *comma;
            self.pos += 1;
            match self.number() {
                Some((v, sp)) if v <= 15 => {
                    target = Some(v as u8);
                    end = sp;
                }
                Some((v, sp)) => {
                    self.diags.push(
                        Diagnostic::error(
                            codes::BAD_ROLL,
                            comma.to(sp),
                            msg!("E0233-target", value = v),
                        )
                        .with_suggestion(",15"),
                    );
                    return node;
                }
                None => {
                    self.err(codes::BAD_ROLL, comma, msg!("E0233-target-missing"));
                    return node;
                }
            }
        }
        let span = node.span_mut().to(end);
        Node::Roll {
            note: Box::new(node),
            div,
            target,
            span,
        }
    }

    /// 音符・和音の後ろでない `:`。続く分割と `,目標` は読み飛ばす（数が E0212 として重ねて出ないように）。
    pub(super) fn stray_colon(&mut self, colon: Span) -> Node {
        self.err(codes::BAD_ROLL, colon, msg!("E0233-no-note"));
        let mut end = colon;
        if matches!(
            self.peek_glued().map(|t| &t.t),
            Some(T::Num(_) | T::Percent)
        ) {
            end = self.length(colon).1;
        }
        if matches!(self.peek_glued().map(|t| &t.t), Some(T::Comma)) {
            self.pos += 1;
            if let Some((_, sp)) = self.number() {
                end = sp;
            }
        }
        Node::Error {
            span: colon.to(end),
        }
    }

    /// 音長（数値と付点、または `%` と tick 数）を読む。`end` は読んだ最後の位置。
    pub(super) fn length(&mut self, start: Span) -> (Length, Span) {
        if let Some(Tok {
            t: T::Percent,
            span,
            ..
        }) = self.peek_glued()
        {
            let pct = *span;
            self.pos += 1;
            return self.tick_length(pct);
        }
        let mut end = start;
        let mut value = None;
        if let Some((v, sp)) = self.number() {
            end = sp;
            if v == 0 || v > MAX_LENGTH_NUMBER || WHOLE_TICKS % v != 0 {
                self.diags.push(Diagnostic::error(
                    codes::BAD_LENGTH,
                    sp,
                    msg!(
                        "E0302-length",
                        value = v,
                        max = MAX_LENGTH_NUMBER,
                        whole = WHOLE_TICKS
                    ),
                ));
            } else {
                value = Some(v);
            }
        }
        let mut dots = 0u8;
        while let Some(Tok {
            t: T::Dot, span, ..
        }) = self.peek_glued()
        {
            self.pos += 1;
            dots = dots.saturating_add(1);
            end = *span;
        }
        if let Some(v) = value {
            if !dots_ok(WHOLE_TICKS / v, dots) {
                self.diags.push(Diagnostic::error(
                    codes::BAD_LENGTH,
                    start.to(end),
                    msg!("E0302-dots", value = v, dots = dots),
                ));
                dots = 0;
            }
        }
        (
            Length {
                value,
                dots,
                ticks: None,
            },
            end,
        )
    }

    /// テンポの小数部（`t128.5` の `.5`、小数第 2 位まで）を読み、1/1000 BPM にする。
    pub(super) fn tempo_fraction(&mut self, int: u32, int_span: Span) -> Option<(u32, Span)> {
        let mut milli = int * 1000;
        let mut end = int_span;
        if let Some(Tok {
            t: T::Dot, span, ..
        }) = self.peek_glued()
        {
            let dot = *span;
            self.pos += 1;
            match self.peek_glued() {
                Some(Tok {
                    t: T::Num(f),
                    span: fs,
                    ..
                }) => {
                    let (f, fs) = (*f, *fs);
                    self.pos += 1;
                    end = fs;
                    if fs.len > 2 {
                        self.err(
                            codes::OUT_OF_RANGE,
                            int_span.to(fs),
                            msg!("E0301-tempo-decimals"),
                        );
                        return None;
                    }
                    milli += if fs.len == 1 { f * 100 } else { f * 10 };
                }
                _ => {
                    self.err(codes::NUMBER_REQUIRED, dot, msg!("E0202-tempo-decimal"));
                    return None;
                }
            }
            if milli > MAX_TEMPO_MILLI {
                self.err(
                    codes::OUT_OF_RANGE,
                    int_span.to(end),
                    msg!("E0301-tempo-range"),
                );
                return None;
            }
        }
        Some((milli, end))
    }

    /// `%` の後ろの tick 数を読む（`c%120`）。数は表記上の tick（全音符 = 1920）。
    pub(super) fn tick_length(&mut self, pct: Span) -> (Length, Span) {
        let mut end = pct;
        let mut ticks = None;
        match self.number() {
            Some((v, sp)) => {
                end = sp;
                if v == 0 {
                    self.diags.push(Diagnostic::error(
                        codes::BAD_LENGTH,
                        pct.to(sp),
                        msg!("E0302-tick-zero"),
                    ));
                } else if v > MAX_TICK_LENGTH {
                    self.diags.push(Diagnostic::error(
                        codes::OUT_OF_RANGE,
                        pct.to(sp),
                        msg!("E0301-tick-too-large", value = v, max = MAX_TICK_LENGTH),
                    ));
                } else {
                    ticks = Some(v);
                }
            }
            None => {
                self.diags.push(Diagnostic::error(
                    codes::BAD_LENGTH,
                    pct,
                    msg!("E0302-tick-missing"),
                ));
            }
        }
        // tick で書くなら付点は要らない
        let mut dots_span = None;
        while let Some(Tok {
            t: T::Dot, span, ..
        }) = self.peek_glued()
        {
            self.pos += 1;
            dots_span = Some(dots_span.map_or(*span, |s: Span| s.to(*span)));
            end = *span;
        }
        if let Some(ds) = dots_span {
            self.diags.push(Diagnostic::error(
                codes::BAD_LENGTH,
                ds,
                msg!("E0302-tick-dot"),
            ));
        }
        (
            Length {
                value: None,
                dots: 0,
                ticks,
            },
            end,
        )
    }

    /// 音名の後ろの臨時記号を読む。戻り値は (半音の変化, 読んだ最後の位置)。
    pub(super) fn accidental(&mut self, start: Span) -> (i8, Span) {
        let mut accidental = 0i8;
        let mut end = start;
        while let Some(t) = self.peek_glued() {
            let d = match t.t {
                T::Plus => 1,
                T::Minus => -1,
                _ => break,
            };
            self.pos += 1;
            end = t.span;
            if accidental != 0 {
                self.err(codes::DOUBLE_ACCIDENTAL, t.span, msg!("E0213-twice"));
                continue;
            }
            accidental = d;
        }
        (accidental, end)
    }

    /// `{` の後ろを読む：`{c e}4`（ポルタメント）。中に書けるのは 2 つの音符と、
    /// その間の `>` `<` だけ。閉じていなければ、`{` だけを誤りにして読み進めない。
    pub(super) fn portamento(&mut self, open: Span) -> Node {
        let mut notes: Vec<Pitch> = Vec::new();
        let mut shift = 0i8;
        let close;
        loop {
            let Some(tok) = self.peek() else {
                self.unclosed_portamento(open);
                return Node::Error { span: open };
            };
            match &tok.t {
                T::RCurly => {
                    self.pos += 1;
                    close = tok.span;
                    break;
                }
                T::Note(letter) => {
                    self.pos += 1;
                    let (accidental, _) = self.accidental(tok.span);
                    if let Some(Tok {
                        t: T::Num(_), span, ..
                    }) = self.peek_glued()
                    {
                        let span = *span;
                        self.pos += 1;
                        self.err(codes::BAD_PORTAMENTO, span, msg!("E0225-length-inside"));
                        while let Some(Tok { t: T::Dot, .. }) = self.peek_glued() {
                            self.pos += 1;
                        }
                    }
                    notes.push(Pitch {
                        letter: *letter,
                        accidental,
                    });
                }
                T::Gt | T::Lt => {
                    self.pos += 1;
                    if notes.len() == 1 {
                        shift += if tok.t == T::Gt { 1 } else { -1 };
                    } else {
                        self.err(
                            codes::BAD_PORTAMENTO,
                            tok.span,
                            msg!("E0225-octave-position"),
                        );
                    }
                }
                _ => {
                    // 同じ行に `}` があれば、そこまで読み飛ばして誤りを1つにまとめる
                    let found = self.toks[self.pos..]
                        .iter()
                        .position(|t| t.t == T::RCurly && t.span.line == open.line);
                    let Some(k) = found else {
                        self.unclosed_portamento(open);
                        return Node::Error { span: open };
                    };
                    self.err(
                        codes::BAD_PORTAMENTO,
                        tok.span,
                        msg!("E0225-not-allowed", cmd = cmd_text(&tok.t)),
                    );
                    let close = self.toks[self.pos + k].span;
                    self.pos += k + 1;
                    let (_, lend) = self.length(close);
                    return Node::Error {
                        span: open.to(lend),
                    };
                }
            }
        }
        let (len, lend) = self.length(close);
        let span = open.to(lend);
        if notes.len() >= 3 {
            // MCK・ppmck の連符 `{ccc}4` のつもりかもしれない。pikopiko の `{ }` はどの方言でも
            // ポルタメントなので、連符は音長で書くよう案内する
            let n = notes.len() as u32;
            let message = match len.value {
                Some(v) if len.dots == 0 && WHOLE_TICKS % (v * n) == 0 => {
                    let each = v * n;
                    let names: Vec<String> = notes
                        .iter()
                        .map(|p| {
                            let acc = match p.accidental {
                                1 => "+",
                                -1 => "-",
                                _ => "",
                            };
                            format!("{}{}{}", p.letter, acc, each)
                        })
                        .collect();
                    msg!(
                        "E0225-count-tuplet",
                        count = notes.len(),
                        example = names.join(" ")
                    )
                }
                _ => msg!("E0225-count-tuplet-any", count = notes.len()),
            };
            self.err(codes::BAD_PORTAMENTO, open.to(close), message);
            return Node::Error { span };
        }
        if notes.len() != 2 {
            self.err(
                codes::BAD_PORTAMENTO,
                open.to(close),
                msg!("E0225-count", count = notes.len()),
            );
            return Node::Error { span };
        }
        Node::Portamento {
            from: notes[0],
            to: notes[1],
            shift,
            len,
            span,
        }
    }

    /// `'` の後ろを読む：`'c e g'4`（和音）。中に書けるのは音符と `>` `<` だけ。
    /// 閉じる `'` は同じ行に書く。閉じていなければ、`'` だけを誤りにして読み進めない。
    pub(super) fn chord(&mut self, open: Span) -> Node {
        let mut notes: Vec<ChordNote> = Vec::new();
        let mut octave = 0i8;
        let close;
        loop {
            let tok = match self.peek() {
                Some(t) if t.span.line == open.line => t,
                _ => return self.unclosed_chord(open),
            };
            match &tok.t {
                T::Quote => {
                    self.pos += 1;
                    close = tok.span;
                    break;
                }
                T::Note(letter) => {
                    self.pos += 1;
                    let (accidental, end) = self.accidental(tok.span);
                    if let Some(Tok {
                        t: T::Num(_), span, ..
                    }) = self.peek_glued()
                    {
                        let span = *span;
                        self.pos += 1;
                        self.err(codes::BAD_CHORD, span, msg!("E0226-length-inside"));
                        while let Some(Tok { t: T::Dot, .. }) = self.peek_glued() {
                            self.pos += 1;
                        }
                    }
                    notes.push(ChordNote {
                        pitch: Pitch {
                            letter: *letter,
                            accidental,
                        },
                        octave,
                        span: tok.span.to(end),
                    });
                }
                T::Gt | T::Lt => {
                    self.pos += 1;
                    octave = octave.saturating_add(if tok.t == T::Gt { 1 } else { -1 });
                }
                _ => {
                    // 同じ行に閉じる `'` があれば、そこまで読み飛ばして誤りを1つにまとめる
                    let found = self.toks[self.pos..]
                        .iter()
                        .position(|t| t.t == T::Quote && t.span.line == open.line);
                    let Some(k) = found else {
                        return self.unclosed_chord(open);
                    };
                    self.err(
                        codes::BAD_CHORD,
                        tok.span,
                        msg!("E0226-not-allowed", cmd = cmd_text(&tok.t)),
                    );
                    let close = self.toks[self.pos + k].span;
                    self.pos += k + 1;
                    let (_, lend) = self.length(close);
                    return Node::Error {
                        span: open.to(lend),
                    };
                }
            }
        }
        let (len, lend) = self.length(close);
        let span = open.to(lend);
        if notes.len() < 2 {
            let mut d = Diagnostic::error(
                codes::BAD_CHORD,
                open.to(close),
                msg!("E0226-too-few", count = notes.len()),
            );
            // 1 音だけなら音符に直す（中のオクターブ記号があるときは候補を出さない）
            if let Some(n) = notes.first().filter(|n| n.octave == 0) {
                let acc = match n.pitch.accidental {
                    1 => "+",
                    -1 => "-",
                    _ => "",
                };
                d = d.with_suggestion(format!("{}{}", n.pitch.letter, acc));
            }
            self.diags.push(d);
            return Node::Error { span };
        }
        if notes.len() > MAX_CHORD_NOTES {
            self.err(
                codes::BAD_CHORD,
                open.to(close),
                msg!("E0226-too-many", max = MAX_CHORD_NOTES, count = notes.len()),
            );
            return Node::Error { span };
        }
        Node::Chord { notes, len, span }
    }
}
