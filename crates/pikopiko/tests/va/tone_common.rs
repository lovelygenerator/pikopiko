//! どの音色でも同じ意味で効く値（`tone_bright`・`tone_len`）の検査。
//!
//! 音の作り方ごとに名前の違う値（`cutoff`・`fmx2_level`・`add_tilt`…）を知らなくても、1 つの名前で明るさと長さを
//! 変えられることが約束なので、作り方の一覧（[`SOURCES`]）の全部と、音色集の全部の音色で確かめる。
#![cfg(feature = "va")]

use super::util::{brightness, check_library, pitched, render, SOURCES, SR};
use pikopiko::synth::tones::LibraryTone;

/// 音の高さを持つ種類のうち、明るくも丸くもなりにくい音色（[`every_library_tone_answers_to_tone_bright`]）。
/// 上げ下げする倍音がほとんどない（正弦波に近い、弦の胴の低い響きが主）か、後ろの歪みやミュートの帯域が倍音を決めている。
const HARDLY_CHANGES: &[&str] = &[
    "cinematic_piano",
    "felt_piano",
    "fuzz_guitar",
    "grain_arp",
    "grain_haze",
    "mute_bass",
    "mute_trumpet",
    "soft_clarinet",
    "soft_glockenspiel",
    "sub_bass",
    "theremin",
    "ukulele",
];

/// 音色 `t` に `extra` を足して、中央の高さで 2 分音符を鳴らした音。
fn play(t: &LibraryTone, extra: &str) -> Vec<[f32; 2]> {
    let octave = match t.kind {
        "bass" => 2,
        "guitar" | "strings" | "brass" => 3,
        _ => 4,
    };
    let (include, name) = (t.include_line(), t.name);
    let src = format!(
        "#synth va\n{include}\nA t120 ${name} {extra} %rev=0 %dly=0 %fader=40 o{octave} c2\n"
    );
    let (song, diags) = pikopiko::synth::compile(&src);
    let song = song.unwrap_or_else(|| panic!("{name}: {diags:?}"));
    pikopiko::synth::render(&song, SR, 0)
}

/// 区間（秒）の力。
fn power(x: &[[f32; 2]], from: f32, to: f32) -> f64 {
    let at = |t: f32| ((t * SR as f32) as usize).min(x.len());
    let part = &x[at(from)..at(to)];
    part.iter().flatten().map(|v| f64::from(*v).powi(2)).sum()
}

/// 既定の 100 を書いても、書かないときと 1 サンプルも変わらない。
#[test]
fn defaults_change_nothing() {
    for base in SOURCES {
        let song = |extra: &str| {
            render(&format!(
                "#synth va\nA t120 {base} {extra} o3 l4 v9 c e r\n"
            ))
        };
        assert_eq!(song(""), song("%tone_bright=100 %tone_len=100"), "{base}");
    }
}

/// `tone_bright` は、どの作り方でも、値の順に暗い方から明るい方へ変わる（強く弾いた音でも弱く弾いた音でも）。
#[test]
fn tone_bright_works_in_every_source() {
    for base in SOURCES {
        for v in [15, 9] {
            let b = |amount: u32| {
                let src = format!(
                    "#synth va\nA t120 {base} %tone_bright={amount} %fader=15 v{v} o3 c1\n"
                );
                brightness(&render(&src), 0.0, 1.0)
            };
            let steps = [0, 50, 100, 150, 200].map(b);
            for pair in steps.windows(2) {
                assert!(pair[1] > pair[0] * 1.03, "{base} v{v}: {steps:?}");
            }
        }
    }
}

/// `tone_len` は、どの作り方でも、消えるまでの長さを変える（離した後の余韻で見る）。
#[test]
fn tone_len_works_in_every_source() {
    for base in SOURCES {
        let tail = |amount: u32| {
            let src = format!("#synth va\nA t120 {base} %release=40 %tone_len={amount} o3 c4 r1\n");
            let x = render(&src);
            power(&x, 0.6, 2.0) / power(&x, 0.0, 0.5)
        };
        let (short, plain, long) = (tail(50), tail(100), tail(200));
        assert!(short < plain * 0.8, "{base}: {short} {plain}");
        assert!(long > plain * 1.2, "{base}: {plain} {long}");
    }
}

/// 音色集のどの音色も、`tone_bright` を下げれば丸く、上げれば明るくなる。
#[test]
fn every_library_tone_answers_to_tone_bright() {
    check_library(|t| {
        // 50ms ごとの明るさの、対数の平均（頭の一瞬だけで決まらないように）
        let b = |amount: u32| {
            let x = play(t, &format!("%tone_bright={amount}"));
            let frames = (0..20).map(|i| i as f32 * 0.05);
            let logs = frames.map(|at| brightness(&x, at, at + 0.05).max(1e-9).ln());
            (logs.sum::<f64>() / 20.0).exp()
        };
        let (dark, plain, bright) = (b(30), b(100), b(170));
        let clear = dark < plain * 0.98 && bright > plain * 1.035;
        // 打楽器と効果音は、もとから高い音だけのもの（ハイハット）も低い音だけのものもあるので、逆に動かないことだけを見る
        let ok = if pitched(t.kind) {
            clear != HARDLY_CHANGES.contains(&t.name)
        } else {
            dark < plain * 1.01 && bright > plain * 0.9
        };
        if !ok {
            return vec![format!(
                "明るさの変化（または例外の一覧）が合わない（{:.2} 倍・{:.2} 倍）",
                dark / plain,
                bright / plain
            )];
        }
        Vec::new()
    });
}
