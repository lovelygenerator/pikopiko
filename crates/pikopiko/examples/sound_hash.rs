//! `va` の音のハッシュを並べる道具：音を変えないつもりの整理（部品の付け替え・速さの改善など）の前後で、
//! 音がサンプル単位で同じかを確かめるために使う。
//!
//! ```text
//! cargo run -p pikopiko --example sound_hash --features va,sfx,sfx-hd -- [群…]
//! ```
//!
//! 1 行に 1 つ「名前 サンプル数 ハッシュ（16 進）」を出す（翻訳できない曲は「名前 ERR 診断コード」）。行の並びは
//! いつも同じなので、前後の出力を `diff` で比べられる。群を省くと全部を出す。
//!
//! 群（どれも 48kHz、ループなしで書き出す）：
//! - `tones`：音色集の全音色を、単音・ポリフォニック・アンサンブルで短いフレーズ（旋律と和音）を鳴らす
//! - `lib`：同じ音色を音色集から読み込んで鳴らす（`@wave`・`@layer` などの定義が要る音色も含む）
//! - `forms`：全部の音色番号を、既定・変調の多い形・ポリフォニックの形・エフェクトを全部かけた形の 4 通りで
//! - `arts`：奏法（金管・弓）の組み合わせ
//! - `osc2`：2 つ目の発振器の声の数・ずれ・広がり・ハードシンク・リング
//! - `songs`：`songs/va/` のデモ曲（効果音の音源を使う曲は `sfx`・`sfx-hd` 機能がないと ERR になる）
//!
//! ハッシュは書き出した左右のサンプルのビット列の FNV-1a。浮動小数点の計算は機種をまたいで同じになるよう
//! 作っているので、同じ機種なら開発のビルドと本番のビルドでも同じ値になる。曲ごとに書き出しは独立なので、
//! CPU の数だけ並べて走らせる（出す順は変わらない）。
use pikopiko::synth::va::{presets::PRESETS, VA};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// 鳴らすフレーズ：旋律（8 分）と和音 2 つと全音符。単音・和音・つなぎ・音の終わりを通る。
const PHRASE: &str = "o4 l8 c e g > c < b g e c 'c e g'4 'd f a'4 c2";
const GROUPS: &[&str] = &["tones", "lib", "forms", "arts", "osc2", "songs"];

/// 書き出した音のハッシュ（FNV-1a、左右のサンプルのビット列）。
fn hash(pcm: &[[f32; 2]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for frame in pcm {
        for s in frame {
            for b in s.to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    h
}

/// 1 つの曲を翻訳して書き出し、出す行を返す。
fn line(name: &str, src: &str) -> String {
    let (song, diags) = pikopiko::synth::compile(src);
    let Some(song) = song else {
        return format!("{name} ERR {}", diags.first().map_or("", |d| d.code));
    };
    let pcm = pikopiko::synth::render(&song, 48_000, 0);
    format!("{name} {} {:016x}", pcm.len(), hash(&pcm))
}

/// 群 `group` の曲（名前と MML）を並べる。
fn jobs(group: &str) -> Vec<(String, String)> {
    // 単音・ポリフォニック・アンサンブル（奏者の数は群ごとに決めてある。変えると前に保存した値と比べられない）
    let modes = [("mono", ""), ("poly", "%poly=1"), ("ens", "%poly=1 %ens=4")];
    let modes3 = [("mono", ""), ("poly", "%poly=1"), ("ens", "%poly=1 %ens=3")];
    let mut v = Vec::new();
    match group {
        "tones" => {
            for p in PRESETS {
                for (k, extra) in modes {
                    v.push((
                        format!("{k}/{}", p.name),
                        format!("#synth va\nA t140 {} {extra} {PHRASE}\n", p.body),
                    ));
                }
            }
        }
        "lib" => {
            for p in PRESETS {
                for (k, extra) in modes {
                    v.push((
                        format!("lib-{k}/{}", p.name),
                        format!(
                            "#synth va\n#include \"@va/all\"\nA t140 ${} {extra} {PHRASE}\n",
                            p.name
                        ),
                    ));
                }
            }
        }
        "forms" => {
            let forms = [
                "",
                "%voices=9 %detune=40 %uni_drift=40 %uni_curve=30 %uni_blend=70 %osc2=2 %osc2_voices=3 %sub=40 %noise=20 %lfo_dest=4 %lfo_depth=40 %fm_uni=3 %fm_det=30 %fm_drift=50 %fm_env=40 %wt=3 %wt_pos=40 %wt_warp=30 %lfo2_dest=1 %lfo2_depth=30",
                "%poly=1 %voices=5 %osc2=1 %humanize=30 %fmx_ops=3 %sync=1 %ring=20",
                "%tdrive=40 %crush_bits=6 %comp=50 %phaser=40 %flanger=30 %grain=40 %rev=40 %dly=30 %cho=30 %sat=30 %bass_boost=6 %stut=1 %gate_th=30 %fshift=20 %exc=30 %img=40 %rot=30 %tape=30 %mbc=40",
            ];
            for t in 0..VA.tones.len() {
                for (i, f) in forms.iter().enumerate() {
                    v.push((
                        format!("form/@{t}/{i}"),
                        format!("#synth va\nA t140 @{t} {f} {PHRASE}\nB @{t} {f} o3 l16 [c c g c]4 'c g'2\n"),
                    ));
                }
            }
        }
        "arts" => {
            let arts = [
                "%brass=70 %brass_curve=20 %brass_lag=40",
                "%fall=12 %fall_time=30 %fall_curve=40 %fall_fade=50 %release=60",
                "%fall=30 %fall_time=10 %release=40 %brass=40",
                "%bmute=2 %bmute_amt=80 %flutter=40 %flutter_rate=30 %growl=50",
                "%bmute=4 %bmute_open=30 %bmute_amt=100 %brass=50",
                "%bow=60 %scratch=40",
                "%bow_drift=60 %symp=50 %bow=30 %glide=20 %glide_dip=10 %vbody=80 %bow_pos=20",
                "%bow=40 %brass=40 %fall=6 %fall_time=20 %expr=70",
            ];
            for t in [0, 1, 2, 12, 17, 18] {
                for (i, a) in arts.iter().enumerate() {
                    for (k, extra) in modes3 {
                        v.push((
                            format!("arts/@{t}/{i}/{k}"),
                            format!("#synth va\nA t140 @{t} {a} {extra} {PHRASE}\nB @{t} {a} o3 l8 c d e& f g4 r4 'c e'2\n"),
                        ));
                    }
                }
            }
        }
        "osc2" => {
            let cfgs = [
                "%osc2=1 %osc2_voices=2",
                "%osc2=2 %osc2_voices=3 %osc2_det=60",
                "%osc2=3 %osc2_voices=7 %osc2_det=100 %width=40",
                "%osc2=1 %osc2_voices=5 %width=0",
                "%osc2=2 %osc2_voices=4 %sync=1 %sync_pitch=36",
                "%osc2=1 %sync=1 %sync_pitch=30 %lfo_dest=11 %lfo_depth=50",
                "%osc2=3 %osc2_voices=6 %osc2_oct=3 %osc2_fine=60 %ring=40",
                "%osc2=2 %osc2_voices=7 %sync=1 %width=100 %osc2_mix=80",
            ];
            for t in [0, 1, 2, 3, 12, 13, 20] {
                for (i, c) in cfgs.iter().enumerate() {
                    for (k, extra) in modes3 {
                        v.push((
                            format!("osc2/@{t}/{i}/{k}"),
                            format!("#synth va\nA t140 @{t} {c} {extra} {PHRASE}\n"),
                        ));
                    }
                }
            }
        }
        "songs" => {
            let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/songs/va");
            let mut files: Vec<_> = std::fs::read_dir(dir)
                .expect("songs/va を読めない")
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "mml"))
                .collect();
            files.sort();
            for p in files {
                let src = std::fs::read_to_string(&p).expect("曲を読めない");
                v.push((
                    format!("song/{}", p.file_name().unwrap().to_string_lossy()),
                    src,
                ));
            }
        }
        _ => {
            eprintln!("知らない群：{group}（使えるのは {}）", GROUPS.join("・"));
            std::process::exit(2);
        }
    }
    v
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let groups: Vec<&str> = if args.is_empty() {
        GROUPS.to_vec()
    } else {
        args.iter().map(String::as_str).collect()
    };
    let all: Vec<(String, String)> = groups.iter().flat_map(|g| jobs(g)).collect();
    let out: Vec<Mutex<String>> = all.iter().map(|_| Mutex::new(String::new())).collect();
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some((name, src)) = all.get(i) else {
                    break;
                };
                *out[i].lock().unwrap() = line(name, src);
            });
        }
    });
    for l in out {
        println!("{}", l.into_inner().unwrap());
    }
}
