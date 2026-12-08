//! マイコンでも動く音源（`no_std`・ヒープなし）。使う音源を機能で選ぶ。
//!
//! MML の `#synth` での選び方と説明（`SynthSpec`）は PC 側の `pikopiko` にある。

#[cfg(feature = "apu2a03")]
pub mod apu2a03;
#[cfg(feature = "ay")]
pub mod ay;
#[cfg(feature = "buzzer")]
pub mod buzzer;
#[cfg(any(
    feature = "ay",
    feature = "sn76489",
    feature = "apu2a03",
    feature = "scc",
    feature = "dmg",
    feature = "fm4",
    feature = "pcm"
))]
pub mod common;
#[cfg(feature = "dmg")]
pub mod dmg;
#[cfg(feature = "fm4")]
pub mod fm4;
#[cfg(feature = "pcm")]
pub mod pcm;
#[cfg(feature = "scc")]
pub mod scc;
#[cfg(feature = "sfx")]
pub mod sfx;
#[cfg(feature = "sn76489")]
pub mod sn76489;
