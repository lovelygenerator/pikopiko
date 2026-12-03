//! ドラムの音色を録音した音（WAV）に差し替える登録口。
//!
//! 既定のドラムは、鳴らすたびにその場で合成する（ファイルを同梱しない）。好みのキックや
//! スネアを使いたいときは、[`DrumSample`] を作って [`crate::synth::va::VaSynth::set_drum_sample`] で
//! ドラムの音色（[`crate::synth::va::engine::tone`] の `KICK`〜`KICK808` と `RIM`〜`RIDE`）に登録する。MML は変えなくてよい。
//!
//! ```
//! use pikopiko::synth::va::{engine::tone, DrumSample, VaSynth};
//!
//! // 実際には std::fs::read("kick.wav") などで読む
//! let wav = pikopiko::export::wav::encode_pcm16(&[[0.5, 0.5]; 4800], 48_000);
//! let kick = DrumSample::from_wav(&wav).unwrap();
//!
//! let (song, _) = pikopiko::synth::compile("#synth va\nA t140 @5 o2 c4 c4 c4 c4");
//! let song = song.unwrap();
//! let mut synth = VaSynth::new(&song.synth, 48_000, song.tracks.len());
//! synth.set_drum_sample(tone::KICK, Some(kick)).unwrap();
//! let pcm = pikopiko::render_to_vec_looped_with(&song, 48_000, Box::new(synth), 0);
//! assert!(!pcm.is_empty());
//! ```

use std::fmt;
use std::sync::Arc;

/// ドラムに使う録音した音（モノラル、-1〜1）。複製しても中身は共有する（`Arc`）。
#[derive(Clone, PartialEq)]
pub struct DrumSample {
    pub(crate) data: Arc<[f32]>,
    pub(crate) rate: u32,
    pub(crate) root_key: Option<u8>,
}

impl DrumSample {
    /// グラニュラー（トラックのミキサーのエフェクト）へ渡す、読み取り専用の形。
    pub(crate) fn grain_source(&self) -> crate::mixer::fx::GrainSource<'_> {
        crate::mixer::fx::GrainSource {
            data: &self.data,
            rate: self.rate,
            root_key: self.root_key,
        }
    }
}

impl fmt::Debug for DrumSample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DrumSample")
            .field("frames", &self.data.len())
            .field("rate", &self.rate)
            .field("root_key", &self.root_key)
            .finish()
    }
}

/// 録音した音を読めなかった理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SampleError {
    /// WAV（RIFF / WAVE）ではない、または壊れている。
    NotWav,
    /// 対応していない形式（対応は整数 PCM の 8・16・24・32 ビットと、浮動小数点の 32 ビット）。
    /// `format` は WAV の形式の番号（1 が整数 PCM、3 が浮動小数点）、`bits` はサンプルのビット数。
    Unsupported {
        /// WAV の形式の番号。
        format: u16,
        /// サンプルのビット数。
        bits: u16,
    },
    /// チャンネル数が 0。
    NoChannels,
    /// 音が入っていない。
    Empty,
    /// 長すぎる（[`MAX_SAMPLE_SECS`] 秒まで）。
    TooLong,
    /// サンプルレートが 0。
    BadRate,
    /// ドラムの音色でない（[`crate::synth::va::engine::tone`] の `KICK`〜`KICK808` と `RIM`〜`RIDE` に登録できる）。
    NotDrum(u8),
    /// サンプラーのスロットの番号が範囲の外（0〜7）。
    BadSlot(u8),
}

impl crate::text::Localized for SampleError {
    fn text_key(&self) -> &'static str {
        match self {
            SampleError::NotWav => "err-sample-not-wav",
            SampleError::Unsupported { .. } => "err-sample-unsupported",
            SampleError::NoChannels => "err-sample-no-channels",
            SampleError::Empty => "err-sample-empty",
            SampleError::TooLong => "err-sample-too-long",
            SampleError::BadRate => "err-sample-bad-rate",
            SampleError::NotDrum(_) => "err-sample-not-drum",
            SampleError::BadSlot(_) => "err-sample-bad-slot",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::Int;
        match self {
            SampleError::Unsupported { format, bits } => {
                f("format", Int(*format as i64));
                f("bits", Int(*bits as i64));
            }
            SampleError::TooLong => f("max", Int(MAX_SAMPLE_SECS as i64)),
            SampleError::NotDrum(t) => f("tone", Int(*t as i64)),
            SampleError::BadSlot(s) => f("slot", Int(*s as i64)),
            _ => {}
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::synth::va::text_table::CATALOGS
    }
}

impl core::fmt::Display for SampleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for SampleError {}

/// `#sample` で読み込んだ録音が WAV として読めるかを調べる（読めなければ診断 E0604 の文）。
pub(crate) fn check_wav(
    path: &str,
    bytes: &[u8],
) -> Result<(), crate::compiler::diagnostic::Message> {
    DrumSample::from_wav(bytes)
        .map(|_| ())
        .map_err(|e| wav_error_message(&e, path))
}

/// WAV として読めない理由の診断の文（E0604）。
fn wav_error_message(e: &SampleError, path: &str) -> crate::compiler::diagnostic::Message {
    use crate::msg;
    match *e {
        SampleError::NotWav => msg!("E0604-not-wav", path = path),
        SampleError::Unsupported { format, bits } => {
            msg!(
                "E0604-unsupported",
                path = path,
                format = format,
                bits = bits
            )
        }
        SampleError::NoChannels => msg!("E0604-no-channels", path = path),
        SampleError::Empty => msg!("E0604-empty", path = path),
        SampleError::TooLong => msg!("E0604-too-long", path = path, max = MAX_SAMPLE_SECS),
        SampleError::BadRate => msg!("E0604-bad-rate", path = path),
        // `from_wav` が返さないもの（登録のときの誤り）
        SampleError::NotDrum(_) | SampleError::BadSlot(_) => msg!("E0604-not-wav", path = path),
    }
}

/// 登録できる録音の長さの上限（秒）。
pub const MAX_SAMPLE_SECS: u32 = 10;

impl DrumSample {
    /// モノラルの音（-1〜1）とそのサンプルレートから作る。範囲の外の値は -1〜1 に収める。
    pub fn from_mono(samples: &[f32], sample_rate: u32) -> Result<Self, SampleError> {
        if sample_rate == 0 {
            return Err(SampleError::BadRate);
        }
        if samples.is_empty() {
            return Err(SampleError::Empty);
        }
        if samples.len() as u64 > sample_rate as u64 * MAX_SAMPLE_SECS as u64 {
            return Err(SampleError::TooLong);
        }
        let data: Arc<[f32]> = samples
            .iter()
            .map(|v| {
                if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        Ok(DrumSample {
            data,
            rate: sample_rate,
            root_key: None,
        })
    }

    /// WAV ファイルの中身から作る。ステレオ以上は左右を平均してモノラルにする。
    pub fn from_wav(bytes: &[u8]) -> Result<Self, SampleError> {
        let (samples, rate) = decode_wav(bytes)?;
        DrumSample::from_mono(&samples, rate)
    }

    /// 音符の高さで再生の速さを変える。`key`（MIDI ノート番号、`o4 c` = 60）の音符で元の速さ、
    /// 1 オクターブ上で 2 倍の速さになる。既定（呼ばない）では、どの高さで書いても元の速さで鳴らす。
    pub fn with_root_key(mut self, key: u8) -> Self {
        self.root_key = Some(key.min(127));
        self
    }

    /// フレーム数。
    pub fn len(&self) -> usize {
        self.data.len()
    }

    /// 音が入っていないか（作れたものは必ず 1 フレーム以上ある）。
    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    /// 元のサンプルレート。
    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    /// 元の速さで鳴らしたときの長さ（秒）。
    pub fn secs(&self) -> f32 {
        self.data.len() as f32 / self.rate as f32
    }
}

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// WAV を読んでモノラルの音とサンプルレートにする（長さは [`MAX_SAMPLE_SECS`] 秒まで）。
fn decode_wav(b: &[u8]) -> Result<(Vec<f32>, u32), SampleError> {
    decode_wav_limited(b, None)
}

/// WAV を読んでモノラルの音とサンプルレートにする。`max_frames` を渡すと、長さの上限を秒ではなく
/// サンプル数で決める（ウェーブテーブルの取り込みは、サンプルレートによらず点の数で決まるため）。
pub(crate) fn decode_wav_limited(
    b: &[u8],
    max_frames: Option<usize>,
) -> Result<(Vec<f32>, u32), SampleError> {
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(SampleError::NotWav);
    }
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32le(b, i + 4).ok_or(SampleError::NotWav)? as usize;
        let body = b.get(i + 8..(i + 8).saturating_add(size).min(b.len()));
        let body = body.ok_or(SampleError::NotWav)?;
        match id {
            b"fmt " => {
                let mut format = u16le(body, 0).ok_or(SampleError::NotWav)?;
                let channels = u16le(body, 2).ok_or(SampleError::NotWav)?;
                let rate = u32le(body, 4).ok_or(SampleError::NotWav)?;
                let bits = u16le(body, 14).ok_or(SampleError::NotWav)?;
                if format == 0xFFFE {
                    // WAVE_FORMAT_EXTENSIBLE：サブフォーマットの GUID の先頭 2 バイトが形式
                    format = u16le(body, 24).ok_or(SampleError::NotWav)?;
                }
                fmt = Some((format, channels, rate, bits));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        // チャンクは 2 バイト境界にそろう
        i = i + 8 + size + (size & 1);
    }
    let (format, channels, rate, bits) = fmt.ok_or(SampleError::NotWav)?;
    let data = data.ok_or(SampleError::NotWav)?;
    if channels == 0 {
        return Err(SampleError::NoChannels);
    }
    if rate == 0 {
        return Err(SampleError::BadRate);
    }
    let read: fn(&[u8]) -> f32 = match (format, bits) {
        (1, 8) => |s| (s[0] as f32 - 128.0) / 128.0,
        (1, 16) => |s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0,
        (1, 24) => |s| (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8_388_608.0,
        (1, 32) => |s| i32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f32 / 2_147_483_648.0,
        (3, 32) => |s| f32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        _ => return Err(SampleError::Unsupported { format, bits }),
    };
    let width = bits as usize / 8;
    let frame = width * channels as usize;
    let limit = max_frames.unwrap_or(rate as usize * MAX_SAMPLE_SECS as usize);
    if data.len() / frame > limit {
        return Err(SampleError::TooLong);
    }
    let out: Vec<f32> = data
        .chunks_exact(frame)
        .map(|f| {
            let sum: f32 = f.chunks_exact(width).map(read).sum();
            sum / channels as f32
        })
        .collect();
    if out.is_empty() {
        return Err(SampleError::Empty);
    }
    Ok((out, rate))
}
