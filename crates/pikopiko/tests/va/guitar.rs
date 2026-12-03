//! `va` のギターの奏法音：ブリッジミュート（`%mute`・`%mute_vel`）、ハーモニクス（`%harm`・`%nharm_mix`）、
//! フィードバック（`%fbk`・`%fbk_time`）。どれも既定（0）では音を 1 サンプルも変えない。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(p: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    let s: f32 = p[a..b].iter().map(|x| x[0] * x[0]).sum();
    (s / (b - a) as f32).sqrt()
}

/// 区間の上向きの零点通過の数（高さの目安）。
fn rising(p: &[[f32; 2]], from: f32, to: f32) -> usize {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    p[a..b]
        .windows(2)
        .filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0)
        .count()
}

const NOTE: &str = "#synth va\nA t120 @0 {P} o3 l1 v15 a1";

fn with(extra: &str) -> Vec<[f32; 2]> {
    render(&NOTE.replace("{P}", extra))
}

#[test]
fn defaults_leave_the_sound_unchanged() {
    let plain = with("%cutoff=100");
    let zero = with("%cutoff=100 %mute=0 %mute_vel=0 %nharm=0 %fbk=0");
    assert!(plain == zero);
}

#[test]
fn palm_mute_darkens_and_shortens() {
    let plain = with("%cutoff=127 %sustain=100");
    let muted = with("%cutoff=127 %sustain=100 %mute=100");
    // 後ろ（音の途中）が小さくなる
    assert!(rms(&muted, 0.5, 1.0) < rms(&plain, 0.5, 1.0) * 0.5);
    // こもる：細かい揺れ（零点通過）が減る
    assert!(rising(&muted, 0.0, 0.1) <= rising(&plain, 0.0, 0.1));
    assert!(muted.iter().all(|x| x[0].is_finite()));
}

#[test]
fn mute_vel_lets_the_loud_note_open() {
    let src = |v: u8, extra: &str| {
        render(&format!(
            "#synth va\nA t120 @0 %cutoff=127 %sustain=100 {extra} o3 l2 v{v} a r"
        ))
    };
    let plain = src(15, "");
    let open = src(15, "%mute=100 %mute_vel=100");
    // v15 は mute_vel 100 でミュートが外れ、ミュートなしと同じになる
    assert!(plain == open);
    let soft = src(8, "%mute=100 %mute_vel=100");
    let soft_plain = src(8, "");
    assert!(rms(&soft, 0.25, 0.5) < rms(&soft_plain, 0.25, 0.5));
}

#[test]
fn natural_harmonic_sounds_higher_and_mixes_back() {
    let plain = with("%cutoff=127 %sustain=100");
    let harm = with("%cutoff=127 %sustain=100 %nharm=1");
    // 2 倍の高さ：上向きの零点通過がほぼ 2 倍（基音の周期が鋸波の 1 周期に当たる）
    let (a, b) = (rising(&plain, 0.2, 1.0), rising(&harm, 0.2, 1.0));
    assert!(b as f32 > a as f32 * 1.6, "{a} {b}");
    // 混ぜ具合 0 なら元の音と同じ
    let none = with("%cutoff=127 %sustain=100 %nharm=1 %nharm_mix=0");
    assert!(none == plain);
    assert!(harm.iter().all(|x| x[0].is_finite() && x[0].abs() < 4.0));
}

#[test]
fn feedback_grows_after_its_delay() {
    let plain = with("%cutoff=127 %sustain=100");
    let fbk = with("%cutoff=127 %sustain=100 %fbk=100 %fbk_time=300");
    // 始まる前（0.3 秒まで）は同じ
    assert!(rms(&fbk, 0.05, 0.25) == rms(&plain, 0.05, 0.25));
    // 育った後は大きくなる
    assert!(rms(&fbk, 1.5, 1.95) > rms(&plain, 1.5, 1.95) * 1.5);
    assert!(fbk.iter().all(|x| x[0].is_finite() && x[0].abs() < 40.0));
}

#[test]
fn polyphonic_chord_with_techniques_stays_finite() {
    let s = render(
        "#synth va\nA t120 @1 %poly=1 %mute=60 %nharm=2 %fbk=50 %fbk_time=200 o3 l1 'c e g'",
    );
    assert!(s.iter().all(|x| x[0].is_finite() && x[1].is_finite()));
}
