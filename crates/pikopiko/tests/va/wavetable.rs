//! `va` のウェーブテーブル音色（`@13`）：`%wt`・`%wt_pos`・`%wt_warp` と LFO の行き先 9。
#![cfg(feature = "va")]

const SR: u32 = 48_000;
const HZ: f32 = 220.0; // o3 の a

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| f[0])
        .collect()
}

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

fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @13 %voices=1 %cutoff=127 {extra} o3 l1 v15 a")
}

fn peak(p: &[f32]) -> f32 {
    p.iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn renders_audible_and_finite() {
    let pcm = render(&song(""));
    assert!(pcm.iter().all(|x| x.is_finite()));
    assert!(peak(&pcm) > 0.05);
    assert!(tone_at(&pcm, 0.2, 1.0, HZ) > 0.01);
}

#[test]
fn position_changes_the_harmonics() {
    // 表 0 は 位置 0 がのこぎり波（偶数倍音あり）、100 が矩形波（偶数倍音なし）
    let saw = render(&song("%wt=0 %wt_pos=0"));
    let sq = render(&song("%wt=0 %wt_pos=100"));
    let even_saw = tone_at(&saw, 0.2, 1.0, HZ * 2.0) / tone_at(&saw, 0.2, 1.0, HZ);
    let even_sq = tone_at(&sq, 0.2, 1.0, HZ * 2.0) / tone_at(&sq, 0.2, 1.0, HZ);
    assert!(even_saw > even_sq * 3.0, "saw {even_saw} square {even_sq}");
}

#[test]
fn tables_differ() {
    let a = render(&song("%wt=0"));
    let b = render(&song("%wt=2"));
    assert_ne!(a, b);
}

#[test]
fn warp_changes_the_sound() {
    assert_ne!(render(&song("%wt_warp=0")), render(&song("%wt_warp=80")));
}

#[test]
fn lfo_can_sweep_the_position() {
    let still = render(&song(""));
    let moving = render(&song("%lfo_dest=9 %lfo_depth=100 %lfo_rate=60"));
    assert_ne!(still, moving);
}
