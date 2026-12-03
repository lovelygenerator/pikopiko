//! `sfx-hd` のプリセット。`va`・`sfx` と同じく、本体のマクロ（`$名前 = ...`）で使う。
//!
//! ```
//! use pikopiko::synth::sfx_hd::presets;
//! let p = presets::find("hd_explosion_big").unwrap();
//! let src = format!("#synth sfx-hd\n{}\nA $hd_explosion_big o3 c2", p.macro_line());
//! let (song, diags) = pikopiko::synth::compile(&src);
//! assert!(diags.is_empty(), "{diags:?}");
//! ```
//!
//! プリセットは組み込みの音色集（`#include "@sfx-hd/<カテゴリ>"`、[`crate::synth::tones::sfx_hd`]）の音色と
//! 同じもので、中身の正本は音色集のファイル（`tones/sfx-hd/*.mml`）。
//!
//! 名前は `sfx` のプリセットと区別できるよう `hd_` で始める（同じ曲で両方のマクロを並べても
//! ぶつからない）。

/// 1 つのプリセット（本体の [`crate::synth::SynthPreset`]）。
pub use crate::synth::SynthPreset as Preset;

/// プリセットの種類（[`Preset::kind`] の値）。
pub mod kind {
    pub const SHOOT: &str = "shoot";
    pub const EXPLOSION: &str = "explosion";
    pub const HIT: &str = "hit";
    pub const PICKUP: &str = "pickup";
    pub const UI: &str = "ui";
    pub const MOVE: &str = "move";
    pub const POWERUP: &str = "powerup";
}

const fn preset(
    name: &'static str,
    kind: &'static str,
    body: &'static str,
    defs: &'static [&'static str],
) -> Preset {
    Preset {
        name,
        kind,
        body,
        defs,
    }
}

/// すべてのプリセット。組み込みの音色集（`tones/sfx-hd/*.mml`、[`crate::synth::tones::sfx_hd::FILES`]）の
/// 音色をファイルの順・書いた順に並べたもので、ビルドのとき `build.rs` が作る。種類はファイル名（効果音の
/// カテゴリ）。音色を直すときは音色集のファイルを直す（ここには中身を書かない）。
pub const PRESETS: &[Preset] = include!(concat!(env!("OUT_DIR"), "/sfx-hd-presets.rs"));

/// 名前でプリセットを探す。
pub fn find(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}
