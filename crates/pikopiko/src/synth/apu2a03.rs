//! Ricoh 2A03（ファミコン / NES の APU。DPCM を除く）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::apu2a03` にある（マイコンでも動くように）。
//!
//! パルス 2（トラック A・B）・三角波 1（トラック C）・ノイズ 1（トラック D）。DPCM（サンプルの再生）は
//! 入れない（`basic` 音源のドラムや `va` のサンプル差し替えを使う）。パルスの音色番号 `@n` は
//! デューティ（0 = 12.5%、1 = 25%、2 = 50%、3 = 75%）。トラック C は音量が 0 か 1 以上かだけで、
//! トラック D は音の高さを持たない（`%noise_period` で決める）。

pub use pikopiko_runtime::synth::apu2a03::{Apu2a03Config, Apu2a03Synth, DEFAULT_CLOCK_HZ};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-2a03.rs"));
}

const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "noise_mode",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "noise_period",
        min: 0,
        max: 15,
        default: 6,
        scope: Scope::Synth,
    },
    // スイープはパルス（トラック A・B）ごとに持つので、トラック単位にする（効果音の割り込みで、
    // 借りたチャンネルだけを BGM の値に戻すため）
    ParamInfo {
        name: "sweep_shift",
        min: 0,
        max: 7,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sweep_period",
        min: 0,
        max: 7,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sweep_neg",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Track,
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
    default: "1789773",
}];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ) as f64;
    // 三角波が最も低く（クロック ÷ 32 ÷ 2048）、パルスが最も高い（タイマー 8 以上の クロック ÷ 16 ÷ 9）
    let lo = hz_to_key(clock / (32.0 * 2048.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(clock / (16.0 * 9.0)).floor().clamp(0.0, 127.0) as u8;
    (lo, hi)
}

pub const APU_2A03: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "2a03",
    aliases: &["apu", "nes", "famicom"],
    max_tracks: 4,
    polyphony: 1,
    tones: &[
        ToneInfo { id: 0 },
        ToneInfo { id: 1 },
        ToneInfo { id: 2 },
        ToneInfo { id: 3 },
    ],
    default_tone: 2,
    unpitched_tones: &[],
    duty_tones: true,
    wave_memory: false,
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
            Box::new(Apu2a03Synth::new(apu2a03_config(cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::apu2a03` の設定に直す。
pub fn apu2a03_config(cfg: &SynthConfig) -> Apu2a03Config {
    Apu2a03Config::new().with_clock_hz(cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(APU_2A03.options[0].default, DEFAULT_CLOCK_HZ.to_string());
    }
}
