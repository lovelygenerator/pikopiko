//! `Expander::node`：構文木の 1 項目（音符・休符・ループ・マクロ・`@` コマンド・`%` パラメータなど）を
//! イベントにする。
//!
//! 長い `match` だが、項目ごとの扱いの一覧として 1 か所にまとめておく（構文解析の `parse_item` と
//! 対になる）。

use super::*;

impl<'a> Expander<'a> {
    pub(super) fn node(&mut self, n: &Node, st: &mut State) {
        // `&` の直後に来てよいのは音符と和音だけ。和音の後の `&` の次は和音だけ（和音を伸ばすのは `^`）
        if let Some(tie) = st.tie_open {
            let ok = match n {
                Node::Chord { .. } | Node::MacroRef { .. } => true,
                Node::Note { .. } => !st.tie_from_chord,
                _ => false,
            };
            if !ok {
                let msg = if st.tie_from_chord && matches!(n, Node::Note { .. }) {
                    msg!("E0210-chord-to-note")
                } else {
                    msg!("E0210-no-note-after-tie")
                };
                st.tie_open = None;
                st.tie_from_chord = false;
                self.diags.push(Diagnostic::error(codes::BAD_TIE, tie, msg));
            }
        }
        match n {
            Node::Note { pitch, len, span } => {
                let key = (st.octave + 1) * 12 + pitch.semitone() + st.transpose;
                let dur = self.ticks(len, st.len_ticks, *span);
                if !(0..=127).contains(&key) {
                    self.diags.push(Diagnostic::error(
                        codes::KEY_OUT_OF_RANGE,
                        *span,
                        msg!("E0304-range", key = key),
                    ));
                    self.flush(st);
                    st.tick += dur;
                    st.last_extendable = Extendable::Note;
                    return;
                }
                let key = key as u8;
                if key < self.key_range.0 || key > self.key_range.1 {
                    self.diags.push(Diagnostic::warning(
                        codes::KEY_OUTSIDE_SYNTH,
                        *span,
                        msg!(
                            "W0501-outside",
                            synth = self.spec.name,
                            note = crate::report::info::key_name(key),
                            low = crate::report::info::key_name(self.key_range.0),
                            high = crate::report::info::key_name(self.key_range.1)
                        ),
                    ));
                }
                let tied = st.tie_open.take().is_some();
                match (&mut st.pending, tied) {
                    (Some(p), true) if p.key == key => {
                        p.seg_len += dur;
                    }
                    (Some(_), true) => {
                        // 違う高さへのタイ：切らずに音だけ変える（レガート）
                        let start = st.tick;
                        st.pending = Some(Pending::new(start, dur, key, st));
                        let vel = st.vol;
                        self.push(st, start, EventKind::NoteOn { key, vel }, *span);
                    }
                    _ => {
                        self.flush(st);
                        let start = st.tick;
                        st.pending = Some(Pending::new(start, dur, key, st));
                        let vel = st.vol;
                        self.push(st, start, EventKind::NoteOn { key, vel }, *span);
                    }
                }
                st.tick += dur;
                st.last_extendable = Extendable::Note;
            }
            Node::Portamento {
                from,
                to,
                shift,
                len,
                span,
            } => {
                let dur = self.ticks(len, st.len_ticks, *span);
                let key1 = (st.octave + 1) * 12 + from.semitone() + st.transpose;
                let oct2 = st.octave + *shift as i32;
                if !(0..=9).contains(&oct2) {
                    self.diags.push(Diagnostic::error(
                        codes::OCTAVE_OUT_OF_RANGE,
                        *span,
                        msg!("E0305-range", octave = oct2),
                    ));
                    self.flush(st);
                    st.tick += dur;
                    st.last_extendable = Extendable::Porta;
                    return;
                }
                let key2 = (oct2 + 1) * 12 + to.semitone() + st.transpose;
                st.octave = oct2;
                if !(0..=127).contains(&key1) || !(0..=127).contains(&key2) {
                    let bad = if (0..=127).contains(&key1) {
                        key2
                    } else {
                        key1
                    };
                    self.diags.push(Diagnostic::error(
                        codes::KEY_OUT_OF_RANGE,
                        *span,
                        msg!("E0304-range", key = bad),
                    ));
                    self.flush(st);
                    st.tick += dur;
                    st.last_extendable = Extendable::Porta;
                    return;
                }
                for key in [key1 as u8, key2 as u8] {
                    if key < self.key_range.0 || key > self.key_range.1 {
                        self.diags.push(Diagnostic::warning(
                            codes::KEY_OUTSIDE_SYNTH,
                            *span,
                            msg!(
                                "W0501-outside",
                                synth = self.spec.name,
                                note = crate::report::info::key_name(key),
                                low = crate::report::info::key_name(self.key_range.0),
                                high = crate::report::info::key_name(self.key_range.1)
                            ),
                        ));
                    }
                }
                self.flush(st);
                let start = st.tick;
                let key = key1 as u8;
                st.pending = Some(Pending::new(start, dur, key, st));
                let vel = st.vol;
                self.push(st, start, EventKind::NoteOn { key, vel }, *span);
                if key1 != key2 {
                    // 鳴っている間（ゲートを含む）に着くようにする
                    let gated = gated_len(dur, st.gate, st.gate_cut);
                    let cents = ((key2 - key1) * 100) as i16;
                    self.push(st, start, EventKind::Portamento { cents, frames: 0 }, *span);
                    if !self.aborted {
                        self.glides.push((self.events.len() - 1, start, gated));
                    }
                }
                st.tick += dur;
                st.last_extendable = Extendable::Porta;
            }
            Node::Chord { notes, len, span } => self.chord(notes, len, *span, st),
            Node::Roll {
                note,
                div,
                target,
                span,
            } => self.roll(note, div, *target, *span, st),
            Node::Rest { len, span } => {
                self.flush(st);
                st.tick += self.ticks(len, st.len_ticks, *span);
                st.last_extendable = Extendable::Rest;
            }
            Node::Extend { len, span } => {
                let dur = self.ticks(len, st.len_ticks, *span);
                match st.last_extendable {
                    Extendable::Note | Extendable::Porta | Extendable::Chord => {
                        if let Some(p) = &mut st.pending {
                            p.seg_len += dur;
                        }
                    }
                    Extendable::Rest => {}
                    Extendable::None => {
                        self.diags.push(Diagnostic::error(
                            codes::EXTEND_WITHOUT_NOTE,
                            *span,
                            msg!("E0204-no-note"),
                        ));
                        return;
                    }
                }
                st.tick += dur;
            }
            Node::Tie { span } => {
                if st.last_extendable == Extendable::Chord {
                    // 和音と和音をつなぐ（次が和音でなければ、次の要素で E0210）
                    if st.pending.is_some() {
                        st.tie_open = Some(*span);
                        st.tie_from_chord = true;
                    } else {
                        self.diags.push(Diagnostic::error(
                            codes::BAD_TIE,
                            *span,
                            msg!("E0210-no-note-before"),
                        ));
                    }
                } else if st.last_extendable == Extendable::Porta {
                    self.diags.push(Diagnostic::error(
                        codes::BAD_TIE,
                        *span,
                        msg!("E0210-after-portamento"),
                    ));
                } else if st.last_extendable != Extendable::Note || st.pending.is_none() {
                    self.diags.push(Diagnostic::error(
                        codes::BAD_TIE,
                        *span,
                        msg!("E0210-no-note-before"),
                    ));
                } else {
                    st.tie_open = Some(*span);
                    st.tie_from_chord = false;
                }
            }
            Node::Octave { value, .. } => {
                st.octave = *value as i32;
                st.last_extendable = Extendable::None;
            }
            Node::OctaveUp { span } | Node::OctaveDown { span } => {
                let up = matches!(n, Node::OctaveUp { .. });
                let next = st.octave + if up { 1 } else { -1 };
                if !(0..=9).contains(&next) {
                    self.diags.push(Diagnostic::error(
                        codes::OCTAVE_OUT_OF_RANGE,
                        *span,
                        msg!("E0305-range", octave = next),
                    ));
                } else {
                    st.octave = next;
                }
                st.last_extendable = Extendable::None;
            }
            Node::DefaultLength { len, span } => {
                st.len_ticks = self.ticks(len, st.len_ticks, *span) as u32;
                st.last_extendable = Extendable::None;
            }
            Node::Tempo { value, ramp, span } => {
                let t = st.tick;
                match ramp {
                    None => self.push(st, t, EventKind::Tempo(*value), *span),
                    Some(len) => {
                        // 加速・減速。今のテンポは全トラックのテンポが出そろってから
                        // 決まるので、ここでは覚えておくだけ（時間は進めない）
                        let dur = self.ticks(len, st.len_ticks, *span);
                        self.ramps.push(Ramp {
                            track: st.track,
                            start: t,
                            ticks: dur,
                            target: *value,
                            span: *span,
                        });
                    }
                }
                st.last_extendable = Extendable::None;
            }
            Node::Volume { value, .. } => {
                st.vol = *value;
                st.last_extendable = Extendable::None;
            }
            Node::VolumeRel { delta, span } => {
                let want = st.vol as i32 + *delta as i32;
                let got = want.clamp(0, 15);
                if got != want {
                    self.diags.push(Diagnostic::warning(
                        codes::VOLUME_CLAMPED,
                        *span,
                        msg!("W0108-clamped", want = want, got = got),
                    ));
                }
                st.vol = got as u8;
                st.last_extendable = Extendable::None;
            }
            Node::Transpose { value, .. } => {
                st.transpose = *value as i32;
                st.last_extendable = Extendable::None;
            }
            Node::Gate { value, .. } => {
                st.gate = *value;
                st.last_extendable = Extendable::None;
            }
            Node::GateCut { ticks, .. } => {
                st.gate_cut = *ticks as u64 * NOTATION_SCALE as u64;
                st.last_extendable = Extendable::None;
            }
            Node::Tone { value, span } => {
                st.last_extendable = Extendable::None;
                if !self.spec.has_tone(*value) {
                    let ids: Vec<String> = self
                        .spec
                        .tones
                        .iter()
                        .map(|t| format!("@{}", t.id))
                        .collect();
                    self.diags.push(Diagnostic::error(
                        codes::TONE_UNAVAILABLE,
                        *span,
                        msg!(
                            "E0505-unknown",
                            synth = self.spec.name,
                            value = value,
                            tones = ids.join(" ")
                        ),
                    ));
                    return;
                }
                let t = st.tick;
                self.push(st, t, EventKind::Tone(*value), *span);
            }
            Node::Param {
                name,
                value,
                word,
                ramp,
                span,
            } => {
                st.last_extendable = Extendable::None;
                // `%out=名前`：曲の出口（`#out`）へ送る。`%bus=名前` と同じ送り方で、送り先が出口であることを確かめる
                if name == "out" {
                    if !uses_mixer(self.spec) {
                        // `#out` の行で知らせた（W0120）ときは重ねない
                        if !self.mix_warned && self.ast.buses.is_empty() {
                            self.mix_warned = true;
                            self.diags.push(Diagnostic::warning(
                                codes::NO_MIXER,
                                *span,
                                msg!("W0120-out", synth = self.spec.name),
                            ));
                        }
                        return;
                    }
                    if ramp.is_some() {
                        self.diags.push(Diagnostic::error(
                            codes::BAD_PARAM_SYNTAX,
                            *span,
                            msg!("E0219-word", name = name),
                        ));
                        return;
                    }
                    let k = match out_target(self.ast, word.as_deref(), *value, *span) {
                        Ok(k) => k,
                        Err(d) => {
                            self.diags.push(*d);
                            return;
                        }
                    };
                    let (Some(_), Some(idx)) =
                        (&self.bus_plan, mixer_param_index(self.spec, "bus"))
                    else {
                        return;
                    };
                    let t = st.tick;
                    self.push(
                        st,
                        t,
                        EventKind::Param {
                            id: idx as u16,
                            value: BUS_REF + k as u32,
                        },
                        *span,
                    );
                    return;
                }
                // `%mix.名前`：トラックのミキサーの値（音源に同じ名前があっても、ミキサーの値を書く）
                let mixer = name.starts_with("mix.");
                let name = match name.strip_prefix("mix.") {
                    Some(n) => {
                        if !uses_mixer(self.spec) {
                            if !self.mix_warned {
                                self.mix_warned = true;
                                self.diags.push(Diagnostic::warning(
                                    codes::NO_MIXER,
                                    *span,
                                    msg!("W0120-mix", synth = self.spec.name),
                                ));
                            }
                            return;
                        }
                        if !is_mixer_name(n) {
                            self.diags.push(Diagnostic::error(
                                codes::UNKNOWN_PARAM,
                                *span,
                                msg!("E0504-mix", name = n),
                            ));
                            return;
                        }
                        n
                    }
                    None => name.as_str(),
                };
                // `%mix.名前` は、音源が同じ名前を持っていても、一覧の後ろのミキサーの値
                let idx = if mixer {
                    mixer_param_index(self.spec, name)
                } else {
                    self.spec.param_index(name)
                };
                let Some(idx) = idx else {
                    let names: Vec<&str> = self.spec.params.iter().map(|p| p.name).collect();
                    let message = if names.is_empty() {
                        msg!("E0504-unknown-none", synth = self.spec.name, name = name)
                    } else {
                        msg!(
                            "E0504-unknown",
                            synth = self.spec.name,
                            name = name,
                            names = names.join(", ")
                        )
                    };
                    let mut d = Diagnostic::error(codes::UNKNOWN_PARAM, *span, message);
                    // 候補の値は、そのパラメータの範囲に収める（範囲の外の値を案内すると、直した先で E0301 になる）
                    let near = crate::nearest(name, &names);
                    if let Some(q) =
                        near.and_then(|n| self.spec.params.iter().find(|p| p.name == n))
                    {
                        d = d.with_suggestion(format!(
                            "%{}={}",
                            q.name,
                            (*value).clamp(q.min, q.max)
                        ));
                    }
                    self.diags.push(d);
                    return;
                };
                let p = &self.spec.params[idx];
                // `%bus=名前`：`#bus` で定義したバスへ送る（番号は曲を組み立てるときに決める。`buses.rs`）
                let value = match word {
                    Some(w) => {
                        if name != "bus" || ramp.is_some() {
                            self.diags.push(Diagnostic::error(
                                codes::BAD_PARAM_SYNTAX,
                                *span,
                                msg!("E0219-word", name = name),
                            ));
                            return;
                        }
                        let Some(k) = self.ast.buses.iter().position(|b| &b.name == w) else {
                            self.diags.push(undefined_bus(self.ast, w, *span));
                            return;
                        };
                        if self.bus_plan.is_none() {
                            // バスの定義に誤りがある（そちらで知らせた）か、ミキサーを使わない音源
                            return;
                        }
                        let t = st.tick;
                        self.push(
                            st,
                            t,
                            EventKind::Param {
                                id: idx as u16,
                                value: BUS_REF + k as u32,
                            },
                            *span,
                        );
                        return;
                    }
                    None => value,
                };
                if *value < p.min || *value > p.max {
                    // 一覧の名前で出す（チップの音源のミキサーのパンは `mix.pan`。案内もそのまま書ける）
                    self.diags.push(
                        Diagnostic::error(
                            codes::OUT_OF_RANGE,
                            *span,
                            msg!(
                                "E0301-param",
                                name = p.name,
                                value = value,
                                min = p.min,
                                max = p.max
                            ),
                        )
                        .with_suggestion(format!(
                            "%{}={}",
                            p.name,
                            (*value).clamp(p.min, p.max)
                        )),
                    );
                    return;
                }
                let t = st.tick;
                if let Some(len) = ramp {
                    // 今の値は全トラックが出そろってから決まるので、ここでは覚えておくだけ
                    let dur = self.ticks(len, st.len_ticks, *span);
                    self.param_ramps.push(ParamRamp {
                        seq: self.events.len(),
                        track: st.track,
                        id: idx as u16,
                        synth_wide: p.scope == crate::synth::Scope::Synth,
                        start: t,
                        ticks: dur,
                        target: *value,
                        span: *span,
                    });
                    return;
                }
                self.push(
                    st,
                    t,
                    EventKind::Param {
                        id: idx as u16,
                        value: *value,
                    },
                    *span,
                );
            }
            Node::Loop {
                body,
                break_at,
                count,
                ..
            } => {
                st.last_extendable = Extendable::None;
                self.loop_depth += 1;
                for i in 0..*count {
                    let last = i + 1 == *count;
                    match (last, break_at) {
                        (true, Some(b)) => self.seq(&body[..*b], st),
                        _ => self.seq(body, st),
                    }
                    if self.aborted {
                        break;
                    }
                }
                self.loop_depth -= 1;
            }
            Node::MacroRef { name, span } => {
                let Some(idx) = self.ast.macros.iter().position(|m| &m.name == name) else {
                    let mut d = Diagnostic::error(
                        codes::UNDEFINED_MACRO,
                        *span,
                        msg!("E0401-undefined", name = name),
                    );
                    let names: Vec<&str> =
                        self.ast.macros.iter().map(|m| m.name.as_str()).collect();
                    // 音色集の音色の名前なら、綴りの近い名前より読み込みの行を案内する
                    // （生成AI や人が音色集の音色を `#include` せずに呼んだとき）
                    if let Some(t) = crate::synth::tones::find(self.spec, name) {
                        d = d.with_suggestion(t.include_line());
                    } else if let Some(near) = crate::nearest(name, &names) {
                        d = d.with_suggestion(format!("${}", near));
                    }
                    self.diags.push(d);
                    return;
                };
                self.used[idx] = true;
                if self.stack.contains(&idx) {
                    self.diags.push(Diagnostic::error(
                        codes::RECURSIVE_MACRO,
                        *span,
                        msg!("E0402-recursive", name = name),
                    ));
                    return;
                }
                self.stack.push(idx);
                let nodes = &self.ast.macros[idx].nodes;
                self.seq(nodes, st);
                self.stack.pop();
            }
            Node::LoopPoint { span } => {
                st.last_extendable = Extendable::None;
                if let Some((_, prev)) = st.loop_point {
                    self.diags.push(Diagnostic::error(
                        codes::LOOP_POINT_TWICE,
                        *span,
                        msg!("E0405-twice", line = prev.line),
                    ));
                } else {
                    st.loop_point = Some((st.tick, *span));
                }
            }
            Node::Envelope { name, span } => {
                st.last_extendable = Extendable::None;
                let Some(di) = self.ast.envelopes.iter().position(|e| &e.name == name) else {
                    let mut d = Diagnostic::error(
                        codes::UNDEFINED_ENVELOPE,
                        *span,
                        msg!("E0407-undefined", name = name),
                    );
                    let names: Vec<&str> =
                        self.ast.envelopes.iter().map(|e| e.name.as_str()).collect();
                    if let Some(near) = crate::nearest(name, &names) {
                        d = d.with_suggestion(format!("@env {}", near));
                    }
                    self.diags.push(d);
                    return;
                };
                let idx = match self.env_map[di] {
                    Some(i) => i,
                    None => {
                        if self.envelopes.len() >= MAX_ENVELOPES {
                            self.diags.push(Diagnostic::error(
                                codes::BAD_ENVELOPE_DEF,
                                *span,
                                msg!("E0221-too-many", max = MAX_ENVELOPES),
                            ));
                            return;
                        }
                        let i = self.envelopes.len() as u8;
                        self.envelopes
                            .push(VolumeEnvelope::from_def(&self.ast.envelopes[di]));
                        self.env_map[di] = Some(i);
                        i
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Envelope(idx), *span);
            }
            Node::Vibrato { name, span } => {
                st.last_extendable = Extendable::None;
                let idx = if name == "off" {
                    None
                } else {
                    let Some(di) = self.ast.vibratos.iter().position(|e| &e.name == name) else {
                        let names: Vec<&str> =
                            self.ast.vibratos.iter().map(|e| e.name.as_str()).collect();
                        self.undefined_effect("@vib", "@vib {} = 12 55 30", name, &names, *span);
                        return;
                    };
                    match self.vib_map[di] {
                        Some(i) => Some(i),
                        None => {
                            if self.vibratos.len() >= MAX_ENVELOPES {
                                self.too_many_effects(term("vibrato"), *span);
                                return;
                            }
                            let d = &self.ast.vibratos[di];
                            let i = self.vibratos.len() as u8;
                            self.vibratos.push(Vibrato {
                                name: d.name.clone(),
                                delay: d.delay,
                                speed: d.speed,
                                depth: d.depth,
                            });
                            self.vib_map[di] = Some(i);
                            Some(i)
                        }
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Vibrato(idx), *span);
            }
            Node::Detune { name, span } => {
                st.last_extendable = Extendable::None;
                let idx = if name == "off" {
                    None
                } else {
                    let Some(di) = self.ast.detunes.iter().position(|e| &e.name == name) else {
                        let names: Vec<&str> =
                            self.ast.detunes.iter().map(|e| e.name.as_str()).collect();
                        self.undefined_effect(
                            "@detune",
                            "@detune {} = 0 -20 …",
                            name,
                            &names,
                            *span,
                        );
                        return;
                    };
                    match self.detune_map[di] {
                        Some(i) => Some(i),
                        None => {
                            if self.detunes.len() >= MAX_ENVELOPES {
                                self.too_many_effects(term("detune"), *span);
                                return;
                            }
                            let d = &self.ast.detunes[di];
                            let i = self.detunes.len() as u8;
                            self.detunes.push(DetuneEnvelope {
                                name: d.name.clone(),
                                steps: d.steps.iter().map(|s| (s.cents, s.frames)).collect(),
                                loop_at: d.loop_at.map(|v| v as u16),
                                release_at: d.release_at.map(|v| v as u16),
                            });
                            self.detune_map[di] = Some(i);
                            Some(i)
                        }
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Detune(idx), *span);
            }
            Node::Shot { name, volume, span } => {
                if self.in_shot {
                    self.diags.push(Diagnostic::error(
                        codes::BAD_SHOT,
                        *span,
                        msg!("E0230-in-shot", name = name),
                    ));
                    return;
                }
                let Some(di) = self.ast.shots.iter().position(|s| &s.name == name) else {
                    self.diags.push(Diagnostic::error(
                        codes::UNDEFINED_SHOT,
                        *span,
                        msg!("E0415-undefined", name = name),
                    ));
                    return;
                };
                let id = match self.shot_map[di] {
                    Some(i) => i,
                    None => {
                        if self.shot_order.len() >= MAX_ENVELOPES {
                            self.too_many_effects(term("shot"), *span);
                            return;
                        }
                        let i = self.shot_order.len() as u8;
                        self.shot_order.push(di);
                        self.shot_map[di] = Some(i);
                        i
                    }
                };
                let vel = volume.unwrap_or(st.vol);
                let t = st.tick;
                self.push(st, t, EventKind::Shot { id, vel }, *span);
            }
            Node::Mark { name, span } => {
                // 何度も通る場所（ループ・マクロの中）には書けない（位置が 1 つに決まらない）
                if self.loop_depth > 0 || !self.stack.is_empty() {
                    self.diags.push(Diagnostic::error(
                        codes::MARKER_IN_LOOP,
                        *span,
                        msg!("E0414-in-loop", name = name),
                    ));
                    return;
                }
                self.record_marker(name, st.track, st.tick, *span);
            }
            Node::Swing { value, .. } => {
                // 音には影響しない。ここから先のこのトラックのスウィングを記録する
                // （ずらすのは展開の最後。`song::swing`）
                let t = st.tick;
                self.swings.push((st.track, t, *value));
            }
            Node::BarCheck { bar, span } => {
                // 音には影響しない。展開した位置が小節の頭か（その番号の小節の頭か）だけを確かめる
                self.check_bar(*bar, st.track, st.tick, *span);
            }
            Node::Arp { name, span } => {
                st.last_extendable = Extendable::None;
                let idx = if name == "off" {
                    None
                } else {
                    let Some(di) = self.ast.arps.iter().position(|e| &e.name == name) else {
                        let names: Vec<&str> =
                            self.ast.arps.iter().map(|e| e.name.as_str()).collect();
                        self.undefined_effect("@arp", "@arp {} = * 0 4 7", name, &names, *span);
                        return;
                    };
                    match self.arp_map[di] {
                        Some(i) => Some(i),
                        None => {
                            if self.arps.len() >= MAX_ENVELOPES {
                                self.too_many_effects(term("arpeggio"), *span);
                                return;
                            }
                            let d = &self.ast.arps[di];
                            let i = self.arps.len() as u8;
                            self.arps.push(DetuneEnvelope {
                                name: d.name.clone(),
                                steps: d.steps.iter().map(|s| (s.cents, s.frames)).collect(),
                                loop_at: d.loop_at.map(|v| v as u16),
                                release_at: d.release_at.map(|v| v as u16),
                            });
                            self.arp_map[di] = Some(i);
                            Some(i)
                        }
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Arp(idx), *span);
            }
            Node::Duty { name, span } => {
                st.last_extendable = Extendable::None;
                let idx = if name == "off" {
                    None
                } else {
                    let Some(di) = self.ast.duties.iter().position(|e| &e.name == name) else {
                        let names: Vec<&str> =
                            self.ast.duties.iter().map(|e| e.name.as_str()).collect();
                        self.undefined_effect("@duty", "@duty {} = 0:4 1:4", name, &names, *span);
                        return;
                    };
                    match self.duty_map[di] {
                        Some(i) => Some(i),
                        None => {
                            if self.duties.len() >= MAX_ENVELOPES {
                                self.too_many_effects(term("duty"), *span);
                                return;
                            }
                            let i = self.duties.len() as u8;
                            self.duties
                                .push(VolumeEnvelope::from_def(&self.ast.duties[di]));
                            self.duty_map[di] = Some(i);
                            Some(i)
                        }
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Duty(idx), *span);
            }
            Node::Layer { slot, name, span } => {
                self.layer_select(st, *slot, name, *span);
            }
            Node::Wavetable { name, span } => {
                st.last_extendable = Extendable::None;
                self.wavetable_select(st, name, *span);
            }
            Node::Wave { name, span } => {
                st.last_extendable = Extendable::None;
                let Some(wi) = self.ast.waves.iter().position(|e| &e.name == name) else {
                    let names: Vec<&str> = self.ast.waves.iter().map(|e| e.name.as_str()).collect();
                    self.undefined_effect("@wave", "@wave {} = v0 v1 … v31", name, &names, *span);
                    return;
                };
                let idx = match self.wave_map[wi] {
                    Some(i) => i,
                    None => {
                        if self.waves.len() >= MAX_ENVELOPES {
                            self.too_many_effects(term("wave"), *span);
                            return;
                        }
                        let i = self.waves.len() as u8;
                        self.waves.push(self.ast.waves[wi].values);
                        self.wave_map[wi] = Some(i);
                        i
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::Wave(idx), *span);
            }
            Node::Fm { name, span } => {
                st.last_extendable = Extendable::None;
                let Some(fi) = self.ast.fm_defs.iter().position(|e| &e.name == name) else {
                    let names: Vec<&str> =
                        self.ast.fm_defs.iter().map(|e| e.name.as_str()).collect();
                    self.undefined_effect(
                        "@fm",
                        "@fm {} = ALG FB / AR DR SR RR SL TL KS ML DT AM / …",
                        name,
                        &names,
                        *span,
                    );
                    return;
                };
                let idx = match self.fm_map[fi] {
                    Some(i) => i,
                    None => {
                        if self.fm_patches.len() >= MAX_ENVELOPES {
                            self.too_many_effects(term("fm"), *span);
                            return;
                        }
                        let i = self.fm_patches.len() as u8;
                        self.fm_patches.push(self.ast.fm_defs[fi].values);
                        self.fm_map[fi] = Some(i);
                        i
                    }
                };
                let t = st.tick;
                self.push(st, t, EventKind::FmPatch(idx), *span);
            }
            Node::Error { .. } => {}
        }
    }
}
