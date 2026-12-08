//! トラックごとの発音の状態（[`TrackActivity`]）。トラック別のメーターや、鍵盤の光り方に使う。
//!
//! なぜ必要か：`Player` は音源 1 つに全トラックを混ぜて出すので、混ざった後の音からトラックごとの
//! 大きさは取れない。代わりに、`Player` が音源へ渡したイベント（音の高さ・音量・エンベロープ）から、
//! 「いま鳴らしている音」を読む。**音そのものを測った値ではない**：音源の中のフィルターや
//! エフェクトは含まず、ミュート（とソロ）のトラックは鳴っていない扱いになる。
//!
//! 読み取りは確保も待ちもしない（`Player` の描画と同じスレッドから呼ぶ。別のスレッドから見るには
//! ミキサーの `MixerHandle::track_activity` を使う）。

use super::*;

/// トラック 1 つの、いまの発音の状態。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct TrackActivity {
    /// 音を鳴らしている（離していない、または余韻の途中）。ミュートされていれば `false`。
    pub sounding: bool,
    /// 最後に鳴らした音の高さ（MIDI のノート番号。再生中の移調を含む）。和音は先頭の音。
    pub key: u8,
    /// いまの音量（0〜15）。音量（`v`）とエンベロープを掛けた値。鳴っていなければ 0。
    pub volume: u8,
    /// 音を鳴らした回数（音・和音のたびに 1 増える。巻き戻しやループでは戻らない）。
    /// 前に読んだ値との差で、読んでいない間に鳴った音の数がわかる（短い音の取りこぼしを防ぐ）。
    pub note_ons: u32,
    /// 最後に鳴らした音・和音の音の数（単音は 1、まだ鳴らしていなければ 0）。
    pub chord_len: u8,
    /// 最後に鳴らした音・和音の構成音の音名（ピッチクラス）の集合。ビット `n`（0〜11、0 = C）が立っていれば
    /// その音名を含む。移調を含む。和音の色や、跳躍・和音の厚みの表示に使う（全部の音の高さは持たない）。
    pub chord_pcs: u16,
    /// 音を離した回数（音を止めるたびに 1 増える。巻き戻しやループでは戻らない）。`note_ons` と同じく
    /// 前に読んだ値との差で、読んでいない間に終わった短い音を数えられる（音の長さの表示に使う）。
    pub note_offs: u32,
}

impl Player {
    /// トラックの数。
    pub fn track_count(&self) -> usize {
        self.env.len()
    }

    /// トラック `track` のいまの発音の状態。範囲の外なら鳴っていない状態を返す。
    pub fn track_activity(&self, track: usize) -> TrackActivity {
        let Some(env) = self.env.get(track) else {
            return TrackActivity::default();
        };
        let audible = track < 32 && self.audible_mask() & (1 << track) != 0;
        let sounding = audible && (env.is_held() || env.is_releasing());
        TrackActivity {
            sounding,
            key: self.track_key[track],
            volume: if sounding { env.volume() } else { 0 },
            note_ons: self.track_ons[track],
            chord_len: self.track_chord_len[track],
            chord_pcs: self.track_chord_pcs[track],
            note_offs: self.track_offs[track],
        }
    }

    /// 音を鳴らしたことを記録する（`process_events` から）。`keys` は鳴らした音（移調後。和音は全部）。
    pub(super) fn record_note_on(&mut self, track: usize, keys: &[u8]) {
        let Some(&first) = keys.first() else {
            return;
        };
        if let (Some(k), Some(n)) = (self.track_key.get_mut(track), self.track_ons.get_mut(track)) {
            *k = first;
            *n = n.wrapping_add(1);
            self.track_chord_len[track] = keys.len().min(u8::MAX as usize) as u8;
            self.track_chord_pcs[track] = keys.iter().fold(0u16, |m, &k| m | 1 << (k % 12));
        }
    }

    /// 音を離したことを記録する（`process_events` から）。
    pub(super) fn record_note_off(&mut self, track: usize) {
        if let Some(n) = self.track_offs.get_mut(track) {
            *n = n.wrapping_add(1);
        }
    }
}
