//! PikoPiko の拡張音源 `va`（Virtual Analog＝アナログシンセを模したシンセ音源）。
//!
//! 差し替え口（`SynthSpec` と `Synth`）だけを使う、シンセ音楽向けの音源（最初の用途はトランス）。
//! `va` 機能で入り、MML で `#synth va` と書くと選べる。CLI・MCP では既定で入る。
//! 解析・再生・書き出しは [`crate::synth::compile`]・[`crate::synth::player`]・
//! [`crate::synth::render`]（内蔵の音源と機能で入れた拡張音源の一覧 [`crate::synth::ALL`] を使う）。
//!
//! ```
//! let src = "#synth va\nA t138 @1 o4 l8 c e g >c<";
//! let (song, diags) = pikopiko::synth::compile(src);
//! assert!(diags.is_empty(), "{diags:?}");
//! let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
//! assert!(!pcm.is_empty());
//! ```

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明・エラーの文）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-va.rs"));
}

mod dsp;
/// 決定的な数学関数（`libm`）。音源共通の部品から使う。
use pikopiko_runtime::kit::m;
pub mod dx7;
pub mod engine;
pub mod presets;
pub mod sample;

use std::sync::Arc;

use crate::{Command, Song};
pub use engine::{
    envelope_shape, envelope_window, wavetables_built, EnvKind, EnvShape, VaSynth, VA,
};
pub use sample::{DrumSample, SampleError};

/// [`crate::synth::render`] と同じだが、`solo` を指定するとそのトラック（番号）だけを鳴らす。パートごとの書き出し用。
/// リバーブとディレイは、そのトラックが送った分だけが鳴る。長さは [`crate::synth::render`] と同じ（余韻を含む）。
pub fn render_solo(song: &Song, sample_rate: u32, loops: u32, solo: Option<u8>) -> Vec<[f32; 2]> {
    let mut p = crate::synth::player(Arc::new(song.clone()), sample_rate);
    p.handle(Command::SetSolo(solo));
    if loops > 0 {
        p.handle(Command::SetLooping(true));
        p.handle(Command::SetLoopLimit(Some(loops)));
    }
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 1024];
    while !p.is_finished() {
        let n = p.render_counted(&mut buf);
        out.extend_from_slice(&buf[..n]);
    }
    out
}
