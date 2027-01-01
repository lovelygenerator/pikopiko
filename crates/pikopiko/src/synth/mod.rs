//! Synths: their descriptions ([`SynthSpec`]), the list of all synths ([`ALL`]) and the PC-only synths (`va`, `sfx`, `sfx-hd`, `voice` and so on).
//!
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
#[cfg(track_mixer)]
#[allow(unused_macros)] // チップの音源をすべて機能で外したビルドでは使わない
macro_rules! chip_params {
    ($own:ident) => {{
        const ALL: [crate::synth::ParamInfo; $own.len() + crate::synth::chipmix::EXTRA] =
            crate::synth::chipmix::params($own);
        &ALL
    }};
}
#[cfg(not(track_mixer))]
#[allow(unused_macros)]
macro_rules! chip_params {
    ($own:ident) => {
        $own
    };
}

/// チップの音源を作る：ミキサーを組み込むビルドでは `chipmix` で包む（`$own` は音源の自分のパラメータの数、
/// `$n` は曲のトラックの数（隠れたトラックを含む））。
#[cfg(track_mixer)]
#[allow(unused_macros)]
macro_rules! chip_create {
    ($inner:expr, $own:expr, $n:expr, $sr:expr) => {
        crate::synth::chipmix::wrap($inner, $own, $n, $sr)
    };
}
#[cfg(not(track_mixer))]
#[allow(unused_macros)]
macro_rules! chip_create {
    ($inner:expr, $own:expr, $n:expr, $sr:expr) => {{
        let _ = ($own, $n, $sr);
        $inner
    }};
}

#[cfg(feature = "ay")]
mod ay;
pub(crate) mod basic;
#[cfg(feature = "buzzer")]
mod buzzer;
#[cfg(track_mixer)]
pub(crate) mod chipmix;
mod config;
pub mod derived;
mod knob;
mod registry;
#[cfg(track_mixer)]
mod songmix;
mod spec;
pub(crate) use spec::is_mixer_param;
#[cfg_attr(
    not(any(
        feature = "basic",
        feature = "ay",
        feature = "buzzer",
        feature = "apu2a03",
        feature = "scc",
        feature = "dmg",
        feature = "fm4",
        feature = "pcm",
        feature = "voice"
    )),
    allow(unused_imports)
)]
pub(crate) use spec::numbered_tones;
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
// 歌う音源 `voice`（合成の声に旋律と歌詞を歌わせる）。説明はモジュールの中
#[cfg(feature = "voice")]
pub mod voice;

#[cfg(feature = "ay")]
pub use ay::{ay_config, AY_3_8912, YM2149};
pub use tones::ToneFile;

#[cfg(feature = "basic")]
pub use basic::BASIC;
pub use basic::{basic_param, VoiceBank};
#[cfg(feature = "buzzer")]
pub use buzzer::{buzzer_config, BUZZER};
#[cfg(feature = "ay")]
pub use pikopiko_runtime::synth::ay::{AyConfig, AySynth, AyVariant, Pan};
#[cfg(feature = "buzzer")]
pub use pikopiko_runtime::synth::buzzer::{BuzzerConfig, BuzzerSynth, Duty, Tone};

/// 音を作る実体。定義はランタイム層の `pikopiko-runtime` にある（`no_std` でも使えるように）。
pub use pikopiko_runtime::Synth;

pub use config::{
    SampleAsset, SampleLoop, SynthConfig, WavetableAsset, WavetableSource, SAMPLE_SLOTS,
    WAVETABLE_EXTRACT_MAX, WAVETABLE_MEMORY_LIMIT, WAVETABLE_SLOTS,
};
pub use knob::{Knob, KNOB_STEPS};
pub use registry::{
    all, compile, create, create_builtin, create_for_song, default_of, find, missing_synths,
    options, player, player_with, render, ALL, BUILTIN,
};
pub use spec::{
    CheckSample, CheckWavetable, OptionInfo, OptionKind, ParamInfo, Scope, SynthPreset, SynthSpec,
    ToneInfo,
};

/// ランタイムの音源 `synth` が正しい高さで出せる音域（音の高さを持つチャンネルの音域の和）。
///
/// チップの音源の [`SynthSpec::key_range`] が使う。音域の判定（レジスタの値に収まるか）は音源の実体
/// （`pikopiko_runtime` の `Synth::key_range`）だけに書き、翻訳の検査と鳴らす側で同じ答えにする（式を写すと
/// クロックの既定値や分周の違いでずれるため）。ノイズなど音の高さを持たないチャンネルは除く。
#[cfg(any(
    feature = "ay",
    feature = "sn76489",
    feature = "apu2a03",
    feature = "scc",
    feature = "dmg",
    feature = "fm4"
))]
pub(crate) fn pitched_key_range(synth: &dyn pikopiko_runtime::Synth, channels: usize) -> (u8, u8) {
    let mut range: Option<(u8, u8)> = None;
    for ch in (0..channels).filter(|&ch| !synth.is_unpitched(ch)) {
        let (lo, hi) = synth.key_range(ch);
        range = Some(range.map_or((lo, hi), |(a, b)| (a.min(lo), b.max(hi))));
    }
    range.unwrap_or((0, 127))
}
