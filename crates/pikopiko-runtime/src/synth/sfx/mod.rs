//! 効果音音源 `sfx`（レトロ系）の合成エンジン。
//!
//! sfxr / bfxr の系統の効果音（コイン、レーザー、爆発、パワーアップ、ダメージ、ジャンプ、
//! 選択音）を、パラメータ 1 組から作る。MML を知らない。整数だけで計算し、ヒープを使わないので
//! `no_std` のマイコンでも動く。同じパラメータ・サンプルレートなら、どの機種でも同じ音になる。
//! MML の音源 `#synth sfx`（解析と音源の説明）は PC 側の `pikopiko`（`sfx` 機能）にある。
//!
//! MML の音源のトラック 1 本分の音の作り方（[`SfxChannel`]）はここに置き、PC の音源とマイコンの音源
//! [`SfxSynth`]（`pikopiko build` で作ったイベント列バイナリを [`crate::binary::Sequencer`] で鳴らす）が共有する。
//!
//! ```
//! use pikopiko_runtime::synth::sfx::{generate, render_mono, Category};
//! let p = generate(Category::Laser, 42);
//! let mut buf = [0i16; 44_100];
//! let n = render_mono(&p, 44_100, &mut buf);
//! assert!(n > 0);
//! ```
//!
//! パラメータはテキスト（`@n %名前=値 …`）と相互に変換でき（[`SfxParams::write_text`]、
//! [`SfxParams::parse`]）、MML・エディタ・AI の間でそのまま受け渡せる。

mod channel;
mod fixed;
mod gen;
mod params;
mod synth;
mod tables;
mod voice;

pub use channel::{fade_frames, pan_gains, SfxChannel, FADE_MS, MAX_TAIL_SECS, PAN_GAINS};

pub use fixed::Rng;
pub use gen::{generate, mutate};
pub use params::{
    id, param_index, wave, Category, ParamDef, ParseError, SfxParams, CENTER, PARAMS,
};
pub use synth::SfxSynth;
#[cfg(feature = "alloc")]
pub use voice::render_vec;
pub use voice::{render_mono, Voice};
