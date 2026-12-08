//! 音量エンベロープ・ビブラート・デチューン・アルペジオの表を引く。
//!
//! 表はバイト列の中にそのまま置き、ヒープに写さない（マイコンでも動かすため）。可変長の表
//! （エンベロープ・デチューン・アルペジオ）は先頭から数えて `index` 番目を探す。表の数は 255 までで
//! 音を鳴らすときだけ引くので、索引を持たない作りにしている。表は `header` で検査済みとして読む。

use super::*;

/// 表の 1 件の「ループする段」「離したときに移る段」の番号を読む。バイト列では 0 が「なし」、
/// それ以外は段の番号 + 1（エンベロープ・デチューン・アルペジオの表で同じ書き方）。`u16` に
/// 収まらなければ壊れた表として `None`。
fn step_index(v: u32) -> Option<Option<u16>> {
    match v {
        0 => Some(None),
        v => u16::try_from(v - 1).ok().map(Some),
    }
}

/// デチューン表の1件を読む。`pos` は次の件へ進む。
pub(super) fn read_detune<'a>(data: &'a [u8], pos: &mut usize) -> Option<Detune<'a>> {
    let n = read_varint(data, pos)? as usize;
    let l = read_varint(data, pos)?;
    let r = read_varint(data, pos)?;
    let end = pos.checked_add(n.checked_mul(PACKED_STEP_LEN)?)?;
    let steps = data.get(*pos..end)?;
    *pos = end;
    Some(Detune {
        steps: DetuneSteps::Packed(steps),
        loop_at: step_index(l)?,
        release_at: step_index(r)?,
    })
}

/// デチューン表（`start` から）の `index` 番目。表は [`Sequencer::new`] で検査済み。
pub(super) fn detune_at(data: &[u8], start: usize, index: u8) -> Option<Detune<'_>> {
    let mut pos = start;
    let mut found = None;
    for _ in 0..=index {
        found = read_detune(data, &mut pos);
        found?;
    }
    found
}

/// ビブラート表（`start` から）の `index` 番目。
pub(super) fn vibrato_at(data: &[u8], start: usize, index: u8) -> Option<Vibrato> {
    let at = start.checked_add(index as usize * VIBRATO_ENTRY_LEN)?;
    match data.get(at..at.checked_add(VIBRATO_ENTRY_LEN)?)? {
        &[delay, speed, depth] => Some(Vibrato {
            delay,
            speed,
            depth,
        }),
        _ => None,
    }
}

/// 音量エンベロープ・ビブラート・デチューンの表を引く。
#[derive(Clone, Copy)]
pub(super) struct Lookup<'a> {
    pub(super) data: &'a [u8],
    pub(super) tables: Tables,
    /// 再生中の移調（半音）。音を鳴らすときだけ使う。
    pub(super) transpose: i8,
}

impl<'a> Lookup<'a> {
    pub(super) fn env(&self, i: Option<u8>) -> Option<Envelope<'a>> {
        i.and_then(|i| envelope_at(self.data, self.tables.env, i))
    }
    pub(super) fn vib(&self, i: Option<u8>) -> Option<Vibrato> {
        i.and_then(|i| vibrato_at(self.data, self.tables.vib, i))
    }
    pub(super) fn det(&self, i: Option<u8>) -> Option<Detune<'a>> {
        i.and_then(|i| detune_at(self.data, self.tables.det, i))
    }
    /// トラックが今鳴らしている音の音程エフェクト（選んでいる表の番号から引く）。
    pub(super) fn pitch_fx(&self, c: &Cursor) -> PitchFx<'a> {
        PitchFx {
            vib: self.vib(c.vib_current),
            detune: self.det(c.detune_current),
            arp: self.arp(c.arp_current),
        }
    }
    /// 波形表の `i` 番目（符号つき 8 ビット、`WAVE_LEN` 個）。表は [`Sequencer::new`] で検査済み。
    pub(super) fn wave(&self, i: u8) -> Option<[i8; WAVE_LEN]> {
        if i >= self.tables.waves {
            return None;
        }
        let at = self.tables.wave + i as usize * WAVE_LEN;
        let bytes = self.data.get(at..at + WAVE_LEN)?;
        let mut w = [0i8; WAVE_LEN];
        for (d, s) in w.iter_mut().zip(bytes) {
            *d = *s as i8;
        }
        Some(w)
    }
    /// FM 音色表の `i` 番目（[`crate::PATCH_LEN`] バイト。曲のバイト列の中を指す）。表は [`Sequencer::new`] で検査済み。
    pub(super) fn patch(&self, i: u8) -> Option<&'a [u8]> {
        if i >= self.tables.fms {
            return None;
        }
        let at = self.tables.fm + i as usize * crate::PATCH_LEN;
        self.data.get(at..at + crate::PATCH_LEN)
    }
    /// 音色エンベロープ表（`@duty`）の `i` 番目。形は音量エンベロープと同じ。
    pub(super) fn duty(&self, i: Option<u8>) -> Option<Envelope<'a>> {
        i.filter(|&i| i < self.tables.duties)
            .and_then(|i| envelope_at(self.data, self.tables.duty, i))
    }
    /// アルペジオの表は、デチューンの表と同じ形（段はセント = 半音 × 100）。
    pub(super) fn arp(&self, i: Option<u8>) -> Option<Detune<'a>> {
        i.and_then(|i| detune_at(self.data, self.tables.arp, i))
    }
}

/// エンベロープ表の1件を読む。`pos` は次の件へ進む。
pub(super) fn read_envelope<'a>(data: &'a [u8], pos: &mut usize) -> Option<Envelope<'a>> {
    let n = read_varint(data, pos)? as usize;
    let l = read_varint(data, pos)?;
    let r = read_varint(data, pos)?;
    let end = pos.checked_add(n)?;
    let steps = data.get(*pos..end)?;
    *pos = end;
    Some(Envelope {
        steps,
        loop_at: step_index(l)?,
        release_at: step_index(r)?,
    })
}

/// エンベロープ表（`start` から）の `index` 番目。表は [`Sequencer::new`] で検査済み。
pub(super) fn envelope_at(data: &[u8], start: usize, index: u8) -> Option<Envelope<'_>> {
    let mut pos = start;
    let mut found = None;
    for _ in 0..=index {
        found = read_envelope(data, &mut pos);
        found?;
    }
    found
}
