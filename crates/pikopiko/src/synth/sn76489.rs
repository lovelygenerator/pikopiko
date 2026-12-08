//! Texas Instruments SN76489（マスターシステム・メガドライブ・ゲームギア・BBC Micro などの PSG）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::sn76489` にある（マイコンでも動くように）。
//!
//! 矩形波 3 チャンネル（トラック A〜C）とノイズ 1 チャンネル（トラック D）、10 ビットの分周、
//! 4 ビット・2dB 刻みの減衰を持つ。実機と同じく 4 つ目のトラックがノイズで、音の高さを持たない
//! （`o4 c` などの音の高さは無視され、音量だけが効く）。ノイズの種類と速さは `%noise_mode`・`%noise_rate`。

pub use pikopiko_runtime::synth::sn76489::{Sn76489Config, Sn76489Synth, DEFAULT_CLOCK_HZ};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-sn76489.rs"));
}

const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "noise_mode",
        min: 0,
        max: 1,
        default: 1,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "noise_rate",
        min: 0,
        max: 3,
        default: 1,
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
    default: "3579545",
}];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ) as f64;
    // 分周値は 10 ビット（1〜1023）
    let lo = hz_to_key(clock / (32.0 * 1023.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(clock / 32.0).floor().clamp(0.0, 127.0) as u8;
    (lo, hi)
}

pub const SN76489: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "sn76489",
    aliases: &["sn76496", "psg"],
    max_tracks: 4,
    polyphony: 1,
    tones: &[ToneInfo { id: 0 }],
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: false,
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
            Box::new(Sn76489Synth::new(sn76489_config(cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::sn76489` の設定に直す。
pub fn sn76489_config(cfg: &SynthConfig) -> Sn76489Config {
    Sn76489Config::new().with_clock_hz(cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(SN76489.options[0].default, DEFAULT_CLOCK_HZ.to_string());
    }
}
