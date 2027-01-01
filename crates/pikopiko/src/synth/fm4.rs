//! 16 ビット機向けの 4 オペレーター FM 音源 `fm4`（架空のチップ）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::fm4` にある（マイコンでも動くように、整数だけで作る）。
//!
//! FM 6 チャンネル（トラック A〜F）、1 チャンネル 4 オペレーター、OPN 系と同じ 8 つのアルゴリズムと
//! エンベロープ。音色は内蔵の `@0`〜`@7`（サイン波・エレクトリックピアノ・ベース・ブラス・ベル・オルガン・
//! ストリングス・リード）。オペレーターごとの SSG-EG（`%ssg1`〜`%ssg4`）と音程のずれ（`%sd1`〜`%sd4`、
//! FM 音源の 3 チャンネル目の特殊モードの代わり）はトラックの値で書く。PSG は持たないので、PSG と組み合わせるときは範囲つきの `#synth` で
//! `sn76489` などと並べる。

pub use pikopiko_runtime::synth::fm4::{
    Fm4Config, Fm4Synth, OpParams, Patch, CHANNELS, DEFAULT_CLOCK_HZ, TONES,
};

use super::{
    numbered_tones, pitched_key_range, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig,
    SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-fm4.rs"));
}

/// パラメータの並びは `pikopiko_runtime::synth::fm4::param` の番号と同じ（`params_match_runtime` が見張る）。
const PARAMS: &[ParamInfo] = &[
    ParamInfo {
        name: "pan",
        min: 0,
        max: 16,
        default: 8,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "lfo",
        min: 0,
        max: 8,
        default: 0,
        scope: Scope::Synth,
    },
    ParamInfo {
        name: "ams",
        min: 0,
        max: 3,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "pms",
        min: 0,
        max: 7,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "bits",
        min: 9,
        max: 14,
        default: 14,
        scope: Scope::Synth,
    },
    // SSG-EG とオペレーターごとの音程のずれ（オペレーター 1〜4 の順。番号は `param::SSG1`・`SD1` から続く）
    ParamInfo {
        name: "ssg1",
        min: 0,
        max: 15,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "ssg2",
        min: 0,
        max: 15,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "ssg3",
        min: 0,
        max: 15,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "ssg4",
        min: 0,
        max: 15,
        default: 0,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sd1",
        min: 0,
        max: 4800,
        default: 2400,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sd2",
        min: 0,
        max: 4800,
        default: 2400,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sd3",
        min: 0,
        max: 4800,
        default: 2400,
        scope: Scope::Track,
    },
    ParamInfo {
        name: "sd4",
        min: 0,
        max: 4800,
        default: 2400,
        scope: Scope::Track,
    },
];

const OPTIONS: &[OptionInfo] = &[OptionInfo {
    name: "clock",
    kind: OptionKind::Range {
        min: 1_000_000,
        max: 20_000_000,
    },
    default: "8000000",
}];

const TONE_LIST: &[ToneInfo] = &numbered_tones::<8>();

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    // 音域の判定は音源の実体にだけ書く（クロックと分周から、レジスタの値に収まる高さ）
    pitched_key_range(&Fm4Synth::new(fm4_config(cfg), 48_000, CHANNELS), CHANNELS)
}

pub const FM4: SynthSpec = SynthSpec {
    texts: text_table::CATALOGS,
    name: "fm4",
    aliases: &[],
    max_tracks: CHANNELS,
    polyphony: 1,
    tones: TONE_LIST,
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: false,
    wave_memory: false,
    fm_patches: true,
    params: chip_params!(PARAMS),
    options: OPTIONS,
    presets: &[],
    knobs: &[],
    tone_files: super::tones::chip::FM4_FILES,
    check_sample: None,
    check_wavetable: None,
    key_range,
    create: |cfg, sr, n| {
        chip_create!(
            Box::new(Fm4Synth::new(fm4_config(cfg), sr, n)),
            PARAMS.len(),
            n,
            sr
        )
    },
};

/// `#synth` の設定を `pikopiko_runtime::synth::fm4` の設定に直す。
pub fn fm4_config(cfg: &SynthConfig) -> Fm4Config {
    Fm4Config::new().with_clock_hz(cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(FM4.options[0].default, DEFAULT_CLOCK_HZ.to_string());
        assert_eq!(FM4.tones.len(), TONES);
    }

    #[test]
    fn params_match_runtime() {
        use pikopiko_runtime::synth::fm4::param;
        let names: Vec<&str> = PARAMS.iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            [
                "pan", "lfo", "ams", "pms", "bits", "ssg1", "ssg2", "ssg3", "ssg4", "sd1", "sd2",
                "sd3", "sd4"
            ]
        );
        assert_eq!(PARAMS[usize::from(param::SSG1)].name, "ssg1");
        assert_eq!(PARAMS[usize::from(param::SD1)].name, "sd1");
        assert_eq!(PARAMS[usize::from(param::SD1)].default, param::SD_CENTER);
        for (name, id) in [
            ("pan", param::PAN),
            ("lfo", param::LFO),
            ("ams", param::AMS),
            ("pms", param::PMS),
            ("bits", param::BITS),
        ] {
            assert_eq!(PARAMS[usize::from(id)].name, name);
        }
    }
}
