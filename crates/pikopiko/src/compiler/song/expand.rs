//! 展開の流れ：構文木（`Ast`）から `Song` を作る本体（`expand_impl` と段階ごとの関数）、ショットの中身の展開
//! （`expand_shot`）、使われたショットの記録（`ShotRefs`）、`#synth` の音源の決定（`resolve_synth`）。
//!
//! トラックごとに [`Expander`] で平らなイベント列にし、全トラックを時刻順に並べ、テンポや
//! パラメータの変化（`ramps.rs`）を解き、最後に警告（`warnings.rs`）を出す。

use super::*;

/// トラック名（`A`〜`Z`）のチャンネルの番号（`A` = 0）。
///
/// チャンネルは名前で決める（書いた順ではない）。2A03 の三角波（トラック C）のように、チャンネルごとに
/// 役目が違う音源で、`C` だけを書いても三角波で鳴るようにするため。名前の前のチャンネルを書いて
/// いなければ、そこは空のトラックになる（[`song_track_names`]）。
pub(crate) fn track_channel(name: &str) -> u8 {
    name.bytes()
        .next()
        .filter(u8::is_ascii_uppercase)
        .map_or(0, |b| b - b'A')
}

/// チャンネルの番号（`A` = 0）のトラック名の文字。[`track_channel`] の逆（0〜25 で `A`〜`Z`）。
pub(crate) fn track_letter(channel: u8) -> char {
    char::from(b'A' + channel)
}

/// 曲のトラック名の並び（`A` から、書いたトラックのいちばん後ろの名前まで、抜けも含める）。
/// [`Song::tracks`] の添字がそのままチャンネルの番号になる。
fn song_track_names(ast: &Ast) -> Vec<String> {
    let n = ast
        .tracks
        .iter()
        .map(|t| track_channel(&t.name) as usize + 1)
        .max()
        .unwrap_or(0);
    (0..n).map(|i| track_letter(i as u8).to_string()).collect()
}

/// `in_shot` はショットの中身を展開しているとき（中ではショットを鳴らせない）。
///
/// 段階：音源を決める（`resolve_lanes`）→ 録音の `on=` を確かめて録音と表を音源に配る
/// （`check_sample_tracks`・`give_assets`）→ 録音と表の中身を確かめる（`check_assets`）→ トラック名と
/// 範囲を確かめる（`check_track_names`・`check_lanes`）→ 歌詞を歌える音源か確かめる
/// （`check_lyrics_synths`）→ バスを決める（`buses::plan`）→ トラックを展開する（`expand_tracks`）→
/// 使っていない定義を知らせる（`unused_definition_warnings`）→ ショットの中身を展開する
/// （`expand_shots`）→ ループ点を確かめる（`check_loop_point`）→ バスの数が収まるか確かめる
/// （`check_bus_room`・`check_number_buses`）→ 誤りがなければ `Song` を組み立てる（`build_song`）。
pub(super) fn expand_impl(
    ast: &Ast,
    synths: &[&SynthSpec],
    in_shot: bool,
) -> (Option<Song>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let mut lanes = resolve_lanes(ast, synths, &mut diags);
    let lane_of = track_lanes(&lanes);
    if !in_shot {
        check_sample_tracks(ast, &lane_of, &mut diags);
    }
    give_assets(ast, &mut lanes, &lane_of, in_shot);
    let spec = lanes[0].spec;
    // 取り込んだ表が使うメモリの合計（`@wavetable` の表も、展開しながらここへ足す）。ショットは
    // 同じ録音を持つので、調べるのは本文のときだけ
    let wavetable_bytes = if in_shot {
        0
    } else {
        check_assets(ast, &lanes, &mut diags)
    };
    let lane_map = track_lanes(&lanes);
    let single = lanes.len() == 1 && lanes[0].range.is_none();
    if single {
        check_track_names(ast, spec, &mut diags);
    }
    check_lanes(ast, &lanes, &lane_map, &mut diags);
    if !in_shot {
        check_lyrics_synths(ast, &lanes, &lane_map, &mut diags);
    }
    let key_range = lanes[0].key_range;
    // バスと出口の値は先頭の音源のパラメータで書く。範囲つきの曲では、PC の曲全体のミキサーが送りを受ける
    let mut bus_plan = buses::plan(ast, lanes[0].spec, !in_shot, &mut diags);
    if let Some(plan) = &mut bus_plan {
        for l in &lanes[1..] {
            if let Some(i) = buses::mixer_param_index(l.spec, "bus") {
                plan.send_ids.push(i as u16);
            }
        }
    }
    let mut ex = Expander::new(ast, spec, key_range, diags, in_shot);
    ex.lane_specs = lanes.iter().map(|l| (l.spec, l.key_range)).collect();
    ex.track_lane = lane_map;
    ex.wavetable_bytes = wavetable_bytes;
    ex.bus_plan = bus_plan;
    let tracks = expand_tracks(&mut ex);
    // `@wavetable` で作った表は、表を読む音源に渡す
    let made = std::mem::take(&mut ex.wavetable_assets);
    for l in lanes
        .iter_mut()
        .filter(|l| l.spec.check_wavetable.is_some() || single)
    {
        l.config.wavetables.extend(made.iter().cloned());
    }
    if !in_shot && !ast.layers.is_empty() {
        ex.layer_timbres = ex.layer_timbres();
    }
    unused_definition_warnings(&mut ex);
    let mut shot_songs = expand_shots(&mut ex, synths);
    let loop_tick = check_loop_point(&mut ex, &tracks);
    check_bus_room(&mut ex, single);
    if !single {
        let ids: Vec<Option<u16>> = ex
            .lane_specs
            .iter()
            .map(|l| buses::mixer_param_index(l.0, "bus").map(|i| i as u16))
            .collect();
        let bus_id = |lane: u8| ids.get(usize::from(lane)).copied().flatten();
        check_number_buses(&ex.events, &ex.track_lane, &bus_id, &mut ex.diags);
    }
    let mut diags = std::mem::take(&mut ex.diags);
    diags.sort_by_key(|d| (d.span.source, d.span.line, d.span.col));
    // ループやマクロの中の同じ誤りは1回だけ報告する
    diags.dedup_by(|a, b| a.is_repeat_of(b));
    if diags.iter().any(|d| d.is_error()) {
        return (None, diags);
    }
    let song = build_song(ex, lanes, &tracks, loop_tick, &mut shot_songs, &mut diags);
    (Some(song), diags)
}

/// 録音（`#sample`）の `on=トラック` が、どの音源も受け持たないトラックを指していないか（E0228）。
/// 本文のときだけ呼ぶ。
fn check_sample_tracks(ast: &Ast, lane_of: &[u8], diags: &mut Vec<Diagnostic>) {
    for a in &ast.samples {
        if let Some(t) = a.on {
            if lane_of[usize::from(t)] == NO_SYNTH {
                diags.push(Diagnostic::error(
                    codes::BAD_DIRECTIVE_VALUE,
                    a.span,
                    msg!("E0228-sample-on", track = track_letter(t).to_string()),
                ));
            }
        }
    }
}

/// 録音（`#sample`）と取り込む表（`#wavetable`）を音源の設定に配る。録音は、`on=トラック` があれば
/// そのトラックを受け持つ音源だけに、なければ全部に渡す（ショットの中身は別の音源で鳴らすので、
/// `on=` によらず全部）。表は全部の音源に渡す。
fn give_assets(ast: &Ast, lanes: &mut [Lane<'_>], lane_of: &[u8], in_shot: bool) {
    for (i, l) in lanes.iter_mut().enumerate() {
        l.config.samples = ast
            .samples
            .iter()
            .filter(|a| {
                in_shot
                    || a.on
                        .is_none_or(|t| usize::from(lane_of[usize::from(t)]) == i)
            })
            .cloned()
            .collect();
        l.config.wavetables = ast.wavetables.clone();
    }
}

/// 録音と取り込む表の中身を、それを使う音源に調べてもらう（同じ音源を 2 つのレーンで使っても 1 回
/// だけ）。表が使うメモリの合計が上限を超えたら、そこから先の表は誤り（E0605）。返すのは表が使う
/// メモリの合計（`@wavetable` の表は展開しながらここへ足す）。本文のときだけ呼ぶ。
fn check_assets(ast: &Ast, lanes: &[Lane<'_>], diags: &mut Vec<Diagnostic>) -> usize {
    let mut wavetable_bytes = 0usize;
    let mut checked: Vec<&str> = Vec::new();
    for l in lanes {
        if checked.contains(&l.spec.name) {
            continue;
        }
        checked.push(l.spec.name);
        if let Some(check) = l.spec.check_sample {
            for a in &ast.samples {
                if let Err(m) = check(&a.path, &a.data) {
                    diags.push(Diagnostic::error(codes::BAD_SAMPLE, a.span, m));
                }
            }
        }
        if let Some(check) = l.spec.check_wavetable {
            for a in &ast.wavetables {
                match check(a) {
                    Ok(bytes) if wavetable_bytes + bytes > crate::synth::WAVETABLE_MEMORY_LIMIT => {
                        diags.push(Diagnostic::error(
                            codes::BAD_WAVETABLE,
                            a.span,
                            msg!(
                                "E0605-memory",
                                path = a.label(),
                                max = crate::synth::WAVETABLE_MEMORY_LIMIT >> 20
                            ),
                        ));
                    }
                    Ok(bytes) => wavetable_bytes += bytes,
                    Err(m) => diags.push(Diagnostic::error(codes::BAD_WAVETABLE, a.span, m)),
                }
            }
        }
    }
    wavetable_bytes
}

/// 音源が 1 つで範囲のない曲で、音源のチャンネルより後ろの名前のトラックを書いていないか（E0503。
/// チャンネルは名前で決まるので、`B` までの音源に `C` は書けない）。範囲つきの曲は、範囲の大きさで
/// 確かめる（`check_lanes`）。最初の 1 つだけ知らせる。
fn check_track_names(ast: &Ast, spec: &SynthSpec, diags: &mut Vec<Diagnostic>) {
    if let Some(t) = ast
        .tracks
        .iter()
        .find(|t| track_channel(&t.name) as usize >= spec.max_tracks)
    {
        let last = track_letter(spec.max_tracks.clamp(1, 26) as u8 - 1).to_string();
        diags.push(Diagnostic::error(
            codes::TOO_MANY_TRACKS,
            t.span,
            msg!(
                "E0503-name",
                synth = spec.name,
                max = spec.max_tracks,
                last = last,
                name = t.name.clone()
            ),
        ));
    }
}

/// 歌詞（`#lyrics`）を、歌える音源（パラメータ `lyric` を持つ音源）のトラックにだけ書いたか（E0508）。
/// 本文のときだけ呼ぶ。
fn check_lyrics_synths(
    ast: &Ast,
    lanes: &[Lane<'_>],
    lane_map: &[u8],
    diags: &mut Vec<Diagnostic>,
) {
    for l in &ast.lyrics {
        let lane = lane_map[usize::from(l.track)];
        let sings = lanes
            .get(usize::from(lane))
            .is_some_and(|x| lyrics_param(x.spec).is_some());
        if !sings {
            let name = lanes.get(usize::from(lane)).map_or("-", |x| x.spec.name);
            diags.push(Diagnostic::error(
                codes::SYNTH_CANNOT_SING,
                l.span,
                msg!(
                    "E0508-lyrics",
                    track = track_letter(l.track).to_string(),
                    synth = name
                ),
            ));
        }
    }
}

/// `#bus` を使う曲で、層の隠れたトラックと使うバスを足しても、ミキサーが送れる数に収まるか
/// （`buses::check_room`）。バスのない曲では何もしない。
fn check_bus_room(ex: &mut Expander<'_>, single: bool) {
    let Some(plan) = &ex.bus_plan else {
        return;
    };
    let mut layer_pairs: Vec<(u8, u8)> = ex
        .layer_sels
        .iter()
        .filter(|s| s.def.is_some())
        .map(|s| (s.track, s.slot))
        .collect();
    layer_pairs.sort_unstable();
    layer_pairs.dedup();
    let ast = ex.ast;
    let tracks = song_track_names(ast).len() + layer_pairs.len();
    let used = plan.used(&ex.events);
    let span = ast.buses[0].span;
    buses::check_room(
        plan,
        &used,
        tracks,
        ex.spec_of(0),
        !single,
        span,
        &mut ex.diags,
    );
}

impl<'a> Expander<'a> {
    /// 展開を始める状態。定義の対応表（`*_map`）は、使ったときに曲の表の番号を入れる。
    fn new(
        ast: &'a Ast,
        spec: &'a SynthSpec,
        key_range: (u8, u8),
        diags: Vec<Diagnostic>,
        in_shot: bool,
    ) -> Self {
        Expander {
            ast,
            spec,
            key_range,
            lane_specs: vec![(spec, key_range)],
            track_lane: vec![0; 26],
            diags,
            events: Vec::new(),
            steps: 0,
            aborted: false,
            stack: Vec::new(),
            used: vec![false; ast.macros.len()],
            env_map: vec![None; ast.envelopes.len()],
            envelopes: Vec::new(),
            vib_map: vec![None; ast.vibratos.len()],
            vibratos: Vec::new(),
            detune_map: vec![None; ast.detunes.len()],
            detunes: Vec::new(),
            arp_map: vec![None; ast.arps.len()],
            arps: Vec::new(),
            duties: Vec::new(),
            duty_map: vec![None; ast.duties.len()],
            waves: Vec::new(),
            wave_map: vec![None; ast.waves.len()],
            fm_patches: Vec::new(),
            fm_map: vec![None; ast.fm_defs.len()],
            wavetable_map: vec![None; ast.wavetable_defs.len()],
            wavetable_assets: Vec::new(),
            wavetable_used: vec![false; ast.wavetable_defs.len()],
            wavetable_bytes: 0,
            waves_in_tables: vec![false; ast.waves.len()],
            wavetable_warned: false,
            glides: Vec::new(),
            ramps: Vec::new(),
            param_ramps: Vec::new(),
            markers: Vec::new(),
            swings: Vec::new(),
            bar_memo: BarMemo::default(),
            loop_depth: 0,
            shot_map: vec![None; ast.shots.len()],
            shot_order: Vec::new(),
            in_shot,
            layer_sels: Vec::new(),
            layer_used: vec![false; ast.layers.len()],
            layer_timbres: Vec::new(),
            roll_stroke: None,
            bus_plan: None,
            mix_warned: false,
        }
    }
}

/// トラックを展開した結果のうち、ループ点の検査と `Song` の組み立てに使うもの。
struct TrackPass {
    /// 曲の長さ（いちばん長いトラックの終わり、tick）。
    length_ticks: u64,
    /// ループ点 `*` の (tick, 位置)。トラックごとに 1 つまで。
    loop_points: Vec<(u64, Span)>,
    /// `loop_points` と同じ順の、ループ点を書いたトラック。
    loop_tracks: Vec<u8>,
    /// トラックごとの終わりの tick（書いた順）。
    track_ends: Vec<u64>,
}

/// トラックを順に展開する。展開が打ち切られたら（大きすぎる繰り返しなど）残りのトラックは読まない。
fn expand_tracks(ex: &mut Expander<'_>) -> TrackPass {
    let ast = ex.ast;
    let mut pass = TrackPass {
        length_ticks: 0,
        loop_points: Vec::new(),
        loop_tracks: Vec::new(),
        track_ends: Vec::with_capacity(ast.tracks.len()),
    };
    for track in &ast.tracks {
        let ti = track_channel(&track.name);
        ex.use_track(ti);
        let mut st = State::new(ti);
        ex.seq(&track.nodes, &mut st);
        ex.flush(&mut st);
        pass.length_ticks = pass.length_ticks.max(st.tick);
        pass.track_ends.push(st.tick);
        if let Some(lp) = st.loop_point {
            pass.loop_points.push(lp);
            pass.loop_tracks.push(ti);
        }
        if ex.aborted {
            break;
        }
    }
    pass
}

/// ショットの中身を展開する（使っていないものも、誤りを知らせるため）。ショットのテンポの既定は、
/// 曲の頭のテンポ。結果はショットの定義の順。
fn expand_shots(ex: &mut Expander<'_>, synths: &[&SynthSpec]) -> Vec<Option<Song>> {
    let ast = ex.ast;
    let first_tempo = ex
        .events
        .iter()
        .filter(|e| e.tick == 0)
        .find_map(|e| match e.kind {
            EventKind::Tempo(t) => Some(t),
            _ => None,
        });
    let mut shot_songs: Vec<Option<Song>> = Vec::with_capacity(ast.shots.len());
    for def in &ast.shots {
        let (song, d) = expand_shot(ast, def, first_tempo, synths);
        ex.diags.extend(d);
        shot_songs.push(song);
    }
    shot_songs
}

/// ループ点を確かめ、その tick を返す（なければ `None`）。トラックごとのループ点の位置が
/// そろっているか、曲の終わりにないか、テンポやパラメータの変化がまたいでいないかを見て、
/// 誤りがなければ曲より短いトラックを知らせる。
fn check_loop_point(ex: &mut Expander<'_>, tracks: &TrackPass) -> Option<u64> {
    let ast = ex.ast;
    let length_ticks = tracks.length_ticks;
    let &(first, first_span) = tracks.loop_points.first()?;
    for &(t, sp) in &tracks.loop_points[1..] {
        if t != first {
            ex.diags.push(Diagnostic::error(
                codes::LOOP_POINT_MISMATCH,
                sp,
                msg!(
                    "E0406-mismatch",
                    line = first_span.line,
                    first = notation_ticks(first),
                    here = notation_ticks(t)
                ),
            ));
        }
    }
    if first >= length_ticks {
        ex.diags.push(Diagnostic::warning(
            codes::LOOP_POINT_AT_END,
            first_span,
            msg!("W0103-at-end"),
        ));
    }
    // パラメータの変化もループ点をまたげない
    for r in &ex.param_ramps {
        if r.start < first && first < r.start + r.ticks {
            ex.diags.push(Diagnostic::error(
                codes::PARAM_RAMP_ACROSS_LOOP,
                r.span,
                msg!("E0412-across"),
            ));
        }
    }
    // 加速・減速はループ点をまたげない（戻ったときのテンポが決まらない）
    for r in &ex.ramps {
        if r.start < first && first < r.start + r.ticks {
            ex.diags.push(Diagnostic::error(
                codes::TEMPO_RAMP_ACROSS_LOOP,
                r.span,
                msg!("E0411-across"),
            ));
        }
    }
    // ループ再生では、曲の終わり（いちばん長いトラックの終わり）で全トラックがそろって戻る。
    // 短いトラックは戻るまで黙るので、書き忘れの可能性を知らせる。
    // 誤りがあるとき（ループ点の位置の違いなど）は、そちらを先に直してもらう
    if !ex.diags.iter().any(|d| d.is_error()) {
        for (track, &end) in ast.tracks.iter().zip(&tracks.track_ends) {
            if end == 0 || end >= length_ticks {
                continue;
            }
            let span = track.nodes.last().map(node_span).unwrap_or(track.span);
            // 修正候補（置き換える文字列）は付けない。足す休符は文中で示す
            ex.diags.push(Diagnostic::warning(
                codes::TRACK_SHORTER_THAN_SONG,
                span,
                msg!(
                    "W0107-short",
                    track = track.name,
                    length = notation_ticks(end),
                    song = notation_ticks(length_ticks),
                    short = notation_ticks(length_ticks - end),
                    rest = rest_text(length_ticks - end)
                ),
            ));
        }
    }
    Some(first)
}

/// 誤りのない展開の結果から `Song` を組み立てる。テンポとパラメータの変化・ポルタメントを解いて
/// イベントを時刻順に並べ、最後の警告（変化の打ち切り・音程を持たない音色）を `diags` に足す。
fn build_song(
    mut ex: Expander<'_>,
    lanes: Vec<Lane<'_>>,
    tracks: &TrackPass,
    loop_tick: Option<u64>,
    shot_songs: &mut [Option<Song>],
    diags: &mut Vec<Diagnostic>,
) -> Song {
    let ast = ex.ast;
    let spec = ex.lane_specs[0].0;
    let length_ticks = tracks.length_ticks;
    let shots: Vec<Shot> = ex
        .shot_order
        .iter()
        .filter_map(|&di| {
            let def = &ast.shots[di];
            shot_songs[di].take().map(|s| Shot {
                name: def.name.clone(),
                duck: def.duck,
                song: Box::new(s),
            })
        })
        .collect();
    let envelopes = std::mem::take(&mut ex.envelopes);
    let vibratos = std::mem::take(&mut ex.vibratos);
    let detunes = std::mem::take(&mut ex.detunes);
    let arps = std::mem::take(&mut ex.arps);
    let duties = std::mem::take(&mut ex.duties);
    let waves = std::mem::take(&mut ex.waves);
    let fm_patches = std::mem::take(&mut ex.fm_patches);
    let mut markers: Vec<Marker> = ex
        .markers
        .iter()
        .map(|(name, tick, _, _)| Marker {
            name: name.clone(),
            tick: *tick,
        })
        .collect();
    markers.sort_by_key(|m| m.tick);
    let mut events = ex.events;
    resolve_ramps(&mut events, &ex.ramps, length_ticks);
    let before_ramps = diags.len();
    // トラックの音源（`ex` の一部はもう取り出したので、表を写して引く）
    let lane_specs = ex.lane_specs.clone();
    let track_lane = ex.track_lane.clone();
    let lane_of = |t: u8| track_lane.get(usize::from(t)).copied().unwrap_or(0);
    let spec_of = |t: u8| {
        lane_specs
            .get(usize::from(lane_of(t)))
            .map_or(spec, |l| l.0)
    };
    for span in resolve_param_ramps(
        &mut events,
        &ex.param_ramps,
        &spec_of,
        &lane_of,
        length_ticks,
    ) {
        diags.push(Diagnostic::warning(
            codes::PARAM_RAMP_OVERWRITTEN,
            span,
            msg!("W0112-overwritten"),
        ));
    }
    let frame_hz = ast
        .frame
        .unwrap_or(pikopiko_runtime::envelope::FRAME_HZ as u8);
    resolve_glides(&mut events, &ex.glides, frame_hz);
    // ショットの中身にはかけない（鳴らす位置は本体の拍に合わせる）
    let default_swing = if ex.in_shot { None } else { ast.swing };
    let mut length_ticks = length_ticks;
    let mut loop_tick = loop_tick;
    swing::apply(
        &mut events,
        &ex.swings,
        default_swing,
        tracks
            .loop_tracks
            .first()
            .map(|&t| (t, tracks.loop_points[0].0)),
        &mut length_ticks,
        &mut loop_tick,
    );
    events.sort_by_key(|e| (e.tick, rank(&e.kind)));
    if !ex.in_shot && !ast.lyrics.is_empty() {
        let param_of = |t: u8| lyrics_param(spec_of(t)).map(|i| i as u16);
        lyrics::apply(&mut events, &ast.lyrics, &param_of, length_ticks, diags);
    }
    let before = before_ramps;
    let mut names = song_track_names(ast);
    apply_layers(
        &mut events,
        &mut names,
        &ex.layer_sels,
        &ex.layer_timbres,
        &spec_of,
        diags,
    );
    let mut outs = Vec::new();
    if let Some(plan) = &ex.bus_plan {
        buses::apply(
            plan,
            ast,
            &mut events,
            &mut names,
            &mut outs,
            !ex.in_shot,
            diags,
        );
    }
    let ranged = lanes.len() > 1 || lanes[0].range.is_some();
    let track_synths = song_track_lanes(&names, &track_lane, ranged);
    let multi = lanes.len() > 1;
    let all_tones = track_tones(&events, names.len(), &|t| spec_of(t).default_tone);
    let all_params = track_params(&events, names.len());
    let mut configs = Vec::with_capacity(lanes.len());
    for (i, lane) in lanes.into_iter().enumerate() {
        let mut config = lane.config;
        let lane_spec = lane.spec;
        // 音源を組み合わせた曲では、検査はその音源のトラックだけで行う
        let copy;
        let mine: &[Event] = if multi {
            copy = lane_events(&events, &track_synths, i);
            &copy
        } else {
            &events
        };
        synth_warnings(lane_spec, &config, mine, names.len(), diags);
        // 音源のチャンネルの順に並べ直す（音源が 1 つの曲では、トラックの番号のまま）
        let channels = lane_tracks(&track_synths, i);
        config.track_tones = channels.iter().map(|&t| all_tones[t].clone()).collect();
        config.track_params = channels.iter().map(|&t| all_params[t].clone()).collect();
        configs.push(config);
    }
    if multi {
        localize_layer_links(&mut events, &track_synths, &lane_specs);
    }
    if diags.len() > before {
        diags.sort_by_key(|d| (d.span.source, d.span.line, d.span.col));
    }
    Song {
        ppq: PPQ,
        events,
        loop_tick,
        length_ticks,
        tracks: names,
        synths: configs,
        track_synths,
        default_tone: spec.default_tone,
        meta: ast.meta.clone(),
        frame_hz,
        markers,
        meter: ast
            .meter
            .map(|(num, den)| Meter { num, den })
            .unwrap_or_default(),
        envelopes,
        vibratos,
        detunes,
        arps,
        duties,
        waves,
        fm_patches,
        shots,
        outs,
    }
}

/// ショットの中身（`@shot 名前 = 音源 MML`）を、その音源の 1 トラックの曲として展開する。
/// 本体の定義（マクロ・エンベロープ・音程エフェクト）とフレームの長さを使える。中身に `t` が無ければ、
/// 本体の曲の始まりのテンポ（`tempo`）で鳴らす。
pub(super) fn expand_shot(
    ast: &Ast,
    def: &crate::compiler::ast::ShotDef,
    tempo: Option<u32>,
    synths: &[&SynthSpec],
) -> (Option<Song>, Vec<Diagnostic>) {
    let mut nodes = def.nodes.clone();
    if let Some(t) = tempo {
        if !nodes.iter().any(has_tempo) {
            nodes.insert(
                0,
                Node::Tempo {
                    value: t,
                    ramp: None,
                    span: def.span,
                },
            );
        }
    }
    let sub = Ast {
        dialect: ast.dialect.clone(),
        synths: vec![SynthDirective {
            name: def.synth.clone(),
            name_span: def.synth_span,
            options: Vec::new(),
            span: def.synth_span,
            range: None,
        }],
        macros: ast.macros.clone(),
        expansions: ast.expansions.clone(),
        envelopes: ast.envelopes.clone(),
        vibratos: ast.vibratos.clone(),
        detunes: ast.detunes.clone(),
        arps: ast.arps.clone(),
        duties: ast.duties.clone(),
        waves: ast.waves.clone(),
        fm_defs: ast.fm_defs.clone(),
        wavetable_defs: ast.wavetable_defs.clone(),
        shots: Vec::new(),
        layers: Vec::new(),
        // 歌詞は本体の曲のトラックのもの
        lyrics: Vec::new(),
        tracks: vec![crate::compiler::ast::Track {
            name: "A".into(),
            nodes,
            span: def.span,
        }],
        meta: Default::default(),
        frame: ast.frame,
        meter: None,
        swing: None,
        // ショットの中身は別の音源で鳴らすので、曲のバスへは送らない
        buses: Vec::new(),
        sources: ast.sources.clone(),
        samples: ast.samples.clone(),
        wavetables: ast.wavetables.clone(),
    };
    let (song, mut diags) = expand_impl(&sub, synths, true);
    // 音源が無ければ、代わりの音源（`basic`）で検査した誤りは出さない
    if diags
        .iter()
        .any(|d| d.code == codes::UNKNOWN_SYNTH && d.span == def.synth_span)
    {
        diags.retain(|d| d.code == codes::UNKNOWN_SYNTH);
        return (None, diags);
    }
    // 本体の定義を使わなかったという警告は、ショットの中では出さない
    diags.retain(|d| {
        !matches!(
            d.code,
            codes::UNUSED_MACRO | codes::UNUSED_ENVELOPE | codes::UNUSED_EFFECT
        )
    });
    let Some(song) = song else {
        return (None, diags);
    };
    let secs = crate::report::info::ticks_to_secs(&song, song.length_ticks);
    if secs > MAX_SHOT_SECS {
        diags.push(Diagnostic::error(
            codes::SHOT_TOO_LONG,
            def.span,
            msg!(
                "E0417-too-long",
                name = def.name,
                secs = format!("{secs:.1}"),
                max = MAX_SHOT_SECS as u32
            ),
        ));
        return (None, diags);
    }
    (Some(song), diags)
}

/// ショットの中身が使う定義の名前（マクロの中で使うものも）。
#[derive(Default)]
pub(super) struct ShotRefs {
    pub(super) macros: Vec<String>,
    pub(super) envelopes: Vec<String>,
    pub(super) vibratos: Vec<String>,
    pub(super) detunes: Vec<String>,
    pub(super) arps: Vec<String>,
    pub(super) duties: Vec<String>,
    pub(super) waves: Vec<String>,
    pub(super) fms: Vec<String>,
    pub(super) wavetables: Vec<String>,
    /// 中を見た引数つきマクロの呼び出し（`Ast::expansions` の添字）。
    expansions: Vec<u32>,
}

impl ShotRefs {
    pub(super) fn collect(&mut self, ast: &Ast, nodes: &[Node]) {
        for n in nodes {
            match n {
                Node::MacroRef { name, .. } => {
                    if !self.macros.contains(name) {
                        self.macros.push(name.clone());
                        if let Some(m) = ast.macros.iter().find(|m| &m.name == name) {
                            self.collect(ast, &m.nodes);
                        }
                    }
                }
                Node::MacroCall { name, index, .. } => {
                    if !self.macros.contains(name) {
                        self.macros.push(name.clone());
                    }
                    if !self.expansions.contains(index) {
                        self.expansions.push(*index);
                        if let Some(e) = ast.expansions.get(*index as usize) {
                            self.collect(ast, &e.nodes);
                        }
                    }
                }
                Node::Envelope { name, .. } => self.envelopes.push(name.clone()),
                Node::Vibrato { name, .. } => self.vibratos.push(name.clone()),
                Node::Detune { name, .. } => self.detunes.push(name.clone()),
                Node::Arp { name, .. } => self.arps.push(name.clone()),
                Node::Duty { name, .. } => self.duties.push(name.clone()),
                Node::Wave { name, .. } => self.waves.push(name.clone()),
                Node::Fm { name, .. } => self.fms.push(name.clone()),
                Node::Wavetable { name, .. } => {
                    self.wavetables.push(name.clone());
                    // 表に並べた波形も、ショットの中で使ったと数える
                    if let Some(d) = ast.wavetable_defs.iter().find(|d| &d.name == name) {
                        self.waves.extend(d.waves.iter().map(|(w, _)| w.clone()));
                    }
                }
                Node::Loop { body, .. } => self.collect(ast, body),
                _ => {}
            }
        }
    }
}

pub(super) fn has_tempo(n: &Node) -> bool {
    match n {
        Node::Tempo { .. } => true,
        Node::Loop { body, .. } => body.iter().any(has_tempo),
        _ => false,
    }
}

/// `#synth` 指令から音源と設定を決める。誤りは診断に積み、`basic` で続ける。
pub(super) fn resolve_synth<'a>(
    d: Option<&SynthDirective>,
    synths: &[&'a SynthSpec],
    diags: &mut Vec<Diagnostic>,
) -> (&'a SynthSpec, SynthConfig) {
    let fallback: &'a SynthSpec = synth::default_of(synths).unwrap_or(synth::basic::FALLBACK);
    let Some(d) = d else {
        return (fallback, SynthConfig::defaults(fallback));
    };
    let Some(spec) = synth::find(synths, &d.name) else {
        let names: Vec<&str> = synths.iter().map(|c| c.name).collect();
        let mut e = Diagnostic::error(
            codes::UNKNOWN_SYNTH,
            d.name_span,
            msg!("E0501-unknown", name = d.name, names = names.join(", ")),
        );
        if let Some(n) = crate::nearest(&d.name, &names) {
            e = e.with_suggestion(n);
        }
        diags.push(e);
        return (fallback, SynthConfig::defaults(fallback));
    };
    let mut config = SynthConfig::defaults(spec);
    let mut seen: Vec<&str> = Vec::new();
    for (key, value, span) in &d.options {
        let Some(opt) = spec.options.iter().find(|o| o.name == key) else {
            let names: Vec<&str> = spec.options.iter().map(|o| o.name).collect();
            let message = if names.is_empty() {
                msg!("E0502-unknown-none", synth = spec.name, key = key)
            } else {
                msg!(
                    "E0502-unknown",
                    synth = spec.name,
                    key = key,
                    names = names.join(", ")
                )
            };
            diags.push(Diagnostic::error(codes::BAD_SYNTH_OPTION, *span, message));
            continue;
        };
        if seen.contains(&key.as_str()) {
            diags.push(Diagnostic::error(
                codes::BAD_SYNTH_OPTION,
                *span,
                msg!("E0502-twice", key = key),
            ));
            continue;
        }
        seen.push(key);
        let ok = match opt.kind {
            OptionKind::Range { min, max } => value
                .parse::<u32>()
                .ok()
                .is_some_and(|v| (min..=max).contains(&v)),
            OptionKind::Choice(list) => list.contains(&value.as_str()),
        };
        if !ok {
            let message = match opt.kind {
                OptionKind::Range { min, max } => msg!(
                    "E0502-bad-range",
                    key = key,
                    value = value,
                    min = min,
                    max = max
                ),
                OptionKind::Choice(list) => msg!(
                    "E0502-bad-choice",
                    key = key,
                    value = value,
                    choices = list.join(" / ")
                ),
            };
            diags.push(
                Diagnostic::error(codes::BAD_SYNTH_OPTION, *span, message)
                    .with_suggestion(format!("{}={}", key, opt.default)),
            );
            continue;
        }
        if let Some(slot) = config.options.iter_mut().find(|(k, _)| k == key) {
            slot.1 = value.clone();
        }
    }
    (spec, config)
}

/// トラックごとに、0 でない値にするパラメータの番号（重複なし、小さい順）。音源が大きなバッファの要る
/// エフェクトを使うトラックにだけ前もって作るために [`SynthConfig::track_params`] に入れる。
fn track_params(events: &[Event], tracks: usize) -> Vec<Vec<u16>> {
    let mut out = vec![Vec::new(); tracks];
    for e in events {
        if let (EventKind::Param { id, value }, Some(list)) =
            (e.kind, out.get_mut(usize::from(e.track)))
        {
            if value != 0 && !list.contains(&id) {
                list.push(id);
            }
        }
    }
    for list in &mut out {
        list.sort_unstable();
    }
    out
}

/// トラックごとに、選ぶ音色の番号（最初の音色と `@n`。重複なし、小さい順）。音源が大きな状態を
/// 使うトラックにだけ前もって確保するために [`SynthConfig::track_tones`] に入れる。
fn track_tones(events: &[Event], tracks: usize, default_tone: &dyn Fn(u8) -> u8) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = (0..tracks)
        .map(|t| vec![default_tone(t.min(255) as u8)])
        .collect();
    for e in events {
        if let (EventKind::Tone(t), Some(list)) = (e.kind, out.get_mut(usize::from(e.track))) {
            if !list.contains(&t) {
                list.push(t);
            }
        }
    }
    for list in &mut out {
        list.sort_unstable();
    }
    out
}

/// 音源を組み合わせた曲で、層の隠れたトラックが親を指す値（`lay_of`、親のトラックの番号 + 1）を、親の音源の
/// 中のチャンネルの番号 + 1 に直す（音源は自分のチャンネルの番号しか知らないため）。
fn localize_layer_links(
    events: &mut [Event],
    track_synths: &[u8],
    lanes: &[(&SynthSpec, (u8, u8))],
) {
    let channel_of = |track: usize| -> Option<usize> {
        let lane = *track_synths.get(track)?;
        Some(track_synths[..track].iter().filter(|&&l| l == lane).count())
    };
    for e in events {
        let EventKind::Param { id, value } = &mut e.kind else {
            continue;
        };
        let Some(&lane) = track_synths.get(usize::from(e.track)) else {
            continue;
        };
        let Some((spec, _)) = lanes.get(usize::from(lane)) else {
            continue;
        };
        if spec.param_index(LAYER_OF) != Some(usize::from(*id)) || *value == 0 {
            continue;
        }
        if let Some(ch) = channel_of(*value as usize - 1) {
            *value = ch as u32 + 1;
        }
    }
}

/// 歌える音源のパラメータ `lyric` の番号（歌詞の音節を渡す口。ない音源は歌詞を受けない）。
pub(super) fn lyrics_param(spec: &SynthSpec) -> Option<usize> {
    spec.params.iter().position(|p| p.name == "lyric")
}
