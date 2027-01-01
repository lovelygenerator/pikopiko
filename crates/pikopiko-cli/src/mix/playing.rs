//! トラックごとの演奏の変化：強弱の種類の数と、まったく同じ小節が続く長さ。
//!
//! 譜面（展開したイベント）だけを読む。音の高さと強さ、小節の中の位置を比べるので、フィルターや音量の動きだけが
//! 違う小節は「同じ」と数える（音符の並びに変化があるかを見るため）。

use pikopiko::{ChordKeys, EventKind, Song};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};

/// 1 つのトラックの演奏の変化。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct TrackPlaying {
    /// トラックの名前。
    pub name: String,
    /// 鳴らした音の数（和音とショットは 1 つと数える）。
    pub notes: usize,
    /// 強弱（`v`）の種類の数。
    pub velocities: usize,
    /// 強弱を自動でばらす `%humanize` を使っているか。
    pub humanized: bool,
    /// まったく同じ小節が続いた最長の数（音のない小節は数えない）。
    pub repeated_bars: usize,
}

/// 鳴らしたもの。
#[derive(PartialEq)]
enum What {
    Note(u8),
    Chord(ChordKeys),
    Shot(u8),
}

/// 小節の中の 1 音：小節の頭からの位置・鳴らしたもの・強さ。
type Hit = (u64, What, u8);

/// 音符のあるトラックの演奏を、トラックの順に数える。層の隠れたトラックは親と同じ音符なので含めない。
pub(super) fn analyze(song: &Song) -> Vec<TrackPlaying> {
    let bar = song.meter.bar_ticks(song.ppq).max(1);
    let mut hits: HashMap<usize, Vec<(u64, Hit)>> = HashMap::new();
    let mut humanized: BTreeSet<usize> = BTreeSet::new();
    for e in &song.events {
        let track = usize::from(e.track);
        let (what, vel) = match e.kind {
            EventKind::NoteOn { key, vel } => (What::Note(key), vel),
            EventKind::Chord { keys, vel, .. } => (What::Chord(keys), vel),
            EventKind::Shot { id, vel } => (What::Shot(id), vel),
            EventKind::Param { id, value } => {
                if value > 0 && param_name(song, track, id) == Some("humanize") {
                    humanized.insert(track);
                }
                continue;
            }
            _ => continue,
        };
        hits.entry(track)
            .or_default()
            .push((e.tick / bar, (e.tick % bar, what, vel)));
    }
    (0..song.tracks.len())
        .filter(|&t| song.layer_parent(t).is_none())
        .filter_map(|t| {
            let hits = hits.get(&t)?;
            let velocities: BTreeSet<u8> = hits.iter().map(|(_, h)| h.2).collect();
            Some(TrackPlaying {
                name: song.tracks[t].clone(),
                notes: hits.len(),
                velocities: velocities.len(),
                humanized: humanized.contains(&t),
                repeated_bars: longest_repeat(hits),
            })
        })
        .collect()
}

/// トラック `track` の音源の、番号 `id` のパラメータの名前。
fn param_name(song: &Song, track: usize, id: u16) -> Option<&'static str> {
    let synth = &song.synths[song.synth_index(track)?].name;
    let spec = pikopiko::synth::find(pikopiko::synth::all(), synth)?;
    spec.params.get(usize::from(id)).map(|p| p.name)
}

/// 時刻順の音（小節の番号つき）から、同じ中身の小節が続く最長の数を求める。
fn longest_repeat(hits: &[(u64, Hit)]) -> usize {
    let bars: Vec<&[(u64, Hit)]> = hits.chunk_by(|a, b| a.0 == b.0).collect();
    let same = |a: &[(u64, Hit)], b: &[(u64, Hit)]| {
        a[0].0 + 1 == b[0].0 && a.iter().map(|h| &h.1).eq(b.iter().map(|h| &h.1))
    };
    bars.chunk_by(|a, b| same(a, b))
        .map(<[_]>::len)
        .max()
        .unwrap_or(0)
}
