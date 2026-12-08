//! `#sample` などで読み込む WAV ファイルの読み取り（録音を使う音源 `va`・`pcm` が共有する）。
//!
//! 何のためにあるか：WAV を読む処理と、読めないときの診断（E0604）の文を 1 か所にまとめ、音源ごとに
//! 同じ規則（対応する形式・長さの上限・ステレオのまとめ方）で読むため。
//!
//! 約束：対応するのは整数 PCM の 8・16・24・32 ビットと浮動小数点の 32 ビット。ステレオ以上は左右を
//! 平均してモノラルにする。長さは既定で [`MAX_SECS`] 秒まで。

/// 読み込める録音の長さの上限（秒）。
pub(crate) const MAX_SECS: u32 = 10;

/// WAV を読めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WavError {
    /// WAV（RIFF / WAVE）ではない、または壊れている。
    NotWav,
    /// 対応していない形式。
    Unsupported { format: u16, bits: u16 },
    /// チャンネル数が 0。
    NoChannels,
    /// 音が入っていない。
    Empty,
    /// 長すぎる。
    TooLong,
    /// サンプルレートが 0。
    BadRate,
}

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// WAV の `smpl` チャンクの最初のループ（始まりと終わり。終わりは含まない、フレームの位置）。
/// チャンクがない・ループがない・形が違うなら `None`。音を作るソフトが書き込むループ点を使うため。
pub(crate) fn smpl_loop(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return None;
    }
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32le(b, i + 4)? as usize;
        let body = b.get(i + 8..(i + 8).saturating_add(size).min(b.len()))?;
        if id == b"smpl" {
            // 36 バイトの頭の 28 バイト目がループの数、その後ろに 24 バイトずつ
            // （識別子・種類・始まり・終わり（含む）・小数・回数）
            if u32le(body, 28)? == 0 {
                return None;
            }
            let start = u32le(body, 36 + 8)?;
            let end = u32le(body, 36 + 12)?.checked_add(1)?;
            return (end > start).then_some((start, end));
        }
        i = i + 8 + size + (size & 1);
    }
    None
}

/// `#sample` で読み込んだ録音が WAV として読めるかを調べる（読めなければ診断 E0604 の文）。
pub(crate) fn check(path: &str, bytes: &[u8]) -> Result<(), crate::compiler::diagnostic::Message> {
    decode(bytes, None)
        .map(|_| ())
        .map_err(|e| message(e, path))
}

/// WAV として読めない理由の診断の文（E0604）。
pub(crate) fn message(e: WavError, path: &str) -> crate::compiler::diagnostic::Message {
    use crate::msg;
    match e {
        WavError::NotWav => msg!("E0604-not-wav", path = path),
        WavError::Unsupported { format, bits } => {
            msg!(
                "E0604-unsupported",
                path = path,
                format = format,
                bits = bits
            )
        }
        WavError::NoChannels => msg!("E0604-no-channels", path = path),
        WavError::Empty => msg!("E0604-empty", path = path),
        WavError::TooLong => msg!("E0604-too-long", path = path, max = MAX_SECS),
        WavError::BadRate => msg!("E0604-bad-rate", path = path),
    }
}

/// WAV を読んでモノラルの音とサンプルレートにする。`max_frames` を渡すと、長さの上限を秒ではなく
/// サンプル数で決める（ウェーブテーブルの取り込みは、サンプルレートによらず点の数で決まるため）。
pub(crate) fn decode(b: &[u8], max_frames: Option<usize>) -> Result<(Vec<f32>, u32), WavError> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(WavError::NotWav);
    }
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32le(b, i + 4).ok_or(WavError::NotWav)? as usize;
        let body = b.get(i + 8..(i + 8).saturating_add(size).min(b.len()));
        let body = body.ok_or(WavError::NotWav)?;
        match id {
            b"fmt " => {
                let mut format = u16le(body, 0).ok_or(WavError::NotWav)?;
                let channels = u16le(body, 2).ok_or(WavError::NotWav)?;
                let rate = u32le(body, 4).ok_or(WavError::NotWav)?;
                let bits = u16le(body, 14).ok_or(WavError::NotWav)?;
                if format == 0xFFFE {
                    // WAVE_FORMAT_EXTENSIBLE：サブフォーマットの GUID の先頭 2 バイトが形式
                    format = u16le(body, 24).ok_or(WavError::NotWav)?;
                }
                fmt = Some((format, channels, rate, bits));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        // チャンクは 2 バイト境界にそろう
        i = i + 8 + size + (size & 1);
    }
    let (format, channels, rate, bits) = fmt.ok_or(WavError::NotWav)?;
    let data = data.ok_or(WavError::NotWav)?;
    if channels == 0 {
        return Err(WavError::NoChannels);
    }
    if rate == 0 {
        return Err(WavError::BadRate);
    }
    let read: fn(&[u8]) -> f32 = match (format, bits) {
        (1, 8) => |s| (s[0] as f32 - 128.0) / 128.0,
        (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
        (1, 24) => |s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0,
        (1, 32) => |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
        (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        _ => return Err(WavError::Unsupported { format, bits }),
    };
    let width = bits as usize / 8;
    let frame = width * channels as usize;
    let limit = max_frames.unwrap_or(rate as usize * MAX_SECS as usize);
    if data.len() / frame > limit {
        return Err(WavError::TooLong);
    }
    let out: Vec<f32> = data
        .chunks_exact(frame)
        .map(|f| {
            let sum: f32 = f.chunks_exact(width).map(read).sum();
            sum / channels as f32
        })
        .collect();
    if out.is_empty() {
        return Err(WavError::Empty);
    }
    Ok((out, rate))
}
