//! ソロ（[`crate::Command::SetSolo`]）で一緒に鳴らすトラックを求める。
//!
//! ## 何のためにあるか
//!
//! バス（`#bus`・`#out`・`%bus=6`）へ送ったトラックの音は、送り先のトラックのエフェクトを通ってから外へ出る。
//! ソロにしたトラックのチャンネルだけを鳴らすと送り先が消えて、音が出なくなる（トラックごとの書き出しと
//! 測定が無音になる）。ミキサーのソロと同じ動きにするため、次のトラックも一緒に鳴らす。
//!
//! - 送り先（そこからさらに送る先も）。
//! - そのトラックへ送ってくるトラック（バスをソロにすると、バスにまとめた音が聞こえる）。
//!
//! ## 守っている約束
//!
//! 送り先は、曲のどこかで一度でも送る所を全部数える（途中で送り先を変える曲でも、ソロの間に音が消えない）。
//! 送り先でも自分の音符を鳴らすトラックは、その音もソロに混ざる。
//! 求めるのは再生役を作るときの 1 回だけで、鳴らしている間は表を引くだけにする。

use crate::compiler::song::EventKind;
use crate::Song;

/// ビットで表せるトラックの数（音源の `next` が受け取る、鳴らすチャンネルのマスクの幅）。
const BITS: usize = 32;

/// トラックごとの、ソロにしたとき鳴らすチャンネルのビットマスク（添字はトラックの番号）。
pub(super) fn solo_masks(song: &Song) -> Vec<u32> {
    let n = song.tracks.len().min(BITS);
    let to = sends(song, n);
    // 送ってくる側へは、送る向きを逆にたどる
    let mut from = vec![0u32; n];
    for (t, &mask) in to.iter().enumerate() {
        for (d, back) in from.iter_mut().enumerate() {
            if mask & (1 << d) != 0 {
                *back |= 1 << t;
            }
        }
    }
    (0..n).map(|t| reach(&to, t) | reach(&from, t)).collect()
}

/// トラックごとの、直接の送り先のビットマスク。
fn sends(song: &Song, n: usize) -> Vec<u32> {
    // `bus` のパラメータの番号は音源ごとに違う。曲全体のミキサーのトラック（範囲つきの曲のバス）は
    // 音源を持たないが、値はどれかの音源の番号で書いてあるので、全部の番号で見る
    let ids: Vec<Option<u16>> = song
        .synths
        .iter()
        .map(|c| {
            let spec = crate::synth::find(crate::synth::all(), &c.name)?;
            spec.mixer_param_index("bus").map(|i| i as u16)
        })
        .collect();
    let mut to = vec![0u32; n];
    for e in &song.events {
        let EventKind::Param { id, value } = e.kind else {
            continue;
        };
        let track = usize::from(e.track);
        let is_bus = match song.synth_index(track) {
            Some(s) => ids.get(s) == Some(&Some(id)),
            None => ids.contains(&Some(id)),
        };
        // 値は送り先のトラックの番号 + 1（0 は送らない）
        let dest = (value as usize).wrapping_sub(1);
        if is_bus && track < n && dest < n && dest != track {
            to[track] |= 1 << dest;
        }
    }
    to
}

/// `start` から `edges` をたどって着くトラック（`start` を含む）のビットマスク。
fn reach(edges: &[u32], start: usize) -> u32 {
    let mut seen = 1u32 << start;
    loop {
        let next = (0..edges.len())
            .filter(|t| seen & (1 << t) != 0)
            .fold(seen, |m, t| m | edges[t]);
        if next == seen {
            return seen;
        }
        seen = next;
    }
}
