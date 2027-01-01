//! 録音を鳴らす 8 ビットの PCM 音源 `pcm`。
//!
//! 音を作る実体は `pikopiko-runtime` の `synth::pcm`（マイコンでも動くよう、録音の表を借りて整数で鳴らす）。
//! ここにあるのは検査用の説明（[`SynthSpec`]）と、`#sample` で読み込んだ WAV を録音の表のバイト列にする
//! 変換（[`bank_bytes`]）。変換した表が音の約束で、`Player` もイベント列バイナリも同じ表を鳴らす。
//!
//! 4 チャンネル（トラック A〜D）。`@0`〜`@7` で `#sample` のスロット 0〜7 の録音を選び、鍵盤の高さで
//! 再生の速さを変える（元の高さで元の速さ）。ドラムを足すときは、範囲つきの `#synth` で `fm4` などと並べる。
//! WAV がなくても、組み込みのドラムキット（[`kit`]、`#sample 0 "@pcm/kick"`）で試せる。

pub mod kit;

pub use pikopiko_runtime::synth::pcm::{
    adpcm, param, Bank, PcmSynth, SampleInfo, CHANNELS, DEFAULT_RATE, DEFAULT_ROOT, MAX_LEN,
    MAX_RATE, MAX_RELEASE_MS, MIN_RATE, SLOTS,
};

use super::{
    numbered_tones, OptionInfo, OptionKind, ParamInfo, SampleAsset, Scope, SynthConfig, SynthSpec,
    ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-pcm.rs"));
}

/// パラメータの並びは `pikopiko_runtime::synth::pcm::param` の番号と同じ（`params_match_runtime` が見張る）。
const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "pan",
        min: 0,
        max: 16,
        default: 8,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "oneshot",
        min: 0,
        max: 1,
        default: 1,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "interp",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "release",
        min: 0,
        max: MAX_RELEASE_MS,
        default: 0,
        scope: Scope::Track,
    },
];

const OPTIONS: &[OptionInfo] = &[
    OptionInfo {
        name: "rate",
        kind: OptionKind::Range {
            min: MIN_RATE,
            max: MAX_RATE,
        },
        default: "16000",
    },
    OptionInfo {
        name: "format",
        kind: OptionKind::Choice(&["pcm8", "adpcm"]),
        default: "pcm8",
    },
];

const TONE_LIST: &[ToneInfo] = &numbered_tones::<8>();

pub const PCM: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "pcm",
    aliases: &[],
    max_tracks: CHANNELS,
    polyphony: 1,
    tones: TONE_LIST,
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: false,
    wave_memory: false,
    fm_patches: false,
    params: chip_params!(PARAMS),
    options: OPTIONS,
    presets: &[],
    knobs: &[],
    tone_files: super::tones::chip::PCM_FILES,
    check_sample: Some(super::wavfile::check),
    check_wavetable: None,
    key_range: |_| (0, 127),
    create: |cfg, sr, n| {
        let bank = bank_for(cfg);
        let synth = PcmSynth::new(bank, sr, n).expect("変換した録音の表は読める");
        chip_create!(Box::new(synth), PARAMS.len(), n, sr)
    },
};

/// `#synth pcm rate=` の録音の速さ（Hz）。
pub fn rate(cfg: &SynthConfig) -> u32 {
    cfg.get_u32("rate")
        .unwrap_or(DEFAULT_RATE)
        .clamp(MIN_RATE, MAX_RATE)
}

/// 録音の中身の持ち方（`#synth pcm format=`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Encoding {
    /// 8 ビットの PCM（既定）。
    #[default]
    Pcm8,
    /// 4 ビットの ADPCM（IMA 方式）。大きさは約半分で、16 ビットの精度で戻す。
    Adpcm,
}

/// `#synth pcm format=` の録音の持ち方。
pub fn encoding(cfg: &SynthConfig) -> Encoding {
    match cfg.get("format") {
        Some("adpcm") => Encoding::Adpcm,
        _ => Encoding::Pcm8,
    }
}

/// 曲の `#synth pcm` の設定（`rate=`・`format=`・`#sample`）から録音の表のバイト列を作る。`Player` と
/// イベント列バイナリはどちらもこれを使う（同じ表を鳴らす約束）。
pub fn bank_for(cfg: &SynthConfig) -> Vec<u8> {
    encode_bank(&cfg.samples, rate(cfg), encoding(cfg))
}

/// `#sample` で読み込んだ録音を、8 ビットの PCM の録音の表にする（[`encode_bank`] の [`Encoding::Pcm8`]）。
pub fn bank_bytes(samples: &[SampleAsset], rate: u32) -> Vec<u8> {
    encode_bank(samples, rate, Encoding::Pcm8)
}

/// `#sample` で読み込んだ録音を、録音の表のバイト列（`pikopiko_runtime::synth::pcm` の形）にする。
///
/// 1 つの録音は、左右をまとめたモノラルにし、直流（平均）を除き、`rate` の速さへ直線で補って変換し、
/// 8 ビット（-127〜127）に丸める（ディザーは掛けない。同じ WAV からはいつも同じバイト列）。
/// [`Encoding::Adpcm`] では、8 ビットに丸めずに 16 ビット（8 ビットの PCM と同じ大きさになる
/// ±32512）にして 4 ビットの ADPCM へ符号化し、ループの始まりの復号の状態を表に書く。
/// [`MAX_LEN`] サンプルを超えた分は切り捨てる。ループ点（`#sample … loop=`、書かなければ WAV の
/// `smpl` チャンク）は速さの比で変換後の位置に直す。読めない WAV・スロットが範囲の外のものは入れない
/// （WAV が読めないことは翻訳のときに E0604 で知らせる）。同じスロットは後に書いたものを使う。
pub fn encode_bank(samples: &[SampleAsset], rate: u32, encoding: Encoding) -> Vec<u8> {
    let rate = rate.clamp(MIN_RATE, MAX_RATE);
    // スロットごとに（元の高さ、ループの始まりと長さ、中身（-1〜1、直流を除いて変換した値））
    type Entry = (u8, (u16, u16), Vec<f64>);
    let mut slots: [Option<Entry>; SLOTS] = Default::default();
    for a in samples {
        let Some(slot) = slots.get_mut(usize::from(a.slot)) else {
            continue;
        };
        let Ok((mono, src_rate)) = super::wavfile::decode(&a.data, None) else {
            continue;
        };
        let data = resample(&mono, src_rate, rate);
        if data.is_empty() {
            continue;
        }
        let looping = loop_points(a, mono.len(), src_rate, rate, data.len());
        *slot = Some((a.root_key.unwrap_or(DEFAULT_ROOT).min(127), looping, data));
    }
    let mut out = Vec::new();
    out.extend_from_slice(&(rate as u16).to_le_bytes());
    out.push(slots.iter().filter(|s| s.is_some()).count() as u8);
    for (i, s) in slots.iter().enumerate() {
        if let Some((root, (loop_start, loop_len), data)) = s {
            let adpcm = encoding == Encoding::Adpcm;
            out.push(i as u8 | if adpcm { 0x80 } else { 0 });
            out.push(*root);
            out.extend_from_slice(&(data.len() as u16).to_le_bytes());
            out.extend_from_slice(&loop_start.to_le_bytes());
            out.extend_from_slice(&loop_len.to_le_bytes());
            if adpcm {
                let (start, loop_state, body) = to_adpcm(data, usize::from(*loop_start));
                out.extend_from_slice(&start.pred.to_le_bytes());
                out.push(start.index);
                out.extend_from_slice(&loop_state.pred.to_le_bytes());
                out.push(loop_state.index);
                out.extend_from_slice(&body);
            } else {
                out.extend(data.iter().map(|&v| to_i8(v) as u8));
            }
        }
    }
    out
}

/// ループ点（変換した後の始まりと長さ。ループしなければ `(0, 0)`）。元の WAV のフレームの位置
/// （`loop=` か WAV の `smpl` チャンク）を、速さの比で変換後の位置に直し、録音の中に収める。
/// 長さが 0 になるループ（短すぎる・始まりが録音の外）はループしない。
fn loop_points(a: &SampleAsset, src_len: usize, from: u32, to: u32, len: usize) -> (u16, u16) {
    let Some((start, end)) = a.loop_frames(src_len as u32) else {
        return (0, 0);
    };
    let scale =
        |f: u32| ((u64::from(f) * u64::from(to) + u64::from(from) / 2) / u64::from(from)) as usize;
    let s = scale(start).min(len);
    let e = scale(end).min(len);
    if e <= s {
        return (0, 0);
    }
    (s as u16, (e - s) as u16)
}

/// 変換した値（-1〜1）を 8 ビット（-127〜127）に丸める。
fn to_i8(v: f64) -> i8 {
    (v * 127.0).round().clamp(-127.0, 127.0) as i8
}

/// 変換した値（-1〜1）を 4 ビットの ADPCM にする。16 ビットの値は 8 ビットの PCM を 256 倍したのと同じ
/// 大きさ（±32512）。返すのは、始まりの復号の状態（[`adpcm::pick_start`] で選ぶ）、ループの始まり
/// （`loop_start` 番目を戻す前）の復号の状態、中身（1 バイトに下の 4 ビットから 2 つ）。
fn to_adpcm(data: &[f64], loop_start: usize) -> (adpcm::State, adpcm::State, Vec<u8>) {
    let xs: Vec<i16> = data
        .iter()
        .map(|&v| (v * 32_512.0).round().clamp(-32_512.0, 32_512.0) as i16)
        .collect();
    let start = adpcm::pick_start(&xs);
    let mut st = start;
    let mut loop_state = st;
    let mut body = vec![0u8; xs.len().div_ceil(2)];
    for (k, &x) in xs.iter().enumerate() {
        if k == loop_start {
            loop_state = st;
        }
        let n = adpcm::encode(&mut st, x);
        body[k / 2] |= if k % 2 == 0 { n } else { n << 4 };
    }
    (start, loop_state, body)
}

/// モノラルの音（-1〜1、速さ `from`）を、直流を除いて速さ `to` の 8 ビットにする。
#[cfg(test)]
fn convert(mono: &[f32], from: u32, to: u32) -> Vec<i8> {
    resample(mono, from, to).into_iter().map(to_i8).collect()
}

/// モノラルの音（-1〜1、速さ `from`）を、直流を除いて速さ `to` へ直線で補って変換する（丸める前の値）。
fn resample(mono: &[f32], from: u32, to: u32) -> Vec<f64> {
    if mono.is_empty() || from == 0 {
        return Vec::new();
    }
    let mean = mono.iter().map(|&v| f64::from(v)).sum::<f64>() / mono.len() as f64;
    let at = |i: usize| f64::from(mono[i.min(mono.len() - 1)]) - mean;
    let len = ((mono.len() as u64 * u64::from(to)).div_ceil(u64::from(from)) as usize).min(MAX_LEN);
    let step = f64::from(from) / f64::from(to);
    (0..len)
        .map(|n| {
            let x = n as f64 * step;
            let i = x as usize;
            let f = x - i as f64;
            at(i) + (at(i + 1) - at(i)) * f
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_match_runtime() {
        for (name, id) in [
            ("pan", param::PAN),
            ("oneshot", param::ONESHOT),
            ("interp", param::INTERP),
            ("release", param::RELEASE),
        ] {
            assert_eq!(PARAMS[usize::from(id)].name, name);
        }
        assert_eq!(PCM.options[0].default, DEFAULT_RATE.to_string());
        assert_eq!(PCM.options[1].name, "format");
        assert_eq!(PCM.tones.len(), SLOTS);
    }

    #[test]
    fn convert_resamples_and_removes_dc() {
        // 48kHz の 480 サンプル（10ms）を 16kHz にすると 160 サンプル
        let src: Vec<f32> = (0..480)
            .map(|i| if i % 96 < 48 { 0.75 } else { -0.25 })
            .collect();
        let out = convert(&src, 48_000, 16_000);
        assert_eq!(out.len(), 160);
        // 直流（平均 0.25）を除いて ±0.5（127 × 0.5 = 63.5 は 64 に丸める）
        assert_eq!(out[0], 64);
        assert_eq!(*out.iter().min().unwrap(), -64);
    }
}
