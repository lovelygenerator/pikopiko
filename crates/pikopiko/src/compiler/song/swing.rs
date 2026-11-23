//! スウィング（`#swing`・`@swing`）の適用：展開のあと、拍の裏の音の時刻をずらす。
//!
//! 音符の長さ・休符・ループ・`@bar` の数え方はずらさずに（`Swing::warp` は組の頭と終わりを動かさない）、
//! できあがったイベントの tick だけを、そのトラックで有効なスウィングで写し直す。こうしておくと
//! バイナリにも全部の音源にも同じように効き、音源や `Sequencer` を変えなくてよい。
//!
//! 守っていること：
//! - テンポ（全トラックに効く）はずらさない。組の頭と終わりは動かないので、テンポの位置は拍に乗ったまま。
//! - トラックの中の順序は保つ。`@swing` の切り替えをまたいで逆転しないよう、トラックごとに
//!   「前のイベントより前に戻さない」下限を置く。
//! - ポルタメントのフレーム数は、ずらす前の音長から決めてある（ずれは数 tick 以内で、聞き分けられない）。

use super::*;

/// `track` の `tick`（ずらす前）で有効なスウィング。そのトラックの最後の `@swing` のうち、`tick` 以前のもの。
/// なければ曲の `#swing`。
fn active(
    swings: &[(u8, u64, Option<Swing>)],
    default: Option<Swing>,
    track: u8,
    tick: u64,
) -> Option<Swing> {
    swings
        .iter()
        .rev()
        .find(|(t, at, _)| *t == track && *at <= tick)
        .map(|(_, _, v)| *v)
        .unwrap_or(default)
}

/// イベントとループ点・曲の長さにスウィングをかける。何も指定がなければ何もしない。
/// `loop_at` はループ点の (トラック, tick)。
pub(super) fn apply(
    events: &mut [Event],
    swings: &[(u8, u64, Option<Swing>)],
    default: Option<Swing>,
    loop_at: Option<(u8, u64)>,
    length_ticks: &mut u64,
    loop_tick: &mut Option<u64>,
) {
    if swings.is_empty() && default.is_none() {
        return;
    }
    // ずらす前の時刻の順にそろえてから、トラックごとに下限をつけて写す
    events.sort_by_key(|e| (e.tick, rank(&e.kind)));
    let mut floor: Vec<u64> = Vec::new();
    for e in events.iter_mut() {
        if matches!(e.kind, EventKind::Tempo(_)) {
            continue;
        }
        let Some(s) = active(swings, default, e.track, e.tick) else {
            continue;
        };
        let t = e.track as usize;
        if floor.len() <= t {
            floor.resize(t + 1, 0);
        }
        let w = s.warp(e.tick).max(floor[t]);
        floor[t] = w;
        e.tick = w;
        *length_ticks = (*length_ticks).max(w);
    }
    if let (Some((track, tick)), Some(lt)) = (loop_at, loop_tick.as_mut()) {
        if let Some(s) = active(swings, default, track, tick) {
            *lt = s.warp(tick);
        }
    }
}
