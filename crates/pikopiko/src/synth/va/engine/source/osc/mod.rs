//! 発振器：メロディの音色ごとの波形（鋸歯状波・パルス・FM など、`melodic`）と、2 つ目の発振器・ノイズの層
//! （`layer`）。スーパーソウの声の表と音の始まりの位相は重ね方（`unison.rs`）に置く。
//!
//! どれも 1 サンプル分の値を返す純粋な計算で、状態（位相）は呼ぶ側（`Channel`・`PolyVoice`）が持つ。

use super::*;

mod layer;
mod melodic;

pub(in crate::synth::va::engine) use layer::*;
pub(in crate::synth::va::engine) use melodic::*;

#[cfg(test)]
mod tests;
