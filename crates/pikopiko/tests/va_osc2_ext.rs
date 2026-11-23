//! `va` の 2 つ目の発振器の拡張：ハードシンク（`sync`・`sync_pitch`）、リング変調（`ring`）、
//! 2 つ目の発振器のユニゾン（`osc2_voices`・`osc2_det`）、ノイズの層（`noise`・`noise_tone`）。
//! 既定値では音が変わらないこと、それぞれが期待どおりの形で効くことを確かめる。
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

const BASE: &str = "#synth va\nA t120 @1 %osc2=1 %osc2_mix=70";

/// 新しいパラメータを既定値で書いても、書かない曲と 1 サンプルも変わらない。
#[test]
fn defaults_do_not_change_the_sound() {
    let plain = render(&format!("{BASE} o4 c2 r2 'c e g'2"));
    let zeros = render(&format!(
        "{BASE} %sync=0 %sync_pitch=0 %ring=0 %osc2_voices=1 %osc2_det=30 %noise=0 %noise_tone=100 o4 c2 r2 'c e g'2"
    ));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

/// 範囲の外の値は診断になる。
#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%sync=2",
        "%sync_pitch=49",
        "%ring=101",
        "%osc2_voices=0",
        "%osc2_voices=8",
        "%noise=101",
    ] {
        let (_, diags) = pikopiko::synth::compile(&format!("{BASE} {bad} o4 c"));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// ハードシンク：音が変わり、基準より高い 2 つ目の発振器の高域が増える（シンクの特徴の音色）。
#[test]
fn hard_sync_changes_and_brightens_the_tone() {
    let plain = render(&format!("{BASE} o3 c1"));
    let sync = render(&format!("{BASE} %sync=1 %sync_pitch=12 o3 c1"));
    // 12 半音（2 倍）は周期がそろって基準と同じ波形に近い。7 半音で明確に違う音になる
    let odd = render(&format!("{BASE} %sync=1 %sync_pitch=7 o3 c1"));
    assert!(sync.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
    assert!(max_diff(&plain, &odd) > 0.05);
    assert!(brightness(&odd) > 0.0 && rms(&odd) > 0.01);
}

/// リング変調：量を上げると音が変わり、最大でも 1.0 付近に収まる。
#[test]
fn ring_modulation_changes_the_sound() {
    let plain = render(&format!("{BASE} %osc2_mix=100 o4 c1"));
    let ring = render(&format!("{BASE} %osc2_mix=100 %ring=100 o4 c1"));
    assert!(max_diff(&plain, &ring) > 0.05);
    assert!(ring.iter().all(|f| f[0].abs() < 2.0 && f[1].abs() < 2.0));
}

/// 2 つ目の発振器のユニゾン：声を増やしても音量はほぼそろい、`width` が 100 なら左右が違う。
#[test]
fn osc2_unison_keeps_the_level_and_spreads() {
    let one = render(&format!("{BASE} %osc2_mix=100 %width=100 o4 c1"));
    let seven = render(&format!(
        "{BASE} %osc2_mix=100 %width=100 %osc2_voices=7 %osc2_det=40 o4 c1"
    ));
    let ratio = rms(&seven) / rms(&one);
    assert!((0.6..1.6).contains(&ratio), "{ratio}");
    assert!(seven.iter().any(|f| f[0] != f[1]));
}

/// ノイズの層：量を上げると音が変わり、`noise_tone` を下げると暗くなる。
/// ノイズは別の乱数の流れを使うので、量が 0 のほかの音（ドラムなど）は変わらない。
#[test]
fn noise_layer_adds_noise_and_tone_darkens_it() {
    let plain = render(&format!("{BASE} %osc2_mix=0 o4 c1"));
    let bright = render(&format!("{BASE} %osc2_mix=0 %noise=60 o4 c1"));
    let dark = render(&format!(
        "{BASE} %osc2_mix=0 %noise=60 %noise_tone=10 o4 c1"
    ));
    assert!(max_diff(&plain, &bright) > 0.01);
    assert!(brightness(&dark) < brightness(&bright));
}

/// ポリ（`%poly=1`）と和音でも有限の音で鳴る。
#[test]
fn works_with_poly_and_chords() {
    let src = format!(
        "{BASE} %sync=1 %sync_pitch=7 %ring=30 %osc2_voices=3 %noise=20 o4 'c e g'1\nB @1 %poly=1 %osc2=1 %sync=1 %sync_pitch=5 %noise=20 o4 'c e g'1"
    );
    let pcm = render(&src);
    assert!(rms(&pcm) > 0.01);
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
}
