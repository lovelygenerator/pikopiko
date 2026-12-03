//! 実機の聞き取りの確かめ（出力・ゲーム全体のミキサー・曲の出口・パン・リミッター・出力デバイスの追従）。
//!
//! ```sh
//! cargo run -p pikopiko --release --example listen_check --features output,va
//! cargo run -p pikopiko --release --example listen_check --features output,va -- 結果を足すファイル
//! ```
//!
//! 何のためにあるか：音の出力とデバイスの追従は自動のテストで確かめられない（音を聞く・ヘッドホンを抜き差しする
//! 必要がある）。決まった順に短い音を鳴らし、何を聞くかを表示して、聞こえ方を `y`（よい）・`n`（おかしい）・
//! `r`（もう一度）・`s`（飛ばす）で答えてもらう。答えは画面にまとめ、ファイルを渡せばその末尾に足す。
//! 1 つでも `n` があれば終了コード 1（スクリプトからまとめて呼べるように）。
//!
//! 鳴らす音は 1 つの確かめにつき 5 秒ほど（デバイスの追従だけは抜き差しの間ずっと鳴らす）。

use std::io::{BufRead, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pikopiko::mixer::{BusId, Clip, ClipOptions, PlayOptions};
use pikopiko::output::Output;
use pikopiko::Command;

/// 曲を鳴らすバスと、出口をつなぐバス。
const MUSIC: BusId = BusId(1);
const DRUMS: BusId = BusId(3);

/// チップの音源（AY）の短いフレーズ。
const CHIP: &str = "#synth ay\nA t150 o4 l8 [c e g >c< g e]2\nB o3 l4 [c g]3\nC @1 l16 [c r]12";
/// `va` の短いフレーズ。
const VA: &str = "#synth va\nA t140 @3 o4 l8 [c e g b]2\nB @5 o2 l4 [c c c c]2\nC @6 l4 [r c]4";
/// ドラムを出口 `drums` へ送る曲（メロディは曲のバスのまま）。
const OUTS: &str = "#synth va\n#out drums %comp=40\nA t130 @5 %out=drums o2 l4 [c c c c]4\nB @6 %out=drums l4 [r c]8\nC @3 o4 l2 [e g a g]2";
/// チップの音源をミキサーに通し、メロディを左へ（ミキサーのパン）。
const CHIP_MIX: &str =
    "#synth ay\nA t140 %mix.pan=0 %rev=40 o5 l8 [c e g e]4\nB %mix.pan=16 o3 l4 [c g]4";
/// パンで動かすモノの音（1 拍の音を並べる）。
const BEEP: &str = "A t120 @1 o5 v14 c4";
/// リミッターを試す大きな音。
const LOUD: &str = "#synth va\nA t120 @3 o3 v15 %gain=400 c1";

/// 確かめの 1 つ。
struct Check {
    name: &'static str,
    listen: &'static str,
    run: fn(&mut Output, u32),
}

fn song(src: &str) -> Arc<pikopiko::Song> {
    let (song, diags) = pikopiko::synth::compile(src);
    for d in diags.iter().filter(|d| d.is_error()) {
        eprintln!("{} {}", d.code, d.message());
    }
    Arc::new(song.expect("曲を解析できない"))
}

fn wait(d: Duration) {
    std::thread::sleep(d);
}

fn stop(out: &mut Output) {
    let _ = out.stop_bus(MUSIC, Duration::from_millis(200));
    let _ = out.stop_bus(DRUMS, Duration::from_millis(200));
    let _ = out.stop_bus(BusId(0), Duration::from_millis(200));
    wait(Duration::from_millis(300));
    let _ = out.set_bus_volume(DRUMS, 1.0, Duration::ZERO);
    let _ = out.resume_bus(DRUMS, Duration::ZERO);
}

fn play(out: &mut Output, src: &str, rate: u32) -> pikopiko::mixer::SoundId {
    let p = pikopiko::synth::player(song(src), rate);
    out.play_with(
        p,
        PlayOptions {
            bus: MUSIC,
            ..Default::default()
        },
    )
    .expect("曲を鳴らせない")
}

const CHECKS: &[Check] = &[
    Check {
        name: "出力（チップの音源）",
        listen: "AY の短いフレーズが、途切れ・ノイズなしで 4 秒ほど鳴る",
        run: |out, rate| {
            play(out, CHIP, rate);
            wait(Duration::from_secs(4));
        },
    },
    Check {
        name: "出力（va）",
        listen: "va のメロディ・ベース・スネアが、途切れ・ノイズなしで 5 秒ほど鳴る",
        run: |out, rate| {
            play(out, VA, rate);
            wait(Duration::from_secs(5));
        },
    },
    Check {
        name: "曲の出口（バスの音量）",
        listen: "最初はドラムとメロディ。2.5 秒でドラムだけが消え、メロディは鳴り続ける",
        run: |out, rate| {
            let id = play(out, OUTS, rate);
            out.route_out(id, "drums", Some(DRUMS)).expect("出口をつなげない");
            wait(Duration::from_millis(2500));
            let _ = out.set_bus_volume(DRUMS, 0.0, Duration::from_millis(100));
            wait(Duration::from_millis(2500));
        },
    },
    Check {
        name: "曲の出口（一時停止と再開）",
        listen: "2 秒でドラムだけが止まり、さらに 2 秒で戻る（メロディは途切れない）",
        run: |out, rate| {
            let id = play(out, OUTS, rate);
            out.route_out(id, "drums", Some(DRUMS)).expect("出口をつなげない");
            wait(Duration::from_secs(2));
            let _ = out.pause_bus(DRUMS, Duration::from_millis(100));
            wait(Duration::from_secs(2));
            let _ = out.resume_bus(DRUMS, Duration::from_millis(100));
            wait(Duration::from_secs(1));
        },
    },
    Check {
        name: "チップの音源をミキサーに通す",
        listen: "AY のメロディが左、ベースが右から聞こえ、メロディにリバーブが掛かる",
        run: |out, rate| {
            play(out, CHIP_MIX, rate);
            wait(Duration::from_secs(5));
        },
    },
    Check {
        name: "パン（等パワー）",
        listen: "同じ音が 左 → 左寄り → 中央 → 右寄り → 右 と動き、どの位置でも大きさがほぼ同じ",
        run: |out, rate| {
            let clip = Clip::render(&song(BEEP), rate);
            for pan in [-1.0, -0.5, 0.0, 0.5, 1.0] {
                let _ = out.play_clip(
                    &clip,
                    ClipOptions {
                        pan,
                        volume: 0.7,
                        ..Default::default()
                    },
                );
                wait(Duration::from_millis(900));
            }
        },
    },
    Check {
        name: "リミッター",
        listen: "大きな和音を 4 つ重ねても、音が割れず（バリバリ言わず）に鳴る",
        run: |out, rate| {
            for i in 0..4 {
                let src = LOUD.replace("o3", &format!("o{}", 3 + i % 2));
                play(out, &src, rate);
                wait(Duration::from_millis(400));
            }
            wait(Duration::from_secs(3));
        },
    },
    Check {
        name: "出力デバイスの追従",
        listen: "鳴っている間（20 秒）に、ヘッドホンを抜き差しするか、タスクバーの音量から既定の出力デバイスを切り替える。切り替えた先で鳴り続け、表示の「開き直した回数」が増える",
        run: |out, rate| {
            let mut p = pikopiko::synth::player(song(VA), rate);
            p.handle(Command::SetLooping(true));
            out.play_with(
                p,
                PlayOptions {
                    bus: MUSIC,
                    ..Default::default()
                },
            )
            .expect("曲を鳴らせない");
            let start = Instant::now();
            let mut last = u32::MAX;
            while start.elapsed() < Duration::from_secs(20) {
                let n = out.device_changes();
                if n != last {
                    println!("    開き直した回数：{n}");
                    last = n;
                }
                wait(Duration::from_millis(250));
            }
        },
    },
];

/// 1 行読む（入力が尽きたら「飛ばす」）。
fn ask(prompt: &str) -> String {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    match std::io::stdin().lock().read_line(&mut line) {
        Ok(0) | Err(_) => "s".into(),
        Ok(_) => line.trim().to_lowercase(),
    }
}

fn main() {
    let log = std::env::args().nth(1);
    let mut out = Output::open_default().expect("音声出力を開けない");
    let rate = out.sample_rate();
    println!(
        "出力：{} Hz・{} チャンネル。音量を控えめにしてから始めてください。",
        rate,
        out.channels()
    );
    let mut results = Vec::new();
    for (i, c) in CHECKS.iter().enumerate() {
        println!("\n[{}/{}] {}", i + 1, CHECKS.len(), c.name);
        println!("  聞くこと：{}", c.listen);
        let answer = loop {
            if ask("  Enter で鳴らす（s で飛ばす）：") == "s" {
                break "s".to_string();
            }
            (c.run)(&mut out, rate);
            stop(&mut out);
            let note = loop {
                let a = ask("  聞こえ方は？ y=よい / n=おかしい / r=もう一度 / s=飛ばす：");
                if matches!(a.as_str(), "y" | "n" | "r" | "s") {
                    break a;
                }
            };
            if note != "r" {
                break note;
            }
        };
        let memo = if answer == "n" {
            ask("  どうおかしかったか（1 行、空でもよい）：")
        } else {
            String::new()
        };
        results.push((c.name, answer, memo));
    }

    let mut summary = String::from("\n== 聞き取りの結果 ==\n");
    for (name, a, memo) in &results {
        let mark = match a.as_str() {
            "y" => "OK  ",
            "n" => "NG  ",
            _ => "SKIP",
        };
        summary.push_str(&format!("{mark} {name}"));
        if !memo.is_empty() {
            summary.push_str(&format!("（{memo}）"));
        }
        summary.push('\n');
    }
    summary.push_str(&format!(
        "出力デバイスを開き直した回数（全体）：{}\n",
        out.device_changes()
    ));
    print!("{summary}");
    if let Some(path) = log {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
        {
            let _ = f.write_all(summary.as_bytes());
        }
    }
    if results.iter().any(|(_, a, _)| a == "n") {
        std::process::exit(1);
    }
}
