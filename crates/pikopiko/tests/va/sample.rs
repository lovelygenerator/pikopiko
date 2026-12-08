//! ドラムを録音した音に差し替える登録口。
#![cfg(feature = "va")]

use pikopiko::synth::va::{engine::tone, DrumSample, SampleError, VaSynth};

fn wav(fmt: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data.len() as u32 + 10).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    // 知らないチャンク（奇数の大きさ、埋め草つき）を飛ばせること
    b.extend_from_slice(b"junk");
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&[0, 0]);
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&fmt.to_le_bytes());
    b.extend_from_slice(&channels.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    let block = channels * bits / 8;
    b.extend_from_slice(&(rate * block as u32).to_le_bytes());
    b.extend_from_slice(&block.to_le_bytes());
    b.extend_from_slice(&bits.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data.len() as u32).to_le_bytes());
    b.extend_from_slice(data);
    b
}

#[test]
fn reads_common_wav_formats() {
    // 16 ビットのステレオは左右の平均
    let d: Vec<u8> = [16384i16, 0, -32768, -32768]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let s = DrumSample::from_wav(&wav(1, 2, 22_050, 16, &d)).unwrap();
    assert_eq!((s.len(), s.sample_rate()), (2, 22_050));
    // 8・24・32 ビット整数と 32 ビット浮動小数点
    assert_eq!(
        DrumSample::from_wav(&wav(1, 1, 8000, 8, &[128, 255, 0]))
            .unwrap()
            .len(),
        3
    );
    let d24 = [0x00, 0x00, 0x40, 0x00, 0x00, 0xC0];
    assert_eq!(
        DrumSample::from_wav(&wav(1, 1, 8000, 24, &d24))
            .unwrap()
            .len(),
        2
    );
    let d32: Vec<u8> = [i32::MAX, i32::MIN]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    assert_eq!(
        DrumSample::from_wav(&wav(1, 1, 8000, 32, &d32))
            .unwrap()
            .len(),
        2
    );
    let df: Vec<u8> = [0.5f32, -0.25]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    assert_eq!(
        DrumSample::from_wav(&wav(3, 1, 8000, 32, &df))
            .unwrap()
            .len(),
        2
    );
    // pikopiko が書き出す WAV も読める
    let own = pikopiko::export::wav::encode_pcm16(&[[0.25, 0.25]; 100], 48_000);
    let s = DrumSample::from_wav(&own).unwrap();
    assert_eq!(s.len(), 100);
    assert!((s.secs() - 100.0 / 48_000.0).abs() < 1e-6);
}

#[test]
fn rejects_bad_input() {
    assert_eq!(DrumSample::from_wav(b"not a wav"), Err(SampleError::NotWav));
    assert!(matches!(
        DrumSample::from_wav(&wav(1, 1, 8000, 12, &[0, 0])),
        Err(SampleError::Unsupported {
            format: 1,
            bits: 12
        })
    ));
    assert_eq!(
        DrumSample::from_wav(&wav(1, 0, 8000, 16, &[0, 0])),
        Err(SampleError::NoChannels)
    );
    assert_eq!(
        DrumSample::from_wav(&wav(1, 1, 8000, 16, &[])),
        Err(SampleError::Empty)
    );
    assert_eq!(DrumSample::from_mono(&[0.1], 0), Err(SampleError::BadRate));
    assert_eq!(
        DrumSample::from_mono(&vec![0.0; 8000 * 11], 8000),
        Err(SampleError::TooLong)
    );
    let mut synth = VaSynth::new(&pikopiko::synth::SynthConfig::default(), 48_000, 1);
    let s = DrumSample::from_mono(&[0.5], 48_000).unwrap();
    assert_eq!(
        synth.set_drum_sample(tone::SAW, Some(s.clone())),
        Err(SampleError::NotDrum(tone::SAW))
    );
    assert_eq!(
        synth.set_drum_sample(99, Some(s.clone())),
        Err(SampleError::NotDrum(99))
    );
    assert!(synth.set_drum_sample(tone::KICK808, Some(s)).is_ok());
    assert!(synth.drum_sample(tone::KICK808).is_some());
    assert!(synth.drum_sample(tone::KICK).is_none());
    // 範囲外・NaN の値は収める
    let s = DrumSample::from_mono(&[2.0, f32::NAN, -3.0], 8000).unwrap();
    assert_eq!(s.len(), 3);
}

fn render(src: &str, setup: impl FnOnce(&mut VaSynth)) -> Vec<[f32; 2]> {
    let (song, d) = pikopiko::synth::compile(src);
    let song = song.unwrap_or_else(|| panic!("{d:?}"));
    let mut synth = VaSynth::new(song.primary_synth(), 48_000, song.tracks.len());
    setup(&mut synth);
    pikopiko::render_to_vec_looped_with(&song, 48_000, Box::new(synth), 0)
}

fn sine(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (i as f32 * std::f32::consts::TAU * 440.0 / 48_000.0).sin() * 0.8)
        .collect()
}

/// 音が出ている（絶対値が `th` を超える）最後のフレーム。
fn last_loud(pcm: &[[f32; 2]], th: f32) -> usize {
    pcm.iter().rposition(|f| f[0].abs() > th).unwrap_or(0)
}

#[test]
fn registered_sample_replaces_the_synthesized_drum() {
    let src = "#synth va\nA t120 @5 o2 c4";
    let synth = render(src, |_| {});
    // 登録しなければ、合成の音のまま（va::render と同じ）
    let (song, _) = pikopiko::synth::compile(src);
    assert_eq!(synth, pikopiko::synth::render(&song.unwrap(), 48_000, 0));
    // 無音の録音にすると無音になる
    let silent = render(src, |c| {
        c.set_drum_sample(
            tone::KICK,
            Some(DrumSample::from_mono(&[0.0; 4800], 48_000).unwrap()),
        )
        .unwrap();
    });
    assert!(silent
        .iter()
        .all(|f| f[0].abs() < 1e-4 && f[1].abs() < 1e-4));
    // 0.5 秒の正弦波：合成のキックと違う音で、録音の長さまで鳴る
    let tone_pcm = render(src, |c| {
        c.set_drum_sample(
            tone::KICK,
            Some(DrumSample::from_mono(&sine(24_000), 48_000).unwrap()),
        )
        .unwrap();
    });
    assert_ne!(tone_pcm, synth);
    let end = last_loud(&tone_pcm, 0.05);
    assert!((23_000..25_000).contains(&end), "{end}");
    // 合成に戻す
    let back = render(src, |c| {
        let s = DrumSample::from_mono(&sine(24_000), 48_000).unwrap();
        c.set_drum_sample(tone::KICK, Some(s)).unwrap();
        c.set_drum_sample(tone::KICK, None).unwrap();
    });
    assert_eq!(back, synth);
}

#[test]
fn rate_and_root_key_change_the_speed() {
    let src_at = |note: &str| format!("#synth va\nA t60 @9 {note}1");
    let len = |note: &str, s: DrumSample| {
        let pcm = render(&src_at(note), |c| {
            c.set_drum_sample(tone::TOM, Some(s)).unwrap()
        });
        last_loud(&pcm, 0.05)
    };
    let base = || DrumSample::from_mono(&sine(24_000), 48_000).unwrap();
    // 既定ではどの高さでも元の速さ
    let a = len("o2 c", base());
    let b = len("o5 c", base());
    assert!((a as i64 - b as i64).abs() < 400, "{a} {b}");
    // 基準の音（o4 c）から 1 オクターブ上は 2 倍の速さ（半分の長さ）
    let root = len("o4 c", base().with_root_key(60));
    let up = len("o5 c", base().with_root_key(60));
    assert!((root as f32 / up as f32 - 2.0).abs() < 0.1, "{root} {up}");
    // 24 kHz で録った音を 48 kHz で鳴らすと、元の速さのまま長さは 2 倍
    let half_rate = DrumSample::from_mono(&sine(12_000), 24_000).unwrap();
    let c = len("o2 c", half_rate);
    assert!((c as i64 - a as i64).abs() < 400, "{c} {a}");
}

#[test]
fn tail_covers_a_long_sample() {
    // 曲の終わりの後も、録音を最後まで鳴らす
    let pcm = render("#synth va\nA t240 @5 o2 c16", |c| {
        c.set_drum_sample(
            tone::KICK,
            Some(DrumSample::from_mono(&sine(96_000), 48_000).unwrap()),
        )
        .unwrap();
    });
    assert!(pcm.len() >= 96_000, "{}", pcm.len());
    let end = last_loud(&pcm, 0.05);
    assert!(end > 94_000, "{end}");
}
