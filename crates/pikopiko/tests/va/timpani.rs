//! `va` のティンパニ `@19`：音程が下がらない・モードの比・ロールで鳴りが途切れない・撥の硬さ・手で止める。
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

/// `from` 秒から `len` サンプルの区間で、周波数 `hz` の成分の振幅（ハン窓をかけた DFT の 1 点）。
fn amp(x: &[f32], from: f32, len: usize, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let seg = &x[a..(a + len).min(x.len())];
    let n = seg.len() as f32;
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    for (i, v) in seg.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
        let ph = std::f64::consts::TAU * hz as f64 * i as f64 / SR as f64;
        re += (v * w) as f64 * ph.cos();
        im += (v * w) as f64 * ph.sin();
        wsum += w as f64;
    }
    (2.0 * (re * re + im * im).sqrt() / wsum) as f32
}

/// `lo`〜`hi` Hz の中で一番強い周波数（0.05Hz 刻み）。
fn peak_hz(x: &[f32], from: f32, len: usize, lo: f32, hi: f32) -> f32 {
    let mut best = (0.0, lo);
    let mut f = lo;
    while f <= hi {
        let a = amp(x, from, len, f);
        if a > best.0 {
            best = (a, f);
        }
        f += 0.05;
    }
    best.1
}

fn cents(a: f32, b: f32) -> f32 {
    1200.0 * (a / b).log2()
}

fn rms(x: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    (x[a..b].iter().map(|v| v * v).sum::<f32>() / (b - a) as f32).sqrt()
}

/// o2 の d（約 73.4Hz）。
const D2: f32 = 73.416;

#[test]
fn pitch_does_not_fall_like_a_tom() {
    let timp = render("#synth va\nA t120 @19 %decay=120 o2 v15 d1");
    let early = peak_hz(&timp, 0.03, 8192, 66.0, 82.0);
    let late = peak_hz(&timp, 0.5, 8192, 66.0, 82.0);
    assert!(cents(early, D2).abs() < 15.0, "{early}");
    assert!(cents(late, D2).abs() < 10.0, "{late}");
    assert!(cents(early, late).abs() < 15.0, "{early} {late}");
    // タムは出だしで高く、そこから下がる（比べのため）
    let tom = render("#synth va\nA t120 @9 %decay=110 o2 v15 d1");
    let tom_early = peak_hz(&tom, 0.0, 1024, 60.0, 400.0);
    assert!(cents(tom_early, D2) > 100.0, "{tom_early}");
}

#[test]
fn modes_sit_near_timpani_ratios() {
    let x = render("#synth va\nA t120 @19 %decay=120 %timp_mallet=80 o2 v15 d1");
    let main = amp(&x, 0.02, 16384, D2);
    for r in [1.50f32, 1.98] {
        let on = amp(&x, 0.02, 16384, D2 * r);
        let off = amp(&x, 0.02, 16384, D2 * (r - 0.22));
        assert!(on > off * 4.0, "{r}: {on} {off}");
        assert!(on < main, "{r}: {on} {main}");
    }
}

#[test]
fn roll_keeps_ringing_at_the_pitch() {
    // 32 分音符で 1 小節。主な音の成分が音全体のどれだけを占めるか（タムは叩くたびに音程が動く）
    let share = |src: &str| {
        let x = render(src);
        let a = amp(&x, 0.5, 48_000, D2);
        (a * a / 2.0) / rms(&x, 0.5, 1.5).powi(2)
    };
    let timp = share("#synth va\nA t120 @19 %decay=120 o2 v12 d1:32 r1");
    let tom = share("#synth va\nA t120 @9 %decay=110 o2 v12 d1:32 r1");
    assert!(timp > 0.6, "{timp}");
    assert!(timp > tom * 3.0, "{timp} {tom}");
}

#[test]
fn harder_mallet_is_brighter() {
    let ratio = |mallet: u32| {
        let x = render(&format!(
            "#synth va\nA t120 @19 %decay=120 %timp_mallet={mallet} o2 v15 d1"
        ));
        amp(&x, 0.01, 8192, D2 * 2.44) / amp(&x, 0.01, 8192, D2)
    };
    let (soft, hard) = (ratio(0), ratio(100));
    assert!(hard > soft * 2.0, "{soft} {hard}");
}

#[test]
fn damping_shortens_the_ring() {
    let ring = |damp: u32| {
        let x = render(&format!(
            "#synth va\nA t120 @19 %decay=120 %timp_damp={damp} o2 v15 d1"
        ));
        rms(&x, 1.0, 1.4) / rms(&x, 0.0, 0.2)
    };
    let (open, damped) = (ring(0), ring(80));
    assert!(damped < open * 0.1, "{open} {damped}");
}

#[test]
fn volume_of_a_roll_moves_only_with_new_strokes() {
    // 強さを下げても、鳴っている余韻の音量は跳ばない（隣り合うサンプルの差が小さい）
    let x = render("#synth va\nA t120 @19 %decay=120 o2 v15 d4 v3 d4 r2");
    let jump = x.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
    let peak = x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(jump < peak * 0.25, "{jump} {peak}");
    assert!(x.iter().all(|v| v.is_finite()));
}
