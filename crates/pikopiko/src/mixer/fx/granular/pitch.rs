//! 粒の高さ：コードの音（`%gr_chord`・`%gr_strum`）、和音の音ごと（`%gr_voices`）、音階への丸め（`%gr_quant`）。

use super::*;

/// `%gr_chord` の値ごとの、コードの音（根音からの半音、1 オクターブの中）。0 はコードモードなし。
/// 1 = オクターブだけ、2 = 5 度、3 = メジャー、4 = マイナー、5 = sus4、6 = メジャー 7th、
/// 7 = マイナー 7th、8 = セブンス、9 = add9（9 度を 1 オクターブの中の 2 として持つ）、
/// 10 = マイナー 9th、11 = 5 度の積み重ね（0・7・2・9。オクターブを重ねると 5 度ずつ上がる響き）。
pub(super) const CHORDS: [&[u8]; 12] = [
    &[0],
    &[0],
    &[0, 7],
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 5, 7],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 4, 7, 10],
    &[0, 2, 4, 7],
    &[0, 2, 3, 7, 10],
    &[0, 2, 7, 9],
];
/// コードモードで選べる音の数の上限（4 オクターブ × 5 音 + 一番上の根音）。
pub(super) const MAX_CHORD_NOTES: usize = 21;

/// `%gr_strum` の値（コードの音の選び方）。
pub(super) mod strum {
    /// 粒ごとにランダム（和音の雲）。
    pub const RANDOM: u32 = 0;
    /// 低い音から順に（上がるアルペジオ）。
    pub const UP: u32 = 1;
    /// 高い音から順に。
    pub const DOWN: u32 = 2;
    /// 上がって下がる。
    pub const UP_DOWN: u32 = 3;
}

/// `gr_quant` の値ごとの音階（主音からの半音、1 オクターブの中）。0 は丸めない。
pub(super) const SCALES: [&[u8]; 5] = [
    &[],
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 4, 7, 9],
];

/// 主音からの高さ `semis`（半音、端数あり）を、`gr_quant` の音階のいちばん近い音へ丸める
/// （`quant` が 0 か範囲外ならそのまま）。
pub(super) fn quantize(semis: f32, quant: u32) -> f32 {
    let Some(scale) = SCALES.get(quant as usize).filter(|s| !s.is_empty()) else {
        return semis;
    };
    let oct = (semis / 12.0).floor();
    let r = semis - oct * 12.0;
    let near = scale
        .iter()
        .map(|&d| f32::from(d))
        .chain([12.0])
        .min_by(|a, b| (a - r).abs().total_cmp(&(b - r).abs()))
        .unwrap_or(0.0);
    oct * 12.0 + near
}

impl GranularFx {
    /// 次の粒で選ぶ和音の音の位置（`n` 個のうち）。`strum` の並び方に従う。
    pub(super) fn pick_index(&mut self, n: usize, strum_mode: u32) -> usize {
        let i = match strum_mode {
            strum::UP => self.strum_step % n,
            strum::DOWN => n - 1 - self.strum_step % n,
            strum::UP_DOWN if n > 1 => {
                let k = self.strum_step % (2 * n - 2);
                if k < n {
                    k
                } else {
                    2 * n - 2 - k
                }
            }
            strum::UP_DOWN => 0,
            // `strum::RANDOM`（範囲外の値もランダムとして扱う）
            _ => (self.unit() * n as f32) as usize % n,
        };
        self.strum_step = self.strum_step.wrapping_add(1);
        i
    }

    /// `gr_voices` のとき、鳴っている和音の音から次の粒の高さ（Hz）を選ぶ（低い順に並べて `gr_strum` で選ぶ）。
    pub(super) fn voice_hz(&mut self, s: &Shape) -> Option<f32> {
        if !s.voices || s.chord_n < 2 {
            return None;
        }
        let mut hz = s.chord_hz;
        hz[..s.chord_n].sort_by(f32::total_cmp);
        let i = self.pick_index(s.chord_n, s.strum);
        Some(hz[i])
    }

    /// コードモードで、次の粒の高さ（根音からの半音）を選ぶ。音域 `crange` 半音の中のコードの音を
    /// 低い順に並べ、`strum` に従ってランダム・順番に選ぶ。
    pub(super) fn chord_semis(&mut self, s: &Shape) -> f32 {
        let tones = CHORDS[(s.chord as usize).min(CHORDS.len() - 1)];
        let mut notes = [0u8; MAX_CHORD_NOTES];
        let mut n = 0;
        'oct: for oct in 0..=4u8 {
            for &t in tones {
                let semi = oct * 12 + t;
                if u32::from(semi) > s.crange || n == MAX_CHORD_NOTES {
                    break 'oct;
                }
                notes[n] = semi;
                n += 1;
            }
        }
        let i = self.pick_index(n, s.strum);
        f32::from(notes[i])
    }
}
