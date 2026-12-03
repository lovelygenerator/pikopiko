//! `@wave` を `basic`（`@5`）と `va`（`@13`・`%wt=8`）で鳴らす。
//!
//! 波形メモリを持たない音源でも、32 個の波形を書けば鳴ることと、音源どうしで波形の形が音に出る
//! ことを確かめる。`Player` の音だけを見る（バイナリの往復は `wave.rs` が SCC で見ている）。
#![cfg(feature = "va")]

use std::sync::Arc;

use pikopiko::synth::{compile as compile_all, player};

const SR: u32 = 22_050;

fn render(src: &str, frames: usize) -> Vec<[f32; 2]> {
    let (song, d) = compile_all(src);
    let song = song.unwrap_or_else(|| panic!("{d:?}"));
    let mut p = player(Arc::new(song), SR);
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
    out
}

fn peak(out: &[[f32; 2]]) -> f32 {
    out.iter().flatten().fold(0.0f32, |a, &b| a.max(b.abs()))
}

fn square_def(name: &str) -> String {
    let v: Vec<String> = (0..32)
        .map(|n| if n < 16 { "127" } else { "-128" }.to_string())
        .collect();
    format!("@wave {name} = {}", v.join(" "))
}

fn zero_def(name: &str) -> String {
    format!("@wave {name} = {}", vec!["0"; 32].join(" "))
}

fn ramp_def(name: &str) -> String {
    let v: Vec<String> = (0..32).map(|n| (n * 8 - 128).to_string()).collect();
    format!("@wave {name} = {}", v.join(" "))
}

#[test]
fn basic_wave_tone_plays_the_written_wave() {
    // 前半 127・後半 -128 は、`basic` の 50% 矩形波（`@2`）とほぼ同じ音（振幅の差は 1/128）
    let sq = render(&format!("{}\nA @5 @wave s c4", square_def("s")), 4000);
    let plain = render("A @2 c4", 4000);
    assert!(peak(&sq) > 0.1);
    for (a, b) in sq.iter().zip(&plain) {
        assert!((a[0] - b[0]).abs() < 0.01, "{a:?} {b:?}");
    }
    // 0 だけの波形は無音、傾きの波形は別の音
    assert_eq!(
        peak(&render(
            &format!("{}\nA @5 @wave z c4", zero_def("z")),
            2000
        )),
        0.0
    );
    let ramp = render(&format!("{}\nA @5 @wave r c4", ramp_def("r")), 4000);
    assert_ne!(ramp, sq);
}

#[test]
fn basic_wave_tone_starts_as_a_triangle() {
    // `@wave` を書かなくても鳴る（最初は `@3` と同じ形の三角波）。波形メモリの段差だけを
    // 帯域制限するので、同じ形かは帯域制限をやめて（`%alias=1`）比べる
    let a = render("A %alias=1 @5 c4", 4000);
    let b = render("A %alias=1 @3 c4", 4000);
    assert!(peak(&a) > 0.1);
    for (x, y) in a.iter().zip(&b) {
        assert!((x[0] - y[0]).abs() < 0.01);
    }
}

#[test]
fn va_wave_plays_through_the_wavetable_oscillator() {
    let play = |def: String| {
        render(
            &format!("#synth va\n{def}\nA @13 %wt=8 %voices=1 @wave w o4 c2"),
            8000,
        )
    };
    let sq = play(square_def("w"));
    let ramp = play(ramp_def("w"));
    assert!(peak(&sq) > 0.05 && peak(&sq).is_finite());
    assert!(peak(&sq) <= 1.5);
    assert_ne!(sq, ramp, "波形が音に出ていない");
    // 0 だけの波形は無音
    assert!(peak(&play(zero_def("w"))) < 1e-6);
}

#[test]
fn va_wave_is_replaced_by_a_later_wave() {
    let src = format!(
        "#synth va\n{}\n{}\nA @13 %wt=8 %voices=1 o4 @wave a c8 @wave b c8",
        square_def("a"),
        zero_def("b")
    );
    let out = render(&src, 12_000);
    // 前半（a）は鳴り、後半（b）は無音になる
    let half = out.len() / 2;
    assert!(peak(&out[..half / 2]) > 0.05);
    assert!(peak(&out[half + 2000..]) < 1e-3);
}
