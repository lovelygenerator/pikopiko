//! ゲームボーイ（DMG）の APU。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::dmg` にある（マイコンでも動くように）。
//!
//! パルス 2（トラック A・B。A はスイープつき）・波形メモリ 1（トラック C。32 個の 4 ビット。
//! `@wave` で差し替える）・ノイズ 1（トラック D）。パルスの音色番号 `@n` はデューティ
//! （0 = 12.5%、1 = 25%、2 = 50%、3 = 75%）、トラック C の `@n` は内蔵波形の番号（0〜7）。
//! トラック C の音量は 4 段（`v` の 0 = 消音、1〜5 = 25%、6〜10 = 50%、11〜15 = 100%）。

pub use pikopiko_runtime::synth::dmg::{DmgConfig, DmgSynth, DEFAULT_CLOCK_HZ};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-dmg.rs"));
}

const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "noise_shift",
        min: 0,
        max: 15,
        default: 4,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "noise_div",
        min: 0,
        max: 7,
        default: 1,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "noise_width",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "sweep_shift",
        min: 0,
        max: 7,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "sweep_period",
        min: 0,
        max: 7,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "sweep_neg",
        min: 0,
        max: 1,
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

const OPTIONS: &[OptionInfo] = &[OptionInfo {
    name: "clock",
    kind: OptionKind::Range {
        min: 100_000,
        max: 10_000_000,
    },
    default: "4194304",
}];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ) as f64;
    // 11 ビットの X（0〜2047）：波形が最も低く（クロック ÷ 64 ÷ 2048）、パルスが最も高い（クロック ÷ 32）
    let lo = hz_to_key(clock / (64.0 * 2048.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(clock / 32.0).floor().clamp(0.0, 127.0) as u8;
    (lo, hi)
}

pub const DMG: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "dmg",
    aliases: &["gameboy", "gb"],
    max_tracks: 4,
    polyphony: 1,
    tones: &[
        ToneInfo { id: 0 },
        ToneInfo { id: 1 },
        ToneInfo { id: 2 },
        ToneInfo { id: 3 },
        ToneInfo { id: 4 },
        ToneInfo { id: 5 },
        ToneInfo { id: 6 },
        ToneInfo { id: 7 },
    ],
    default_tone: 2,
    unpitched_tones: &[],
    duty_tones: true,
    wave_memory: true,
    fm_patches: false,
    params: chip_params!(PARAMS),
    options: OPTIONS,
    presets: &[],
    knobs: &[],
    tone_files: &[],
    check_sample: None,
    check_wavetable: None,
    key_range,
    create: |cfg, sr, n| {
        chip_create!(
            Box::new(DmgSynth::new(dmg_config(cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::dmg` の設定に直す。
pub fn dmg_config(cfg: &SynthConfig) -> DmgConfig {
    DmgConfig::new().with_clock_hz(cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(DMG.options[0].default, DEFAULT_CLOCK_HZ.to_string());
    }
}
