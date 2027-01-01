//! 層（`@layer 名前 = 音色`、`@layer2 名前`・`@layer3 名前`）の展開：層を選んだトラック（親）ごとに、
//! 親の演奏を写した**隠れたトラック**を作る。
//!
//! ## なぜこの形か
//!
//! 役割の違う音（明るく短いアタック・暗く長いボディ・ノイズの息）を重ねると、音に厚みと実際の楽器らしさが
//! 出る。役割ごとに別のフィルターと音量のエンベロープが要るので、層ごとに 1 トラック分の音作りを丸ごと
//! 持たせる。音源の口（`Synth`）とイベント列バイナリの形を変えずにそれを作るため、翻訳のときに層を
//! 隠れたトラックへ展開する。隠れたトラックは親の音符・強さ・移調・音程エフェクトをそのまま写すので、
//! 層の間で音符がずれない。音色だけを層の定義から取る。
//!
//! ## 約束
//!
//! - 隠れたトラックは、書いたトラックの後ろに置く（`Song::tracks` の名前は `親:層の番号`。例 `A:2`）。
//!   親の番号を [`Song::layer_parent`] で引ける。
//! - 隠れたトラックの頭に、音源のパラメータ `lay_of`（親の番号 + 1）を置く。音源は層のトラックを
//!   先に鳴らし、親のエフェクトの前に足す（音源の側の約束。`lay_of` を持つ音源だけが層を持てる）。
//! - 写すもの：音符（`NoteOn`・`NoteOff`・和音）、音量エンベロープ・ビブラート・デチューン・
//!   アルペジオ・ポルタメント、演奏のパラメータ（[`PERFORMANCE_PARAMS`]）。音色（`@n`・ほかの `%`・
//!   `@duty`・`@wave`）は写さない（層の音色は層の定義から取る）。
//! - 層を選び直すと、前の定義で書いたパラメータのうち新しい定義にないものは既定値に戻す（`@n` を
//!   選び直したときと同じく、定義の値だけで決まる音にする）。
//! - 層を外した（`off`）後に始まる音は写さない。外す前に始まった音は、親と同じ所で離す。
//! - 同じ tick では、親のイベントが層のイベントより先に来る（音源が親の発音の乱数を層に写すため）。

use super::*;

/// 層のトラックにも写す、演奏のパラメータ（音色ではなく、弾き方を決めるもの）。
/// 音源にない名前は無視する。
///
/// ダンパーペダル `pedal` も弾き方なので写す。本物の楽器のダンパーは 1 つの鍵盤の全部の弦に同時に効くので、
/// 弦を層で重ねた音色（ハンマーダルシマーなど）でも、親に `%pedal=0` と書いた所で層の響きも一緒に止まるようにする。
/// 層の定義に書いた `pedal` は層を選んだ所で効き、親が同じ tick 以降に書いた値がそれを上書きする。
///
/// 音色全体の明るさ `tone_bright` と長さ `tone_len` も写す。どちらも「重ねた全部をまとめた 1 つの音色」に効く約束なので、
/// 親だけに効くと、親が丸くなった分だけ層の明るい音が目立って、逆に明るく聞こえる。
const PERFORMANCE_PARAMS: &[&str] = &[
    "expr",
    "humanize",
    "hum_time",
    "macro1",
    "macro2",
    "macro3",
    "pedal",
    "tone_bright",
    "tone_len",
];

/// 層を受け持つ音源のパラメータの名前（親のトラックの番号 + 1）。
pub(super) const LAYER_OF: &str = "lay_of";

/// トラックの中で `@layer2 名前` などを書いた所。
pub(super) struct LayerSel {
    pub(super) tick: u64,
    pub(super) track: u8,
    /// 2 か 3。
    pub(super) slot: u8,
    /// 層の定義の添字（`None` は `off`）。
    pub(super) def: Option<usize>,
    pub(super) span: Span,
}

/// 層の定義を音色のイベント（`Tone`・`Param`）にしたもの。
pub(super) struct LayerTimbre {
    pub(super) tone: Option<u8>,
    pub(super) params: Vec<(u16, u32)>,
}

impl Expander<'_> {
    /// `@layer2 名前` の処理（トラックを展開しているとき）。定義を確かめて、選んだ所を覚える。
    pub(super) fn layer_select(&mut self, st: &State, slot: u8, name: &Option<String>, span: Span) {
        let def = match name {
            None => None,
            Some(name) => {
                let Some(di) = self.ast.layers.iter().position(|l| &l.name == name) else {
                    let names: Vec<&str> =
                        self.ast.layers.iter().map(|l| l.name.as_str()).collect();
                    let mut d = Diagnostic::error(
                        codes::UNDEFINED_LAYER,
                        span,
                        msg!("E0419-undefined", name = name.clone()),
                    );
                    if let Some(near) = crate::nearest(name, &names) {
                        d = d.with_suggestion(format!("@layer{slot} {near}"));
                    }
                    self.diags.push(d);
                    return;
                };
                self.layer_used[di] = true;
                Some(di)
            }
        };
        if self.in_shot {
            // ショットの中身は 1 トラックの短い音なので、層は持たせない
            self.diags.push(Diagnostic::error(
                codes::BAD_LAYER,
                span,
                msg!("E0232-in-shot"),
            ));
            return;
        }
        self.layer_sels.push(LayerSel {
            tick: st.tick,
            track: st.track,
            slot,
            def,
            span,
        });
    }

    /// 層の定義を音色のイベントにする（すべての定義。誤りを知らせるため）。音色（`@n`・`%`）以外を
    /// 書いた定義は E0421。結果は定義の順。
    pub(super) fn layer_timbres(&mut self) -> Vec<Option<LayerTimbre>> {
        let ast = self.ast;
        let mut out = Vec::with_capacity(ast.layers.len());
        for (di, def) in ast.layers.iter().enumerate() {
            // 定義は、それを選んだ最初のトラックの音源で読む（`%` の名前と音色の番号は音源ごとに違う）
            if let Some(t) = self
                .layer_sels
                .iter()
                .find(|s| s.def == Some(di))
                .map(|s| s.track)
            {
                self.use_track(t);
            }
            let events_before = self.events.len();
            let ramps_before = self.param_ramps.len();
            let glides_before = self.glides.len();
            let mut st = State::new(u8::MAX);
            self.seq(&def.nodes, &mut st);
            self.flush(&mut st);
            let events: Vec<Event> = self.events.drain(events_before..).collect();
            let timed = st.tick > 0
                || self.param_ramps.len() > ramps_before
                || self.glides.len() > glides_before;
            self.param_ramps.truncate(ramps_before);
            self.glides.truncate(glides_before);
            let mut timbre = LayerTimbre {
                tone: None,
                params: Vec::new(),
            };
            let mut bad = timed;
            for e in &events {
                match e.kind {
                    EventKind::Tone(t) => timbre.tone = Some(t),
                    EventKind::Param { id, value } => {
                        timbre.params.retain(|&(i, _)| i != id);
                        timbre.params.push((id, value));
                    }
                    _ => bad = true,
                }
            }
            if bad {
                self.diags.push(Diagnostic::error(
                    codes::LAYER_HAS_NOTES,
                    def.span,
                    msg!("E0421-not-timbre", name = def.name.clone()),
                ));
                out.push(None);
            } else {
                out.push(Some(timbre));
            }
        }
        out
    }
}

/// 隠れたトラックの名前（`A:2` など）。
pub(super) fn layer_track_name(parent: &str, slot: u8) -> String {
    format!("{parent}:{slot}")
}

/// 時刻順に並べた曲のイベントに、層の隠れたトラックを足す。`names` に隠れたトラックの名前を足す。
/// 層は親のトラックの音源（`spec_of`）で作る。音源が層を持たなければ（`lay_of` がない）、層を選んだ
/// トラックごとに W0117 を知らせて、そのトラックの層は作らない。
pub(super) fn apply_layers<'s>(
    events: &mut Vec<Event>,
    names: &mut Vec<String>,
    sels: &[LayerSel],
    timbres: &[Option<LayerTimbre>],
    spec_of: &dyn Fn(u8) -> &'s SynthSpec,
    diags: &mut Vec<Diagnostic>,
) {
    if sels.is_empty() {
        return;
    }
    let lay_of_index = |spec: &SynthSpec| spec.params.iter().position(|p| p.name == LAYER_OF);
    let mut warned: Vec<u8> = Vec::new();
    for s in sels {
        let spec = spec_of(s.track);
        if lay_of_index(spec).is_none() && !warned.contains(&s.track) {
            warned.push(s.track);
            diags.push(Diagnostic::warning(
                codes::LAYER_UNSUPPORTED,
                s.span,
                msg!("W0117-unsupported", synth = spec.name),
            ));
        }
    }
    // 層を選んだ (親, 層の番号) ごとに隠れたトラックを 1 本。選んだ順（親の番号 → 層の番号）
    let mut pairs: Vec<(u8, u8)> = sels
        .iter()
        .filter(|s| s.def.is_some() && !warned.contains(&s.track))
        .map(|s| (s.track, s.slot))
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    let mut added: Vec<Event> = Vec::new();
    for (parent, slot) in pairs {
        let spec = spec_of(parent);
        let find = |name: &str| spec.params.iter().position(|p| p.name == name);
        let Some(lay_of) = find(LAYER_OF) else {
            continue;
        };
        let perf: Vec<u16> = PERFORMANCE_PARAMS
            .iter()
            .filter_map(|n| find(n))
            .map(|i| i as u16)
            .collect();
        let hidden = names.len() as u8;
        let parent_name = names
            .get(parent as usize)
            .cloned()
            .unwrap_or_else(|| track_letter(parent).to_string());
        names.push(layer_track_name(&parent_name, slot));
        let mut my_sels: Vec<&LayerSel> = sels
            .iter()
            .filter(|s| s.track == parent && s.slot == slot)
            .collect();
        my_sels.sort_by_key(|s| s.tick);
        let track = LayerTrack {
            parent,
            hidden,
            lay_of: lay_of as u16,
            sels: &my_sels,
            perf: &perf,
            spec,
        };
        copy_track(events, &mut added, &track, timbres);
    }
    events.extend(added);
    // 同じ tick・同じ種類の並びでは、親（前から並んでいる）が層（後ろに足した）より先になる
    events.sort_by_key(|e| (e.tick, rank(&e.kind)));
}

/// 作る 1 本の隠れたトラック（親のトラックと層の番号の組 1 つ分）。
struct LayerTrack<'x> {
    /// 親のトラックの番号。
    parent: u8,
    /// 隠れたトラックの番号（曲のトラックの後ろ）。
    hidden: u8,
    /// 音源のパラメータ `lay_of`（どのトラックの層か）の番号。
    lay_of: u16,
    /// この層を選んだ所（tick の順）。
    sels: &'x [&'x LayerSel],
    /// 親から写す演奏のパラメータ（`PERFORMANCE_PARAMS` のうち音源が持つもの）の番号。
    perf: &'x [u16],
    /// 親のトラックの音源。
    spec: &'x SynthSpec,
}

/// 1 本の隠れたトラックのイベントを作る（`events` は時刻順の曲のイベント。作ったものは `out` に足す）。
fn copy_track(
    events: &[Event],
    out: &mut Vec<Event>,
    track: &LayerTrack<'_>,
    timbres: &[Option<LayerTimbre>],
) {
    let &LayerTrack {
        parent,
        hidden,
        lay_of,
        sels,
        perf,
        spec,
    } = track;
    let first_span = sels.first().map(|s| s.span).unwrap_or_default();
    out.push(Event {
        tick: 0,
        track: hidden,
        kind: EventKind::Param {
            id: lay_of,
            value: u32::from(parent) + 1,
        },
        span: first_span,
    });
    let mut next_sel = 0;
    let mut active = false;
    let mut sounding = false;
    // 今の定義で書いたパラメータ（選び直したときに既定値へ戻すため）
    let mut written: Vec<u16> = Vec::new();
    let mut apply = |sel: &LayerSel, out: &mut Vec<Event>, active: &mut bool| {
        let Some(t) = sel
            .def
            .and_then(|d| timbres.get(d))
            .and_then(|t| t.as_ref())
        else {
            *active = false;
            return;
        };
        *active = true;
        let push = |out: &mut Vec<Event>, kind: EventKind| {
            out.push(Event {
                tick: sel.tick,
                track: hidden,
                kind,
                span: sel.span,
            })
        };
        push(out, EventKind::Tone(t.tone.unwrap_or(spec.default_tone)));
        for &id in &written {
            if !t.params.iter().any(|&(i, _)| i == id) {
                let default = spec.params.get(usize::from(id)).map_or(0, |p| p.default);
                push(out, EventKind::Param { id, value: default });
            }
        }
        written.clear();
        for &(id, value) in &t.params {
            push(out, EventKind::Param { id, value });
            written.push(id);
        }
    };
    for e in events.iter().filter(|e| e.track == parent) {
        while next_sel < sels.len() && sels[next_sel].tick <= e.tick {
            apply(sels[next_sel], out, &mut active);
            next_sel += 1;
        }
        let copy = match &e.kind {
            EventKind::NoteOn { .. } | EventKind::Chord { .. } => {
                if active {
                    sounding = true;
                    true
                } else {
                    if sounding {
                        // 外した後の音：前の音を親と同じ所で離す（つなぐ音 `&` では NoteOff が来ないため）
                        out.push(Event {
                            tick: e.tick,
                            track: hidden,
                            kind: EventKind::NoteOff,
                            span: e.span,
                        });
                    }
                    sounding = false;
                    false
                }
            }
            EventKind::NoteOff => std::mem::replace(&mut sounding, false),
            EventKind::Portamento { .. } => sounding,
            EventKind::Envelope(_)
            | EventKind::Vibrato(_)
            | EventKind::Detune(_)
            | EventKind::Arp(_) => true,
            EventKind::Param { id, .. } => perf.contains(id),
            EventKind::Tempo(_)
            | EventKind::Tone(_)
            | EventKind::Duty(_)
            | EventKind::Wave(_)
            | EventKind::FmPatch(_)
            | EventKind::Shot { .. } => false,
        };
        if copy {
            out.push(Event {
                tick: e.tick,
                track: hidden,
                kind: e.kind,
                span: e.span,
            });
        }
    }
    // 曲の終わりより後に書いた選択（音のない所）も、状態として置いておく
    while next_sel < sels.len() {
        apply(sels[next_sel], out, &mut active);
        next_sel += 1;
    }
}
