//! ミキサー（ゲーム全体のミキサーとトラックのミキサー）の重さを測る。
//!
//! 何のためにあるか：曲を `Player` で直接鳴らす場合と比べたゲームのミキサーの上乗せ、曲の出口（`#out`）をバスへ
//! つないだときの重さ、チップの音源にミキサーの値を書いた曲（チャンネルを分けてトラックのミキサーに通す）の重さ、
//! パンを動かしたときの重さを、同じ機械で前後を比べるため。512 フレームずつ鳴らし、1 回ごとの時間（平均・99
//! パーセンタイル・最大）と実時間に対する速さを出す。共有の機械では値がぶれるので、差を見る使い方を想定している
//! （CI では回さない）。曲の重さそのものは `perf_worst` で測る。
//!
//! 使い方：`cargo run --release -p pikopiko --example perf_mixer --features va,sfx,sfx-hd,mixer,sn76489,apu2a03,scc,dmg`
//! （作業フォルダーはリポジトリの最上位。va のデモ曲を読む）
use std::sync::Arc;
use std::time::Instant;

use pikopiko::mixer::{mixer, BusId};

const SR: u32 = 48_000;
const BLOCK: usize = 512;
const SECS: usize = 20;

fn song(src: &str) -> Arc<pikopiko::Song> {
    let (s, d) = pikopiko::synth::compile(src);
    Arc::new(s.unwrap_or_else(|| panic!("{:?}", d.first().map(|d| d.message()))))
}

fn stats(name: &str, mut t: Vec<f64>) {
    let secs = t.len() as f64 * BLOCK as f64 / SR as f64;
    let total: f64 = t.iter().sum();
    let mean = total / t.len() as f64;
    t.sort_by(|a, b| a.total_cmp(b));
    let p99 = t[(t.len() - 1) * 99 / 100];
    let max = *t.last().unwrap();
    println!(
        "{name:<40} 速さ {:>7.1}倍  平均 {:>6.3}ms  p99 {:>6.3}ms  最大 {:>6.3}ms",
        secs / (total / 1000.0),
        mean,
        p99,
        max
    );
}

fn player_case(name: &str, s: Arc<pikopiko::Song>) {
    let mut p = pikopiko::synth::player(s, SR);
    let mut buf = vec![[0.0f32; 2]; BLOCK];
    let mut t = Vec::new();
    for _ in 0..SR as usize * SECS / BLOCK {
        let a = Instant::now();
        p.render(&mut buf);
        t.push(a.elapsed().as_secs_f64() * 1000.0);
    }
    stats(name, t);
}

fn mixer_case(name: &str, songs: &[Arc<pikopiko::Song>], route: Option<&str>) {
    let (mut h, mut m) = mixer(SR);
    for s in songs {
        let id = h.play(s.clone()).unwrap();
        if let Some(o) = route {
            h.route_out(id, o, Some(BusId(2))).unwrap();
        }
    }
    let mut buf = vec![[0.0f32; 2]; BLOCK];
    let mut t = Vec::new();
    for _ in 0..SR as usize * SECS / BLOCK {
        let a = Instant::now();
        m.process_stereo(&mut buf);
        t.push(a.elapsed().as_secs_f64() * 1000.0);
    }
    stats(name, t);
}

fn main() {
    let demo = std::fs::read_to_string("crates/pikopiko/songs/va/demo_future_bass_structured.mml")
        .unwrap();
    let demo = song(&demo);
    println!(
        "予算 {:.2}ms / {BLOCK} フレーム @ {SR}Hz、各 {SECS} 秒",
        BLOCK as f64 * 1000.0 / SR as f64
    );

    println!("--- 1. ゲームのミキサーの上乗せ（va のデモ曲）");
    player_case("Player::render", demo.clone());
    mixer_case(
        "Mixer::process_stereo ×1 曲",
        std::slice::from_ref(&demo),
        None,
    );
    mixer_case("Mixer::process_stereo ×4 曲", &vec![demo.clone(); 4], None);

    println!("--- 2. 曲の出口（#out）");
    let out = "#synth va\n#out drums %comp=60\nA t120 @5 %bus=drums o2 l8 [c c c c c c c c]40\nB t120 @3 %bus=drums o3 l8 [g r g r g r g r]40\nC t120 @3 o4 l2 v12 [e g]40\nD t120 @3 o5 l4 [c e g e]40";
    let out = song(out);
    mixer_case("出口をつながない", std::slice::from_ref(&out), None);
    mixer_case(
        "出口をバスへつなぐ",
        std::slice::from_ref(&out),
        Some("drums"),
    );

    println!("--- 3. チップ（ay・2a03・dmg・scc・sn76489）：ミキサーの値なし / あり（分けて通す）");
    for chip in ["ay", "2a03", "dmg", "scc", "sn76489"] {
        let base = format!("#synth {chip}\nA t140 o4 l16 [c e g >c< g e]200\nB t140 o3 l8 [c g]200\nC t140 o2 l4 [c c]200");
        let mixed = base
            .replace("A t140", "A t140 %mix.fader=90 %mix.pan=4")
            .replace("B t140", "B t140 %mix.pan=12")
            .replace("C t140", "C t140 %mix.fader=80");
        player_case(&format!("{chip} 値なし"), song(&base));
        player_case(&format!("{chip} 値あり"), song(&mixed));
    }

    println!("--- 4. va のパン：固定 / 動かす（`%pan` を音長で変える）");
    let fixed = "#synth va\nA t120 @3 %pan=3 o4 l8 [c e g e]80\nB t120 @3 %pan=13 o3 l4 [c g]80\nC t120 @3 o5 l8 [e g]160\nD t120 @3 o2 l2 [c]80";
    let moving = "#synth va\nA t120 @3 [%pan=0 %pan=16,1 o4 l8 c e g e c e g e]40\nB t120 @3 [%pan=16 %pan=0,1 o3 l4 c g c g]40\nC t120 @3 [%pan=5 %pan=11,2 o5 l8 e g e g e g e g e g e g e g e g]20\nD t120 @3 o2 l2 [c]80";
    player_case("固定のパン", song(fixed));
    player_case("動くパン", song(moving));
}
