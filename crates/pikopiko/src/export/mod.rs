//! Export: songs to other forms (the event-stream binary for microcontrollers, WAV).
//!
//! # 書き出し（曲 → 別の形）
//!
//! 曲（[`Song`](crate::Song)）や作った音を、ほかの場所で使う形にする部品をまとめる。
//!
//! - [`binary`]：マイコンなどのランタイム（`pikopiko-runtime` の `Sequencer`）で鳴らす
//!   イベント列バイナリにする。
//! - [`vgm`]（`vgm` 機能）：AY-3-8912 / YM2149 の曲を VGM（レジスタの書き込みの記録）にする。
//! - [`wav`]：16bit PCM ステレオの WAV にする（外部クレートなし）。
//!
//! どちらも曲を作ったあとに一度だけ動く処理で、オーディオスレッドからは呼ばない。

pub mod binary;
#[cfg(feature = "vgm")]
pub mod vgm;
pub mod wav;
