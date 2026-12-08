//! 1 曲で使う音源の並び（レーン）：`#synth` を音源の説明と設定にし、トラックを音源へ割り当てる。
//!
//! 何のためにあるか：1 曲で音源を組み合わせる（`#synth fm4 A-F` と `#synth sn76489 G-J`）とき、展開・検査・
//! 警告・パラメータの変化はトラックの属する音源で行う必要がある（`%` の名前・音色の番号・音域・既定値が
//! 音源ごとに違う）。ここで音源ごとの「レーン」を作り、トラック → レーンの対応表を持つ。
//!
//! 約束：
//! - 範囲のない `#synth` が 1 つ（か、書いていない）曲は、レーンが 1 つで全部のトラックがそこに入る。
//!   今までの曲は、ここを通しても展開の結果が変わらない（イベントを分けずにそのまま渡す）。
//! - イベントの列は分けない（ポルタメント・パラメータの変化はイベントの添字を覚えているため）。レーンごとの
//!   処理は、トラックのレーンを引いて行うか、読むだけの検査なら写し（[`lane_events`]）で行う。
//! - 範囲つきの曲では、範囲の先頭の名前がその音源のチャンネル 0。範囲の外のトラックは、書いていなければ
//!   どの音源にも属さない空のトラック（[`NO_SYNTH`]）、書いていれば E0507。
//! - 音源ごとのチャンネルは、その音源に属するトラックを曲のトラックの番号の順に並べた位置（層の隠れた
//!   トラックも親の音源に属し、後ろに並ぶ）。ランタイムの音源の束（`Rack`）と同じ規則。

use super::*;
use crate::compiler::ast::TrackRange;

/// どの音源にも属さないトラック（範囲の外の、書いていない名前）。
pub const NO_SYNTH: u8 = u8::MAX;

/// 1 つの音源のレーン：説明・設定・範囲・鳴らせる音域。
pub(super) struct Lane<'a> {
    pub(super) spec: &'a SynthSpec,
    pub(super) config: SynthConfig,
    pub(super) range: Option<TrackRange>,
    pub(super) key_range: (u8, u8),
}

/// `#synth` からレーンを作る（書いていなければ `basic` の 1 つ）。音源・オプションの誤りは `diags` に足す。
pub(super) fn resolve_lanes<'a>(
    ast: &Ast,
    synths: &[&'a SynthSpec],
    diags: &mut Vec<Diagnostic>,
) -> Vec<Lane<'a>> {
    let directives: Vec<Option<&SynthDirective>> = if ast.synths.is_empty() {
        vec![None]
    } else {
        ast.synths.iter().map(Some).collect()
    };
    directives
        .into_iter()
        .map(|d| {
            let (spec, config) = resolve_synth(d, synths, diags);
            let key_range = (spec.key_range)(&config);
            Lane {
                spec,
                config,
                range: d.and_then(|d| d.range),
                key_range,
            }
        })
        .collect()
}

/// トラックの番号（`A` = 0 〜 `Z` = 25）→ レーンの番号。範囲のない曲は全部 0。
pub(super) fn track_lanes(lanes: &[Lane<'_>]) -> Vec<u8> {
    (0..26u8)
        .map(|t| {
            if lanes.len() == 1 && lanes[0].range.is_none() {
                return 0;
            }
            lanes
                .iter()
                .position(|l| l.range.is_some_and(|r| r.contains(t)))
                .map_or(NO_SYNTH, |i| i as u8)
        })
        .collect()
}

/// 範囲つきの曲の検査：書いたトラックがどれかの範囲に入るか（E0507）、範囲が音源のチャンネルの数に
/// 収まるか（E0503）、音源をまたぐ送り（`#bus`・`#out`）を使っていないか（E0507。まだ使えない）。
pub(super) fn check_lanes(ast: &Ast, lanes: &[Lane<'_>], map: &[u8], diags: &mut Vec<Diagnostic>) {
    if lanes.len() == 1 && lanes[0].range.is_none() {
        return;
    }
    for t in &ast.tracks {
        if map.get(usize::from(track_channel(&t.name))) == Some(&NO_SYNTH) {
            diags.push(Diagnostic::error(
                codes::BAD_SYNTH_RANGE,
                t.span,
                msg!("E0507-unassigned", name = t.name.clone()),
            ));
        }
    }
    for l in lanes {
        let Some(r) = l.range else { continue };
        let count = usize::from(r.last - r.first) + 1;
        if count > l.spec.max_tracks {
            let name = |t: u8| char::from(b'A' + t);
            let range = if r.first == r.last {
                name(r.first).to_string()
            } else {
                format!("{}-{}", name(r.first), name(r.last))
            };
            diags.push(Diagnostic::error(
                codes::TOO_MANY_TRACKS,
                r.span,
                msg!(
                    "E0503-range",
                    synth = l.spec.name,
                    max = l.spec.max_tracks,
                    range = range,
                    count = count
                ),
            ));
        }
    }
    if lanes.len() > 1 {
        if let Some(b) = ast.buses.first() {
            diags.push(Diagnostic::error(
                codes::BAD_SYNTH_RANGE,
                b.span,
                msg!("E0507-mixer"),
            ));
        }
    }
}

/// 曲のトラック（隠れたトラックも含む）ごとのレーン。名前のトラックは `map`、層の隠れたトラック
/// （`A:2`）は親のトラックのレーン、それ以外の隠れたトラック（バス・出口。レーンが 1 つの曲だけ）は 0。
pub(super) fn song_track_lanes(names: &[String], map: &[u8]) -> Vec<u8> {
    names
        .iter()
        .map(|n| {
            let parent = n.bytes().next().filter(u8::is_ascii_uppercase);
            match parent {
                Some(b) => map.get(usize::from(b - b'A')).copied().unwrap_or(NO_SYNTH),
                None => 0,
            }
        })
        .collect()
}

/// レーン `lane` に属するトラックのイベントの写し（読むだけの検査に使う。イベントの添字は使えない）。
pub(super) fn lane_events(events: &[Event], track_lanes: &[u8], lane: usize) -> Vec<Event> {
    events
        .iter()
        .filter(|e| track_lanes.get(usize::from(e.track)).copied() == Some(lane as u8))
        .cloned()
        .collect()
}

/// 音源ごとのチャンネルの並び：レーン `lane` に属する曲のトラックの番号を、チャンネルの順に。
pub(super) fn lane_tracks(track_lanes: &[u8], lane: usize) -> Vec<usize> {
    track_lanes
        .iter()
        .enumerate()
        .filter(|(_, &l)| usize::from(l) == lane)
        .map(|(t, _)| t)
        .collect()
}
