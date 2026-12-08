//! 音源。曲が使う音源は `#synth` 指令で選ぶ（既定は `basic`）。
//!
//! 音源は2つの部品でできている。
//!
//! - [`SynthSpec`]：静的な説明。トラック数の上限、音色、パラメータ（`%名前=値`）、
//!   オプション（`#synth 名前 キー=値`）、正しく出せる音域。コンパイル時の検査に使う。
//! - [`Synth`]：音を作る実体。[`SynthSpec::create`] で作り、[`crate::Player`] が駆動する。
//!
//! 新しい音源を足すには、この2つを用意して [`crate::CompileOptions::synths`] に渡す。
//!
//! ファイルの分け方（公開のパスはこのモジュールの直下にそろえてある）：
//!
//! - `spec`：[`SynthSpec`] と、その部品（[`ToneInfo`]・[`ParamInfo`]・[`OptionInfo`]・[`SynthPreset`]）。
//! - `config`：曲が使う音源の設定（[`SynthConfig`]・[`SampleAsset`]・[`WavetableAsset`]・[`WavetableSource`]）。
//! - `knob`：音色を大まかに寄せるつまみ（[`Knob`]）。
//! - `text_key`：説明の文のキー。
//! - [`derived`]：定義から作る音源（既存の音源の上にチャンネル数・音色・パラメータの範囲を絞った型紙）。
//! - `registry`：音源の一覧（[`BUILTIN`]・[`ALL`]）と、一覧から選んで解析・再生・書き出しする口。
//! - [`tones`]：音色集（[`ToneFile`]、音色の一覧と探し方、測る口、利用者の音色集）。
//! - 音源の実体：`ay`・`basic`・`buzzer`（内蔵）と、機能で入る `sn76489`・`apu2a03`・`scc`・`dmg`・`fm4`・`pcm`・`sfx`・`sfx_hd`・`va`。

/// チップの音源の `SynthSpec::params`：ミキサーを組み込むビルドでは、音源の一覧の後ろにトラックのミキサーの
/// パラメータを並べる（`chipmix`）。組み込まないビルドでは音源の一覧のまま。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
macro_rules! chip_params {
    ($own:ident) => {{
        const ALL: [crate::synth::ParamInfo; $own.len() + crate::synth::chipmix::EXTRA] =
            crate::synth::chipmix::params($own);
        &ALL
    }};
}
#[cfg(not(any(feature = "va", feature = "sfx", feature = "sfx-hd")))]
macro_rules! chip_params {
    ($own:ident) => {
        $own
    };
}

/// チップの音源を作る：ミキサーを組み込むビルドでは `chipmix` で包む（`$own` は音源の自分のパラメータの数、
/// `$n` は曲のトラックの数（隠れたトラックを含む））。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
macro_rules! chip_create {
    ($inner:expr, $own:expr, $n:expr, $sr:expr) => {
        crate::synth::chipmix::wrap($inner, $own, $n, $sr)
    };
}
#[cfg(not(any(feature = "va", feature = "sfx", feature = "sfx-hd")))]
macro_rules! chip_create {
    ($inner:expr, $own:expr, $n:expr, $sr:expr) => {{
        let _ = ($own, $n, $sr);
        $inner
    }};
}

mod ay;
mod basic;
mod buzzer;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod chipmix;
mod config;
pub mod derived;
mod knob;
mod registry;
mod spec;
pub(crate) use spec::is_mixer_param;
pub mod text_key;
pub mod tones;
// WAV の読み取り（録音を使う音源が共有する）
#[cfg(any(feature = "va", feature = "pcm"))]
pub(crate) mod wavfile;
// 音源 `fm4`（16 ビット機向けの 4 オペレーター FM 音源）
#[cfg(feature = "fm4")]
pub mod fm4;
// 音源 `pcm`（録音を鳴らす 8 ビットの PCM 音源）
#[cfg(feature = "pcm")]
pub mod pcm;
// 音源 `sn76489`（TI SN76489）
#[cfg(feature = "sn76489")]
pub mod sn76489;
// 音源 `2a03`（ファミコンの APU）・`scc`（コナミ SCC）・`dmg`（ゲームボーイの APU）
#[cfg(feature = "apu2a03")]
pub mod apu2a03;
#[cfg(feature = "dmg")]
pub mod dmg;
#[cfg(feature = "scc")]
pub mod scc;
// 効果音音源 `sfx`（レトロ系）。説明はモジュールの中（外にも書くと、中のリンクがこのモジュールから解決される）
#[cfg(feature = "sfx")]
pub mod sfx;
// 効果音音源 `sfx-hd`（現代系）。説明はモジュールの中
#[cfg(feature = "sfx-hd")]
pub mod sfx_hd;
// 拡張音源 `va`（バーチャルアナログのシンセ音源）。説明はモジュールの中
#[cfg(feature = "va")]
pub mod va;

pub use ay::{ay_config, AY_3_8912, YM2149};
pub use tones::ToneFile;

pub use basic::{basic_param, VoiceBank, BASIC};
pub use buzzer::{buzzer_config, BUZZER};
pub use pikopiko_runtime::synth::ay::{AyConfig, AySynth, AyVariant, Pan};
pub use pikopiko_runtime::synth::buzzer::{BuzzerConfig, BuzzerSynth, Duty, Tone};

/// 音を作る実体。定義はランタイム層の `pikopiko-runtime` にある（`no_std` でも使えるように）。
pub use pikopiko_runtime::Synth;

pub use config::{
    SampleAsset, SampleLoop, SynthConfig, WavetableAsset, WavetableSource, SAMPLE_SLOTS,
    WAVETABLE_EXTRACT_MAX, WAVETABLE_MEMORY_LIMIT, WAVETABLE_SLOTS,
};
pub use knob::{Knob, KNOB_STEPS};
pub use registry::{
    all, compile, create, create_builtin, create_for_song, find, options, player, render, ALL,
    BUILTIN,
};
pub use spec::{
    CheckSample, CheckWavetable, OptionInfo, OptionKind, ParamInfo, Scope, SynthPreset, SynthSpec,
    ToneInfo,
};

/// 周波数から MIDI ノート番号（小数）を求める。
pub(crate) fn hz_to_key(hz: f64) -> f64 {
    69.0 + 12.0 * (hz / 440.0).log2()
}
