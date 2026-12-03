//! 音源（`va`・`sfx`・`sfx-hd`・チップ音源）が共通に使う部品。計算を変えると各音源の音が変わるので、
//! 変えるときは各音源の決定性のテスト（`pikopiko` の `tests/va/determinism.rs`・
//! `sfx_determinism.rs`・`sfx_hd_determinism.rs` のハッシュ）を確かめる。
//!
//! - [`Blep`]：帯域制限した段差（2 点の polyBLEP。チップ音源の折り返しを減らす）。`no_std`・確保なし
//! - [`Rng`]：シード固定の乱数（xorshift64*、シードは splitmix64 で混ぜる）。`no_std`・確保なし
//! - [`m`]：`libm` による決定的な三角関数・指数関数（`libm` 機能）
//! - [`dsp::Svf`]：状態変数フィルター（TPT、`libm` 機能）
//! - `testing`：確保を数えるテスト用のグローバルアロケータ（`testing` 機能、std が要る。テスト専用で、
//!   文書には出さない。`dev-dependencies` からだけ使う）
//!
//! ランタイム層のほかの部品と同じく、`testing` 以外は `no_std` で
//! ヒープを使わない。

pub(crate) mod blep;
#[cfg(feature = "libm")]
pub mod dsp;
#[cfg(feature = "libm")]
pub mod m;
mod rng;
/// テスト専用（`testing` 機能、std が要る）。利用者の API ではないので、文書には出さない。
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing;

pub use blep::Blep;
pub use rng::Rng;
