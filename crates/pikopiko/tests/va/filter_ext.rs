//! `va` のフィルターの拡張：ラダー（`fmode`）、入力の歪み（`fdrive`）、2 つ目のフィルター（`f2`・`f2_type`・`f2_cut`）。
//! 既定値では音が変わらないこと、それぞれが期待どおりに効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    let sum: f32 = pcm.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum();
    (sum / (2 * pcm.len().max(1)) as f32).sqrt()
}

/// 隣どうしの差の RMS を音量で割ったもの（高域が多いほど大きい）。
fn brightness(pcm: &[[f32; 2]]) -> f32 {
    let diff: f32 = pcm
        .windows(2)
        .map(|w| {
            let l = w[1][0] - w[0][0];
            let r = w[1][1] - w[0][1];
            l * l + r * r
        })
        .sum();
    (diff / (2 * pcm.len().max(2)) as f32).sqrt() / rms(pcm).max(1e-9)
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @1 {extra} o3 c1")
}

#[test]
fn defaults_do_not_change_the_sound() {
    let plain = render(&song("%cutoff=60 %res=30"));
    let zeros = render(&song(
        "%cutoff=60 %res=30 %fmode=0 %fdrive=0 %f2=0 %f2_type=0 %f2_cut=64",
    ));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%fmode=2",
        "%fdrive=101",
        "%f2=3",
        "%f2_type=4",
        "%f2_cut=128",
    ] {
        let (_, diags) = pikopiko::synth::compile(&song(bad));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// ラダーは 24dB/oct なので、同じカットオフの 12dB の状態変数より高域が少ない。共振を最大にしても有限で収まる。
#[test]
fn ladder_is_steeper_and_stable() {
    let svf = render(&song("%cutoff=60 %res=10"));
    let lad = render(&song("%cutoff=60 %res=10 %fmode=1"));
    assert!(brightness(&lad) < brightness(&svf));
    for cutoff in [0, 40, 80, 127] {
        for res in [0, 50, 100] {
            let pcm = render(&song(&format!(
                "%fmode=1 %cutoff={cutoff} %res={res} %fdrive=50"
            )));
            assert!(
                pcm.iter()
                    .all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 8.0),
                "{cutoff} {res}"
            );
        }
    }
}

/// 共振を上げると、ラダーはカットオフの付近が強まる（共振で音が変わる）。
#[test]
fn ladder_resonance_changes_the_sound() {
    let low = render(&song("%fmode=1 %cutoff=60 %res=0"));
    let high = render(&song("%fmode=1 %cutoff=60 %res=90"));
    assert!(max_diff(&low, &high) > 0.05);
}

/// 歪み：音が変わり、倍音が増える（明るくなる）。
#[test]
fn drive_adds_harmonics() {
    let clean = render(&song("@3 %cutoff=127"));
    let driven = render(&song("@3 %cutoff=127 %fdrive=80"));
    assert!(max_diff(&clean, &driven) > 0.01);
    assert!(brightness(&driven) > brightness(&clean));
    assert!(driven.iter().all(|f| f[0].is_finite() && f[0].abs() < 4.0));
}

/// 2 つ目のフィルター：ローパス → ハイパスの直列は、ローパスだけより音が細い（バンドパス）。
/// 並列は直列と違う音。
#[test]
fn second_filter_serial_and_parallel() {
    let lp = render(&song("%cutoff=70"));
    let serial = render(&song("%cutoff=70 %f2=1 %f2_type=1 %f2_cut=40"));
    let parallel = render(&song("%cutoff=70 %f2=2 %f2_type=1 %f2_cut=40"));
    assert!(rms(&serial) < rms(&lp));
    assert!(max_diff(&serial, &parallel) > 0.01);
    assert!(max_diff(&lp, &parallel) > 0.01);
    assert!(parallel
        .iter()
        .all(|f| f[0].is_finite() && f[1].is_finite()));
}

/// ポリフォニックと和音でも有限の音で鳴る。
#[test]
fn works_with_poly_and_chords() {
    let src = "#synth va\nA t120 @1 %fmode=1 %res=60 %f2=1 %f2_type=1 %fdrive=30 o3 'c e g'1\nB @1 %poly=1 %fmode=1 %f2=2 %f2_cut=90 o3 'c e g'1";
    let pcm = render(src);
    assert!(rms(&pcm) > 0.01);
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
}
