//! General Instrument AY-3-8910 / 8912 と、ヤマハ YM2149（互換音源）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の `synth::ay` にある。
//!
//! 矩形波3チャンネル、共有のノイズ1つ、チャンネルごとのミキサー、4ビットの対数音量、
//! 共有のハードウェアエンベロープを持つ。音の高さはクロックを整数で割って作るので、
//! 実機と同じ量子化の誤差（わずかな音程のずれ）も再現する。
//!
//! 時間はすべて整数で進める。1サンプルごとにカウンタへクロック数を足し、
//! 「周期 × サンプルレート」を超えた分だけ状態を進める（浮動小数点の積算をしない）。

use pikopiko_runtime::synth::ay::{AyConfig, AySynth, AyVariant, Pan};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

const TONES: &[ToneInfo] = &[ToneInfo { id: 0 }, ToneInfo { id: 1 }, ToneInfo { id: 2 }];

const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "env",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "env_shape",
        min: 0,
        max: 15,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "env_period",
        min: 1,
        max: 65535,
        default: 1024,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "noise",
        min: 0,
        max: 31,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "pan",
        min: 0,
        max: 16,
        default: 8,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "alias",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Synth,
    },
];

const OPTIONS_AY: &[OptionInfo] = &[
    OptionInfo {
        name: "clock",
        kind: OptionKind::Range {
            min: 100_000,
            max: 10_000_000,
        },
        default: "1773400",
    },
    OptionInfo {
        name: "pan",
        kind: OptionKind::Choice(&["mono", "abc", "acb"]),
        default: "mono",
    },
];

const OPTIONS_YM: &[OptionInfo] = &[
    OptionInfo {
        name: "clock",
        kind: OptionKind::Range {
            min: 100_000,
            max: 10_000_000,
        },
        default: "2000000",
    },
    OptionInfo {
        name: "pan",
        kind: OptionKind::Choice(&["mono", "abc", "acb"]),
        default: "mono",
    },
];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(1_773_400) as f64;
    // 周期レジスタは 12 ビット（1〜4095）
    let lo = hz_to_key(clock / (16.0 * 4095.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(clock / 16.0).floor().clamp(0.0, 127.0) as u8;
    (lo, hi)
}

pub const AY_3_8912: SynthSpec = SynthSpec {
    texts: crate::text_table::CATALOGS,
    name: "ay-3-8912",
    aliases: &["ay-3-8910", "ay-3-8913", "ay8910", "ay8912", "ay"],
    max_tracks: 3,
    polyphony: 1,
    tones: TONES,
    default_tone: 0,
    unpitched_tones: &[1],
    duty_tones: false,
    wave_memory: false,
    fm_patches: false,
    params: chip_params!(PARAMS),
    options: OPTIONS_AY,
    presets: &[],
    knobs: &[],
    tone_files: super::tones::chip::AY_FILES,
    check_sample: None,
    check_wavetable: None,
    key_range,
    create: |cfg, sr, n| {
        chip_create!(
            Box::new(AySynth::new(ay_config(AyVariant::Ay, cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

pub const YM2149: SynthSpec = SynthSpec {
    texts: crate::text_table::CATALOGS,
    name: "ym2149",
    aliases: &["ym2149f"],
    max_tracks: 3,
    polyphony: 1,
    tones: TONES,
    default_tone: 0,
    unpitched_tones: &[1],
    duty_tones: false,
    wave_memory: false,
    fm_patches: false,
    params: chip_params!(PARAMS),
    options: OPTIONS_YM,
    presets: &[],
    knobs: &[],
    // 音色集は AY と同じものを `@ay/…` で読む（YM2149 の曲でも使える）。ここに同じ一覧を置くと、
    // 一覧と説明が 2 重になるので置かない
    tone_files: &[],
    check_sample: None,
    check_wavetable: None,
    key_range,
    create: |cfg, sr, n| {
        chip_create!(
            Box::new(AySynth::new(ay_config(AyVariant::Ym, cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::ay` の設定に直す。
pub fn ay_config(variant: AyVariant, cfg: &SynthConfig) -> AyConfig {
    let base = match variant {
        AyVariant::Ay => AyConfig::ay(),
        AyVariant::Ym => AyConfig::ym(),
    };
    base.with_clock_hz(cfg.get_u32("clock").unwrap_or(base.clock_hz))
        .with_pan(match cfg.get("pan") {
            Some("abc") => Pan::Abc,
            Some("acb") => Pan::Acb,
            _ => Pan::Mono,
        })
}
