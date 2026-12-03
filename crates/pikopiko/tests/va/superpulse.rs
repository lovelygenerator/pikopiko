//! `va` のスーパーパルス（`@20`）：矩形波をスーパーソウと同じ重ね方で重ねる音色。
//!
//! 音色の一覧の 1 行（「矩形波 × 表に覚える重ね方 × 広い扱い」）だけで足した音色なので、ここでは
//! 組み合わせた部品がそれぞれ効いていること（幅 `pw`、声の数 `voices`、左右の広がり、最初の位相 `phase_mode`）と、
//! スーパーソウと並べて使える大きさであることを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;
const HZ: f32 = 220.0; // o3 の a

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn song(tone: u8, extra: &str) -> String {
    format!("#synth va\nA t120 @{tone} %cutoff=127 %rev=0 %cho=0 %dly=0 {extra} o3 l1 v15 a")
}

fn left(pcm: &[[f32; 2]]) -> Vec<f32> {
    pcm.iter().map(|f| f[0]).collect()
}

/// `hz` の成分の大きさ（Goertzel）。`from`〜`to` 秒。
fn tone_at(pcm: &[f32], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

fn rms(p: &[f32]) -> f32 {
    (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32).sqrt()
}

#[test]
fn renders_audible_and_finite() {
    let pcm = render(&song(20, ""));
    assert!(pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
    assert!(tone_at(&left(&pcm), 0.2, 1.0, HZ) > 0.01);
}

#[test]
fn width_changes_the_even_harmonics() {
    // 1 声にして比べる（重ねるとずれで倍音が打ち消し合う）。幅 50% は偶数倍音がほぼなく、25% は出る
    let even = |pw: u32| {
        let p = left(&render(&song(20, &format!("%voices=1 %pw={pw}"))));
        tone_at(&p, 0.2, 1.0, HZ * 2.0) / tone_at(&p, 0.2, 1.0, HZ)
    };
    let (half, quarter) = (even(50), even(25));
    assert!(quarter > half * 5.0, "pw50 {half} pw25 {quarter}");
}

#[test]
fn stacks_and_spreads_like_the_supersaw() {
    // 既定（7 声）は左右が違い、1 声で広がりがなければ左右は同じ
    let wide = render(&song(20, ""));
    assert!(wide.iter().any(|f| (f[0] - f[1]).abs() > 1e-3));
    let mono = render(&song(20, "%voices=1 %width=0"));
    assert!(mono.iter().all(|f| (f[0] - f[1]).abs() < 1e-6));
}

#[test]
fn voices_change_the_sound() {
    assert_ne!(
        render(&song(20, "%voices=3")),
        render(&song(20, "%voices=9"))
    );
}

#[test]
fn phase_mode_applies() {
    assert_ne!(
        render(&song(20, "%phase_mode=0")),
        render(&song(20, "%phase_mode=1"))
    );
}

#[test]
fn loudness_is_near_the_supersaw() {
    // 並べて使えるよう、同じ設定のスーパーソウと大きさが大きく違わない（±6dB 以内）
    let pulse = rms(&left(&render(&song(20, ""))));
    let saw = rms(&left(&render(&song(1, ""))));
    let db = 20.0 * (pulse / saw).log10();
    assert!(
        db.abs() < 6.0,
        "superpulse {pulse} supersaw {saw} ({db} dB)"
    );
}

#[test]
fn differs_from_the_supersaw_and_the_square() {
    let pulse = render(&song(20, ""));
    assert_ne!(pulse, render(&song(1, "")));
    assert_ne!(pulse, render(&song(2, "")));
}
