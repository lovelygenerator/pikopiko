//! `va` の周波数シフターのフィードバック（`fshift_fb`）：0 なら従来と同じ音、値があれば戻した分の
//! 成分（ずれが 2 回分）が出て、発散しない。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

const BASE: &str = "#synth va\nA t120 @1 %attack=0 %release=1 %fshift=150 %fshift_mix=100";

#[test]
fn zero_feedback_is_the_same_as_before() {
    let a = render(&format!("{BASE} o4 c1"));
    let b = render(&format!("{BASE} %fshift_fb=0 o4 c1"));
    assert_eq!(a, b);
}

#[test]
fn feedback_changes_the_sound_and_stays_finite() {
    let plain = render(&format!("{BASE} o4 c1 c1"));
    let fb = render(&format!("{BASE} %fshift_fb=95 o4 c1 c1"));
    assert!(plain != fb);
    let peak = fb
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak.is_finite() && peak < 4.0, "{peak}");
}

#[test]
fn out_of_range_feedback_is_rejected() {
    let (_, d) = pikopiko::synth::compile("#synth va\nA @1 %fshift_fb=96 o4 c");
    assert!(!d.is_empty());
}
