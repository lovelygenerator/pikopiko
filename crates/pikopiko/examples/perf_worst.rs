//! 曲を 512 フレームずつ `Player::render` で最後まで鳴らし、1 回ごとの時間（平均・99 パーセンタイル・最大）と
//! 実時間に対する速さを出す。リアルタイムで鳴らすときは、平均より「最悪の 1 回」が音切れを決めるので、それを見る。
//!
//! 使い方：`tools/perf/run.sh [曲.mml ...]`（曲を省くと、重いデモ曲と内蔵音源の曲を測る）。
//! `cargo run --release -p pikopiko --example perf_worst --features va,sn76489 -- 曲.mml`
//!
//! 測るのは音の生成だけ（解析・展開は含めない）。`--release` で測ること。共有の機械では値がぶれるので、
//! 同じ機械で、前後の差を見る使い方を想定している（CI では回さない）。

use std::sync::Arc;
use std::time::Instant;

const RATE: u32 = 44_100;
const BLOCK: usize = 512;

/// 引数がないときに測る曲（`crates/pikopiko/songs/` の下）。
const DEFAULTS: &[&str] = &[
    "crates/pikopiko/songs/va/demo_swing160.mml",
    "crates/pikopiko/songs/va/demo_future_bass_structured.mml",
    "crates/pikopiko/songs/va/demo_hitech_fullon_abyssal_signal_hard.mml",
    "crates/pikopiko/songs/basic/demo_hard_bounce.mml",
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let files: Vec<String> = if args.is_empty() {
        DEFAULTS.iter().map(|s| s.to_string()).collect()
    } else {
        args
    };
    // 1 回の render に使える時間（実時間）
    let budget_ms = BLOCK as f64 * 1000.0 / RATE as f64;
    println!(
        "{:<44} {:>6} {:>8} {:>8} {:>8} {:>8} {:>8}",
        "曲", "tracks", "曲(秒)", "速さ(倍)", "平均ms", "p99ms", "最大ms"
    );
    for f in &files {
        let src = match std::fs::read_to_string(f) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{f}: {e}");
                continue;
            }
        };
        let (song, diags) = pikopiko::synth::compile(&src);
        let Some(song) = song else {
            eprintln!(
                "{f}: 解析できない：{}",
                diags.first().map(|d| d.message()).unwrap_or_default()
            );
            continue;
        };
        let tracks = song.tracks.len();
        let mut player = pikopiko::synth::player(Arc::new(song), RATE);
        let mut buf = vec![[0.0f32; 2]; BLOCK];
        let mut times: Vec<f64> = Vec::new();
        let start = Instant::now();
        while !player.is_finished() && times.len() < RATE as usize * 600 / BLOCK {
            let t = Instant::now();
            player.render(&mut buf);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let wall = start.elapsed().as_secs_f64();
        let secs = times.len() as f64 * BLOCK as f64 / RATE as f64;
        let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
        let mut sorted = times.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let p99 = sorted
            .get(sorted.len().saturating_sub(1) * 99 / 100)
            .copied()
            .unwrap_or(0.0);
        let max = sorted.last().copied().unwrap_or(0.0);
        // いちばん重かった 3 回が曲のどこか（秒）。特定のフレームだけ重い原因（録り終わりの逆再生リバーブ
        // など）を探す手がかりにする
        let mut worst: Vec<(usize, f64)> = times.iter().copied().enumerate().collect();
        worst.sort_by(|a, b| b.1.total_cmp(&a.1));
        let worst_at: Vec<String> = worst
            .iter()
            .take(3)
            .map(|(i, ms)| format!("{:.2}秒={:.1}ms", (*i * BLOCK) as f64 / RATE as f64, ms))
            .collect();
        let name = std::path::Path::new(f)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(f);
        println!(
            "{:<44} {:>6} {:>8.1} {:>8.1} {:>8.3} {:>8.3} {:>8.3}{}",
            name,
            tracks,
            secs,
            secs / wall,
            mean,
            p99,
            max,
            if p99 > budget_ms * 0.5 {
                "  ← p99 が予算の 50% 超（目標外）"
            } else if max > budget_ms {
                "  （最大が予算超。他のプロセスの影響のことがあるので、繰り返して確かめる）"
            } else {
                ""
            }
        );
        println!("    重かった回（曲の位置）：{}", worst_at.join("、"));
    }
    println!("（1 回の予算 = {budget_ms:.2}ms（{BLOCK} フレーム @ {RATE}Hz）。速さ = 曲の長さ ÷ かかった時間）");
}
