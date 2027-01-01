//! `va` のテストが共有する補助：書き出しの標本化周波数 [`SR`]、曲を翻訳して書き出す [`render`]、
//! 2 つの音の差の最大 [`max_diff`]、ある高さの成分の大きさ [`power_near`]、
//! 明るさの目安 [`brightness`]、音の作り方ごとの音色 [`SOURCES`]、
//! 音色集の全部の音色を並行に確かめる [`check_library`]。
//!
//! 何のためにあるか：同じ形の補助がテストのファイルごとに写されていたので、1 つにまとめた（直すときに
//! 1 か所で済む）。ここに置くのは、どのテストでも同じ意味で使う形だけにする。左右を混ぜる・片方だけを
//! 取る書き出しや、音量（RMS）・周波数の成分・明るさの測り方はテストごとに少しずつ違うので、
//! それぞれのファイルに残す。

use pikopiko::synth::tones::{self, LibraryTone};
use pikopiko::synth::va::VA;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// テストで書き出す標本化周波数（Hz）。
pub const SR: u32 = 48_000;

/// `#synth va` の曲を翻訳し、診断が 1 つもないことを確かめてから、[`SR`] でループなしに書き出す
/// （左右のサンプル）。警告も誤りとして扱うのは、意図しない書き方の誤りで音が変わるのを見逃さないため。
pub fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// 2 つの音の、同じ位置のサンプルの差（左右のうち大きいほう）の最大。長さが違えば短いほうまで比べる。
pub fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

/// 高さ `hz` の成分の大きさ（パワー。左右の和）。揺れとデチューンで広がる分（前後 35 セント、低い音では 8Hz）を足す。
///
/// `pcm` は 0.2 秒以上の区間を渡す（窓を掛けるので、短いと隣の高さと分けられない）。
pub fn power_near(pcm: &[[f32; 2]], rate: u32, hz: f64) -> f64 {
    let bin = f64::from(rate) / pcm.len() as f64;
    let reach = ((hz * 0.0204).max(8.0) / bin).ceil() as i32;
    // 窓は 1 度だけ掛ける（調べる高さごとに余弦を計算し直すと、音色集の全部を確かめるのに何倍もかかる）
    let turn = std::f64::consts::TAU / pcm.len() as f64;
    let windowed: Vec<[f64; 2]> = pcm
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let w = 0.5 - 0.5 * (turn * i as f64).cos();
            [f64::from(f[0]) * w, f64::from(f[1]) * w]
        })
        .collect();
    let mut sum = 0.0;
    for k in -reach..=reach {
        let step = std::f64::consts::TAU * (hz + f64::from(k) * bin) / f64::from(rate);
        let turn2 = 2.0 * step.cos();
        let (mut l1, mut l2, mut r1, mut r2) = (0.0, 0.0, 0.0, 0.0);
        for [l, r] in &windowed {
            (l2, l1) = (l1, l + turn2 * l1 - l2);
            (r2, r1) = (r1, r + turn2 * r1 - r2);
        }
        sum += l1 * l1 + l2 * l2 - turn2 * l1 * l2 + r1 * r1 + r2 * r2 - turn2 * r1 * r2;
    }
    sum / (pcm.len() as f64).powi(2)
}

/// 音色集の全部の音色を `problems` に渡し、返った文（約束から外れたところ）が 1 つでもあれば、音色の名前と並べて落とす。
/// 何度も鳴らすので、CPU の数だけのスレッドに分ける。
pub fn check_library(problems: impl Fn(&LibraryTone) -> Vec<String> + Sync) {
    let library = tones::tones(&VA);
    let next = AtomicUsize::new(0);
    let bad = Mutex::new(Vec::new());
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(t) = library.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let p = problems(t);
                    if !p.is_empty() {
                        let line = format!("{}: {}", t.name, p.join("、"));
                        bad.lock().unwrap().push(line);
                    }
                }
            });
        }
    });
    let mut bad = bad.into_inner().unwrap();
    bad.sort();
    assert!(bad.is_empty(), "{} 音色\n{}", bad.len(), bad.join("\n"));
}

/// 音の高さで旋律や和音を弾く種類か（ドラム・打楽器・効果音でない）。
pub fn pitched(kind: &str) -> bool {
    !matches!(
        kind,
        "kick" | "snare" | "hat" | "crash" | "tom" | "perc" | "fx"
    )
}

/// 音量によらない明るさの目安：1 サンプルの差の力 ÷ 元の力（高い成分が多いほど大きい）。
pub fn brightness(x: &[[f32; 2]], from: f32, to: f32) -> f64 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    let (mut e, mut d) = (0.0f64, 0.0f64);
    for i in a.max(1)..b {
        let s = x[i][0] as f64;
        let p = x[i - 1][0] as f64;
        e += s * s;
        d += (s - p) * (s - p);
    }
    d / e.max(1e-12)
}

/// どの作り方でも同じ意味で効く値（`vel_tone`・`tone_bright`・`tone_len`）を試す、音の作り方ごとの音色（FM 2 種・並べた部分音の FM・加算合成・弦・開ききったのこぎり波・
/// ウェーブテーブル・ポリフォニック）。
pub const SOURCES: [&str; 9] = [
    "@12 %fm_index=30 %fm_env=20 %fm_fb=20",
    "@15 %fmx_ops=2 %fmx_algo=0 %fmx2_level=40 %fmx2_env=20",
    "@15 %poly=1 %fmx_ops=3 %fmx_algo=3 %fmx2_ratio=400 %fmx2_level=30 %fmx3_ratio=1000 %fmx3_level=20",
    "@16 %add_n=24 %add_tilt=8 %cutoff=127",
    "@17 %str_exc=0 %str_hard=70 %str_vel=0",
    "@17 %poly=1 %str_exc=1 %str_hard=40 %str_vel=0",
    "@0",
    "@1 %poly=1",
    "@13 %wt=0 %wt_pos=80",
];
