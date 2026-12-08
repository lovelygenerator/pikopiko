//! 16 ビット機向けの 4 オペレーター FM 音源 `fm4`（架空のチップ）。
//!
//! ここにあるのは検査用の説明（[`SynthSpec`]）だけで、音を作る実体は `pikopiko-runtime` の
//! `synth::fm4` にある（マイコンでも動くように、整数だけで作る）。
//!
//! FM 6 チャンネル（トラック A〜F）、1 チャンネル 4 オペレーター、OPN 系と同じ 8 つのアルゴリズムと
//! エンベロープ。音色は内蔵の `@0`〜`@7`（サイン波・エレクトリックピアノ・ベース・ブラス・ベル・オルガン・
//! ストリングス・リード）。PSG は持たないので、PSG と組み合わせるときは範囲つきの `#synth` で
//! `sn76489` などと並べる。

pub use pikopiko_runtime::synth::fm4::{
    Fm4Config, Fm4Synth, OpParams, Patch, CHANNELS, DEFAULT_CLOCK_HZ, TONES,
};

use super::{
    hz_to_key, OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo,
};

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明）。機能を入れたときだけ入る。
#[allow(dead_code)]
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
];

const OPTIONS: &[OptionInfo] = &[OptionInfo {
    name: "clock",
    kind: OptionKind::Range {
        min: 1_000_000,
        max: 20_000_000,
    },
    default: "8000000",
}];

const TONE_LIST: &[ToneInfo] = &[
    ToneInfo { id: 0 },
    ToneInfo { id: 1 },
    ToneInfo { id: 2 },
    ToneInfo { id: 3 },
    ToneInfo { id: 4 },
    ToneInfo { id: 5 },
    ToneInfo { id: 6 },
    ToneInfo { id: 7 },
];

fn key_range(cfg: &SynthConfig) -> (u8, u8) {
    let clock = cfg.get_u32("clock").unwrap_or(DEFAULT_CLOCK_HZ) as f64;
    // F ナンバー（11 ビット）とブロック（3 ビット）で表せる高さ：周波数 = (fnum << block) × クロック ÷ 144 ÷ 2^21
    let hz = |two_inc: f64| two_inc * clock / 144.0 / (1u64 << 21) as f64;
    let lo = hz_to_key(hz(1.0)).ceil().clamp(0.0, 127.0) as u8;
    let hi = hz_to_key(hz((2047u64 << 7) as f64))
        .floor()
        .clamp(0.0, 127.0) as u8;
    (lo, hi)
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
        assert_eq!(names, ["pan", "lfo", "ams", "pms", "bits"]);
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
