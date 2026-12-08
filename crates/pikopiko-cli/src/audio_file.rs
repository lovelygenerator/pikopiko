//! 試聴の音を書き出すファイルの形式（WAV・MP3）。
//!
//! **何のためか**：音色を測る `tone`（`-o`）と MCP の `measure_tone` は、測るために鳴らした音を
//! 人が聴いて確かめる用のファイルにする。WAV は外部のクレートなしで書けるが、スマホの再生アプリ
//! などで読めないことがあり、MP3 にすると聴ける。そこで MP3 も選べるようにする。
//!
//! 約束：
//!
//! - WAV は本体の `pikopiko::export::wav::encode_pcm16`（16bit PCM ステレオ）と同じバイト列。
//! - MP3 は `mp3` 機能（既定で入る）の `audio2mp3-core`（Rust だけで書かれたエンコーダ。C の
//!   ライブラリを組み立てない）で、ステレオの固定ビットレート [`MP3_KBPS`]。先頭に長さと
//!   エンコーダの遅れを書いた Info フレーム（Xing と LAME の拡張）を置き、対応する再生側では
//!   前後の無音を足さずに鳴る。サンプルレートは MPEG-1 の 32000・44100・48000 Hz だけ
//!   （試聴は 44100 Hz で鳴らす）。
//! - 曲の書き出し（`render`・`render_mml`）は WAV のまま。ここは聴いて確かめる用の短い音だけの口。
//! - 誤りの文は使う側（CLI・MCP）の文言で出す（外のライブラリの文はそのまま出さない）。

/// MP3 のビットレート（kbps）。試聴の数秒の音なので、聴き比べで差が出にくい高めの値にする。
pub const MP3_KBPS: u16 = 192;

/// 書き出す音のファイルの形式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AudioFormat {
    /// 16bit PCM ステレオの WAV。
    Wav,
    /// ステレオ・固定ビットレートの MP3（`mp3` 機能）。
    Mp3,
}

/// 音をファイルの形にできなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EncodeError {
    /// `mp3` 機能を外して組み立てたので MP3 を書けない。
    Mp3Unavailable,
    /// MP3 のエンコーダが受け付けなかった（MPEG-1 にないサンプルレートなど）。
    Mp3Failed,
}

impl EncodeError {
    /// 文のキーの後ろの部分（文に入れる値は呼ぶ側の `path` だけ）。キーは呼ぶ側が実行ファイルごとの前置き（`cli-err-`）を付ける。
    ///
    /// 種類ごとの文の決め方をここ（型を定めるクレート）に置くのは、種類を足したときにこの `match` が
    /// コンパイルで知らせるようにするため（実行ファイルは別のクレートなので、`#[non_exhaustive]` の型を
    /// `match` すると `_` の腕が要り、知らせが来ない）。全部の種類に文があることは `error_keys` のテストが見張る。
    pub fn key(&self) -> &'static str {
        match self {
            EncodeError::Mp3Unavailable => "mp3-unavailable",
            EncodeError::Mp3Failed => "mp3-failed",
        }
    }
}

impl AudioFormat {
    /// 名前（`wav`・`mp3`。大文字小文字は区別しない）から形式を決める。知らない名前は `None`。
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "wav" => Some(Self::Wav),
            "mp3" => Some(Self::Mp3),
            _ => None,
        }
    }

    /// 書き出す先の名前の拡張子から形式を決める（`.mp3` なら MP3、ほかは WAV）。
    pub fn from_path(path: &str) -> Self {
        let ext = std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("");
        if ext.eq_ignore_ascii_case("mp3") {
            Self::Mp3
        } else {
            Self::Wav
        }
    }

    /// ファイル名の拡張子（`wav`・`mp3`）。
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
        }
    }

    /// MIME の型（MCP の音の中身を埋めるとき用）。
    pub fn mime(self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
            Self::Mp3 => "audio/mpeg",
        }
    }
}

/// ステレオのサンプル（-1.0〜1.0）を形式 `format` のファイルのバイト列にする。
pub fn encode(
    samples: &[[f32; 2]],
    sample_rate: u32,
    format: AudioFormat,
) -> Result<Vec<u8>, EncodeError> {
    match format {
        AudioFormat::Wav => Ok(pikopiko::export::wav::encode_pcm16(samples, sample_rate)),
        AudioFormat::Mp3 => encode_mp3(samples, sample_rate),
    }
}

#[cfg(feature = "mp3")]
fn encode_mp3(samples: &[[f32; 2]], sample_rate: u32) -> Result<Vec<u8>, EncodeError> {
    use audio2mp3_core::{Bitrate, EncoderConfig, Mp3Encoder};
    let fail = |_| EncodeError::Mp3Failed;
    let bitrate = Bitrate::from_kbps(MP3_KBPS).map_err(fail)?;
    let mut enc = Mp3Encoder::new(EncoderConfig {
        sample_rate,
        channels: 2,
        bitrate,
    })
    .map_err(fail)?;
    enc.enable_info_frame().map_err(fail)?;
    // WAV と同じ丸め方で 16bit にする（左右を交互に並べる）
    let pcm: Vec<i16> = samples
        .iter()
        .flatten()
        .map(|&s| (s.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16)
        .collect();
    let mut out = Vec::new();
    enc.encode(&pcm, &mut out).map_err(fail)?;
    enc.flush(&mut out).map_err(fail)?;
    // 先頭の仮の Info フレームを、長さと遅れの決まった本物に書き換える
    let n = enc.info_frame_size();
    if n > 0 && out.len() >= n {
        enc.info_frame_into(&mut out[..n]).map_err(fail)?;
    }
    Ok(out)
}

#[cfg(not(feature = "mp3"))]
fn encode_mp3(_: &[[f32; 2]], _: u32) -> Result<Vec<u8>, EncodeError> {
    Err(EncodeError::Mp3Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_from_names_and_paths() {
        assert_eq!(AudioFormat::from_name("MP3"), Some(AudioFormat::Mp3));
        assert_eq!(AudioFormat::from_name("wav"), Some(AudioFormat::Wav));
        assert_eq!(AudioFormat::from_name("ogg"), None);
        assert_eq!(AudioFormat::from_path("a/b.Mp3"), AudioFormat::Mp3);
        assert_eq!(AudioFormat::from_path("a.wav"), AudioFormat::Wav);
        assert_eq!(AudioFormat::from_path("noext"), AudioFormat::Wav);
    }

    #[test]
    fn wav_is_the_same_as_the_core() {
        let s = [[0.5, -0.5]; 100];
        assert_eq!(
            encode(&s, 44_100, AudioFormat::Wav).unwrap(),
            pikopiko::export::wav::encode_pcm16(&s, 44_100)
        );
    }

    #[cfg(feature = "mp3")]
    #[test]
    fn mp3_has_frames_and_an_info_frame() {
        let s: Vec<[f32; 2]> = (0..44_100)
            .map(|i| {
                let v = (i as f32 * 440.0 / 44_100.0 * std::f32::consts::TAU).sin() * 0.5;
                [v, v]
            })
            .collect();
        let b = encode(&s, 44_100, AudioFormat::Mp3).unwrap();
        // MPEG-1 Layer III のフレームの同期（11 ビットの 1）と、Info フレームの印
        assert_eq!(b[0], 0xFF);
        assert_eq!(b[1] & 0xE0, 0xE0);
        assert!(b.windows(4).any(|w| w == b"Info"), "Info フレームがない");
        // 192kbps で 1 秒ほど（フレームの区切りと遅れの分だけ長い）
        assert!((24_000..30_000).contains(&b.len()), "{}", b.len());
        // MPEG-1 にないサンプルレートは誤り
        assert_eq!(
            encode(&s, 22_050, AudioFormat::Mp3),
            Err(EncodeError::Mp3Failed)
        );
    }

    #[cfg(not(feature = "mp3"))]
    #[test]
    fn mp3_needs_the_feature() {
        assert_eq!(
            encode(&[[0.0; 2]], 44_100, AudioFormat::Mp3),
            Err(EncodeError::Mp3Unavailable)
        );
    }
}
