//! 表の元を読む：WAV を 1 周期ずつの列に分ける（`clm ` チャンク・`frame=`）、`@wavetable` の波形を列に
//! する、表にしたときのメモリを見積もる（翻訳のときの検査）。

use super::*;

/// WAV の `clm ` チャンク（よく使われるウェーブテーブルの形式が書く、`<!>2048 …` の形）から 1 周期の
/// 点の数を読む。
pub(super) fn clm_frame(b: &[u8]) -> Option<usize> {
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let size = u32::from_le_bytes(b[i + 4..i + 8].try_into().ok()?) as usize;
        let body = b.get(i + 8..(i + 8).saturating_add(size).min(b.len()))?;
        if id == b"clm " {
            let text = core::str::from_utf8(body).ok()?;
            let digits: String = text
                .strip_prefix("<!>")?
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            return digits.parse().ok();
        }
        i += 8 + size + (size & 1);
    }
    None
}

/// `lofi` の階段で、`@wave` の 1 点を何点に伸ばすか（32 × 64 = 2048 点）。
pub(super) const LOFI_STEP: usize = SIZE / pikopiko_runtime::WAVE_LEN;

/// 1 周期の点の数と、列に分けた音（モノラル）。
pub(super) fn split(a: &WavetableAsset) -> Result<(usize, Vec<f32>), ImportError> {
    let (data, frame) = match &a.source {
        WavetableSource::Wav {
            data,
            extract: Some(n),
            ..
        } => {
            // 録音として読み、1 周期ずつ取り出す（長さは録音の上限まで）
            let (pcm, rate) = decode_wav_limited(data, None).map_err(ImportError::Wav)?;
            let frames = extract(&pcm, rate, usize::from(*n))?;
            return Ok((SIZE, frames));
        }
        WavetableSource::Wav { data, frame, .. } => (data, *frame),
        WavetableSource::Waves { waves, lofi, .. } => {
            let one = |v: i8| v as f32 / 128.0;
            return Ok(if *lofi {
                let pcm = waves
                    .iter()
                    .flat_map(|w| w.iter().flat_map(|&v| [one(v); LOFI_STEP]))
                    .collect();
                (SIZE, pcm)
            } else {
                let pcm = waves.iter().flat_map(|w| w.map(one)).collect();
                (pikopiko_runtime::WAVE_LEN, pcm)
            });
        }
    };
    let frame = match clm_frame(data).or(frame.map(|f| f as usize)) {
        Some(f) if !(FRAME_MIN..=FRAME_MAX).contains(&f) => {
            return Err(ImportError::BadFrame { frame: f })
        }
        Some(f) => f,
        None => SIZE,
    };
    let (pcm, _) =
        decode_wav_limited(data, Some(frame * (MAX_FRAMES + 1))).map_err(|e| match e {
            SampleError::TooLong => ImportError::TooManyFrames {
                frames: MAX_FRAMES + 1,
            },
            e => ImportError::Wav(e),
        })?;
    let frames = pcm.len() / frame;
    if frames == 0 {
        return Err(ImportError::TooShort { frame });
    }
    if frames > MAX_FRAMES {
        return Err(ImportError::TooManyFrames { frames });
    }
    Ok((frame, pcm))
}

/// 表にしたときに使うメモリ（バイト）。中身を調べる（`SynthSpec::check_wavetable`）。
///
/// 返すメモリは上限の見積もり：中間の列を全部の組に作ったときの大きさ（実際にどの組に作るかは倍音を
/// 調べないと分からず、翻訳のたびに FFT をしないため）。
///
/// `extract=` は、音の高さを推定できるかが分かるまで取り込めるか決まらないので、ここで表を作る
/// （[`cached`] に覚えるので、曲を作るときに作り直さない）。
pub(crate) fn check(a: &WavetableAsset) -> Result<usize, ImportError> {
    if matches!(
        a.source,
        WavetableSource::Wav {
            extract: Some(_),
            ..
        }
    ) {
        return cached(a).map(|t| t.bytes());
    }
    let (frame, pcm) = split(a)?;
    let sources = pcm.len() / frame;
    let frames = morphed_frames(sources, morph_of(a));
    Ok(frames * frame_points() * core::mem::size_of::<i16>()
        + sources * core::mem::size_of::<u32>())
}

/// `morph=N` の N（`@wavetable` は 1）。
pub(super) fn morph_of(a: &WavetableAsset) -> usize {
    match &a.source {
        WavetableSource::Wav { morph, .. } => usize::from((*morph).max(1)),
        WavetableSource::Waves { .. } => 1,
    }
}

/// 元の列が `frames` 枚のとき、`morph` 倍に細かくした表の列の数（両端の列はそのまま）。全部の組に
/// 中間の列を作ったときの数で、メモリの見積もり（上限）に使う。
pub(super) fn morphed_frames(frames: usize, morph: usize) -> usize {
    (frames.saturating_sub(1)) * morph + 1
}
