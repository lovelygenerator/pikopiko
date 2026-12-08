//! `buzzer` 音源：圧電ブザー（パッシブブザー）を PWM で鳴らすマイコン向けの説明。
//! 音を作る実体は `no_std` の `pikopiko_runtime::synth::buzzer`。

use super::{OptionInfo, OptionKind, ParamInfo, Scope, SynthConfig, SynthSpec, ToneInfo};
use pikopiko_runtime::synth::buzzer::{
    BuzzerConfig, BuzzerSynth, DEFAULT_SLOT_MS, MAX_CHANNELS, SLOT_MS_RANGE,
};

pub const BUZZER: SynthSpec = SynthSpec {
    texts: crate::text_table::CATALOGS,
    name: "buzzer",
    aliases: &["beep"],
    max_tracks: MAX_CHANNELS,
    polyphony: 1,
    tones: &[ToneInfo { id: 0 }, ToneInfo { id: 1 }, ToneInfo { id: 2 }],
    default_tone: 0,
    unpitched_tones: &[],
    duty_tones: true,
    wave_memory: false,
    fm_patches: false,
    params: &[ParamInfo {
        name: "alias",
        min: 0,
        max: 1,
        default: 0,
        scope: Scope::Synth,
    }],
    options: &[OptionInfo {
        name: "slot",
        kind: OptionKind::Range {
            min: SLOT_MS_RANGE.0,
            max: SLOT_MS_RANGE.1,
        },
        default: "16",
    }],
    presets: &[],
    knobs: &[],
    tone_files: crate::synth::tones::chip::BUZZER_FILES,
    check_sample: None,
    check_wavetable: None,
    key_range: |_| (0, 127),
    create: |cfg, sr, n| Box::new(BuzzerSynth::new(buzzer_config(cfg), sr, n)),
};

/// `#synth` の設定を `pikopiko_runtime::synth::buzzer` の設定に直す。
pub fn buzzer_config(cfg: &SynthConfig) -> BuzzerConfig {
    BuzzerConfig::new().with_slot_ms(cfg.get_u32("slot").unwrap_or(DEFAULT_SLOT_MS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_option_matches_runtime() {
        assert_eq!(BUZZER.options[0].default, DEFAULT_SLOT_MS.to_string());
    }
}
