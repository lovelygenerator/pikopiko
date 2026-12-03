//! リアルタイムに音色を編集するときの重さを測る。
//!
//! エディタなどの使う側で音色を直すときに起きることは 2 つある。
//!
//! 1. **再生しながらパラメータが変わる**（`%名前=値` を細かく書いた曲、`%名前=値,音長` の変化、つまみ）。
//!    係数・表の作り直し（ユニゾンの表、フィルター、ウェーブテーブルの選び直しなど）が `render` の中で起きる。
//!    同じ音色でパラメータを変えない曲と、16 分音符ごとに重いパラメータを変える曲を鳴らし、
//!    1 回の `render`（512 フレーム）の平均と p99 の増え方を、1 回の予算（約 11.6ms）に対する割合で出す。
//! 2. **曲を書き直して作り直す**：翻訳と `Player` を作る時間。重いデモ曲で 20 回繰り返し、1 回目と
//!    2 回目以降の中央値を出す（読み込んだ表などを使い回せているかを見る）。
//!
//! 合格の線（層を足すときに決めた目安）：1 はパラメータを変えたときの p99 の増え方が予算の 10% 以内、2 は 50ms 以内。
//!
//! 使い方：`cargo run --release -p pikopiko --example perf_edit --features va,sfx,sfx-hd`
//! （作り直しを測るデモ曲はショットに `sfx-hd` を使う）。`--release` で測ること。
//! 共有の機械では値がぶれるので、同じ機械で前後の差を見る（CI では回さない）。

use std::sync::Arc;
use std::time::Instant;

const RATE: u32 = 44_100;
const BLOCK: usize = 512;
/// 1 つの場合に鳴らす小節の数（4/4、`t120` で 1 小節 2 秒）。
const BARS: usize = 8;
/// 作り直しを測る曲（重いデモ曲と、層を 8 トラックで使う曲と、音色集を読んで 3 層の音色を 5 つ使う曲）。
const REBUILD_SONGS: &[&str] = &[
    "crates/pikopiko/songs/va/demo_future_bass_structured.mml",
    "tools/perf/layers_worst.mml",
    "tools/perf/layers_library.mml",
    "tools/perf/string_worst.mml",
    "tools/perf/physical_library.mml",
];

/// 測る場合：名前と、1 つの 16 分音符の前に書く `%` の候補（16 分音符ごとに順に使う）。
/// 空なら変えない（基準）。どれも同じ音色・同じ和音を鳴らす。
struct Case {
    name: &'static str,
    /// 曲の頭に書く定義（`@layer` など）。
    defs: &'static str,
    head: &'static str,
    changes: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case {
        name: "基準（スーパーソウ 9 声、変えない）",
        defs: "",
        head: "@1 %poly=1 %voices=9 %detune=40",
        changes: &[],
    },
    Case {
        name: "声の数を変える（voices）",
        defs: "",
        head: "@1 %poly=1 %voices=9 %detune=40",
        changes: &["%voices=7", "%voices=9", "%voices=11", "%voices=15"],
    },
    Case {
        name: "ユニゾンの曲線を変える（uni_curve・uni_blend）",
        defs: "",
        head: "@1 %poly=1 %voices=9 %detune=40",
        changes: &[
            "%uni_curve=20 %uni_blend=30",
            "%uni_curve=80 %uni_blend=70",
            "%uni_curve=50 %uni_blend=50",
        ],
    },
    Case {
        name: "フィルターを変える（cutoff・res・ftype）",
        defs: "",
        head: "@1 %poly=1 %voices=9 %detune=40",
        changes: &[
            "%cutoff=40 %res=60 %ftype=0",
            "%cutoff=110 %res=20 %ftype=1",
            "%cutoff=80 %res=80 %ftype=2",
        ],
    },
    Case {
        name: "基準（ウェーブテーブル 9 声、変えない）",
        defs: "",
        head: "@13 %poly=1 %voices=9 %detune=40 %wt=3",
        changes: &[],
    },
    Case {
        name: "表と位置を変える（wt・wt_pos）",
        defs: "",
        head: "@13 %poly=1 %voices=9 %detune=40 %wt=3",
        changes: &["%wt=0 %wt_pos=10", "%wt=3 %wt_pos=60", "%wt=6 %wt_pos=90"],
    },
    Case {
        name: "基準（3 層、変えない）",
        defs: LAYER_DEFS,
        head: "@1 %poly=1 %voices=9 %detune=40 @layer2 body @layer3 air",
        changes: &[],
    },
    Case {
        name: "層を選び直す（@layer2・@layer3）",
        defs: LAYER_DEFS,
        head: "@1 %poly=1 %voices=9 %detune=40 @layer2 body @layer3 air",
        changes: &[
            "@layer2 glass @layer3 off",
            "@layer2 body @layer3 air",
            "@layer2 off @layer3 air",
        ],
    },
    Case {
        name: "基準（物理モデルの弦、和音、変えない）",
        defs: "",
        head: "@17 %poly=1 %str_inh=60 %str_beat=30 %str_decay=200",
        changes: &[],
    },
    Case {
        name: "弦の係数を変える（str_inh・str_decay・str_damp・str_pos）",
        defs: "",
        head: "@17 %poly=1 %str_inh=60 %str_beat=30 %str_decay=200",
        changes: &[
            "%str_inh=20 %str_decay=120 %str_damp=30",
            "%str_inh=100 %str_decay=220 %str_damp=70 %str_pos=10",
            "%str_inh=60 %str_decay=180 %str_damp=50 %str_pos=40",
        ],
    },
    Case {
        name: "弦の係数を滑らかに動かす（%str_inh=…,4 など）",
        defs: "",
        head: "@17 %poly=1 %str_inh=60 %str_beat=30 %str_decay=200",
        changes: &[
            "%str_inh=100,4 %str_pos=10,4",
            "",
            "%str_inh=0,4 %str_pos=50,4",
            "",
        ],
    },
    Case {
        name: "弦の奏法を変える（mute・nharm・body_type）",
        defs: "",
        head: "@17 %poly=1 %str_inh=60 %str_beat=30 %str_decay=200",
        changes: &[
            "%mute=60 %nharm=0 %body_type=1",
            "%mute=0 %nharm=1 %body_type=2",
            "%mute=0 %nharm=0 %body_type=0",
        ],
    },
    Case {
        name: "基準（管、共鳴の束、変えない）",
        defs: "",
        head: "@18 %tube_mode=0 %poly=1 %tube_q=80",
        changes: &[],
    },
    Case {
        name: "共鳴の束の係数を変える（tube_q・tube_odd）",
        defs: "",
        head: "@18 %tube_mode=0 %poly=1 %tube_q=80",
        changes: &[
            "%tube_q=30 %tube_odd=1",
            "%tube_q=100 %tube_odd=0",
            "%tube_q=60",
        ],
    },
    Case {
        name: "共鳴の鋭さを滑らかに動かす（%tube_q=…,4）",
        defs: "",
        head: "@18 %tube_mode=0 %poly=1 %tube_q=80",
        changes: &["%tube_q=20,4", "", "%tube_q=100,4", ""],
    },
    Case {
        name: "基準（管、管とジェット、変えない）",
        defs: "",
        head: "@18 %poly=1",
        changes: &[],
    },
    Case {
        name: "管とジェットを変える（tube_jet・tube_blow・tube_dark）",
        defs: "",
        head: "@18 %poly=1",
        changes: &[
            "%tube_jet=20 %tube_blow=80 %tube_dark=30",
            "%tube_jet=45 %tube_blow=50 %tube_dark=80",
            "%tube_jet=30 %tube_blow=60 %tube_dark=60",
        ],
    },
];

/// 層の場合の定義（ボディ・ガラス・息）。
const LAYER_DEFS: &str = "@layer body = @13 %wt=2 %poly=1 %voices=5 %cutoff=70 %lay_level=80
@layer glass = @13 %wt=6 %poly=1 %voices=3 %cutoff=100 %lay_semi=60 %lay_level=60
@layer air = @4 %poly=1 %hpf=90 %decay=20 %sustain=10 %lay_level=25
";

/// 場合の曲を作る（和音を 16 分音符で刻み、16 分音符ごとに `changes` を順に書く）。
fn case_song(c: &Case) -> String {
    let mut body = String::new();
    for i in 0..BARS * 16 {
        if !c.changes.is_empty() {
            body.push_str(c.changes[i % c.changes.len()]);
            body.push(' ');
        }
        body.push_str("'c e g b'16 ");
    }
    format!("#synth va\n{}A t120 {} o4 {}\n", c.defs, c.head, body)
}

/// 曲を最後まで鳴らし、1 回ごとの時間（ms）を返す。
fn run(src: &str) -> Vec<f64> {
    let (song, diags) = pikopiko::synth::compile(src);
    let Some(song) = song else {
        panic!(
            "解析できない：{}",
            diags.first().map(|d| d.message()).unwrap_or_default()
        );
    };
    let mut player = pikopiko::synth::player(Arc::new(song), RATE);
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
    let mut sorted = times.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let p99 = sorted
        .get(sorted.len().saturating_sub(1) * 99 / 100)
        .copied()
        .unwrap_or(0.0);
    (mean, p99)
}

fn main() {
    let budget = BLOCK as f64 * 1000.0 / RATE as f64;
    println!("## 1. 再生中にパラメータを変える（1 回の予算 {budget:.2}ms）");
    println!(
        "{:<44} {:>8} {:>8} {:>12}",
        "場合", "平均ms", "p99ms", "p99の増え方"
    );
    let mut base = 0.0;
    for c in CASES {
        // 1 回目は表を作る分などが入るので、2 回測って後の方を使う
        let _ = run(&case_song(c));
        let (mean, p99) = stats(&run(&case_song(c)));
        if c.changes.is_empty() {
            base = p99;
            println!("{:<44} {:>8.3} {:>8.3} {:>12}", c.name, mean, p99, "—");
        } else {
            let rise = (p99 - base) / budget * 100.0;
            println!(
                "{:<44} {:>8.3} {:>8.3} {:>10.1}%{}",
                c.name,
                mean,
                p99,
                rise,
                if rise > 10.0 {
                    "  ← 予算の 10% 超"
                } else {
                    ""
                }
            );
        }
    }

    println!();
    println!("## 2. 曲を作り直す（翻訳＋Player を作る）");
    for path in REBUILD_SONGS {
        rebuild(path);
    }
}

/// 曲を 20 回作り直し、1 回目と 2 回目以降の中央値（翻訳と `Player` を作る時間の内訳）を出す。
fn rebuild(path: &str) {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{path}: {e}");
            return;
        }
    };
    let mut times = Vec::new();
    let mut compile_times = Vec::new();
    for _ in 0..20 {
        let t = Instant::now();
        let (song, diags) = pikopiko::synth::compile(&src);
        let Some(song) = song else {
            eprintln!(
                "解析できない：{}",
                diags.first().map(|d| d.message()).unwrap_or_default()
            );
            return;
        };
        compile_times.push(t.elapsed().as_secs_f64() * 1000.0);
        let player = pikopiko::synth::player(Arc::new(song), RATE);
        std::hint::black_box(&player);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let first = times[0];
    let mut rest = times[1..].to_vec();
    rest.sort_by(|a, b| a.total_cmp(b));
    let median = rest[rest.len() / 2];
    let mut ct = compile_times[1..].to_vec();
    ct.sort_by(|a, b| a.total_cmp(b));
    let compile_median = ct[ct.len() / 2];
    println!(
        "{path}: 1 回目 {first:.1}ms、2 回目以降の中央値 {median:.1}ms（うち翻訳 {compile_median:.1}ms、Player を作る {:.1}ms）{}",
        median - compile_median,
        if median > 50.0 { "  ← 50ms 超" } else { "" }
    );
}
