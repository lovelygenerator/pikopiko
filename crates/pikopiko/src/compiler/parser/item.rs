//! 本文の 1 項目を読む `Parser::parse_item`：音符・休符・オクターブ・音量・`@` コマンド・ループ・
//! マクロの呼び出し・`%` パラメータなど、トラックの中に書けるものすべての入口。
//!
//! 長い `match` だが、書けるものの一覧として 1 か所にまとめておく（分けると、どの字句で何を読むかを
//! 追いにくくなる）。各項目の細かい読み方は `notes.rs` などのメソッドに任せる。

use super::*;

impl<'a> Parser<'a> {
    pub(super) fn parse_item(&mut self) -> Option<Node> {
        let tok = self.peek()?;
        self.pos += 1;
        let span = tok.span;
        match &tok.t {
            T::Note(letter) => {
                let (accidental, mut end) = self.accidental(span);
                let (len, lend) = self.length(end);
                if lend != end {
                    end = lend;
                }
                let note = Node::Note {
                    pitch: Pitch {
                        letter: *letter,
                        accidental,
                    },
                    len,
                    span: span.to(end),
                };
                Some(self.note_suffix(note))
            }
            T::Rest => {
                let (len, end) = self.length(span);
                Some(Node::Rest {
                    len,
                    span: span.to(end),
                })
            }
            T::Caret => {
                let (len, end) = self.length(span);
                Some(Node::Extend {
                    len,
                    span: span.to(end),
                })
            }
            T::Amp => Some(Node::Tie { span }),
            T::Gt => Some(Node::OctaveUp { span }),
            T::Lt => Some(Node::OctaveDown { span }),
            T::O => {
                let (v, sp) = self.ranged(tok, term("octave"), 0, 9)?;
                Some(Node::Octave {
                    value: v as u8,
                    span: span.to(sp),
                })
            }
            T::L => {
                if !self.length_follows() {
                    self.err(codes::NUMBER_REQUIRED, span, msg!("E0202-length"));
                    return None;
                }
                let (len, end) = self.length(span);
                if len.value.is_none() && len.ticks.is_none() {
                    return None;
                }
                Some(Node::DefaultLength {
                    len,
                    span: span.to(end),
                })
            }
            T::Tempo => {
                let Some((v, sp)) = self.ranged(tok, term("tempo"), 1, 999) else {
                    // 続く小数部と加速・減速の長さは同じ誤りなので読み飛ばす
                    if matches!(self.peek_glued().map(|t| &t.t), Some(T::Dot)) {
                        self.pos += 1;
                        self.number();
                    }
                    if matches!(self.peek_glued().map(|t| &t.t), Some(T::Comma)) {
                        self.pos += 1;
                        let _ = self.length(span);
                    }
                    return None;
                };
                let (value, mut end) = self.tempo_fraction(v, sp)?;
                // `t140,2`：加速・減速
                let mut ramp = None;
                if let Some(Tok {
                    t: T::Comma,
                    span: comma,
                    ..
                }) = self.peek_glued()
                {
                    let comma = *comma;
                    self.pos += 1;
                    if !self.length_follows() {
                        self.err(codes::NUMBER_REQUIRED, comma, msg!("E0202-tempo-ramp"));
                        return None;
                    }
                    let (len, lend) = self.length(comma);
                    if len.value.is_none() && len.ticks.is_none() {
                        return None;
                    }
                    ramp = Some(len);
                    end = lend;
                }
                Some(Node::Tempo {
                    value,
                    ramp,
                    span: span.to(end),
                })
            }
            T::V => {
                // `v+2` / `v-2` は相対音量
                if let Some((sign, sign_span)) = self.glued_sign() {
                    let (v, sp) = self.signed_tail(tok, sign_span, term("volume-change"))?;
                    if !(1..=15).contains(&v) {
                        let c = v.clamp(1, 15);
                        self.diags.push(
                            Diagnostic::error(
                                codes::OUT_OF_RANGE,
                                span.to(sp),
                                msg!("E0301-relative-volume", value = v),
                            )
                            .with_suggestion(format!(
                                "v{}{}",
                                if sign < 0 { '-' } else { '+' },
                                c
                            )),
                        );
                        return None;
                    }
                    return Some(Node::VolumeRel {
                        delta: (sign * v as i32) as i8,
                        span: span.to(sp),
                    });
                }
                let (v, sp) = self.ranged(tok, term("volume"), 0, 15)?;
                Some(Node::Volume {
                    value: v as u8,
                    span: span.to(sp),
                })
            }
            T::K => {
                // `k-3` / `k3`（移調）。正の値に `+` は付けない
                let sign = match self.glued_sign() {
                    Some((1, sign_span)) => {
                        let (v, sp) = self.signed_tail(tok, sign_span, term("transpose"))?;
                        self.diags.push(
                            Diagnostic::error(
                                codes::STRAY_NUMBER,
                                sign_span,
                                msg!("E0212-transpose-plus"),
                            )
                            .with_suggestion(format!("k{}", v)),
                        );
                        let _ = sp;
                        return None;
                    }
                    Some((_, sign_span)) => Some(sign_span),
                    None => None,
                };
                let (v, sp, neg) = match sign {
                    Some(sign_span) => {
                        let (v, sp) = self.signed_tail(tok, sign_span, term("transpose"))?;
                        (v, sp, true)
                    }
                    None => {
                        let (v, sp) = self.required_number(tok, term("transpose"))?;
                        (v, sp, false)
                    }
                };
                if v > 24 {
                    self.diags.push(
                        Diagnostic::error(
                            codes::OUT_OF_RANGE,
                            span.to(sp),
                            msg!(
                                "E0301-transpose",
                                sign = if neg { "-" } else { "" },
                                value = v
                            ),
                        )
                        .with_suggestion(format!("k{}24", if neg { "-" } else { "" })),
                    );
                    return None;
                }
                let value = if neg { -(v as i32) } else { v as i32 };
                Some(Node::Transpose {
                    value: value as i8,
                    span: span.to(sp),
                })
            }
            T::Q => {
                // `q%30`：音の終わりを tick で切り詰める
                if let Some(Tok {
                    t: T::Percent,
                    span: pct,
                    ..
                }) = self.peek_glued()
                {
                    let pct = *pct;
                    self.pos += 1;
                    let Some((v, sp)) = self.number() else {
                        self.err(codes::NUMBER_REQUIRED, span.to(pct), msg!("E0202-gate-cut"));
                        return Some(Node::Error { span });
                    };
                    if v > NOTATION_WHOLE {
                        self.diags.push(
                            Diagnostic::error(
                                codes::OUT_OF_RANGE,
                                span.to(sp),
                                msg!("E0301-gate-cut", value = v, whole = NOTATION_WHOLE),
                            )
                            .with_suggestion(format!("q%{}", NOTATION_WHOLE)),
                        );
                        return Some(Node::Error { span });
                    }
                    return Some(Node::GateCut {
                        ticks: v,
                        span: span.to(sp),
                    });
                }
                let (v, sp) = self.ranged(tok, term("gate"), 1, 8)?;
                Some(Node::Gate {
                    value: v as u8,
                    span: span.to(sp),
                })
            }
            T::At => {
                // 使える番号は音源ごとに違うので、展開のときに確かめる
                let (v, sp) = self.ranged(tok, term("tone-number"), 0, 255)?;
                Some(Node::Tone {
                    value: v as u8,
                    span: span.to(sp),
                })
            }
            T::LBr => {
                let (body, break_at) = self.parse_seq(Some(span));
                let mut count = self.dialect.default_loop_count.unwrap_or(2);
                let mut until = None;
                // 閉じていない場合は parse_seq が報告済み
                if let Some(Tok {
                    t: T::RBr,
                    span: rs,
                    ..
                }) = self.peek()
                {
                    let rs = *rs;
                    self.pos += 1;
                    if let Some(colon) = self.until_colon() {
                        until = self.until_bar(rs, colon);
                        if until.is_some() {
                            count = 0;
                        }
                    } else {
                        match self.number() {
                            Some((v, _)) if (1..=255).contains(&v) => count = v as u16,
                            Some((v, vs)) => self.diags.push(
                                Diagnostic::error(
                                    codes::OUT_OF_RANGE,
                                    vs,
                                    msg!("E0301-loop-count", value = v),
                                )
                                .with_suggestion(format!("]{}", v.clamp(1, 255))),
                            ),
                            None if self.dialect.default_loop_count.is_some() => {}
                            None => self.diags.push(
                                Diagnostic::error(
                                    codes::LOOP_COUNT_REQUIRED,
                                    rs,
                                    msg!("E0203-missing"),
                                )
                                .with_suggestion("]2"),
                            ),
                        }
                    }
                }
                Some(Node::Loop {
                    body,
                    break_at,
                    count,
                    until,
                    span,
                })
            }
            T::LCurly => Some(self.portamento(span)),
            T::Quote => {
                let chord = self.chord(span);
                Some(self.note_suffix(chord))
            }
            T::Colon => Some(self.stray_colon(span)),
            T::OrnamentName(_) => {
                self.err(codes::BAD_ORNAMENT, span, msg!("E0236-no-note"));
                Some(Node::Error { span })
            }
            T::LParen => Some(self.grace(span)),
            T::RParen => {
                self.err(codes::BAD_ORNAMENT, span, msg!("E0236-unopened"));
                Some(Node::Error { span })
            }
            T::Grace => Some(self.grace_length(span)),
            T::RCurly => {
                self.err(codes::BAD_PORTAMENTO, span, msg!("E0225-unopened"));
                Some(Node::Error { span })
            }
            T::Macro(name) => Some(self.macro_ref(name, span)),
            T::BraceRef(name) => {
                self.diags.push(not_a_param(name, span));
                // 続く音長も同じ誤りなので読み飛ばす
                if self.length_follows() {
                    self.length(span);
                }
                Some(Node::Error { span })
            }
            T::Param(name, value, word) => {
                // `%名前=値,音長`：パラメータを時間で動かす
                let mut ramp = None;
                let mut end = span;
                if let Some(Tok {
                    t: T::Comma,
                    span: comma,
                    ..
                }) = self.peek_glued()
                {
                    let comma = *comma;
                    self.pos += 1;
                    if !self.length_follows() {
                        self.err(codes::NUMBER_REQUIRED, comma, msg!("E0202-param-ramp"));
                        return None;
                    }
                    let (len, lend) = self.length(comma);
                    if len.value.is_none() && len.ticks.is_none() {
                        return None;
                    }
                    ramp = Some(len);
                    end = lend;
                }
                Some(Node::Param {
                    name: name.clone(),
                    value: *value,
                    word: word.clone(),
                    ramp,
                    span: span.to(end),
                })
            }
            T::Env(name) => Some(Node::Envelope {
                name: name.clone(),
                span,
            }),
            T::Vib(name) => Some(Node::Vibrato {
                name: name.clone(),
                span,
            }),
            T::Detune(name) => Some(Node::Detune {
                name: name.clone(),
                span,
            }),
            T::Arp(name) => Some(Node::Arp {
                name: name.clone(),
                span,
            }),
            T::Duty(name) => Some(Node::Duty {
                name: name.clone(),
                span,
            }),
            T::Wave(name) => Some(Node::Wave {
                name: name.clone(),
                span,
            }),
            T::Fm(name) => Some(Node::Fm {
                name: name.clone(),
                span,
            }),
            T::Wavetable(name) => Some(Node::Wavetable {
                name: name.clone(),
                span,
            }),
            T::Layer(slot, name) => Some(Node::Layer {
                slot: *slot,
                name: name.clone(),
                span,
            }),
            T::Mark(name) => Some(Node::Mark {
                name: name.clone(),
                span,
            }),
            T::Swing(value) => Some(Node::Swing {
                value: *value,
                span,
            }),
            T::BarCheck(bar) => Some(Node::BarCheck { bar: *bar, span }),
            T::Shot(name) => {
                // `!名前,音量`
                let mut end = span;
                let mut volume = None;
                if let Some(Tok {
                    t: T::Comma,
                    span: comma,
                    ..
                }) = self.peek_glued()
                {
                    let comma = *comma;
                    self.pos += 1;

                    match self.number() {
                        Some((v, vs)) if v <= 15 => {
                            volume = Some(v as u8);
                            end = vs;
                        }
                        Some((v, vs)) => {
                            self.err(
                                codes::BAD_SHOT,
                                span.to(vs),
                                msg!("E0230-volume", name = name.clone(), value = v),
                            );
                            return Some(Node::Error { span: span.to(vs) });
                        }
                        None => {
                            self.err(
                                codes::NUMBER_REQUIRED,
                                comma,
                                msg!(
                                    "E0202-after",
                                    cmd = format!("!{name},"),
                                    what = term("volume")
                                ),
                            );
                            return Some(Node::Error {
                                span: span.to(comma),
                            });
                        }
                    }
                }
                Some(Node::Shot {
                    name: name.clone(),
                    volume,
                    span: span.to(end),
                })
            }
            T::Comma => {
                self.err(codes::UNKNOWN_CHAR, span, msg!("E0101-comma"));
                Some(Node::Error { span })
            }
            T::Num(_) | T::Dot | T::Plus | T::Minus | T::Percent => {
                if matches!(tok.t, T::Percent) {
                    // 続く tick 数も同じ誤りなので読み飛ばす
                    self.number();
                }
                self.err(
                    codes::STRAY_NUMBER,
                    span,
                    msg!("E0212-stray", cmd = cmd_text(&tok.t)),
                );
                Some(Node::Error { span })
            }
            T::RBr | T::Bar | T::Star => None, // parse_seq で処理する
        }
    }
}
