//! 参照音（WAV）を読んで測る（`tone --ref` と MCP の `measure_tone` の `reference`）。
//!
//! **何のためか**：作者が求める音は、実在の音（参考の曲や紹介の音の切り出し）で示されることが多い。
//! 参照音を音色と同じ物差し（`pikopiko::report::tone`）で測れば、聴けない利用者（生成AI）が
//! 「どの帯域が何 dB 足りないか」を `pikopiko::report::tone::compare` で確かめて直せる。
//!
//! 約束：
//!
//! - 形式は WAV だけ（PCM 16・24 bit、浮動小数点 32 bit。`WAVE_FORMAT_EXTENSIBLE` の中身が同じものも）。
//!   MP3 などはデコーダの依存が要るので読まない（手元で WAV に変換できる）。読み込みは外部の
//!   クレートを使わない。
//! - モノラルは左右に同じ音を置く。3 チャンネル以上は最初の 2 つ（左右）だけを使う。
//! - レートは変換しない（測る側がレートを受け取るので、44.1kHz の参照と 48kHz の試聴も比べられる）。
//! - 切り出し（[`Cut`]）：始め・終わり・音を離した位置（秒、ファイルの頭から）と基音の音名。
//!   長さの目安は 5 秒以下の 1 音。
//! - 誤りは [`ReferenceError`] で返し、文は使う側（CLI・MCP）の文言で出す。

use pikopiko::report::tone::{measure, ToneMetrics};

/// WAV として読めなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WavError {
    /// RIFF / WAVE の形でない（頭の印がない、`fmt `・`data` の塊がない）。
    NotWav,
    /// 読まない符号化（`format` は WAV の形式の番号、`bits` は 1 サンプルのビット数）。
    Unsupported { format: u16, bits: u16 },
    /// 塊の長さがファイルの終わりを越えている（途中で切れたファイル）。
    Truncated,
}

/// 参照音を測れなかった理由。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ReferenceError {
    /// WAV として読めなかった。
    Wav(WavError),
    /// 基音の音名が読めない（`c5`・`f+4`・`b-3` の形）。
    BadNote(String),
    /// 切り出しの範囲が空か、ファイルの外（始め・終わり・離す位置、秒）。
    BadRange,
}

impl ReferenceError {
    /// 文のキーの後ろの部分と、文に入れる値。キーは呼ぶ側が実行ファイルごとの前置き（`cli-err-ref-`）を付ける。
    ///
    /// 種類ごとの文の決め方をここ（型を定めるクレート）に置くのは、種類を足したときにこの `match` が
    /// コンパイルで知らせるようにするため（実行ファイルは別のクレートなので、`#[non_exhaustive]` の型を
    /// `match` すると `_` の腕が要り、知らせが来ない）。全部の種類に文があることは `error_keys` のテストが見張る。
    /// ファイルのパス（`path`）は呼ぶ側が足す。
    pub fn parts(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            ReferenceError::Wav(WavError::NotWav) => ("not-wav", vec![]),
            ReferenceError::Wav(WavError::Truncated) => ("truncated", vec![]),
            ReferenceError::Wav(WavError::Unsupported { format, bits }) => (
                "unsupported",
                vec![("format", format.to_string()), ("bits", bits.to_string())],
            ),
            ReferenceError::BadNote(n) => ("note", vec![("note", n.clone())]),
            ReferenceError::BadRange => ("range", vec![]),
        }
    }
}

/// 参照音の切り出し方。秒はファイルの頭から数える。
#[derive(Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct Cut {
    /// 始め（秒）。省けばファイルの頭。
    pub from: Option<f64>,
    /// 終わり（秒）。省けばファイルの終わり。
    pub to: Option<f64>,
    /// 音を離した位置（秒）。ここから後を余韻として測る。省けば切り出しの終わり。
    pub release: Option<f64>,
    /// 基音の音名（`c5` など。o5 の c = 523.25Hz）。省けば倍音（`harm`）を測らない。
    pub note: Option<String>,
}

pikopiko::runtime::with_setters!(impl Cut {
    with_from => from: Option<f64>,
    with_to => to: Option<f64>,
    with_release => release: Option<f64>,
    with_note => note: Option<String>,
});

/// 音名（`c5`・`f+4`・`f#4`・`b-3`）を周波数（Hz）にする。オクターブの数え方は MML の `o` と同じ
/// （`a4` = 440Hz、`c4` = 261.63Hz）。読めなければ `None`。
pub fn note_hz(name: &str) -> Option<f64> {
    let s = name.trim().to_ascii_lowercase();
    let mut chars = s.chars();
    let base = match chars.next()? {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest: String = chars.collect();
    let (shift, oct) = match rest.chars().next()? {
        '+' | '#' => (1, &rest[1..]),
        '-' => (-1, &rest[1..]),
        _ => (0, rest.as_str()),
    };
    let oct: i32 = oct.parse().ok().filter(|o| (-1..=10).contains(o))?;
    let midi = 12 * (oct + 1) + base + shift;
    Some(440.0 * 2f64.powf(f64::from(midi - 69) / 12.0))
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// WAV のバイト列を、左右の `f32`（±1）とサンプルレートにする。
pub fn read_wav(bytes: &[u8]) -> Result<(Vec<[f32; 2]>, u32), WavError> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(WavError::NotWav);
    }
    let mut fmt: Option<(u16, u16, u32, u16)> = None; // 形式・チャンネル数・レート・ビット数
    let mut data: Option<&[u8]> = None;
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32_at(bytes, pos + 4).ok_or(WavError::Truncated)? as usize;
        let body = pos + 8;
        let end = body.checked_add(len).ok_or(WavError::Truncated)?;
        if end > bytes.len() {
            // data の塊だけは、長さの書き損じ（書き出し途中のファイル）でも有るところまで読む
            if id == b"data" {
                data = Some(&bytes[body..]);
                break;
            }
            return Err(WavError::Truncated);
        }
        match id {
            b"fmt " => {
                let b = &bytes[body..end];
                let mut format = u16_at(b, 0).ok_or(WavError::Truncated)?;
                let channels = u16_at(b, 2).ok_or(WavError::Truncated)?;
                let rate = u32_at(b, 4).ok_or(WavError::Truncated)?;
                let bits = u16_at(b, 14).ok_or(WavError::Truncated)?;
                // WAVE_FORMAT_EXTENSIBLE：中身の形式は SubFormat の頭の 2 バイト
                if format == 0xFFFE {
                    format = u16_at(b, 24).ok_or(WavError::Truncated)?;
                }
                fmt = Some((format, channels, rate, bits));
            }
            b"data" => data = Some(&bytes[body..end]),
            _ => {}
        }
        // 塊は偶数の長さにそろえて並ぶ
        pos = end + (len & 1);
    }
    let ((format, channels, rate, bits), data) = match (fmt, data) {
        (Some(f), Some(d)) => (f, d),
        _ => return Err(WavError::NotWav),
    };
    if channels == 0 || rate == 0 {
        return Err(WavError::NotWav);
    }
    let width = match (format, bits) {
        (1, 16) => 2,
        (1, 24) => 3,
        (3, 32) => 4,
        _ => return Err(WavError::Unsupported { format, bits }),
    };
    let sample = |b: &[u8]| -> f32 {
        match (format, width) {
            (1, 2) => f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0,
            (1, 3) => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
            _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        }
    };
    let frame = width * usize::from(channels);
    let out = data
        .chunks_exact(frame)
        .map(|f| {
            let l = sample(&f[..width]);
            let r = if channels > 1 {
                sample(&f[width..2 * width])
            } else {
                l
            };
            [l, r]
        })
        .collect();
    Ok((out, rate))
}

/// 参照音（WAV のバイト列）を切り出して測る。測り方は音色の試聴と同じ（`measure`）。
pub fn measure_reference(bytes: &[u8], cut: &Cut) -> Result<ToneMetrics, ReferenceError> {
    let (samples, rate) = read_wav(bytes).map_err(ReferenceError::Wav)?;
    let f0 = match &cut.note {
        Some(n) => Some(note_hz(n).ok_or_else(|| ReferenceError::BadNote(n.clone()))?),
        None => None,
    };
    let at = |secs: f64| -> Option<usize> {
        (secs.is_finite() && secs >= 0.0).then(|| (secs * f64::from(rate)).round() as usize)
    };
    let from = match cut.from {
        Some(s) => at(s).ok_or(ReferenceError::BadRange)?,
        None => 0,
    };
    let to = match cut.to {
        Some(s) => at(s).ok_or(ReferenceError::BadRange)?.min(samples.len()),
        None => samples.len(),
    };
    if from >= to {
        return Err(ReferenceError::BadRange);
    }
    let release = match cut.release {
        Some(s) => {
            let r = at(s).ok_or(ReferenceError::BadRange)?;
            if r < from || r > to {
                return Err(ReferenceError::BadRange);
            }
            r - from
        }
        None => to - from,
    };
    Ok(measure(&samples[from..to], rate, release, f0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 試験用の WAV（形式・ビット数・チャンネル数を選ぶ）。
    fn wav(format: u16, bits: u16, channels: u16, frames: &[[f32; 2]]) -> Vec<u8> {
        let mut data = Vec::new();
        for f in frames {
            for &x in f.iter().take(usize::from(channels)) {
                match bits {
                    16 => data.extend_from_slice(&((x * 32767.0) as i16).to_le_bytes()),
                    24 => data.extend_from_slice(&((x * 8_388_607.0) as i32).to_le_bytes()[..3]),
                    _ => data.extend_from_slice(&x.to_le_bytes()),
                }
            }
        }
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&format.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&48_000u32.to_le_bytes());
        let align = channels * bits / 8;
        b.extend_from_slice(&(48_000 * u32::from(align)).to_le_bytes());
        b.extend_from_slice(&align.to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        b
    }

    fn sine() -> Vec<[f32; 2]> {
        (0..48_000)
            .map(|i| {
                let x = 0.5 * (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin();
                [x, x * 0.5]
            })
            .collect()
    }

    #[test]
    fn reads_16_24_and_float() {
        let s = sine();
        for (format, bits) in [(1, 16), (1, 24), (3, 32)] {
            let (got, rate) = read_wav(&wav(format, bits, 2, &s)).unwrap();
            assert_eq!((got.len(), rate), (s.len(), 48_000));
            let err = got
                .iter()
                .zip(&s)
                .map(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()))
                .fold(0.0, f32::max);
            assert!(err < 1e-3, "{bits}: {err}");
        }
    }

    #[test]
    fn mono_is_copied_to_both_sides() {
        let (got, _) = read_wav(&wav(1, 16, 1, &sine())).unwrap();
        assert!(got.iter().all(|f| f[0] == f[1]));
    }

    #[test]
    fn broken_files_are_errors() {
        assert_eq!(read_wav(b"nope"), Err(WavError::NotWav));
        let mut b = wav(1, 8, 2, &sine());
        assert_eq!(
            read_wav(&b),
            Err(WavError::Unsupported { format: 1, bits: 8 })
        );
        // fmt の塊が切れている
        b.truncate(20);
        assert_eq!(read_wav(&b), Err(WavError::Truncated));
    }

    #[test]
    fn notes_and_cuts() {
        assert!((note_hz("a4").unwrap() - 440.0).abs() < 1e-9);
        assert!((note_hz("c4").unwrap() - 261.626).abs() < 0.01);
        assert_eq!(note_hz("f+4"), note_hz("f#4"));
        assert!(note_hz("h4").is_none() && note_hz("c").is_none());
        let bytes = wav(1, 16, 2, &sine());
        let whole = measure_reference(&bytes, &Cut::default()).unwrap();
        assert!(whole.harm.is_none());
        let cut = Cut {
            from: Some(0.1),
            to: Some(0.9),
            release: Some(0.8),
            note: Some("a4".into()),
        };
        let m = measure_reference(&bytes, &cut).unwrap();
        assert!((m.harm.unwrap() - 1.0).abs() < 0.1, "{:?}", m.harm);
        let bad = Cut {
            from: Some(0.9),
            to: Some(0.1),
            ..Cut::default()
        };
        assert_eq!(
            measure_reference(&bytes, &bad),
            Err(ReferenceError::BadRange)
        );
        let bad_note = Cut {
            note: Some("x9".into()),
            ..Cut::default()
        };
        assert!(matches!(
            measure_reference(&bytes, &bad_note),
            Err(ReferenceError::BadNote(_))
        ));
    }
}
