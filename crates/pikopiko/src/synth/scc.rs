//! Konami SCC（コナミの MSX 用カートリッジの波形メモリ音源）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::scc` にある（マイコンでも動くように）。
//!
//! 5 チャンネル（トラック A〜E）。各チャンネルが 32 サンプルの符号つき 8 ビットの波形を持ち、
//! `@wave 名前 = 値×32`（`@n` で指す）で自作の波形に差し替えられる。音色番号 `@n` に
//! 内蔵の波形（0 = 正弦波、1 = 三角波、2 = のこぎり波、3 = 矩形波（既定）、4 = パルス 25%、
//! 5 = パルス 12.5%、6 = オルガン、7 = 奇数倍音）も使える。音量は 4 ビット（0〜15）、
//! 周期は 12 ビット。実機では 5 チャンネル目が 4 チャンネル目と波形を共有するが、
//! 既定では独立にし、`%share=1` で実機と同じにできる。

pub use pikopiko_runtime::synth::scc::{SccConfig, SccSynth, DEFAULT_CLOCK_HZ};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-scc.rs"));
}

const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "share",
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
    default: "3579545",
}];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ) as f64;
    // 周期は 12 ビット（1〜4096）。周波数 = クロック ÷ (32 × 周期)
    let lo = hz_to_key(clock / (32.0 * 4096.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(clock / 32.0).floor().clamp(0.0, 127.0) as u8;
    (lo, hi)
}

pub const SCC: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "scc",
    aliases: &["k051649", "konami-scc"],
    max_tracks: 5,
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
    default_tone: 3,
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
            Box::new(SccSynth::new(scc_config(cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::scc` の設定に直す。
pub fn scc_config(cfg: &SynthConfig) -> SccConfig {
    SccConfig::new().with_clock_hz(cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(SCC.options[0].default, DEFAULT_CLOCK_HZ.to_string());
    }
}
