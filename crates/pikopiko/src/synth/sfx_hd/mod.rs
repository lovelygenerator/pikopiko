//! PikoPiko の効果音音源 `sfx-hd`（現代系）。
//!
//! 層を重ねた厚い効果音（レーザー、ブラスター、爆発、打撃、アイテム、UI 音、風切り音、
//! チャージ、電撃）を作る。1 つの音（パッチ）は 4 つの層の和で、層ごとに音源（正弦波・三角波・
//! 鋸歯状波・矩形波・ノイズ・金属音）、音量のエンベロープ、音の高さの掃引、フィルター
//! （周波数の掃引つき）、遅れを持つ。歪み・音量・パン・リバーブ・リミッターは、音源によらないトラックのミキサーがかける。
//!
//! 2 つの層でできている（レトロ系の `sfx` と同じ形）。
//!
//! 1. **合成エンジン**（[`HdParams`]、[`Voice`]、[`render`]、[`render_mono`]、[`generate`]、
//!    [`mutate`]）：MML を知らない。浮動小数点で計算し、三角関数・指数関数は `libm` で
//!    計算するので、同じパラメータ・サンプルレートなら機種をまたいで同じ音になる。
//! 2. **音源**：`#synth sfx-hd` で選べる MML の音源。音符 1 つで効果音を頭から 1 回鳴らし、
//!    音符の高さで音程とフィルターをずらす（`o4 c` が基準）。音色 `@n` がカテゴリのプリセット。
//!
//! ```
//! // MML で
//! let src = "#synth sfx-hd\nA @0 o4 c4 @2 o3 c2";
//! let (song, diags) = pikopiko::synth::compile(src);
//! assert!(diags.is_empty(), "{diags:?}");
//! let pcm = pikopiko::synth::render(&song.unwrap(), 44_100, 0);
//! assert!(!pcm.is_empty());
//!
//! // Rust の API で
//! use pikopiko::synth::sfx_hd::{generate, render, Category};
//! let p = generate(Category::Blaster, 42);
//! let stereo = render(&p, 44_100);
//! assert!(!stereo.is_empty());
//! ```

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明・エラーの文）。機能を入れたときだけ入る。
#[allow(dead_code)]
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-sfx-hd.rs"));
}

mod adapter;
mod gen;
/// 決定的な数学関数（`libm`）。音源共通の部品から使う。
use pikopiko_runtime::kit::m;
mod engine;
mod mix;
mod params;
pub mod presets;

pub use adapter::{SfxHdSynth, SFX_HD};
pub use engine::Voice;
pub use gen::{generate, mutate, Rng};
pub use params::{
    layer, layer_param, master, param_index, source, Category, HdParams, ParamDef, ParseError,
    COUNT, LAYERS, LAYER_PARAMS, PARAMS,
};

use engine::Track;

/// 効果音全体をステレオで書き出す（歪み・音量・パン・リバーブの余韻・リミッターを含む。音源で
/// `v15` で鳴らしたときと同じ音）。長さは [`HdParams::length_samples`] とミキサーの余韻。
///
/// 音源と同じトラックのミキサーを 1 トラックで使う。マスターのリミッターの先読みの分だけ音が遅れて出るので、
/// その分を頭から削って、鳴らし始めをそろえる。
pub fn render(p: &HdParams, sample_rate: u32) -> Vec<[f32; 2]> {
    let sr = sample_rate.max(1);
    let mut track = Track::new(sr);
    let mut mixer = crate::mixer::TrackMixer::new(sr, 1).with_rev_gain(mix::REV_GAIN);
    let mut tp = crate::mixer::param::defaults(false);
    let mut sp = mix::synth_defaults();
    mix::apply_patch(p, &mut tp, &mut sp);
    track.start(p, 0.0);
    let bpm = 120.0;
    let tail = mixer.tail_secs(0.0, core::iter::once(&tp[..]), &sp, bpm);
    let len = p.length_samples(sr) as usize + (tail * sr as f32) as usize;
    let lat = mixer.latency_frames() as usize;
    (0..len + lat)
        .map(|_| {
            let s = track.next(1.0);
            mixer.process(
                |_| Some(crate::mixer::Strip::plain([s, s], &tp)),
                &sp,
                u32::MAX,
                bpm,
            )
        })
        .skip(lat)
        .collect()
}

/// [`render`] を左右の平均でモノラルにしたもの（前もって音にして持つとき、大きさが半分になる）。
pub fn render_mono(p: &HdParams, sample_rate: u32) -> Vec<f32> {
    render(p, sample_rate)
        .into_iter()
        .map(|[l, r]| (l + r) * 0.5)
        .collect()
}
