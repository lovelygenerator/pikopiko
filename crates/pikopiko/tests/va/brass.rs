//! `va` の金管の奏法：ブラッシー（`brass`）・フォール・ドゥイット（`fall`）・ミュート（`bmute`）・
//! フラッター（`flutter`）・グロウル（`growl`）。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect()
}

fn seg(x: &[f32], from: f32, to: f32) -> &[f32] {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    &x[a..b]
}

/// 零点通過の数から求めた周波数（Hz）。
fn freq(x: &[f32]) -> f32 {
    let n = x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
    n as f32 * SR as f32 / x.len() as f32
}

/// 明るさのめやす：約 1.5kHz の 2 段のハイパスを通した成分の割合（高い成分が多いほど大きい）。
fn bright(x: &[f32]) -> f32 {
    let a = (-std::f32::consts::TAU * 1500.0 / SR as f32).exp();
    let (mut p1, mut y1, mut p2, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let (mut hi, mut all) = (0.0f32, 0.0f32);
    for &v in x {
        // 1 次のハイパスを 2 回
        y1 = a * (y1 + v - p1);
        p1 = v;
        y2 = a * (y2 + y1 - p2);
        p2 = y1;
        hi += y2 * y2;
        all += v * v;
    }
    hi / all.max(1e-12)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

const BASE: &str = "@0 %cutoff=60 %fenv=0 %attack=2 %decay=50 %sustain=90 %release=30";

#[test]
fn defaults_leave_the_sound_unchanged() {
    let src = format!("#synth va\nA t120 {BASE} o4 v15 g2 r2");
    let plain = render(&src);
    let zero = render(&src.replace(
        "%release=30",
        "%release=30 %brass=0 %fall=24 %bmute=0 %flutter=0 %growl=0",
    ));
    assert_eq!(plain, zero);
}

#[test]
fn brass_brightens_hard_notes_more_than_soft_ones() {
    let gap = |brass: u32| {
        let x = render(&format!(
            "#synth va\nA t120 {BASE} %brass={brass} o4 v15 g2 v6 g2"
        ));
        bright(seg(&x, 0.4, 0.9)) / bright(seg(&x, 1.4, 1.9))
    };
    let (plain, brass) = (gap(0), gap(100));
    assert!(brass > plain * 1.3, "{plain} {brass}");
}

#[test]
fn brightness_arrives_after_the_level() {
    let x = render(&format!(
        "#synth va\nA t120 {BASE} %brass=100 %brass_lag=80 o4 v15 g1"
    ));
    assert!(bright(seg(&x, 0.005, 0.025)) < bright(seg(&x, 0.3, 0.5)));
}

#[test]
fn fall_and_doit_bend_after_release() {
    // g4（約 392Hz）を 4 分音符の 6/8 で離し、離した後の音程を見る
    let at = |fall: u32| {
        let x = render(&format!(
            "#synth va\nA t120 {BASE} %release=80 %fall={fall} %fall_time=30 %fall_fade=0 o4 v15 q6 g4 r1"
        ));
        (
            freq(seg(&x, 0.1, 0.3)),
            freq(seg(&x, 0.375 + 0.25, 0.375 + 0.35)),
        )
    };
    let (held, none) = at(24);
    assert!(
        (held - 392.0).abs() < 10.0 && (none - 392.0).abs() < 10.0,
        "{held} {none}"
    );
    let (_, fall) = at(12);
    assert!(fall < 250.0, "{fall}");
    let (_, doit) = at(31);
    assert!(doit > 480.0, "{doit}");
}

#[test]
fn mutes_shape_the_band_and_plunger_opens() {
    let tone = |extra: &str| {
        let x = render(&format!(
            "#synth va\nA t120 {BASE} %cutoff=110 {extra} o4 v15 g1"
        ));
        bright(seg(&x, 0.2, 0.8))
    };
    // カップは高域も丸めるので、ストレートより暗い
    let straight = tone("%bmute=1");
    let cup = tone("%bmute=2");
    assert!(cup < straight * 0.7, "{straight} {cup}");
    let closed = tone("%bmute=4 %bmute_open=0");
    let opened = tone("%bmute=4 %bmute_open=100");
    assert!(opened > closed * 1.3, "{closed} {opened}");
}

#[test]
fn flutter_trembles_at_its_rate() {
    let x = render(&format!(
        "#synth va\nA t120 {BASE} %flutter=100 %flutter_rate=30 o4 v15 g1"
    ));
    // 5ms ごとの大きさの並びを、平均を引いて零点通過で数える
    let win = (SR / 200) as usize;
    let s = seg(&x, 0.2, 1.2);
    let env: Vec<f32> = s.chunks(win).map(rms).collect();
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let centered: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let crossings = centered
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count() as f32;
    assert!((crossings - 30.0).abs() < 6.0, "{crossings}");
}

#[test]
fn growl_and_poly_stay_finite() {
    let x = render(&format!(
        "#synth va\nA t120 {BASE} %growl=100 %brass=80 %fall=10 %poly=1 o4 v15 q6 'c e g'2 r2"
    ));
    assert!(x.iter().all(|v| v.is_finite()));
    assert!(rms(seg(&x, 0.2, 0.6)) > 0.01);
}
