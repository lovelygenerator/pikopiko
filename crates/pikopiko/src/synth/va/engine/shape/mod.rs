//! 源の後の音作りと変調：フィルター（`filter`）、エンベロープ（`env`）とその段の曲がり具合（`curve`）、強弱による柔らかさ（`softness`）、変調（LFO・スロット・マクロ `mods`、
//! ステップ変調・MSEG `seqmod`）、音程の小さな変化（`pitch`）、弦楽器の胴の共鳴（`strings`）、
//! エンベロープの形を画面に描くための値（`graph`。これだけ公開の口）。
//!
//! 部品の項目は `pub(in crate::synth::va::engine)` で、エンジンの中から今までどおりの名前で使う（`engine/mod.rs` が出し直す）。

use super::*;

pub(in crate::synth::va::engine) mod curve;
pub(in crate::synth::va::engine) mod env;
pub(in crate::synth::va::engine) mod filter;
pub(in crate::synth::va::engine) mod graph;
pub(in crate::synth::va::engine) mod mods;
pub(in crate::synth::va::engine) mod pitch;
pub(in crate::synth::va::engine) mod seqmod;
pub(in crate::synth::va::engine) mod softness;
pub(in crate::synth::va::engine) mod strings;

pub(in crate::synth::va::engine) use curve::*;
pub(in crate::synth::va::engine) use env::*;
pub(in crate::synth::va::engine) use filter::*;
pub(in crate::synth::va::engine) use mods::*;
pub(in crate::synth::va::engine) use pitch::*;
pub(in crate::synth::va::engine) use seqmod::*;
pub(in crate::synth::va::engine) use softness::*;
pub(in crate::synth::va::engine) use strings::*;
