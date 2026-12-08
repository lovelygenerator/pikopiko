//! 時間で変わる値を細かい段に開く処理：テンポの加速・減速 `t140,2`（`resolve_ramps`）、
//! パラメータの変化 `%名前=値,音長`（`resolve_param_ramps`）、ポルタメントのつなぎ（`resolve_glides`）。
//!
//! どれも展開のあと、全トラックを時刻順に並べてから行う（別のトラックのテンポの変化も見るため）。
//! 段の細かさ（`RAMP_STEP_TICKS` など）は、聞こえる滑らかさとイベントの数の釣り合いで決めた。

use super::*;

/// 加速・減速（`t140,2`）を、32 分音符ごとの `Tempo` の段にする。
/// 始まりのテンポは、その時点で効いているテンポ（どのトラックのものも）。途中で別の `t`
/// （どのトラックのものも）が来たら、そこで打ち切る。曲の終わりを越える分は作らない。
/// 各段のテンポは区間の始めの値で、整数だけで計算する（どの環境でも同じ）。
pub(super) fn resolve_ramps(events: &mut Vec<Event>, ramps: &[Ramp], length_ticks: u64) {
    if ramps.is_empty() {
        return;
    }
    let mut ramps = ramps.to_vec();
    ramps.sort_by_key(|r| r.start);
    // 書かれたテンポ：(tick, テンポ)。同じ tick では後に書かれたものが勝つ（安定な並べ替え）
    let mut written: Vec<(u64, u32)> = events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Tempo(t) => Some((e.tick, t)),
            _ => None,
        })
        .collect();
    written.sort_by_key(|&(t, _)| t);
    // 作った段も含めたテンポ（前の加速・減速の続きから始められるように）
    let mut all = written.clone();
    for (i, r) in ramps.iter().enumerate() {
        let from = all
            .iter()
            .rfind(|&&(t, _)| t <= r.start)
            .map_or(DEFAULT_TEMPO_MILLI, |&(_, v)| v) as i64;
        // 次の `t`（書かれたテンポか、次の加速・減速の始まり）で打ち切る
        let next_written = written.iter().find(|&&(t, _)| t > r.start).map(|&(t, _)| t);
        let next_ramp = ramps[i + 1..]
            .iter()
            .find(|n| n.start > r.start)
            .map(|n| n.start);
        let cut = [next_written, next_ramp, Some(length_ticks)]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(length_ticks);
        let end = r.start + r.ticks;
        let to = r.target as i64;
        let dur = r.ticks.max(1) as i64;
        let mut k = 1u64;
        while r.start + k * RAMP_STEP_TICKS < end.min(cut) {
            let off = (k * RAMP_STEP_TICKS) as i64;
            let v = (from + (to - from) * off / dur) as u32;
            let tick = r.start + k * RAMP_STEP_TICKS;
            events.push(Event {
                tick,
                track: r.track,
                kind: EventKind::Tempo(v),
                span: r.span,
            });
            all.push((tick, v));
            k += 1;
        }
        // 終わりで着く先のテンポにする。同じ tick に書かれた `t` があればそちらが勝つので置かない。
        // 次の加速・減速がちょうど終わりから始まるときは、着く先のテンポから始められるよう置く
        let chained = next_ramp == Some(end) && next_written != Some(end);
        if (end < cut || chained) && end < length_ticks {
            events.push(Event {
                tick: end,
                track: r.track,
                kind: EventKind::Tempo(r.target),
                span: r.span,
            });
            all.push((end, r.target));
        }
        all.sort_by_key(|&(t, _)| t);
    }
}

/// パラメータを時間で動かす（`%cutoff=100,2`）を、64 分音符ごとの `Param` の段にする。
/// 始まりの値は、その時点で効いている値（トラック単位のパラメータは同じトラックの、音源全体のものは
/// どのトラックのものも。書いていなければ既定値）。途中で同じパラメータを書いたら（`%名前=値` も
/// `%名前=値,長さ` も）そこで打ち切る。値が前の段と同じ段は置かない。整数だけで計算する。
///
/// 同じ位置（時間を進めずに続けて）に後から書いたものも、前の変化を打ち切る（書いた順は
/// [`ParamRamp::seq`] とイベントの並びで決める）。そうして何もしないまま打ち切られた変化の位置を
/// 返す（W0112 にする。`%expr=100,1 %expr=30,1` を「上げてから下げる」と読み違えやすいため）。
///
/// `spec_of` はトラックの音源、`lane_of` はトラックの音源の番号（1 曲で音源を組み合わせたとき、音源全体の
/// パラメータは同じ音源のトラックの間でだけ共有する）。
pub(super) fn resolve_param_ramps<'s>(
    events: &mut Vec<Event>,
    ramps: &[ParamRamp],
    spec_of: &dyn Fn(u8) -> &'s SynthSpec,
    lane_of: &dyn Fn(u8) -> u8,
    length_ticks: u64,
) -> Vec<Span> {
    let mut overwritten = Vec::new();
    if ramps.is_empty() {
        return overwritten;
    }
    let mut ramps = ramps.to_vec();
    ramps.sort_by_key(|r| (r.start, r.seq));
    let same = |synth_wide: bool, a_track: u8, b_track: u8| {
        a_track == b_track || (synth_wide && lane_of(a_track) == lane_of(b_track))
    };
    // 書かれた値：(tick, トラック, 番号, 値, 書いた順)
    let written: Vec<(u64, u8, u16, u32, usize)> = events
        .iter()
        .enumerate()
        .filter_map(|(seq, e)| match e.kind {
            EventKind::Param { id, value } => Some((e.tick, e.track, id, value, seq)),
            _ => None,
        })
        .collect();
    let mut all: Vec<(u64, u8, u16, u32)> = written
        .iter()
        .map(|&(t, tr, id, v, _)| (t, tr, id, v))
        .collect();
    for (i, r) in ramps.iter().enumerate() {
        // 同じ位置で後に書いた値・変化は、この変化を始まりで打ち切る
        let later_here = |t: u64, seq: usize| t > r.start || (t == r.start && seq >= r.seq);
        let default = spec_of(r.track)
            .params
            .get(r.id as usize)
            .map_or(0, |p| p.default);
        let from = all
            .iter()
            .filter(|&&(t, tr, id, _)| {
                id == r.id && t <= r.start && same(r.synth_wide, tr, r.track)
            })
            .max_by_key(|&&(t, ..)| t)
            .map_or(default, |&(.., v)| v) as i64;
        let next_written = written
            .iter()
            .filter(|&&(t, tr, id, _, seq)| {
                id == r.id && later_here(t, seq) && same(r.synth_wide, tr, r.track)
            })
            .map(|&(t, ..)| t)
            .min();
        // 並べ替えたので、後ろの変化はどれも同じ位置なら後に書いたもの
        let next_ramp = ramps[i + 1..]
            .iter()
            .filter(|n| n.id == r.id && same(r.synth_wide, n.track, r.track))
            .map(|n| n.start)
            .min();
        // 同じパラメータを次に書いたところ（なければ打ち切らない）
        let cut = [next_written, next_ramp].into_iter().flatten().min();
        if cut == Some(r.start) && r.ticks > 0 {
            overwritten.push(r.span);
        }
        let end = r.start + r.ticks;
        let stop = [Some(end), cut, Some(length_ticks)]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or(end);
        let to = r.target as i64;
        let dur = r.ticks.max(1) as i64;
        let mut last = from;
        let mut k = 1u64;
        while r.start + k * PARAM_RAMP_STEP_TICKS < stop {
            let off = (k * PARAM_RAMP_STEP_TICKS) as i64;
            let v = from + (to - from) * off / dur;
            let tick = r.start + k * PARAM_RAMP_STEP_TICKS;
            if v != last {
                events.push(Event {
                    tick,
                    track: r.track,
                    kind: EventKind::Param {
                        id: r.id,
                        value: v as u32,
                    },
                    span: r.span,
                });
                all.push((tick, r.track, r.id, v as u32));
                last = v;
            }
            k += 1;
        }
        // 終わりで着く先の値にする（長さ 0 なら始まりで）。同じ tick に書かれた値があれば
        // そちらが勝つので置かない。次の変化がちょうど終わりから始まるときは置く
        let chained = next_ramp == Some(end) && next_written != Some(end) && end > r.start;
        let reached = cut.is_none_or(|c| end < c);
        if (reached || chained) && end <= length_ticks {
            events.push(Event {
                tick: end,
                track: r.track,
                kind: EventKind::Param {
                    id: r.id,
                    value: r.target,
                },
                span: r.span,
            });
            all.push((end, r.track, r.id, r.target));
        }
    }
    overwritten
}

/// ポルタメントのフレーム数を決める。曲全体のテンポ（どのトラックのものも）をたどり、
/// 始まりの tick から `ticks` かかる時間をフレーム（1/`frame_hz` 秒）単位に直す
/// （整数だけで計算するので、どの環境でも同じ）。
pub(super) fn resolve_glides(events: &mut [Event], glides: &[(usize, u64, u64)], frame_hz: u8) {
    if glides.is_empty() {
        return;
    }
    // (tick, テンポ)：同じ tick では後に書かれたものが勝つ
    let mut tempos: Vec<(u64, u32)> = events
        .iter()
        .filter_map(|e| match e.kind {
            EventKind::Tempo(t) => Some((e.tick, t)),
            _ => None,
        })
        .collect();
    tempos.sort_by_key(|&(t, _)| t);
    for &(idx, start, ticks) in glides {
        let end = start + ticks;
        // テンポは 1/1000 BPM
        let mut bpm = DEFAULT_TEMPO_MILLI as u128;
        let mut pos = start;
        // 始まりの時点のテンポ
        for &(t, v) in &tempos {
            if t <= start {
                bpm = v as u128;
            } else {
                break;
            }
        }
        // 1/65536 フレーム単位で足していく（テンポが 1/1000 BPM なので分子も 1000 倍する）
        // 1 分あたりのフレーム数 = 60 × frame_hz
        let per = 60 * frame_hz as u128 * 65536 * 1000;
        let mut total: u128 = 0;
        for &(t, v) in tempos.iter().filter(|&&(t, _)| t > start && t < end) {
            total += (t - pos) as u128 * per / (PPQ as u128 * bpm);
            pos = t;
            bpm = v as u128;
        }
        total += (end - pos) as u128 * per / (PPQ as u128 * bpm);
        let frames = ((total + 32768) >> 16).clamp(1, u16::MAX as u128) as u16;
        if let EventKind::Portamento { frames: f, .. } = &mut events[idx].kind {
            *f = frames;
        }
    }
}

/// パラメータを時間で動かす（`%名前=値,音長`）。
#[derive(Debug, Clone, Copy)]
pub(super) struct ParamRamp {
    /// 書いた順（このときまでに並んだイベントの数）。同じ tick に書いた値・変化のどちらが
    /// 後かを決めるのに使う（後に書いたほうが前の変化を打ち切る）。
    pub(super) seq: usize,
    pub(super) track: u8,
    /// パラメータの番号（[`SynthSpec::params`] の添字）。
    pub(super) id: u16,
    /// 音源全体のパラメータか（始まりの値と打ち切りを、全トラックで見る）。
    pub(super) synth_wide: bool,
    pub(super) start: u64,
    pub(super) ticks: u64,
    pub(super) target: u32,
    pub(super) span: Span,
}

/// パラメータを動かすときの段の間隔（64 分音符 = 表記上 30 tick）。
pub(super) const PARAM_RAMP_STEP_TICKS: u64 = (WHOLE_TICKS / 64) as u64;

/// 加速・減速（`t140,2`）。
#[derive(Debug, Clone, Copy)]
pub(super) struct Ramp {
    pub(super) track: u8,
    pub(super) start: u64,
    /// 変えていく長さ（tick）。
    pub(super) ticks: u64,
    /// 着く先のテンポ（1/1000 BPM）。
    pub(super) target: u32,
    pub(super) span: Span,
}

/// 加速・減速でテンポを区切る間隔（32 分音符 = 表記上 60 tick）。
pub(super) const RAMP_STEP_TICKS: u64 = (WHOLE_TICKS / 32) as u64;
