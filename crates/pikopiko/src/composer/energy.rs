//! 曲のエネルギー曲線：楽譜から「いま曲がどれだけ盛り上がっているか」を拍（または小節）ごとに求める。
//!
//! ビジュアライザーなどの使う側が、曲の流れに合わせた動き（背景・粒子・カメラ）を描くための材料。
//! 音を測らず楽譜から決めるので、**これから先の値も分かる**。ドロップの前のビルドアップ（密度と音域が
//! 上がっていく）を、鳴る前に見つけて演出を仕込める（[`EnergyCurve::ahead`]）。
//!
//! 整数だけで計算するので、同じ曲なら機種によらず同じ値になる。値は 0〜100 で、**その曲の中での相対的な大きさ**
//! （一番密な拍が密度 100）。曲どうしの比べ合いには使えない。
//!
//! ## 何から決めるか
//!
//! 1 つの区間（既定は 1 拍）で、次の 4 つを 0〜1000 にして重みをかけ、最後に前後の区間となだらかにつなぐ（1・2・1 の平均）。
//!
//! | 要素 | 重み | 内容 |
//! | --- | --- | --- |
//! | 密度 | 35% | 区間で始まる音の数（和音は 1 つ）。曲の中で一番多い区間が 1000 |
//! | 鳴っているトラック | 30% | 区間で音が鳴っているトラックの、音が出るトラック全体に対する割合 |
//! | 大きさ | 25% | 鳴っている音の `v`（0〜15）の平均 |
//! | 音域 | 10% | 鳴っている音の高さの平均（C2 が 0、C7 が 1000。音の高さを持たない音色は除く） |
//!
//! 重みと範囲は仮置きで、実際の曲を見て詰める。変えると曲線の形が変わる。

use crate::compiler::song::{ChordKeys, EventKind, Song};
use crate::synth::SynthSpec;

/// 音域の下端（C2）と上端（C7）の MIDI ノート番号。
const REGISTER_LOW: i32 = 36;
const REGISTER_HIGH: i32 = 96;
/// `v` の最大値。
const MAX_VEL: u32 = 15;
/// 要素の重み（百分率。合計 100）。
const W_DENSITY: u32 = 35;
const W_TRACKS: u32 = 30;
const W_VOLUME: u32 = 25;
const W_REGISTER: u32 = 10;

/// エネルギー曲線。`values[i]` は `[i * step_ticks, (i + 1) * step_ticks)` の区間の値（0〜100）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnergyCurve {
    step_ticks: u64,
    values: Vec<u8>,
}

impl EnergyCurve {
    /// `values` と、1 区間の長さ（tick）から作る（外から曲線を持ち込むとき用。`step_ticks` が 0 なら 1）。
    pub fn new(step_ticks: u64, values: Vec<u8>) -> Self {
        Self {
            step_ticks: step_ticks.max(1),
            values,
        }
    }

    /// 1 区間の長さ（tick）。
    pub fn step_ticks(&self) -> u64 {
        self.step_ticks
    }

    /// 区間ごとの値（0〜100）。
    pub fn values(&self) -> &[u8] {
        &self.values
    }

    /// `tick` の値（0〜100）。曲の終わりより先は最後の値、空の曲線は 0。
    pub fn at(&self, tick: u64) -> u8 {
        let Some(last) = self.values.len().checked_sub(1) else {
            return 0;
        };
        let i = usize::try_from(tick / self.step_ticks).unwrap_or(usize::MAX);
        self.values[i.min(last)]
    }

    /// `tick` から `lead_ticks` だけ先の値（先読み。ビルドアップや解決を鳴る前に見つけるため）。
    pub fn ahead(&self, tick: u64, lead_ticks: u64) -> u8 {
        self.at(tick.saturating_add(lead_ticks))
    }

    /// `tick` から `lead_ticks` 先までの間の最大値と、そこまでの上がり（先の最大 − いまの値。負なら 0）。
    /// 「これから盛り上がる」「これから静まる」の判定に使う。
    pub fn peak_ahead(&self, tick: u64, lead_ticks: u64) -> (u8, u8) {
        let now = self.at(tick);
        let end = tick.saturating_add(lead_ticks);
        let mut peak = now;
        let mut t = (tick / self.step_ticks + 1).saturating_mul(self.step_ticks);
        while t <= end {
            peak = peak.max(self.at(t));
            t = t.saturating_add(self.step_ticks);
        }
        (peak, peak.saturating_sub(now))
    }
}

/// 1 つの音（和音は 1 つにまとめる）。
struct Hit {
    track: u8,
    start: u64,
    end: u64,
    vel: u8,
    /// 音の高さの平均（音域の計算用。音の高さを持たない音色は `None`）。
    key: Option<u32>,
}

/// 曲を「音」の並びにする。和音は 1 つ（音の高さは構成音の平均）。
fn hits(song: &Song, spec: Option<&SynthSpec>) -> Vec<Hit> {
    type Open = Option<(ChordKeys, u64, u8, u8)>;
    let mut open: Vec<Open> = vec![None; 256];
    let mut tone = vec![song.default_tone; 256];
    let mut out = Vec::new();
    let close = |out: &mut Vec<Hit>, track: u8, slot: Open, end: u64| {
        if let Some((keys, start, vel, tone)) = slot {
            let keys = keys.as_slice();
            let pitched = !spec.is_some_and(|s| s.is_unpitched(tone)) && !keys.is_empty();
            let key = pitched
                .then(|| keys.iter().map(|&k| u32::from(k)).sum::<u32>() / keys.len() as u32);
            if end > start {
                out.push(Hit {
                    track,
                    start,
                    end,
                    vel,
                    key,
                });
            }
        }
    };
    for e in &song.events {
        let t = e.track as usize;
        match e.kind {
            EventKind::NoteOn { key, vel } => {
                close(&mut out, e.track, open[t].take(), e.tick);
                open[t] = ChordKeys::new(&[key]).map(|k| (k, e.tick, vel, tone[t]));
            }
            EventKind::Chord { keys, vel, .. } => {
                close(&mut out, e.track, open[t].take(), e.tick);
                open[t] = Some((keys, e.tick, vel, tone[t]));
            }
            EventKind::NoteOff => close(&mut out, e.track, open[t].take(), e.tick),
            EventKind::Tone(v) => tone[t] = v,
            _ => {}
        }
    }
    for (t, slot) in open.iter_mut().enumerate() {
        if slot.is_some() {
            let end = song.length_ticks;
            close(&mut out, t as u8, slot.take(), end);
        }
    }
    out
}

/// 曲のエネルギー曲線を、`step_beats` 拍ごとに求める（1 拍の長さは曲の拍子 `#meter`。`step_beats` が 0 なら 1 拍。
/// 1 小節ごとなら `song.meter.num`）。`spec` は、音の高さを持たない音色（ドラムなど）を音域から外すために使う
/// （密度・トラック・大きさには数える）。
pub fn energy_curve(song: &Song, spec: Option<&SynthSpec>, step_beats: u32) -> EnergyCurve {
    let step = song.meter.beat_ticks(song.ppq) * u64::from(step_beats.max(1));
    let hits = hits(song, spec);
    let steps = usize::try_from(song.length_ticks.div_ceil(step))
        .unwrap_or(usize::MAX)
        .max(1);

    // 音が出るトラック全体の数（割合の分母）
    let mut all = [0u64; 4];
    for h in &hits {
        all[usize::from(h.track) / 64] |= 1 << (h.track % 64);
    }
    let total_tracks: u32 = all.iter().map(|w| w.count_ones()).sum();

    struct Cell {
        onsets: u32,
        tracks: [u64; 4],
        vel_sum: u32,
        vel_n: u32,
        key_sum: u64,
        key_n: u32,
    }
    let mut cells: Vec<Cell> = (0..steps)
        .map(|_| Cell {
            onsets: 0,
            tracks: [0; 4],
            vel_sum: 0,
            vel_n: 0,
            key_sum: 0,
            key_n: 0,
        })
        .collect();
    for h in &hits {
        let first = usize::try_from(h.start / step).unwrap_or(usize::MAX);
        let last = usize::try_from((h.end - 1) / step).unwrap_or(usize::MAX);
        for (i, c) in cells
            .iter_mut()
            .enumerate()
            .take(last.saturating_add(1))
            .skip(first)
        {
            if i == first {
                c.onsets += 1;
            }
            c.tracks[usize::from(h.track) / 64] |= 1 << (h.track % 64);
            c.vel_sum += u32::from(h.vel).min(MAX_VEL);
            c.vel_n += 1;
            if let Some(k) = h.key {
                c.key_sum += u64::from(k);
                c.key_n += 1;
            }
        }
    }

    let max_onsets = cells.iter().map(|c| c.onsets).max().unwrap_or(0).max(1);
    let raw: Vec<u32> = cells
        .iter()
        .map(|c| {
            let density = c.onsets * 1000 / max_onsets;
            let tracks = (c.tracks.iter().map(|w| w.count_ones()).sum::<u32>() * 1000)
                .checked_div(total_tracks)
                .unwrap_or(0);
            let volume = (c.vel_sum * 1000)
                .checked_div(c.vel_n * MAX_VEL)
                .unwrap_or(0);
            let register = if c.key_n == 0 {
                0
            } else {
                let mean = (c.key_sum / u64::from(c.key_n)) as i32;
                ((mean - REGISTER_LOW).clamp(0, REGISTER_HIGH - REGISTER_LOW) * 1000
                    / (REGISTER_HIGH - REGISTER_LOW)) as u32
            };
            (W_DENSITY * density + W_TRACKS * tracks + W_VOLUME * volume + W_REGISTER * register)
                / 100
        })
        .collect();

    // 前後の区間となだらかにつなぐ（1・2・1 の平均。端は端の値を繰り返す）
    let at = |i: isize| raw[i.clamp(0, raw.len() as isize - 1) as usize];
    let values = (0..raw.len() as isize)
        .map(|i| {
            let smooth = (at(i - 1) + 2 * at(i) + at(i + 1)) / 4;
            (smooth / 10).min(100) as u8
        })
        .collect();
    EnergyCurve {
        step_ticks: step,
        values,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curve_lookups_clamp_and_look_ahead() {
        let c = EnergyCurve::new(10, vec![10, 20, 90, 30]);
        assert_eq!(c.at(0), 10);
        assert_eq!(c.at(19), 20);
        assert_eq!(c.at(10_000), 30, "終わりより先は最後の値");
        assert_eq!(c.ahead(0, 20), 90);
        assert_eq!(
            c.peak_ahead(0, 25),
            (90, 80),
            "先の最大と、いまからの上がり"
        );
        assert_eq!(
            c.peak_ahead(35, 100),
            (30, 0),
            "もう下がっているなら上がりは 0"
        );
        assert_eq!(c.peak_ahead(25, 100), (90, 0), "いまが山なら上がりは 0");
        assert_eq!(EnergyCurve::new(0, vec![]).at(5), 0);
    }
}
