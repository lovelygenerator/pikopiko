//! 取り込んだウェーブテーブル（`#wavetable`、`@13 %wt=9`）の重さを測る。
//!
//! 取り込んだ表は、組み込みの表より細かい（2048 点・最大 256 列）うえ、高品質の読み方（4 点の補間と
//! 段の間の混ぜ）を使う。リアルタイムに編集しながら鳴らせるかを、次の 2 つで確かめる。
//!
//! 1. **鳴らす重さ**：同じ和音・同じ声の数で、組み込みの表（`%wt=4`）と取り込んだ表（`%wt=9`、256 列）を
//!    鳴らし、1 回の `render`（512 フレーム）の平均と p99、組み込みの表に対する倍率を出す。
//!    `wt_pos` を LFO で動かし、列の間の補間も通す。最も重い場合（16 音 × 15 声）も測る。
//! 2. **作り直す時間**：翻訳と `Player` を作る時間。初めての WAV（表を作る）と、同じ WAV（覚えておいた
//!    表を使う）の中央値を出す。エディタで書き直すたびに起きるのは後者。`morph=1・2・4・8`（列の
//!    間の中間の列を読み込むときに作る）ごとに測る。
//!
//! 3. **3 層の重さ**：層ごとに 15 声・ポリフォニック 20 音で、取り込んだ表と組み込みの表を比べる。
//! 4. **録音から取り出す時間**（`extract=N`）：音の高さの推定と 1 周期の取り出しを含む。
//!
//! 使い方：`cargo run --release -p pikopiko --example perf_wavetable --features va`（`--release` で測ること）。
//! 共有の機械では値がぶれるので、同じ機械で前後の差を見る（CI では回さない）。

use pikopiko::compiler::include::{Files, Include};
use pikopiko::CompileOptions;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

const RATE: u32 = 44_100;
const BLOCK: usize = 512;
/// 取り込む表の 1 周期の点の数と列の数（よく使われる形式の最大）。
const N: usize = 2048;
const FRAMES: usize = 256;

/// 列ごとに倍音の並びが変わる表を書く（`seed` を変えると中身が変わり、覚えておいた表を使えない）。
/// `scatter` なら倍音の位相を列ごとにばらばらにする（スペクトルのモーフが全部の組に中間の列を作る、
/// 最も重い・大きい表）。そうでなければ位相のそろった表（よく配られている表に近く、中間の列はほとんど
/// できない）。
fn write_table(dir: &Path, file: &str, seed: u32, scatter: bool) {
    let mut pcm = Vec::with_capacity(N * FRAMES);
    for f in 0..FRAMES {
        let top = 1 + f * 4; // 列が進むほど倍音が増える（最後の列は約 1000 次）
        let mut wave = vec![0.0f32; N];
        for h in 1..=top {
            let amp = 1.0 / h as f32 * (1.0 + 0.1 * ((h as u32 * 31 + seed * 17) % 7) as f32);
            let phase = if scatter {
                let x = (f as u32).wrapping_mul(2_654_435_761) ^ (h as u32).wrapping_mul(40_503);
                std::f32::consts::TAU * (x % 1000) as f32 / 1000.0
            } else {
                0.0
            };
            let step = std::f32::consts::TAU * h as f32 / N as f32;
            for (i, w) in wave.iter_mut().enumerate() {
                *w += amp * (step * i as f32 + phase).sin();
            }
        }
        let peak = wave.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
        pcm.extend(wave.iter().map(|v| [v / peak * 0.8; 2]));
    }
    std::fs::write(
        dir.join(file),
        pikopiko::export::wav::encode_pcm16(&pcm, RATE),
    )
    .unwrap();
}

/// 3 層の曲：層 1〜3 とも同じ表（`wt`）を、15 声・ポリフォニック 20 音・長めの余韻で鳴らす
/// （和音が重なって、同時に鳴る音が 20 に近づく。最も重い使い方）。
fn layered(wt: &str, chord: &str, tracks: usize) -> String {
    let mut s = format!(
        "#synth va\n#wavetable 0 \"t.wav\"\n\
         @layer l2 = @13 {wt} %voices=15 %detune=30 %lfo_dest=9 %lfo_rate=20 %lfo_depth=80 %release=60\n\
         @layer l3 = @13 {wt} %voices=15 %detune=50 %wt_pos=80 %release=60\n"
    );
    for name in ["A", "B"].iter().take(tracks) {
        s.push_str(&format!(
            "{name} t120 @13 %poly=1 %poly_voices=20 {wt} %voices=15 %detune=40 %lfo_dest=9 %lfo_rate=30 \
             %lfo_depth=100 %wt_pos=50 %release=60 @layer2 l2 @layer3 l3 o3 [{chord}4]16\n"
        ));
    }
    s
}

/// 3 秒の録音を書く（基音 `f0` が 1.5 倍まで上がり、倍音の比が変わる）。`salt` で中身を少し変える。
fn write_recording(dir: &Path, file: &str, f0: f32, salt: u32) {
    let n = RATE as usize * 3;
    let mut ph = 0.0f32;
    let pcm: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            ph += f0 * (1.0 + 0.5 * t) / RATE as f32;
            let x = std::f32::consts::TAU * ph;
            let v: f32 = (1..=20)
                .map(|h| {
                    (h as f32 * x + h as f32 * 0.7).sin() / h as f32 * (1.0 + t * (h % 3) as f32)
                })
                .sum::<f32>()
                * (0.2 + salt as f32 * 1e-4);
            [v, v]
        })
        .collect();
    std::fs::write(
        dir.join(file),
        pikopiko::export::wav::encode_pcm16(&pcm, RATE),
    )
    .unwrap();
}

fn compile(src: &str, files: &Files) -> pikopiko::Song {
    let opts = CompileOptions {
        synths: pikopiko::synth::ALL,
        include: Some(files as &dyn Include),
        ..Default::default()
    };
    let (song, diags) = pikopiko::compile_with(src, &opts);
    song.unwrap_or_else(|| panic!("解析できない：{:?}", diags.first().map(|d| d.message())))
}

/// 曲を最後まで鳴らし、1 回ごとの時間（ms）を返す。
fn run(src: &str, files: &Files) -> Vec<f64> {
    let mut player = pikopiko::synth::player(Arc::new(compile(src, files)), RATE);
    let mut buf = vec![[0.0f32; 2]; BLOCK];
    let mut times = Vec::new();
    while !player.is_finished() {
        let t = Instant::now();
        player.render(&mut buf);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times
}

/// (平均, p99)。
fn stats(times: &[f64]) -> (f64, f64) {
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    let mut s = times.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    (mean, s[s.len().saturating_sub(1) * 99 / 100])
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.total_cmp(b));
    v[v.len() / 2]
}

/// 和音を 8 小節刻む曲を `tracks` 本のトラックで鳴らす。`wt` は表の選び方（`%wt=4` か `%wt=9 %wt_slot=0`）。
fn song(wt: &str, voices: u32, chord: &str, tracks: usize) -> String {
    song_morph(wt, voices, chord, tracks, 1, "t.wav")
}

/// [`song`] の、取り込む WAV と `morph=N`（列の間の中間の列）を選べるもの。
fn song_morph(wt: &str, voices: u32, chord: &str, tracks: usize, morph: u32, file: &str) -> String {
    let mut s = format!("#synth va\n#wavetable 0 \"{file}\" morph={morph}\n");
    for name in ["A", "B"].iter().take(tracks) {
        s.push_str(&format!(
            "{name} t120 @13 %poly=1 {wt} %voices={voices} %detune=40 %lfo_dest=9 %lfo_rate=30 \
             %lfo_depth=100 %wt_pos=50 o3 [{chord}4]32\n"
        ));
    }
    s
}

fn main() {
    let dir = std::env::temp_dir().join(format!("pikopiko-perf-wt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    write_table(&dir, "t.wav", 0, false);
    write_table(&dir, "s.wav", 0, true);
    let files = Files::new(&dir);

    let budget = BLOCK as f64 * 1000.0 / RATE as f64;
    println!("## 1. 鳴らす重さ（1 回の予算 {budget:.2}ms）");
    println!(
        "{:<28} {:>9} {:>9} {:>9} {:>9} {:>7}",
        "場合", "組込平均", "組込p99", "取込平均", "取込p99", "倍率"
    );
    let four = "'c e g b'";
    // 和音は 8 音まで。最も重い場合は 8 音の和音を 2 トラックで鳴らす（16 音）
    let eight = "'c e g b > c e g b'";
    for (name, voices, chord, tracks) in [
        ("4 音 × 1 声", 1, four, 1),
        ("4 音 × 9 声", 9, four, 1),
        ("16 音 × 15 声（最も重い）", 15, eight, 2),
        ("同上、位相ばらばら morph=8", 15, eight, 2),
    ] {
        let morph = if name.contains("morph") { 8 } else { 1 };
        let builtin = song("%wt=4", voices, chord, tracks);
        let file = if morph > 1 { "s.wav" } else { "t.wav" };
        let imported = song_morph("%wt=9 %wt_slot=0", voices, chord, tracks, morph, file);
        // 1 回目は表を作る分などが入るので、2 回測って後の方を使う
        let _ = run(&builtin, &files);
        let (bm, bp) = stats(&run(&builtin, &files));
        let _ = run(&imported, &files);
        let (im, ip) = stats(&run(&imported, &files));
        println!(
            "{:<28} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>6.2}×{}",
            name,
            bm,
            bp,
            im,
            ip,
            im / bm,
            if ip > budget {
                "  ← 予算を超えた"
            } else {
                ""
            }
        );
    }

    println!();
    println!("## 2. 作り直す（翻訳＋Player を作る、256 列の表 1 つ）");
    let mut seed = 1;
    for scatter in [false, true] {
        let kind = if scatter {
            "位相ばらばら"
        } else {
            "位相がそろう"
        };
        for morph in [1, 2, 4, 8] {
            let src = song_morph("%wt=9 %wt_slot=0", 1, four, 1, morph, "c.wav");
            let mut cold = Vec::new();
            for _ in 0..3 {
                write_table(&dir, "c.wav", seed, scatter);
                seed += 1;
                let t = Instant::now();
                let _p = pikopiko::synth::player(Arc::new(compile(&src, &files)), RATE);
                cold.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            let mut warm = Vec::new();
            for _ in 0..10 {
                let t = Instant::now();
                let _p = pikopiko::synth::player(Arc::new(compile(&src, &files)), RATE);
                warm.push(t.elapsed().as_secs_f64() * 1000.0);
            }
            println!(
                "{kind} morph={morph}：初めての WAV（表を作る）{:.1}ms、同じ WAV（覚えた表）{:.1}ms（中央値）",
                median(cold),
                median(warm)
            );
        }
    }

    println!();
    println!("## 3. 3 層（層ごとに 15 声、ポリフォニック 20 音、余韻で音が重なる）");
    println!(
        "{:<28} {:>9} {:>9} {:>9} {:>9} {:>7}",
        "場合", "組込平均", "組込p99", "取込平均", "取込p99", "倍率"
    );
    for (name, chord, tracks) in [
        ("8 音 × 15 声 × 3 層", eight, 1),
        ("同上 × 2 トラック", eight, 2),
    ] {
        let builtin = layered("%wt=4", chord, tracks);
        let imported = layered("%wt=9 %wt_slot=0", chord, tracks);
        let _ = run(&builtin, &files);
        let (bm, bp) = stats(&run(&builtin, &files));
        let (im, ip) = stats(&run(&imported, &files));
        println!(
            "{:<28} {:>9.3} {:>9.3} {:>9.3} {:>9.3} {:>6.2}×{}",
            name,
            bm,
            bp,
            im,
            ip,
            im / bm,
            if ip > budget {
                "  ← 予算を超えた"
            } else {
                ""
            }
        );
    }

    println!();
    println!("## 4. 録音から取り出す（extract=N、3 秒の録音、翻訳＋Player を作る全体）");
    for (name, f0) in [("声くらい 150Hz", 150.0f32), ("ベース 50Hz", 50.0)] {
        for n in [64u32, 256] {
            // 中身を毎回変えて、覚えた表を使わないようにする
            write_recording(&dir, "r.wav", f0, n);
            let src =
                format!("#synth va\n#wavetable 0 \"r.wav\" extract={n}\nA @13 %wt=9 %wt_slot=0 c");
            let t = Instant::now();
            let _p = pikopiko::synth::player(Arc::new(compile(&src, &files)), RATE);
            let cold = t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let _p = pikopiko::synth::player(Arc::new(compile(&src, &files)), RATE);
            let warm = t.elapsed().as_secs_f64() * 1000.0;
            println!("{name} extract={n}：初めて {cold:.1}ms、2 回目 {warm:.1}ms");
        }
    }
    std::fs::remove_dir_all(&dir).ok();
}
