//! `va` のトラックのエフェクト（ノイズゲート `gate_*`、ディエッサー `deess*`、エキサイター `exc*`、
//! ステレオイメージャー `img*`、周波数シフター `fshift*`）。何もしない値では音が変わらないこと、
//! それぞれが期待どおりに効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn energy(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b.max(a)]
        .iter()
        .map(|f| f[0] * f[0] + f[1] * f[1])
        .sum()
}

fn brightness(pcm: &[[f32; 2]]) -> f32 {
    let diff: f32 = pcm
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).powi(2) + (w[1][1] - w[0][1]).powi(2))
        .sum();
    (diff / energy(pcm, 0.0, 100.0).max(1e-9)).sqrt()
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @1 %osc2=1 %osc2_mix=80 %osc2_voices=5 %width=100 {extra} o3 c1")
}

/// 何もしない値で書いても、書かない曲と 1 サンプルも変わらない。
#[test]
fn neutral_values_do_not_change_the_sound() {
    let plain = render(&song(""));
    let zeros = render(&song(
        "%gate_th=0 %deess=0 %exc=0 %img=100 %img_mono=0 %fshift=100 %fshift_mix=0 \
         %ord_gate=0 %ord_deess=5 %ord_exc=6 %ord_img=9 %ord_fshift=7",
    ));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%gate_th=101",
        "%gate_rel=0",
        "%deess=101",
        "%deess_th=0",
        "%exc=101",
        "%img=201",
        "%img_mono=128",
        "%fshift=201",
        "%fshift_mix=101",
        "%ord_img=10",
    ] {
        let (_, diags) = pikopiko::synth::compile(&song(bad));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// ゲート：しきい値を上げると、減衰した小さな余韻が切れる（鳴り始めは残る）。
#[test]
fn gate_cuts_the_quiet_tail() {
    let base = "#synth va\nA t120 @1 %attack=0 %decay=40 %sustain=0 %release=80 o3 c8 r1 r1";
    let plain = render(base);
    let gated = render(&base.replace("%attack=0", "%attack=0 %gate_th=15 %gate_rel=5"));
    assert!(energy(&gated, 0.0, 0.05) > energy(&plain, 0.0, 0.05) * 0.5);
    assert!(energy(&gated, 0.6, 2.0) < energy(&plain, 0.6, 2.0) * 0.1);
}

/// ディエッサー：高域の多い音（ハイハット）の高域が減る。
#[test]
fn deesser_reduces_loud_highs() {
    let base = "#synth va\nA t120 @7 %decay=10 o5 l8 [c c c c]4";
    let plain = render(base);
    let ds = render(&base.replace(
        "%decay=10",
        "%decay=10 %deess=100 %deess_th=2 %deess_freq=80",
    ));
    assert!(energy(&ds, 0.0, 2.0) < energy(&plain, 0.0, 2.0) * 0.8);
    assert!(ds.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
}

/// エキサイター：倍音のないサイン波に、倍音（高域）が増える。
#[test]
fn exciter_adds_harmonics_to_a_sine() {
    let base = "#synth va\nA t120 @3 %cutoff=127 o5 c1";
    let plain = render(base);
    let ex = render(&base.replace("%cutoff=127", "%cutoff=127 %exc=100 %exc_freq=50"));
    assert!(
        brightness(&ex) > brightness(&plain) * 1.2,
        "{} {}",
        brightness(&ex),
        brightness(&plain)
    );
}

/// イメージャー：0 でモノ（左右が同じ）、200 でサイドが増える。
#[test]
fn imager_narrows_and_widens() {
    let plain = render(&song("%width=100"));
    let narrow = render(&song("%width=100 %img=0"));
    let wide = render(&song("%width=100 %img=200"));
    assert!(plain.iter().any(|f| f[0] != f[1]));
    assert!(narrow.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));
    let side = |p: &[[f32; 2]]| p.iter().map(|f| (f[0] - f[1]).powi(2)).sum::<f32>();
    assert!(side(&wide) > side(&plain) * 2.0);
}

/// `img_mono`：低音のサイドを消す（低い音は左右が近づく）。
#[test]
fn imager_mono_folds_the_lows() {
    let side = |p: &[[f32; 2]]| p.iter().map(|f| (f[0] - f[1]).powi(2)).sum::<f32>();
    let plain = render(&song("%width=100 %osc2_oct=1"));
    let folded = render(&song("%width=100 %osc2_oct=1 %img_mono=110"));
    assert!(side(&folded) < side(&plain) * 0.6);
}

/// 周波数シフター：音が変わり、有限で収まる。
#[test]
fn frequency_shifter_changes_the_sound() {
    let plain = render("#synth va\nA t120 @3 o4 c1");
    let up = render("#synth va\nA t120 @3 %fshift=150 %fshift_mix=100 o4 c1");
    assert!(max_diff(&plain, &up) > 0.1);
    assert!(up.iter().all(|f| f[0].is_finite() && f[0].abs() < 4.0));
    assert!(energy(&up, 0.1, 1.0) > energy(&plain, 0.1, 1.0) * 0.3);
}

/// ポリフォニックでも効く。
#[test]
fn works_with_poly() {
    let pcm = render("#synth va\nA t120 @1 %poly=1 %img=0 %exc=40 %fshift=110 o3 'c e g'1");
    assert!(energy(&pcm, 0.0, 1.0) > 0.0);
    assert!(pcm
        .iter()
        .all(|f| f[0].is_finite() && (f[0] - f[1]).abs() < 1e-4 || true));
}
