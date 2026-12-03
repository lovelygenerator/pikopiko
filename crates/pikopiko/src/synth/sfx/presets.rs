//! `sfx` のプリセット。`va` と同じく、本体のマクロ（`$名前 = ...`）で使う。
//!
//! 中身は音色 `@n`（カテゴリ）と `%` パラメータの並び。曲の先頭にマクロとして書き、
//! トラックで `$名前` と呼ぶ。呼んだ後に `%` を書けば値を上書きできる。
//!
//! プリセットは組み込みの音色集（`#include "@sfx/<カテゴリ>"`、[`crate::synth::tones::sfx`]）の音色と
//! 同じもので、中身の正本は音色集のファイル（`tones/sfx/*.mml`）。
//!
//! ```
//! use pikopiko::synth::sfx::presets;
//! let p = presets::find("laser_heavy").unwrap();
//! let src = format!("#synth sfx\n{}\nA $laser_heavy %vol=40 o4 c4", p.macro_line());
//! let (song, diags) = pikopiko::synth::compile(&src);
//! assert!(diags.is_empty(), "{diags:?}");
//! ```

/// 1 つのプリセット（本体の [`crate::synth::SynthPreset`]）。
pub use crate::synth::SynthPreset as Preset;

/// プリセットの種類（[`Preset::kind`] の値）。
pub mod kind {
    pub const PICKUP: &str = "pickup";
    pub const SHOOT: &str = "shoot";
    pub const EXPLOSION: &str = "explosion";
    pub const POWERUP: &str = "powerup";
    pub const HIT: &str = "hit";
    pub const JUMP: &str = "jump";
    pub const UI: &str = "ui";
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

/// すべてのプリセット。組み込みの音色集（`tones/sfx/*.mml`、[`crate::synth::tones::sfx::FILES`]）の音色を
/// ファイルの順・書いた順に並べたもので、ビルドのとき `build.rs` が作る。種類はファイル名（効果音の
/// カテゴリ）。音色を直すときは音色集のファイルを直す（ここには中身を書かない）。
pub const PRESETS: &[Preset] = include!(concat!(env!("OUT_DIR"), "/sfx-presets.rs"));

/// 名前でプリセットを探す。
pub fn find(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}
