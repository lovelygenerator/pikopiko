//! 音の源：旋律の発振器（`osc`・重ね方 `unison`・ウェーブテーブル `wavetable`・取り込んだ表 `wtimport`・
//! 多オペレーターの FM `fmx`・加算合成 `additive`）、ドラム（`drums`・ティンパニ `timpani`）、物理モデル（口 `physical`・
//! 弦 `waveguide`・管 `tube`・リード `reed`・管とリードが共有する部品 `bore`）。1 つの音の流れの最初の段（`pipeline.rs` の `TrackCtx::source`）が呼ぶ部品で、
//! 新しい源はここに足す。
//!
//! 部品の項目は `pub(in crate::synth::va::engine)` で、エンジンの中から今までどおりの名前で使う（`engine/mod.rs` が出し直す）。

use super::*;

pub(in crate::synth::va::engine) mod additive;
pub(in crate::synth::va::engine) mod bore;
pub(in crate::synth::va::engine) mod drums;
pub(in crate::synth::va::engine) mod fmx;
pub(in crate::synth::va::engine) mod osc;
pub(in crate::synth::va::engine) mod physical;
pub(in crate::synth::va::engine) mod reed;
pub(in crate::synth::va::engine) mod timpani;
pub(in crate::synth::va::engine) mod tube;
pub(in crate::synth::va::engine) mod unison;
pub(in crate::synth::va::engine) mod waveguide;
pub(in crate::synth::va::engine) mod wavetable;
pub(in crate::synth::va::engine) mod wtimport;

pub(in crate::synth::va::engine) use additive::*;
pub(in crate::synth::va::engine) use drums::{strike_phases, DrumState};
pub(in crate::synth::va::engine) use fmx::*;
pub(in crate::synth::va::engine) use osc::*;
pub(in crate::synth::va::engine) use physical::*;
pub(in crate::synth::va::engine) use reed::*;
pub(in crate::synth::va::engine) use timpani::*;
pub(in crate::synth::va::engine) use tube::*;
pub(in crate::synth::va::engine) use unison::*;
pub(in crate::synth::va::engine) use waveguide::*;
pub(in crate::synth::va::engine) use wavetable::{
    warp, UserWave, Wavetables, COLS as WT_COLS, TABLES as WT_TABLES,
};
