//! ヘッダーと表を読んで検査する（[`Sequencer::new`] の前半）。
//!
//! 版・flags・トラック数・時間の単位・マーカーと拍子・各表（音量エンベロープ・ビブラート・
//! デチューン・アルペジオ）・拡張ヘッダーを先頭から順に読み、トラックのバイト列の範囲を返す。
//! ここで表の中身まで確かめておくので、再生中に表を引く側（`tables`）は範囲外を気にせずに済む。
//! 表は使っていなくても全部書く（件数 0）。版が違うデータと、知らない必須の拡張ブロックは
//! 誤りにする（黙って違う速さ・違う音で鳴らさない）。

use super::*;

/// ヘッダーを読み、トラックのバイト列の範囲を `ranges` に書く。
/// 戻り値の2つ目は各表の位置。
pub(super) fn read_header(
    data: &[u8],
    ranges: &mut [(usize, usize)],
) -> Result<(Header, Tables), DecodeError> {
    let b0 = *data.first().ok_or(DecodeError::Truncated)?;
    let version = b0 >> 4;
    if version != VERSION {
        return Err(DecodeError::Version(version));
    }
    // flags の 4 ビットはすべて意味を持つので、知らないビットはない
    let flags = b0 & 0x0f;
    let synth = *data.get(1).ok_or(DecodeError::Truncated)?;
    let tracks = *data.get(2).ok_or(DecodeError::Truncated)?;
    if tracks == 0 || tracks as usize > MAX_TRACKS || tracks as usize > ranges.len() {
        return Err(DecodeError::Tracks(tracks));
    }
    let mut pos = 3;
    let unit = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    let length = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    let loop_at = if flags & FLAG_LOOP != 0 {
        Some(read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?)
    } else {
        None
    };
    if unit == 0 || loop_at.is_some_and(|l| l > length) {
        return Err(DecodeError::Header);
    }
    // マーカーと拍子の表
    let mut meter = (4u8, 4u8);
    let mut markers = 0u8;
    let mut markers_at = pos;
    if flags & FLAG_MARKERS != 0 {
        let num = *data.get(pos).ok_or(DecodeError::Truncated)?;
        let den = *data.get(pos + 1).ok_or(DecodeError::Truncated)?;
        pos += 2;
        if !(1..=32).contains(&num) || !matches!(den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(DecodeError::Header);
        }
        meter = (num, den);
        let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
        if count as usize > MAX_MARKERS {
            return Err(DecodeError::Header);
        }
        markers_at = pos;
        let mut last = 0u32;
        for _ in 0..count {
            let m = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
            if m < last || m > length {
                return Err(DecodeError::Header);
            }
            last = m;
        }
        markers = count as u8;
    }
    let mut tables = Tables {
        env: pos,
        vib: pos,
        det: pos,
        arp: pos,
        envelopes: 0,
        vibratos: 0,
        detunes: 0,
        arps: 0,
        wave: pos,
        waves: 0,
        duty: pos,
        duties: 0,
        synth_names: pos,
        synth_map: pos,
        synths: 0,
        fm: pos,
        fms: 0,
        pcm: [(pos, pos); MAX_SYNTHS],
        markers: markers_at,
    };
    // 音量エンベロープ表
    let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    if count as usize > MAX_ENVELOPES {
        return Err(DecodeError::Header);
    }
    tables.env = pos;
    for _ in 0..count {
        let e = read_envelope(data, &mut pos).ok_or(DecodeError::Truncated)?;
        if !e.is_valid() {
            return Err(DecodeError::Header);
        }
    }
    tables.envelopes = count as u8;
    // ビブラート表
    let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    if count as usize > MAX_VIBRATOS {
        return Err(DecodeError::Header);
    }
    tables.vib = pos;
    let end = pos
        .checked_add(count as usize * VIBRATO_ENTRY_LEN)
        .ok_or(DecodeError::Truncated)?;
    if end > data.len() {
        return Err(DecodeError::Truncated);
    }
    pos = end;
    tables.vibratos = count as u8;
    // デチューン表
    let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    if count as usize > MAX_DETUNES {
        return Err(DecodeError::Header);
    }
    tables.det = pos;
    for _ in 0..count {
        let d = read_detune(data, &mut pos).ok_or(DecodeError::Truncated)?;
        if !d.is_valid() {
            return Err(DecodeError::Header);
        }
    }
    tables.detunes = count as u8;
    // アルペジオ表（デチューン表と同じ形）
    let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
    if count as usize > MAX_ARPS {
        return Err(DecodeError::Header);
    }
    tables.arp = pos;
    for _ in 0..count {
        let d = read_detune(data, &mut pos).ok_or(DecodeError::Truncated)?;
        if !d.is_valid() {
            return Err(DecodeError::Header);
        }
    }
    tables.arps = count as u8;
    // 拡張ヘッダー：知らない必須のブロックは断り、それ以外は読み飛ばす
    let mut extensions = 0u8;
    if flags & FLAG_EXTENSIONS != 0 {
        let count = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)?;
        // 空の拡張ヘッダーは書かない約束（同じ曲のバイト列を 1 通りにする）
        if count == 0 || count as usize > MAX_EXTENSIONS {
            return Err(DecodeError::Header);
        }
        for _ in 0..count {
            let id = *data.get(pos).ok_or(DecodeError::Truncated)?;
            pos += 1;
            let len = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)? as usize;
            let end = pos.checked_add(len).ok_or(DecodeError::Truncated)?;
            if end > data.len() {
                return Err(DecodeError::Truncated);
            }
            if id == EXT_BLOCK_WAVES {
                // 波形表：個数（1〜255）と、波形ごとの WAVE_LEN バイト。ブロックは 1 つだけ
                if tables.waves != 0 {
                    return Err(DecodeError::Header);
                }
                let mut p = pos;
                let n = read_varint(&data[..end], &mut p).ok_or(DecodeError::Header)? as usize;
                if n == 0 || n > MAX_WAVES || p + n * WAVE_LEN != end {
                    return Err(DecodeError::Header);
                }
                tables.wave = p;
                tables.waves = n as u8;
            } else if id == EXT_BLOCK_DUTIES {
                // 音色エンベロープ表：個数（1〜255）と、音量エンベロープ表と同じ形の件。ブロックは 1 つだけ
                if tables.duties != 0 {
                    return Err(DecodeError::Header);
                }
                let mut p = pos;
                let n = read_varint(&data[..end], &mut p).ok_or(DecodeError::Header)? as usize;
                if n == 0 || n > MAX_DUTIES {
                    return Err(DecodeError::Header);
                }
                tables.duty = p;
                for _ in 0..n {
                    let e = read_envelope(&data[..end], &mut p).ok_or(DecodeError::Header)?;
                    if !e.is_valid() {
                        return Err(DecodeError::Header);
                    }
                }
                if p != end {
                    return Err(DecodeError::Header);
                }
                tables.duties = n as u8;
            } else if id == EXT_BLOCK_SYNTHS {
                // 音源の割り当て表：音源の数（1〜4）、音源ごとの名前、トラックごとの番号。ブロックは 1 つだけ
                if tables.synths != 0 {
                    return Err(DecodeError::Header);
                }
                let block = &data[..end];
                let mut p = pos;
                let n = read_varint(block, &mut p).ok_or(DecodeError::Header)? as usize;
                if n == 0 || n > MAX_SYNTHS {
                    return Err(DecodeError::Header);
                }
                tables.synth_names = p;
                for _ in 0..n {
                    let len = read_varint(block, &mut p).ok_or(DecodeError::Header)? as usize;
                    let name = p
                        .checked_add(len)
                        .and_then(|e| block.get(p..e))
                        .ok_or(DecodeError::Header)?;
                    if len == 0 || len > MAX_SYNTH_NAME || core::str::from_utf8(name).is_err() {
                        return Err(DecodeError::Header);
                    }
                    p += len;
                }
                let map = block.get(p..end).ok_or(DecodeError::Header)?;
                if map.len() != tracks as usize
                    || map
                        .iter()
                        .any(|&s| s != crate::rack::NO_SYNTH && s as usize >= n)
                {
                    return Err(DecodeError::Header);
                }
                tables.synth_map = p;
                tables.synths = n as u8;
            } else if id == EXT_BLOCK_FM_PATCHES {
                // FM 音色表：個数（1〜255）と、音色ごとの PATCH_LEN バイト。ブロックは 1 つだけ
                if tables.fms != 0 {
                    return Err(DecodeError::Header);
                }
                let mut p = pos;
                let n = read_varint(&data[..end], &mut p).ok_or(DecodeError::Header)? as usize;
                if n == 0 || n > MAX_FM_PATCHES || p + n * crate::PATCH_LEN != end {
                    return Err(DecodeError::Header);
                }
                tables.fm = p;
                tables.fms = n as u8;
            } else if id == EXT_BLOCK_PCM_BANK {
                // 録音の表：音源の番号と、録音の表のバイト列。同じ音源の表は 1 つだけ
                let synth = usize::from(*data.get(pos).ok_or(DecodeError::Header)?);
                let (a, b) = (pos + 1, end);
                // 割り当て表（番号が小さいので先に読んである）がなければ音源は 0 だけ
                if synth >= usize::from(tables.synths.max(1))
                    || tables.pcm[synth].0 != tables.pcm[synth].1
                    || b - a > MAX_PCM_BANK
                    || b.saturating_sub(a) < 3
                {
                    return Err(DecodeError::Header);
                }
                #[cfg(feature = "pcm")]
                if crate::synth::pcm::Bank::parse(&data[a..b]).is_none() {
                    return Err(DecodeError::Header);
                }
                tables.pcm[synth] = (a, b);
            } else if id & EXT_BLOCK_REQUIRED != 0 {
                // 知らない必須のブロックは断る
                return Err(DecodeError::Header);
            }
            pos = end;
        }
        extensions = count as u8;
    }
    for r in ranges.iter_mut().take(tracks as usize) {
        let len = read_varint(data, &mut pos).ok_or(DecodeError::Truncated)? as usize;
        let end = pos.checked_add(len).ok_or(DecodeError::Truncated)?;
        if end > data.len() {
            return Err(DecodeError::Truncated);
        }
        *r = (pos, end);
        pos = end;
    }
    Ok((
        Header {
            synth,
            tracks,
            unit,
            length,
            loop_at,
            version,
            ppq: PPQ,
            envelopes: tables.envelopes,
            vibratos: tables.vibratos,
            detunes: tables.detunes,
            arps: tables.arps,
            waves: tables.waves,
            duties: tables.duties,
            extensions,
            synths: tables.synths,
            fm_patches: tables.fms,
            pcm_bank: tables.pcm.iter().map(|(a, b)| (b - a) as u32).sum(),
            frame_hz: if flags & FLAG_FRAME_50 != 0 { 50 } else { 60 },
            markers,
            meter,
        },
        tables,
    ))
}
