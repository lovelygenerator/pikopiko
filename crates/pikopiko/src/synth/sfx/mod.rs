//! PikoPiko の効果音音源 `sfx`（レトロ系）。
//!
//! sfxr / bfxr の系統の効果音（コイン、レーザー、爆発、パワーアップ、ダメージ、ジャンプ、
//! 選択音）を、パラメータ 1 組から作る。2 つの層でできている。
//!
//! 1. **合成エンジン**（[`SfxParams`]、[`Voice`]、[`render_mono`]、[`generate`]、[`mutate`]）：
//!    `pikopiko-runtime` の `synth::sfx`（`sfx` 機能）。MML を知らない。整数だけで計算し、
//!    ヒープを使わないので `no_std` のマイコンでも動く。ここからも同じ名前で使える。
//! 2. **音源**：`#synth sfx` で選べる MML の音源。
//!    音符 1 つで効果音を頭から 1 回鳴らし（ワンショット）、音符の高さで音程をずらす
//!    （`o4 c` が `%freq` の高さ）。音色 `@n` がカテゴリのプリセットで、`%` で上書きする。
//!
//! ```
//! // MML で
//! let src = "#synth sfx\nA @0 o4 c4 @1 %freq=96 c4 @2 o3 c2";
//! let (song, diags) = pikopiko::synth::compile(src);
//! assert!(diags.is_empty(), "{diags:?}");
//! let pcm = pikopiko::synth::render(&song.unwrap(), 44_100, 0);
//! assert!(!pcm.is_empty());
//! // Rust の API で（MML なし、ヒープなし）
//! use pikopiko::synth::sfx::{generate, render_mono, Category};
//! let p = generate(Category::Laser, 42);
//! let mut buf = [0i16; 44_100];
//! let n = render_mono(&p, 44_100, &mut buf);
//! assert!(n > 0);
//! ```
//!
//! パラメータはテキスト（`@n %名前=値 …`）と相互に変換でき（[`SfxParams::write_text`]、
//! [`SfxParams::parse`]）、MML・エディタ・AI の間でそのまま受け渡せる。

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明・エラーの文）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-sfx.rs"));
}

mod adapter;
mod mix;
pub mod presets;

pub use pikopiko_runtime::synth::sfx::*;

pub use adapter::{SfxSynth, SFX};

/// 効果音全体をステレオで書き出す（PC 用。パンとトラックのミキサー（全体のリミッターなど）を含み、音源で
/// `v15` で鳴らしたときと同じ音）。長さは合成エンジンが鳴り終わるまでとミキサーの余韻。
///
/// 合成エンジンだけの音（整数・モノラル。マイコンと同じ音）は [`render_mono`]・[`render_vec`]。こちらは音源と
/// 同じトラックのミキサーを 1 トラックで通す。マスターのリミッターの先読みの分だけ音が遅れて出るので、
/// その分を頭から削って、鳴らし始めをそろえる。
pub fn render(p: &SfxParams, sample_rate: u32) -> Vec<[f32; 2]> {
    let sr = sample_rate.max(1);
    let mut voice = Voice::new();
    let mut mixer = crate::mixer::TrackMixer::new(sr, 1);
    let mut tp = crate::mixer::param::defaults(false);
    let sp = crate::mixer::attach::synth_defaults();
    mix::apply_patch(p, &mut tp);
    voice.start(p, sr, 0);
    let bpm = 120.0;
    let tail = mixer.tail_secs(0.0, core::iter::once(&tp[..]), &sp, bpm);
    let tail = (tail * sr as f32) as usize;
    let lat = mixer.latency_frames() as usize;
    let mut out = Vec::with_capacity(voice.remaining() as usize + tail);
    let mut step = |s: f32| {
        mixer.process(
            |_| Some(crate::mixer::Strip::plain([s, s], &tp)),
            &sp,
            u32::MAX,
            bpm,
        )
    };
    // 合成エンジンは `min_freq` などで見積もりより早く鳴り終わることがあるので、鳴っている間だけ進め、
    // その後にミキサーの余韻を足す
    while voice.is_active() {
        out.push(step(voice.next_sample() as f32 / 32768.0));
    }
    for _ in 0..tail + lat {
        out.push(step(0.0));
    }
    out.drain(..lat.min(out.len()));
    out
}
