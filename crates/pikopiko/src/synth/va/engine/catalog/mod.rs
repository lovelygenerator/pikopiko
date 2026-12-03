//! 音色の番号（`tone`・`ToneClass`）・パラメータの一覧（`param`・`PARAMS`・読む宣言 `ReadsParams`）・音源の説明（`VA`）。
//!
//! 番号と説明は、曲のイベント列・MML・使う側と共有する約束なので、ここの 3 つで決める（新しい番号は末尾に足す）。
//!
//! 部品の項目は `pub(in crate::synth::va::engine)` で、エンジンの中から今までどおりの名前で使う（`engine/mod.rs` が出し直す）。

use super::*;

pub(in crate::synth::va::engine) mod ids;
pub(in crate::synth::va::engine) mod params;
pub(in crate::synth::va::engine) mod spec;

pub use ids::tone;
pub(in crate::synth::va::engine) use ids::{
    tone_class, tone_def, Osc, StackVoicing, StackWave, ToneClass,
};
pub use params::param;
pub(crate) use params::{id16, id8, ReadsParams};
pub(in crate::synth::va::engine) use params::{read_part, ParamView, PartParams, PARAMS};
pub(in crate::synth::va::engine) use spec::UNPITCHED_TONES;
pub use spec::VA;
