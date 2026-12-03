//! `va` の FM のユニゾンとドリフト：`fm_uni`・`fm_det`・`fm_drift`。
//! 既定では音を変えないこと、声を重ねると音が変わり左右に広がること、ドリフトで音が時間とともに変わること、割れないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render_stereo(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @12 %fm_ratio=200 %fm_index=15 {extra} o3 l1 v15 a")
}

#[test]
fn one_voice_is_the_same_as_before() {
    assert_eq!(
        render_stereo(&song("")),
        render_stereo(&song("%fm_uni=1 %fm_det=80 %fm_drift=0"))
    );
}

#[test]
fn unison_changes_the_sound_and_widens_it() {
    let one = render_stereo(&song(""));
    let uni = render_stereo(&song("%fm_uni=4 %fm_det=40 %width=100"));
    assert_ne!(one, uni);
    let diff: f32 = uni.iter().map(|f| (f[0] - f[1]).abs()).sum();
    assert!(diff > 1.0, "left/right do not differ: {diff}");
    assert!(uni
        .iter()
        .flatten()
        .all(|x| x.is_finite() && x.abs() <= 1.0));
}

#[test]
fn drift_changes_the_sound_over_time() {
    let still = render_stereo(&song("%fm_uni=2 %fm_det=20"));
    let drift = render_stereo(&song("%fm_uni=2 %fm_det=20 %fm_drift=100"));
    assert_ne!(still, drift);
}

#[test]
fn drift_alone_works_with_one_voice() {
    let still = render_stereo(&song(""));
    let drift = render_stereo(&song("%fm_drift=100"));
    assert_ne!(still, drift);
}
