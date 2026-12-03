//! # ミキサー
//!
//! 音を混ぜる層。音を作る部分（音源）と混ぜる部分（ミキサー）を分け、ミキサーを音源によらず共通にする。
//! 曲の中のトラックと、ゲーム全体の曲・録音を、同じ部品と同じ木構造で混ぜることを目指している（DAW・FMOD と同じ考え方）。
//!
//! 公開しているのは、曲・録音を混ぜてゲーム全体の音にするミキサー（`mixer` 機能。`Mixer`・`MixerHandle`・
//! `Clip`・`BusId` など。出力デバイスへ出すのは `crate::output`）。曲の中のトラックを混ぜる部品は、使う音源
//! （`va`・`sfx`・`sfx-hd`）の機能で組み込み、まだ公開しない（ゲーム全体のミキサーとまとめるときに決める）。
//!
//! 曲の中のトラックのミキサーの中身：
//! - `fx`：エフェクト（インサート・センド・マスター）。チャンネルのチェーン（`FxChain`）とセンド（`SendBus`）
//! - `dsp`：エフェクトと音源が共有する DSP の部品（遅延線・状態変数フィルター・2 倍のレートなど）
//! - `param`：ミキサーのパラメータの番号（`va` の番号と同じ）・情報（`INFO`）と、読む番号の宣言（`ReadsParams`）
//! - `TrackMixer`：トラックごとの音を受けて混ぜる本体（`sfx`・`sfx-hd` が使う。`va` は段階 4 で載せる）
//! - `attach`：効果音の音源のパラメータの一覧の後ろに、ミキサーのパラメータを並べる部品
//!
//! 守っている約束：混ぜる処理・エフェクトの処理でメモリを確保しない（作るときにだけ確保する）。三角関数・指数関数は
//! `m`（`libm`）だけを使い、機種をまたいで同じ音にする。このモジュールは音源（`synth::va` など）を参照しない
//! （音源がミキサーを使う向き）。

// `va` だけが使う部品（弦の共鳴の弦の表・一部のフィルターの出力など）と効果音の音源だけが使う部品（`attach`）は、
// 片方の機能だけのビルドでは使われない
#![cfg_attr(
    not(all(feature = "va", any(feature = "sfx", feature = "sfx-hd"))),
    allow(dead_code, unused_imports)
)]

#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod attach;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd", feature = "mixer"))]
pub(crate) mod dsp;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod fx;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd", feature = "mixer"))]
pub(crate) mod limiter;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd", feature = "mixer"))]
pub(crate) mod pan;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod param;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod rrev;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
mod track;

/// 曲・録音を混ぜてゲーム全体の音にするミキサー（`mixer` 機能）。公開の型はこのモジュールから出し直す。
#[cfg(feature = "mixer")]
pub(crate) mod game;
#[cfg(feature = "mixer")]
pub use game::*;

/// トラックのミキサーのパラメータの説明の表（`locales/synths-mixer-<言語>.ftl`、キーは `mixer-param-<名前>`）。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-track-mixer.rs"));
}

/// トラックのミキサーのパラメータ `name` の説明を `lang` で（なければ英語、それもなければ空）。
/// ミキサーのパラメータでない名前は空。音源の説明（[`crate::synth::SynthSpec::text`]）が、
/// 音源の表にないときに引く。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) fn param_text(name: &str, lang: &str) -> &'static str {
    // 音源と名前が重なるミキサーの値は、一覧に `mix.名前` で並ぶ（チップの音源の `mix.pan`）
    let name = name.strip_prefix("mix.").unwrap_or(name);
    if !param::INFO.iter().any(|p| p.name == name) {
        return "";
    }
    let key = format!("mixer-param-{name}");
    match crate::text::find(text_table::CATALOGS, lang, &key) {
        Some([crate::text::Seg::Lit(t)]) => t,
        _ => "",
    }
}

#[cfg(all(test, feature = "va"))]
pub(crate) use track::TrackMixerReads;
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
pub(crate) use track::{Strip, TrackMixer};

/// 決定的な数学関数（`libm`）。エフェクトと DSP の部品はこれだけを使う。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd", feature = "mixer"))]
pub(crate) use pikopiko_runtime::kit::m;
