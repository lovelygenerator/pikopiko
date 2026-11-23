//! 音色集の音色を試聴フレーズで鳴らして測る口と、似すぎの判定の比べる相手。
//!
//! 音色を試聴フレーズで鳴らして測るのは [`crate::report::tone`]。音色集の音色は種類が測る種類
//! （[`Category`]）と同じ名前なので、[`audition_mml`]・[`report`] でそのまま測れる。
//!
//! 新しい音色を作るとき、既存の音色と似すぎていないかを [`compare`] で確かめる（同じ種類の音色集の
//! 音色とプリセットを相手に [`tone::similar`]）。生成AI がパラメータを少し変えただけの候補を並べるのを
//! 防ぐため。
//!
//! 音色の一覧と探し方（引くだけで鳴らさない部分）は [`super::catalog`]。
//!
//! ```
//! # #[cfg(feature = "va")] {
//! use pikopiko::synth::tones;
//!
//! let t = tones::find(&pikopiko::synth::va::VA, "pluck_bass").unwrap();
//! let src = tones::audition_mml(&t).unwrap();
//! assert!(pikopiko::synth::compile(&src).0.is_some());
//! # }
//! ```

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use super::catalog::{find, includes_for, tones, LibraryTone};
use crate::report::tone::{self, Category, ToneMetrics, ToneReport};
use crate::synth::{SynthPreset, SynthSpec};
use crate::Diagnostic;

/// 音色集の音色を、その種類の試聴フレーズ（[`tone::audition_mml`]）で鳴らす曲の MML。
/// 曲では `#include` で読み込んで `$名前` で呼ぶ（使う人が書くのと同じ形で鳴らす）。
/// 種類が [`Category`] にないときは `None`。
pub fn audition_mml(t: &LibraryTone) -> Option<String> {
    let mml = tone::audition_mml(t.category()?, t.synth, &format!("${}", t.name));
    // 1 行目の `#synth` の後ろに読み込みの行を入れる
    let (head, rest) = mml.split_once('\n')?;
    Some(format!("{head}\n{}\n{rest}", t.include_line()))
}

/// 音色 `timbre` を試聴フレーズで鳴らす曲（[`tone::audition_mml`]）。`timbre` が呼ぶ音色集の音色
/// （[`includes_for`]）は読み込みの行を先に足す。`timbre` が `$kawaii_pluck` だけでも、音色集の
/// その音色を鳴らせる。
pub fn audition_mml_for(spec: &SynthSpec, category: Category, timbre: &str) -> String {
    let includes = includes_for(spec, timbre);
    if includes.is_empty() {
        return tone::audition_mml(category, spec.name, timbre);
    }
    let text = format!("{}\n{timbre}", includes.join("\n"));
    tone::audition_mml(category, spec.name, &text)
}

/// 音色集の音色を試聴フレーズで鳴らして測る（[`tone::report`]）。種類が [`Category`] にないときは `None`。
pub fn report(t: &LibraryTone, sample_rate: u32) -> Option<Result<ToneReport, Vec<Diagnostic>>> {
    let category = t.category()?;
    let mml = audition_mml(t)?;
    let (song, diags) = crate::synth::compile(&mml);
    Some(match song {
        Some(song) => Ok(tone::report(category, &song, mml, sample_rate)),
        None => Err(diags),
    })
}

/// プリセットを測る種類。プリセットの種類（`SynthPreset::kind`）が測る種類にあればそれ、
/// 測る種類にない名前は `lead`、ドラム（`drum`）は名前で `kick`・`snare`（クラップを含む）・
/// `crash`・`tom` に分け、残り（ハイハット・ライド）を `hat` にする。
pub fn preset_category(p: &SynthPreset) -> Category {
    let n = p.name;
    match p.kind {
        "drum" if n.contains("kick") => Category::Kick,
        "drum" if n.contains("snare") || n.contains("clap") => Category::Snare,
        "drum" if n.contains("crash") => Category::Crash,
        "drum" if n.contains("tom") => Category::Tom,
        "drum" => Category::Hat,
        other => Category::from_name(other).unwrap_or(Category::Lead),
    }
}

/// 比べる相手：音源 `spec` の、種類 `category` の音色集の音色とプリセットを測ったもの（名前と数値）。音色集から作ったプリセット（`va`）は音色集の音色として 1 度だけ入る。
///
/// 相手を測るには音を鳴らす必要があり、何度も呼ぶと遅いので、音源・種類・レートごとに覚えておく
/// （中身は組み込みの定数から決まるので、プロセスの間は変わらない）。測れなかった音色は入れない。
pub fn references(
    spec: &SynthSpec,
    category: Category,
    sample_rate: u32,
) -> Arc<Vec<(String, ToneMetrics)>> {
    type Cache = Mutex<HashMap<(String, &'static str, u32), Arc<Vec<(String, ToneMetrics)>>>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let key = (spec.name.to_string(), category.name(), sample_rate);
    let cache = CACHE.get_or_init(Default::default);
    if let Some(v) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return v;
    }
    let mut out = Vec::new();
    for t in tones(spec)
        .iter()
        .filter(|t| t.category() == Some(category))
    {
        if let Some(Ok(r)) = report(t, sample_rate) {
            out.push((t.name.to_string(), r.metrics));
        }
    }
    // 音色集から作ったプリセット（`va`）は上で測ったので、音色集にないものだけ足す
    for p in spec
        .presets
        .iter()
        .filter(|p| preset_category(p) == category && find(spec, p.name).is_none())
    {
        if let Ok(r) = tone::audition(category, spec.name, p.body, sample_rate) {
            out.push((p.name.to_string(), r.metrics));
        }
    }
    let out = Arc::new(out);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, out.clone());
    }
    out
}
/// 測った結果 `r` を、音源 `spec` の同じ種類の音色集の音色とプリセットと比べ、近い順に
/// [`ToneReport::similar`] へ入れる（`limit` 個まで）。`r` 自身と同じ名前の相手は除けない
/// （名前を知らないため）ので、既存の音色を測ったときは距離 0 の自分が先頭に来る。
pub fn compare(r: &mut ToneReport, spec: &SynthSpec, sample_rate: u32, limit: usize) {
    let refs = references(spec, r.category, sample_rate);
    let mut v = tone::similar(&r.metrics, refs.iter().map(|(n, m)| (n.as_str(), m)));
    v.truncate(limit);
    r.similar = v;
}
