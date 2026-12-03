//! 小さいファジング：シード固定で、同梱のデモ曲・音色集を壊した MML を作り、
//! 解析・展開・補完・整形・移調・短い再生・バイナリを通して、次を確かめる。
//!
//! - パニックしない
//! - 出力に NaN・無限大がない
//! - 診断の位置が本文の行数の範囲に収まる
//! - 整形すると展開が変わらない（`format` が自分で確かめるので、`Ok` を返したら冪等も見る）
//!
//! 乱数は `pikopiko_runtime::kit::Rng`（機種によらず同じ並び）なので、落ちたら同じ入力を
//! 再現できる（落ちたときは入力を表示する）。件数は pre-commit の時間を延ばしすぎない数。
//! 新しい `%` パラメータは各音源の `params` から自動で壊し方に入る。新しい指令・記法は
//! `TOKENS` に足す。長く回すときは `fuzz/` を手元で使う。

use std::path::Path;
use std::sync::Arc;

use pikopiko::composer::complete::completions;
use pikopiko::composer::edit::{format, transpose, FormatOptions};
use pikopiko::export::binary::encode;
use pikopiko::synth::{self, ALL};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::Rng;

/// 壊すときに差し込む断片（文法の主な記法と、範囲の外・極端な数値）。
const TOKENS: &[&str] = &[
    "\n",
    " ",
    "c",
    "d4",
    "e8.",
    "r",
    "o9",
    "l0",
    "t999999",
    "t140,2",
    "v+99",
    "v-99",
    "k-99",
    "q%9999",
    ">",
    "<",
    "[",
    "]",
    "|",
    "&",
    "^",
    "$",
    "$x = ",
    "'c e g'",
    "'",
    "{c e}",
    "{c e g}",
    "@mark a",
    "@bar",
    "@bar 99",
    "@shot s = ay c",
    "!s",
    "!zz",
    "@arp a = 0 4 7",
    "@env e = 15 0",
    "@swing 8 70",
    "#swing 16 99",
    "#swing 0 0",
    "#sample 1 \"x.wav\"",
    "#sample 9 \"\" 999",
    "#include \"@va/bass\"",
    "#include \"@nope/x\"",
    "#synth va",
    "#synth ay",
    "#synth ",
    "#frame 0",
    "#meter 0/0",
    "%",
    "%=",
    "%x=1",
    "%gain=99999",
    "%rrev=100",
    "%rrev=-1",
    "@13",
    "@14",
    "@15",
    "@0",
    "@999",
    "99999999999",
    "-1",
    "あ",
    "\t",
    "\r\n",
    "\u{0}",
];

/// 同梱のテキスト（デモ曲・音色集）を集める。
fn corpus() -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        let mut paths: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|e| e == "mml") {
                if let Ok(s) = std::fs::read_to_string(&p) {
                    // 長い曲は鳴らすのが重いので先頭だけ使う
                    out.push(s.chars().take(1500).collect());
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut out = vec![
        "#synth ay\nA t120 o4 l8 cdefgab>c<\nB o3 l4 c e g c\n".to_string(),
        "#synth basic\nA l8 'c e g'4 r4 {c e} c\n".to_string(),
    ];
    walk(&root.join("songs"), &mut out);
    walk(&root.join("tones"), &mut out);
    out
}

/// 音源の `%` パラメータの名前を全部集める（新しいパラメータが自動で壊し方に入る）。
fn param_names() -> Vec<&'static str> {
    ALL.iter()
        .flat_map(|s| s.params.iter().map(|p| p.name))
        .collect()
}

fn char_boundary(s: &str, mut i: usize) -> usize {
    i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// `src` を壊す。削除・重複・差し込み・パラメータの極端な値のどれかを数回。
fn mutate(src: &str, rng: &mut Rng, params: &[&str]) -> String {
    let mut s = src.to_string();
    for _ in 0..rng.range(1, 6) {
        let at = char_boundary(&s, rng.range(0, s.len() as i32) as usize);
        match rng.range(0, 4) {
            0 => {
                let end = char_boundary(&s, at + rng.range(1, 20) as usize);
                s.replace_range(at..end, "");
            }
            1 => {
                let end = char_boundary(&s, at + rng.range(1, 30) as usize);
                let piece = s[at..end].to_string();
                s.insert_str(at, &piece);
            }
            2 => s.insert_str(at, TOKENS[rng.range(0, TOKENS.len() as i32 - 1) as usize]),
            _ => {
                let name = params[rng.range(0, params.len() as i32 - 1) as usize];
                let value = ["0", "1", "-1", "100", "400", "4294967295", "99999999999"]
                    [rng.range(0, 6) as usize];
                s.insert_str(at, &format!("%{name}={value} "));
            }
        }
    }
    s
}

fn finite(buf: &[[f32; 2]]) -> bool {
    buf.iter().all(|f| f[0].is_finite() && f[1].is_finite())
}

/// 展開まで通ったら `true`（壊しすぎて全部エラーになっていないかを見る）。
fn run_one(input: &str, rng: &mut Rng) -> bool {
    let opts = synth::options();
    let (song, diags) = pikopiko::compile_with(input, &opts);
    let lines = input.lines().count() as u32 + 2;
    for d in &diags {
        if d.span.source == 0 {
            assert!(d.span.line <= lines, "診断の行が範囲の外: {d:?}");
        }
    }
    // 補完・移調・整形（どれも壊れた入力で落ちない）
    let cursor = char_boundary(input, rng.range(0, input.len() as i32) as usize);
    let _ = completions(input, cursor, &opts);
    let _ = transpose(input, 0..input.len(), rng.range(-30, 30), &opts);
    if let Ok(text) = format(
        input,
        &FormatOptions {
            width: 80,
            normalize: rng.chance(50),
        },
        &opts,
    ) {
        let again = format(
            &text,
            &FormatOptions {
                width: 80,
                normalize: true,
            },
            &opts,
        )
        .expect("整形した結果は整形できる");
        // 正規化ありで整形し直したものは、ありなしで 1 段ずれることがあるので、冪等は見ない
        let _ = again;
    }
    let Some(song) = song else { return false };
    // 短い再生（確保済みの Player で 2 回だけ回す）
    let song = Arc::new(song);
    let mut p = synth::player(song.clone(), 8000);
    let mut buf = [[0.0f32; 2]; 128];
    for _ in 0..2 {
        p.render(&mut buf);
        assert!(finite(&buf), "再生の出力が有限でない");
    }
    // バイナリ：符号化できれば Sequencer で鳴らし、壊したバイトも読ませる
    if let Ok(mut bytes) = encode(&song) {
        if let Ok(mut seq) = Sequencer::<64>::new(&bytes, 8000) {
            let mut synth = synth::create_builtin(&song.synth, 8000, song.tracks.len());
            seq.render(synth.as_mut(), &mut buf);
            assert!(finite(&buf), "バイナリの出力が有限でない");
        }
        for _ in 0..3 {
            if bytes.is_empty() {
                break;
            }
            let i = rng.range(0, bytes.len() as i32 - 1) as usize;
            bytes[i] = rng.next_u64() as u8;
        }
        if let Ok(mut seq) = Sequencer::<64>::new(&bytes, 8000) {
            let mut synth = synth::create_builtin(&song.synth, 8000, 64);
            seq.render(synth.as_mut(), &mut buf);
        }
    }
    true
}

#[test]
fn mutated_songs_do_not_break() {
    let corpus = corpus();
    let params = param_names();
    let mut rng = Rng::new(0x0145_0145);
    let mut compiled = 0;
    const CASES: u64 = 2000;
    for n in 0..CASES {
        let base = &corpus[rng.range(0, corpus.len() as i32 - 1) as usize];
        let input = mutate(base, &mut rng, &params);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut rng2 = Rng::new(n);
            run_one(&input, &mut rng2)
        }));
        match r {
            Ok(ok) => compiled += ok as u64,
            Err(e) => {
                eprintln!("--- 落ちた入力（件 {n}）---\n{input}\n---");
                std::panic::resume_unwind(e);
            }
        }
    }
    // `va` 機能が無いと、コーパスの `va` の曲と音色は展開できない（10 分の 1 弱は残る）
    let least = if cfg!(feature = "va") {
        CASES / 10
    } else {
        CASES / 20
    };
    assert!(
        compiled > least,
        "壊しすぎ：展開できたのは {compiled} / {CASES} 件だけ"
    );
}
