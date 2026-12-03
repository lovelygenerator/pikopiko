//! ミキサーでゲームの BGM と効果音を鳴らす例（実機で確かめるための対話型）。
//!
//! ```sh
//! cargo run -p pikopiko --release --example mixer_game --features output,va
//! ```
//!
//! BGM（`va` の曲）を先読みして鳴らし、効果音をクリップで重ねる。1 行ずつコマンドを打って Enter：
//!
//! | コマンド | 内容 |
//! | --- | --- |
//! | `s` | 効果音を 1 回（再生速度と定位を毎回変える） |
//! | `a` | 効果音の連打（0.25 秒ごと）を入れる・切る |
//! | `d` | BGM のバスを下げる（ダッキング）・戻す |
//! | `p` | BGM のバスを一時停止・再開 |
//! | `n` | 次の小節の頭で、もう 1 曲へ 1 秒のクロスフェード |
//! | `+` / `-` | テンポ倍率を 0.1 ずつ（先読みの分だけ遅れて効く） |
//! | `l 数` | 先読みの長さ（ミリ秒）を変える |
//! | `q` | 終わる |
//!
//! 1 秒ごとに、出力デバイスを開き直した回数・先読みの溜まり具合・尽きた回数・再生位置を表示する。
//! 開き直しに失敗するとその理由を表示し（開けるまで自動でやり直す）、出力がない間は「（出力なし）」と出す。
//! 鳴らしたまま、ヘッドホンを抜き差ししたり、OS の設定（Windows ならタスクバーの音量の出力デバイス）で
//! 既定の出力デバイスを切り替えたりすると、
//! 開き直した回数が増えて鳴り続けることを確かめられる。

use std::io::BufRead;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

use pikopiko::mixer::{BusId, Clip, ClipOptions, PlayOptions, SoundId, SwitchAt, SwitchOptions};
use pikopiko::output::Output;
use pikopiko::Command;

const MUSIC: BusId = BusId(1);
const SFX: BusId = BusId(2);
const LOOKAHEAD: Duration = Duration::from_millis(200);

const SONG_A: &str = include_str!("../songs/va/demo_hitech190.mml");
const SONG_B: &str = include_str!("../songs/va/demo_hyper180.mml");
const SHOT: &str = "@env d = 15 12 9 6 4 2 1 0\nA t240 @env d @1 o6 l32 c e g >c";

fn song(src: &str) -> Arc<pikopiko::Song> {
    let (song, diags) = pikopiko::synth::compile(src);
    for d in diags.iter().filter(|d| d.is_error()) {
        eprintln!("{} {}", d.code, d.message());
    }
    Arc::new(song.expect("曲を解析できない"))
}

fn looped(song: &Arc<pikopiko::Song>, rate: u32) -> pikopiko::Player {
    let mut p = pikopiko::synth::player(song.clone(), rate);
    p.handle(Command::SetLooping(true));
    p
}

fn main() {
    let mut out = Output::open_default().expect("音声出力を開けない");
    let rate = out.sample_rate();
    println!(
        "出力：{} Hz・{} チャンネル（既定のデバイスの変化に追従する）",
        rate,
        out.channels()
    );
    let songs = [song(SONG_A), song(SONG_B)];
    let shot = Clip::render(&song(SHOT), rate);

    let mut current = 0usize;
    let mut bgm: SoundId = out
        .play_with(
            looped(&songs[current], rate),
            PlayOptions {
                bus: MUSIC,
                fade_in: Duration::from_millis(500),
                lookahead: LOOKAHEAD,
            },
        )
        .expect("BGM を鳴らせない");

    let (tx, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    println!("コマンド：s 効果音 / a 連打 / d ダッキング / p 一時停止 / n 曲の切り替え / + - テンポ / l 数 先読み(ms) / q 終わる");

    let mut auto = false;
    let mut ducked = false;
    let mut paused = false;
    let mut tempo = 1.0f32;
    let mut shots = 0u32;
    let mut last_auto = Instant::now();
    let mut last_status = Instant::now();
    let mut changes = out.device_changes();
    let fire = |out: &mut Output, n: u32| {
        // 再生速度と定位を毎回少しずつ変える
        let rate = 0.8 + (n % 5) as f32 * 0.1;
        let pan = ((n % 7) as f32 - 3.0) / 3.0;
        let _ = out.play_clip(
            &shot,
            ClipOptions {
                bus: SFX,
                rate,
                pan,
                volume: 0.6,
                ..Default::default()
            },
        );
    };
    loop {
        while let Ok(line) = rx.try_recv() {
            let cmd = line.trim();
            match cmd {
                "q" => {
                    let _ = out.stop_bus(MUSIC, Duration::from_millis(300));
                    std::thread::sleep(Duration::from_millis(400));
                    return;
                }
                "s" => {
                    shots += 1;
                    fire(&mut out, shots);
                }
                "a" => {
                    auto = !auto;
                    println!("効果音の連打：{}", if auto { "入" } else { "切" });
                }
                "d" => {
                    ducked = !ducked;
                    let v = if ducked { 0.3 } else { 1.0 };
                    let _ = out.set_bus_volume(MUSIC, v, Duration::from_millis(300));
                    println!("ダッキング：{}", if ducked { "下げた" } else { "戻した" });
                }
                "p" => {
                    paused = !paused;
                    let fade = Duration::from_millis(200);
                    let _ = if paused {
                        out.pause_bus(MUSIC, fade)
                    } else {
                        out.resume_bus(MUSIC, fade)
                    };
                    println!("BGM：{}", if paused { "一時停止" } else { "再開" });
                }
                "n" => {
                    current = 1 - current;
                    match out.switch(
                        bgm,
                        looped(&songs[current], rate),
                        SwitchOptions {
                            fade: Duration::from_secs(1),
                            at: SwitchAt::NextBar,
                            lookahead: LOOKAHEAD,
                        },
                    ) {
                        Ok(id) => {
                            bgm = id;
                            tempo = 1.0;
                            println!("次の小節の頭で切り替える");
                        }
                        Err(e) => println!("切り替えられない：{e}"),
                    }
                }
                "+" | "-" => {
                    tempo = (tempo + if cmd == "+" { 0.1 } else { -0.1 }).clamp(0.5, 2.0);
                    let _ = out.send(bgm, Command::SetTempoScale(tempo));
                    let delay = out.lookahead(bgm).unwrap_or_default();
                    println!(
                        "テンポ倍率 {tempo:.1}（{} ms 後に聞こえる）",
                        delay.as_millis()
                    );
                }
                _ => {
                    if let Some(ms) = cmd
                        .strip_prefix("l ")
                        .and_then(|v| v.trim().parse::<u64>().ok())
                    {
                        match out.set_lookahead(bgm, Duration::from_millis(ms)) {
                            Ok(()) => println!("先読み：{ms} ms"),
                            Err(e) => println!("先読みを変えられない：{e}"),
                        }
                    } else if !cmd.is_empty() {
                        println!("知らないコマンド：{cmd}");
                    }
                }
            }
        }
        if auto && last_auto.elapsed() >= Duration::from_millis(250) {
            last_auto = Instant::now();
            shots += 1;
            fire(&mut out, shots);
        }
        if let Some(e) = out.take_error() {
            // 開き直しに失敗した（開けるまで自動でやり直している）
            println!("出力デバイスを開けない（やり直し中）：{e}");
        }
        if out.device_changes() != changes {
            changes = out.device_changes();
            println!(
                "★ 出力デバイスを開き直した（{changes} 回目）：{} チャンネル",
                out.channels()
            );
        }
        if last_status.elapsed() >= Duration::from_secs(1) {
            last_status = Instant::now();
            let ahead = out.lookahead(bgm).unwrap_or_default();
            let under = out.lookahead_underruns(bgm).unwrap_or(0);
            let pos = out.position(bgm).unwrap_or(0);
            let beat = pos / u64::from(pikopiko::PPQ);
            println!(
                "{}曲 {} 拍 {:>4} / 先読み {:>4} ms / 尽きた {:>3} 回 / 開き直し {} 回 / 遅れ {:.1} ms / 効果音 {}",
                if out.is_connected() { "" } else { "（出力なし）" },
                current + 1,
                beat,
                ahead.as_millis(),
                under,
                changes,
                out.output_latency_secs() * 1000.0,
                shots
            );
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
