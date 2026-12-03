//! `va` の表情 `expr` と、トラックのエフェクトの順番 `ord_*` の検査。
//!
//! - `expr`：弓の圧力・息の強さのように、音量・フィルターの開き・弓のノイズを 1 つで動かす。
//!   既定（100）では 1 サンプルも変えない（既存の曲の音を守る。`tests/va/determinism.rs` のハッシュも見張る）。
//! - `ord_*`：トラックのエフェクトの順番を MML から変える。既定値では今の順と同じ音。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// 区間（秒）の RMS（左）。
fn rms(x: &[[f32; 2]], from: f32, to: f32) -> f64 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    let e: f64 = x[a..b].iter().map(|s| (s[0] as f64).powi(2)).sum();
    (e / (b - a) as f64).sqrt()
}

/// 音量によらない明るさの目安：1 サンプルの差の力 ÷ 元の力（高い成分が多いほど大きい）。
fn brightness(x: &[[f32; 2]], from: f32, to: f32) -> f64 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    let (mut e, mut d) = (0.0f64, 0.0f64);
    for i in a.max(1)..b {
        let s = x[i][0] as f64;
        let p = x[i - 1][0] as f64;
        e += s * s;
        d += (s - p) * (s - p);
    }
    d / e.max(1e-12)
}

const STRINGS: &str = "@0 %body=85 %bow=30 %scratch=30 %attack=6 %sustain=90 %release=18 %pan=8";

#[test]
fn expr_100_changes_nothing() {
    let base = format!("#synth va\nA t120 {STRINGS} o4 l2 a e 'a e'\n");
    let with = format!("#synth va\nA t120 {STRINGS} %expr=100 o4 l2 a e 'a e'\n");
    assert_eq!(render(&base), render(&with));
    let poly = format!("#synth va\nA t120 {STRINGS} %poly=1 o4 l2 'a e' 'b e'\n");
    let poly_with = format!("#synth va\nA t120 {STRINGS} %poly=1 %expr=100 o4 l2 'a e' 'b e'\n");
    assert_eq!(render(&poly), render(&poly_with));
}

#[test]
fn lower_expr_is_quieter_and_darker() {
    let full = render(&format!("#synth va\nA t120 {STRINGS} o4 a1\n"));
    let half = render(&format!("#synth va\nA t120 {STRINGS} %expr=50 o4 a1\n"));
    let (rf, rh) = (rms(&full, 0.3, 1.5), rms(&half, 0.3, 1.5));
    // 50 で約 -12dB（フィルターも閉じるので、それより少し小さい）
    let db = 20.0 * (rh / rf).log10();
    assert!((-18.0..-10.0).contains(&db), "{db} dB");
    assert!(
        brightness(&half, 0.3, 1.5) < brightness(&full, 0.3, 1.5) * 0.8,
        "表情を下げるとこもる"
    );
}

#[test]
fn expr_set_before_the_note_applies_from_the_start() {
    // 鳴っていない間に変えた表情は、次の音の頭からその大きさ（なめらかにつなぐ途中から始めない）
    let a = render(&format!("#synth va\nA t120 {STRINGS} %expr=40 o4 a2\n"));
    let b = render(&format!("#synth va\nA t120 {STRINGS} r16 %expr=40 o4 a2\n"));
    let shift = (SR as f32 * 60.0 / 120.0 / 4.0) as usize;
    assert_eq!(&a[..2_000], &b[shift..shift + 2_000]);
}

#[test]
fn expr_ramp_is_a_smooth_crescendo() {
    // %expr=値,音長 で弓を強めていくと、音量が増え、段ごとに跳ねない
    let x = render(&format!(
        "#synth va\nA t120 {STRINGS} %expr=10 %expr=100,1 o4 a1\n"
    ));
    let early = rms(&x, 0.3, 0.6);
    let late = rms(&x, 1.5, 1.9);
    assert!(late > early * 4.0, "{early} → {late}");
    // 隣り合うサンプルの差が、音の大きさに比べて大きく跳ねない（ジッパーノイズがない）
    let peak = x.iter().map(|s| s[0].abs()).fold(0.0f32, f32::max);
    for w in x.windows(2).take((1.9 * SR as f32) as usize) {
        assert!((w[1][0] - w[0][0]).abs() < peak * 0.5);
    }
}

#[test]
fn expr_scales_bow_noise() {
    // 弓のノイズだけを取り出す：同じ音を `bow` ありとなしで鳴らし、差を比べる
    let src = |bow: u32, expr: u32| {
        format!("#synth va\nA t120 @0 %bow={bow} %expr={expr} %sustain=90 o4 a1\n")
    };
    let noise_full: Vec<f64> = render(&src(60, 100))
        .iter()
        .zip(render(&src(0, 100)))
        .map(|(a, b)| (a[0] - b[0]) as f64)
        .collect();
    let noise_half: Vec<f64> = render(&src(60, 50))
        .iter()
        .zip(render(&src(0, 50)))
        .map(|(a, b)| (a[0] - b[0]) as f64)
        .collect();
    let e = |v: &[f64]| v.iter().map(|s| s * s).sum::<f64>();
    // 表情 50：ノイズの量 × 0.5、音量 × 0.25、さらにこもるので、力は 1/64 より小さい
    assert!(e(&noise_half) < e(&noise_full) / 32.0);
}

#[test]
fn default_order_params_change_nothing() {
    let body = "@1 %tdrive=60 %crush_bits=6 %comp=70 %phaser=50 %flanger=40 %eq_gain=40 o3 l8 [c g >c< g]2";
    let base = render(&format!("#synth va\nA t120 {body}\n"));
    let with = render(&format!(
        "#synth va\nA t120 %ord_tdrive=1 %ord_crush=2 %ord_eq=3 %ord_comp=4 %ord_phaser=5 %ord_flanger=6 {body}\n"
    ));
    assert_eq!(base, with);
}

#[test]
fn order_params_change_the_sound() {
    // コンプを歪みの前に動かすと音が変わる（並べた順にかかっている）
    let body = "@1 %tdrive=80 %comp=90 o3 l8 [c g >c< g]2";
    let base = render(&format!("#synth va\nA t120 {body}\n"));
    let moved = render(&format!("#synth va\nA t120 %ord_comp=0 {body}\n"));
    assert_ne!(base, moved);
    // 位置が同じなら既定の順（コンプを歪みと同じ 1 にしても、歪みが先）
    let tie = render(&format!("#synth va\nA t120 %ord_comp=1 {body}\n"));
    assert_eq!(base, tie);
}

/// 取扱説明書の例（表情とエフェクトの順番）がそのまま通る。
#[test]
fn guide_examples() {
    render(
        "#synth va
A t96 @0 %body=85 %bow=18 %attack=6 %sustain=90 %release=18 %expr=20 %expr=100,1 o4 l1 a %expr=30,1 a
",
    );
    render(
        "#synth va
A t120 @1 %comp=70 %tdrive=60 %ord_comp=0 o3 l8 [c c g c]2
B @1 %flanger=60 %crush_bits=5 %ord_flanger=0 o4 l4 c e g e
",
    );
}
