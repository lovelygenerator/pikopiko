//! 1 トラックを平らなイベント列にする `Expander` と、その状態（`State`：オクターブ・音長・音量・
//! 音色など、`Pending`：まだ出していないタイ・スラーの音）。
//!
//! ループ・マクロは呼ぶたびに中の項目をたどり直し、`MAX_EVENTS`・`MAX_STEPS` を超えたら止める
//! （書き間違いの無限ループでも固まらないように）。1 項目の処理は `node.rs`。

use super::*;

/// 音を鳴らす長さ（`q` の割合で縮め、`q%n` の分を引く）。`len` は音長（内部の tick）。
/// `gate`・`gate_cut` は音を書いた時点の値（音の後に書いた `q`・`q%n` はその音に効かない）。
/// `q%n` で短くなりすぎるときは表記上 1 tick を下限にする（音長がそれより短ければ音長）。
pub(super) fn gated_len(len: u64, gate: u8, gate_cut: u64) -> u64 {
    let g = (len * gate as u64 / 8).max(1).min(len.max(1));
    if gate_cut == 0 {
        return g;
    }
    g.saturating_sub(gate_cut)
        .max(NOTATION_SCALE as u64)
        .min(len.max(1))
}

pub(super) struct State {
    pub(super) track: u8,
    pub(super) tick: u64,
    pub(super) octave: i32,
    pub(super) len_ticks: u32,
    pub(super) vol: u8,
    pub(super) gate: u8,
    /// `q%n` で切り詰める量（内部の tick）。
    pub(super) gate_cut: u64,
    /// 移調（`k`、半音）。音符・ポルタメント・和音の高さに足す。
    pub(super) transpose: i32,
    /// 鳴らし始めてまだ確定していない音：(開始tick, 長さ, key, span)
    pub(super) pending: Option<Pending>,
    /// 直前が `&` で、次の音符（か和音）につなぐ。
    pub(super) tie_open: Option<Span>,
    /// 開いている `&` が和音の後に書かれたか（次は和音でなければならない）。
    pub(super) tie_from_chord: bool,
    /// `^` が付けられる直前の要素（音符か休符）があるか。
    pub(super) last_extendable: Extendable,
    /// `*` の (tick, 位置)。
    pub(super) loop_point: Option<(u64, Span)>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Extendable {
    None,
    Note,
    /// ポルタメント（`^` で伸ばせるが、`&` ではつなげない）。
    Porta,
    /// 和音（`^` で伸ばせるが、`&` ではつなげない）。
    Chord,
    Rest,
}

pub(super) struct Pending {
    pub(super) seg_start: u64,
    pub(super) seg_len: u64,
    pub(super) key: u8,
    /// 音を書いた時点の `q`（`&` と次の音符の間には `q` を書けないので、つないだ音も同じ値）。
    pub(super) gate: u8,
    /// 音を書いた時点の `q%n`（内部の tick）。
    pub(super) gate_cut: u64,
}

impl Pending {
    pub(super) fn new(seg_start: u64, seg_len: u64, key: u8, st: &State) -> Self {
        Pending {
            seg_start,
            seg_len,
            key,
            gate: st.gate,
            gate_cut: st.gate_cut,
        }
    }

    /// 鳴らす長さ（内部の tick）。
    pub(super) fn gated(&self) -> u64 {
        gated_len(self.seg_len, self.gate, self.gate_cut)
    }
}

impl State {
    pub(super) fn new(track: u8) -> Self {
        State {
            track,
            tick: 0,
            octave: DEFAULT_OCTAVE as i32,
            len_ticks: DEFAULT_LENGTH_TICKS,
            vol: DEFAULT_VOLUME,
            gate: DEFAULT_GATE,
            gate_cut: 0,
            transpose: 0,
            pending: None,
            tie_open: None,
            tie_from_chord: false,
            last_extendable: Extendable::None,
            loop_point: None,
        }
    }
}

pub(super) struct Expander<'a> {
    pub(super) ast: &'a Ast,
    /// いま展開しているトラックの音源（[`Expander::use_track`] で切り替える）。
    pub(super) spec: &'a SynthSpec,
    /// いま展開しているトラックの音源で、正しく鳴らせる音域。
    pub(super) key_range: (u8, u8),
    /// 曲の音源ごとの説明と音域（レーンの順。`lanes.rs`）。
    pub(super) lane_specs: Vec<(&'a SynthSpec, (u8, u8))>,
    /// トラックの番号（`A` = 0）→ レーンの番号（`lanes::NO_SYNTH` はどれにも属さない）。
    pub(super) track_lane: Vec<u8>,
    pub(super) diags: Vec<Diagnostic>,
    pub(super) events: Vec<Event>,
    pub(super) steps: usize,
    pub(super) aborted: bool,
    pub(super) stack: Vec<usize>,
    pub(super) used: Vec<bool>,
    /// エンベロープの定義の添字 → 曲の中の番号（使われたものだけ）。
    pub(super) env_map: Vec<Option<u8>>,
    pub(super) envelopes: Vec<VolumeEnvelope>,
    pub(super) vib_map: Vec<Option<u8>>,
    pub(super) vibratos: Vec<Vibrato>,
    pub(super) detune_map: Vec<Option<u8>>,
    pub(super) detunes: Vec<DetuneEnvelope>,
    pub(super) arp_map: Vec<Option<u8>>,
    pub(super) arps: Vec<DetuneEnvelope>,
    pub(super) duties: Vec<VolumeEnvelope>,
    pub(super) duty_map: Vec<Option<u8>>,
    /// 波形メモリの波形（`@wave`）。曲の中の番号は使われた順。
    pub(super) waves: Vec<[i8; pikopiko_runtime::WAVE_LEN]>,
    pub(super) wave_map: Vec<Option<u8>>,
    /// FM 音源の音色（`@fm`）。曲の中の番号は使われた順。
    pub(super) fm_patches: Vec<[u8; pikopiko_runtime::PATCH_LEN]>,
    pub(super) fm_map: Vec<Option<u8>>,
    /// `@wavetable` の定義の添字 → 置いたスロット（使われたものだけ）。
    pub(super) wavetable_map: Vec<Option<u8>>,
    /// `@wavetable` で作った表（置いた順。展開の後で音源の設定の `wavetables` に足す）。
    pub(super) wavetable_assets: Vec<crate::synth::WavetableAsset>,
    /// 取り込んだ表が使うメモリの合計（`#wavetable` の分から始める）。
    pub(super) wavetable_bytes: usize,
    /// `@wavetable` の定義を曲の中で使ったか（置けなかったときも。使っていない警告に使う）。
    pub(super) wavetable_used: Vec<bool>,
    /// `@wave` の定義のうち、使った `@wavetable` に並べたもの（使っていない警告を出さない）。
    pub(super) waves_in_tables: Vec<bool>,
    /// ウェーブテーブルを持たない音源で `@wavetable` を使った警告を出したか（曲で 1 回だけ）。
    pub(super) wavetable_warned: bool,
    /// ポルタメントのイベント：(`events` の添字, 始まりの tick, かける tick 数)。
    /// フレーム数は全トラックのテンポが出そろってから決める。
    pub(super) glides: Vec<(usize, u64, u64)>,
    /// 加速・減速（`t140,2`）。テンポの段は全トラックのテンポが出そろってから作る。
    pub(super) ramps: Vec<Ramp>,
    /// パラメータを時間で動かす（`%cutoff=100,2`）。段は全トラックが出そろってから作る。
    pub(super) param_ramps: Vec<ParamRamp>,
    /// マーカー（名前、tick、位置、最初に書いたトラックの番号）。
    pub(super) markers: Vec<(String, u64, Span, u8)>,
    /// `@swing` の指定（トラック、tick、値）。トラックごとに tick の順に並ぶ。
    pub(super) swings: Vec<(u8, u64, Option<Swing>)>,
    /// 小節の確認で、トラックごとに最後に知らせたずれ（同じずれを続けて出さないため。`bars.rs`）。
    pub(super) bar_memo: BarMemo,
    /// いま展開しているループ `[ ]` の深さ。
    pub(super) loop_depth: u32,
    /// ショットの定義の添字 → 曲の中の番号（使われたものだけ）。
    pub(super) shot_map: Vec<Option<u8>>,
    /// 曲で使うショットの定義の添字（使われた順）。
    pub(super) shot_order: Vec<usize>,
    /// ショットの中身を展開している（中ではショットを鳴らせない）。
    pub(super) in_shot: bool,
    /// トラックの中で層を選んだ所（`@layer2 名前` など。書いた順）。
    pub(super) layer_sels: Vec<LayerSel>,
    /// 層の定義を使ったか（定義の添字）。
    pub(super) layer_used: Vec<bool>,
    /// ロール（`e1:32`）の 1 打を展開している間の、1 打の長さ（内部の tick）。`Some` の間は
    /// [`Expander::ticks`] が音符の音長の代わりにこれを返す（`roll.rs`）。
    pub(super) roll_stroke: Option<u64>,
    /// 層の定義を音色のイベントにしたもの（定義の順。誤りのあった定義は `None`）。
    pub(super) layer_timbres: Vec<Option<LayerTimbre>>,
    /// `#bus` の定義を確かめたもの（バスがない・音源がミキサーを使わない・誤りがあれば `None`。`buses.rs`）。
    pub(super) bus_plan: Option<BusPlan>,
    /// ミキサーを使わない音源で `%mix.名前` を書いた警告を出したか（曲で 1 回だけ）。
    pub(super) mix_warned: bool,
}

/// 1曲で使えるエンベロープの数の上限（イベント列バイナリで1バイトの番号にするため）。
pub const MAX_ENVELOPES: usize = 255;

pub(crate) fn node_span(n: &Node) -> Span {
    match n {
        Node::Note { span, .. }
        | Node::Rest { span, .. }
        | Node::Extend { span, .. }
        | Node::Tie { span }
        | Node::Octave { span, .. }
        | Node::OctaveUp { span }
        | Node::OctaveDown { span }
        | Node::DefaultLength { span, .. }
        | Node::Tempo { span, .. }
        | Node::Volume { span, .. }
        | Node::VolumeRel { span, .. }
        | Node::Transpose { span, .. }
        | Node::Gate { span, .. }
        | Node::GateCut { span, .. }
        | Node::Tone { span, .. }
        | Node::Loop { span, .. }
        | Node::MacroRef { span, .. }
        | Node::Param { span, .. }
        | Node::LoopPoint { span }
        | Node::Envelope { span, .. }
        | Node::Vibrato { span, .. }
        | Node::Detune { span, .. }
        | Node::Arp { span, .. }
        | Node::Duty { span, .. }
        | Node::Wave { span, .. }
        | Node::Fm { span, .. }
        | Node::Wavetable { span, .. }
        | Node::Layer { span, .. }
        | Node::Mark { span, .. }
        | Node::Swing { span, .. }
        | Node::BarCheck { span, .. }
        | Node::Portamento { span, .. }
        | Node::Chord { span, .. }
        | Node::Roll { span, .. }
        | Node::Shot { span, .. }
        | Node::Error { span } => *span,
    }
}

impl<'a> Expander<'a> {
    pub(super) fn push(&mut self, st: &State, tick: u64, kind: EventKind, span: Span) {
        if self.events.len() >= MAX_EVENTS {
            self.abort(span);
            return;
        }
        self.events.push(Event {
            tick,
            track: st.track,
            kind,
            span,
        });
    }

    pub(super) fn abort(&mut self, span: Span) {
        if !self.aborted {
            self.aborted = true;
            self.diags.push(Diagnostic::error(
                codes::TOO_LONG,
                span,
                msg!("E0404-too-long", events = MAX_EVENTS, steps = MAX_STEPS),
            ));
        }
    }

    /// 保留中の音を閉じる（NoteOff を置く）。
    pub(super) fn flush(&mut self, st: &mut State) {
        st.tie_from_chord = false;
        if let Some(tie) = st.tie_open.take() {
            self.diags.push(Diagnostic::error(
                codes::BAD_TIE,
                tie,
                msg!("E0210-no-note-after"),
            ));
        }
        if let Some(p) = st.pending.take() {
            let gated = p.gated();
            let span = Span::default();
            self.push(st, p.seg_start + gated, EventKind::NoteOff, span);
        }
    }

    pub(super) fn ticks(&mut self, len: &Length, default: u32, span: Span) -> u64 {
        if let Some(stroke) = self.roll_stroke {
            return stroke;
        }
        if let Some(t) = len.ticks {
            // tick で書いた音長（表記上の tick）
            return t as u64 * NOTATION_SCALE as u64;
        }
        let base = match len.value {
            Some(v) => WHOLE_TICKS / v,
            None => default,
        };
        if !dots_ok(base, len.dots) {
            self.diags.push(Diagnostic::error(
                codes::BAD_LENGTH,
                span,
                msg!(
                    "E0302-default-dots",
                    ticks = notation_ticks(base as u64),
                    dots = len.dots
                ),
            ));
            return base as u64;
        }
        let mut t = base as u64;
        for d in 1..=len.dots {
            t += (base >> d) as u64;
        }
        t
    }

    pub(super) fn seq(&mut self, nodes: &[Node], st: &mut State) {
        for n in nodes {
            if self.aborted {
                return;
            }
            self.steps += 1;
            if self.steps > MAX_STEPS {
                self.abort(node_span(n));
                return;
            }
            self.node(n, st);
        }
    }

    /// 和音（`'c e g'4`）。中の `>` `<` は和音の後に残さない。
    pub(super) fn chord(&mut self, notes: &[ChordNote], len: &Length, span: Span, st: &mut State) {
        // `&` でつないだ和音は、前の音を離さずに音源へ渡す（`legato`）。`&` がなければ、隙間がなくても
        // 前の音を離してから新しい音として鳴らす（単音と同じ。音源はエンベロープを頭から鳴らす）
        let tied = st.tie_open.take().is_some();
        st.tie_from_chord = false;
        let dur = self.ticks(len, st.len_ticks, span);
        let mut keys = [0u8; MAX_CHORD_NOTES];
        let mut ok = true;
        for (i, n) in notes.iter().enumerate().take(MAX_CHORD_NOTES) {
            let oct = st.octave + n.octave as i32;
            if !(0..=9).contains(&oct) {
                self.diags.push(Diagnostic::error(
                    codes::OCTAVE_OUT_OF_RANGE,
                    n.span,
                    msg!("E0305-range", octave = oct),
                ));
                ok = false;
                continue;
            }
            let key = (oct + 1) * 12 + n.pitch.semitone() + st.transpose;
            if !(0..=127).contains(&key) {
                self.diags.push(Diagnostic::error(
                    codes::KEY_OUT_OF_RANGE,
                    n.span,
                    msg!("E0304-range", key = key),
                ));
                ok = false;
                continue;
            }
            let key = key as u8;
            if key < self.key_range.0 || key > self.key_range.1 {
                self.diags.push(Diagnostic::warning(
                    codes::KEY_OUTSIDE_SYNTH,
                    n.span,
                    msg!(
                        "W0501-outside",
                        synth = self.spec.name,
                        note = crate::report::info::key_name(key),
                        low = crate::report::info::key_name(self.key_range.0),
                        high = crate::report::info::key_name(self.key_range.1)
                    ),
                ));
            }
            keys[i] = key;
        }
        if notes.len() > self.spec.polyphony as usize {
            // 1 音しか鳴らせない音源には、アルペジオ（分散和音）も案内する
            let message = if self.spec.polyphony <= 1 {
                msg!("E0506-mono", synth = self.spec.name, count = notes.len())
            } else {
                msg!(
                    "E0506-too-many",
                    synth = self.spec.name,
                    max = self.spec.polyphony,
                    count = notes.len()
                )
            };
            self.diags.push(Diagnostic::error(
                codes::CHORD_OVER_POLYPHONY,
                span,
                message,
            ));
            ok = false;
        }
        let keys = ChordKeys::new(&keys[..notes.len().min(MAX_CHORD_NOTES)]);
        let (true, Some(keys)) = (ok, keys) else {
            self.flush(st);
            st.tick += dur;
            st.last_extendable = Extendable::Chord;
            return;
        };
        let legato = tied && st.pending.is_some();
        if legato {
            st.pending = None;
        } else {
            self.flush(st);
        }
        let start = st.tick;
        st.pending = Some(Pending::new(start, dur, keys.as_slice()[0], st));
        let vel = st.vol;
        self.push(st, start, EventKind::Chord { keys, vel, legato }, span);
        st.tick += dur;
        st.last_extendable = Extendable::Chord;
    }

    pub(super) fn undefined_effect(
        &mut self,
        cmd: &str,
        example: &str,
        name: &str,
        names: &[&str],
        span: Span,
    ) {
        let mut d = Diagnostic::error(
            codes::UNDEFINED_EFFECT,
            span,
            msg!(
                "E0409-undefined",
                cmd = cmd,
                name = name,
                example = example.replace("{}", name)
            ),
        );
        if let Some(near) = crate::nearest(name, names) {
            d = d.with_suggestion(format!("{} {}", cmd, near));
        }
        self.diags.push(d);
    }

    pub(super) fn too_many_effects(&mut self, what: DiagArg, span: Span) {
        self.diags.push(Diagnostic::error(
            codes::BAD_EFFECT_DEF,
            span,
            msg!("E0223-too-many", what = what, max = MAX_ENVELOPES),
        ));
    }
}

impl<'a> Expander<'a> {
    /// トラック `track`（`A` = 0）の音源に切り替える（検査・音域・既定値をその音源で行うため）。
    /// どの音源にも属さないトラックは先頭の音源のまま（そのトラックは E0507 で止まる）。
    pub(super) fn use_track(&mut self, track: u8) {
        let lane = self
            .track_lane
            .get(usize::from(track))
            .copied()
            .unwrap_or(0);
        if let Some(&(spec, key_range)) = self.lane_specs.get(usize::from(lane)) {
            self.spec = spec;
            self.key_range = key_range;
        }
    }

    /// トラック `track` の音源。
    pub(super) fn spec_of(&self, track: u8) -> &'a SynthSpec {
        let lane = self
            .track_lane
            .get(usize::from(track))
            .copied()
            .unwrap_or(0);
        self.lane_specs
            .get(usize::from(lane))
            .map_or(self.lane_specs[0].0, |l| l.0)
    }
}
