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
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::catalog::{find, includes_for, tones, LibraryTone};
use crate::report::tone::{self, Category, ToneMetrics, ToneReport};
use crate::synth::{SynthPreset, SynthSpec};
use crate::Diagnostic;

/// 音色集の音色を、その種類の試聴フレーズ（[`tone::audition_mml`]）で鳴らす曲の MML。
/// 曲では `#include` で読み込んで `$名前` で呼ぶ（使う人が書くのと同じ形で鳴らす）。
/// 種類が [`Category`] にないときは `None`。トラックと高さは音色の設定（[`LibraryTone::audition_options`]）。
pub fn audition_mml(t: &LibraryTone) -> Option<String> {
    let mml = tone::audition_mml_with(
        t.category()?,
        t.synth,
        &format!("${}", t.name),
        &t.audition_options(),
    );
    // 1 行目の `#synth` の後ろに読み込みの行を入れる
    let (head, rest) = mml.split_once('\n')?;
    Some(format!("{head}\n{}\n{rest}", t.include_line()))
}

/// 音色 `timbre` を試聴フレーズで鳴らす曲（[`tone::audition_mml`]）。`timbre` が呼ぶ音色集の音色
/// （[`includes_for`]）は読み込みの行を先に足す。`timbre` が `$kawaii_pluck` だけでも、音色集の
/// その音色を鳴らせる。鳴らすトラックと高さは [`audition_options_for`]。
pub fn audition_mml_for(spec: &SynthSpec, category: Category, timbre: &str) -> String {
    audition_mml_for_with(spec, category, timbre, &audition_options_for(spec, timbre))
}

/// [`audition_mml_for`] と同じ曲を、決めた設定（鳴らすトラックと高さ。[`tone::AuditionOptions`]）で作る。
/// 音色集にない音色をトラック D のノイズで測るときなど、使う側がトラックや高さを選ぶため
/// （`pikopiko tone --track`・MCP の `measure_tone` の `track`）。
pub fn audition_mml_for_with(
    spec: &SynthSpec,
    category: Category,
    timbre: &str,
    options: &tone::AuditionOptions,
) -> String {
    let includes = includes_for(spec, timbre);
    if includes.is_empty() {
        return tone::audition_mml_with(category, spec.name, timbre, options);
    }
    let text = format!("{}\n{timbre}", includes.join("\n"));
    tone::audition_mml_with(category, spec.name, &text, options)
}

/// 音色 `timbre` を測るときの設定。最後の行が音色集の音色の呼び出し（`$psg_kick` だけ）なら、
/// その音色のトラックと高さ（[`LibraryTone::audition_options`]。`sn76489` のドラムはトラック D）、
/// そうでなければ既定（トラック A）。音色集の音色を名前だけで測ったとき、音色集の検査と同じ曲で
/// 鳴らすため。
pub fn audition_options_for(spec: &SynthSpec, timbre: &str) -> tone::AuditionOptions {
    let last = timbre.lines().map(str::trim).rfind(|l| !l.is_empty());
    last.and_then(|l| l.strip_prefix('$'))
        .filter(|name| name.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .filter(|name| {
            !timbre.contains(&format!("${name} =")) && !timbre.contains(&format!("${name}="))
        })
        .and_then(|name| find(spec, name))
        .map(|t| t.audition_options())
        .unwrap_or_default()
}

/// 音色集の音色を試聴フレーズで鳴らして測る（[`tone::report`]）。種類が [`Category`] にないときは `None`。
pub fn report(t: &LibraryTone, sample_rate: u32) -> Option<Result<ToneReport, Vec<Diagnostic>>> {
    let category = t.category()?;
    let mml = audition_mml(t)?;
    let (song, diags) = crate::synth::compile(&mml);
    Some(match song {
        Some(song) => Ok(tone::report_with(
            category,
            &song,
            mml,
            sample_rate,
            t.audition_options(),
        )),
        None => Err(diags),
    })
}

/// [`report`] for many tones at once, spread over the CPU cores (results keep the input order).
///
/// たくさんの音色をまとめて測る（[`report`] と同じ結果を、渡した順に返す）。
///
/// 測るには試聴フレーズを鳴らすので 1 音色に時間がかかる。音色どうしは関係がないため、CPU の数だけの
/// スレッドに分ける。結果はスレッドの数によらない。スレッドの使えない環境（`wasm32`）ではその場で順に測る。
pub fn reports(
    tones: &[LibraryTone],
    sample_rate: u32,
) -> Vec<Option<Result<ToneReport, Vec<Diagnostic>>>> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(tones.len());
    if threads <= 1 {
        return tones.iter().map(|t| report(t, sample_rate)).collect();
    }
    // 音色ごとに重さが違うので、まとめて割り振らず、手の空いたスレッドが次の 1 つを取る
    let next = AtomicUsize::new(0);
    let work = || {
        std::iter::from_fn(|| {
            let i = next.fetch_add(1, Ordering::Relaxed);
            tones.get(i).map(|t| (i, report(t, sample_rate)))
        })
        .collect::<Vec<_>>()
    };
    let mut all: Vec<_> = std::thread::scope(|s| {
        let running: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        running
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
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
    let mut same = tones(spec);
    same.retain(|t| t.category() == Some(category));
    for (t, r) in same.iter().zip(reports(&same, sample_rate)) {
        if let Some(Ok(r)) = r {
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
