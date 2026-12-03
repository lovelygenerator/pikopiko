//! `va` のバス（`bus`）：トラックの音を、別のトラックのエフェクトを通してから全体へ出す。
//! 書かなければ今までと同じ音であること、送り先のエフェクトが送った音に効くこと、
//! 後ろへ向かない指定は無視されること、割れないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]]) -> f32 {
    (pcm.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * pcm.len()) as f32).sqrt()
}

/// A（音を鳴らす）→ B（鳴らさないバス）。`b` は B のパラメータ、`a` は A の `bus` の指定。
fn song(a: &str, b: &str) -> String {
    format!("#synth va\nA t120 @3 {a} o4 l1 v15 a\nB @3 {b} r1")
}

#[test]
fn off_by_default() {
    let plain = render("#synth va\nA t120 @3 o4 l1 v15 a");
    let routed_nowhere = render(&song("%bus=0", ""));
    assert_eq!(plain, routed_nowhere);
}

#[test]
fn bus_passes_the_sound_through_the_target_track() {
    // 送り先に何も書かなければ、そのまま全体へ出る（音は同じ）
    let direct = render(&song("", ""));
    let through = render(&song("%bus=2", ""));
    assert_eq!(rms(&direct), rms(&through));
}

#[test]
fn target_effects_act_on_the_sum() {
    let dry = render(&song("%bus=2", ""));
    // 送り先の歪みが、送った音に効く
    let driven = render(&song("%bus=2", "%tdrive=100 %tdrive_type=3"));
    assert_ne!(dry, driven);
    // 送り先の EQ で音を削ると、バスを通した音が小さくなる（直接出す音には効かない）
    let cut = render(&song("%bus=2", "%eq_type=1 %eq_freq=127 %eq_gain=0"));
    let direct_cut = render(&song("", "%eq_type=1 %eq_freq=127 %eq_gain=0"));
    assert_ne!(cut, dry);
    assert_eq!(direct_cut, render(&song("", "")));
}

#[test]
fn only_later_tracks_can_be_targets() {
    // 自分自身や前のトラックへの指定は無視して、全体へ直接出す
    let plain = render(&song("", ""));
    assert_eq!(plain, render(&song("%bus=1", "")));
    let two = "#synth va\nA t120 @3 o4 l1 v15 a\nB @3 %bus=1 %tdrive=100 o4 l1 v15 a";
    let none = "#synth va\nA t120 @3 o4 l1 v15 a\nB @3 %tdrive=100 o4 l1 v15 a";
    assert_eq!(render(two), render(none));
}

#[test]
fn stays_finite_and_below_full_scale() {
    let src = "#synth va\nA t120 @1 %bus=3 o3 l4 c e g > c\nB @0 %bus=3 o4 l4 c e g > c\nC @3 %comp=100 %tdrive=60 %mbc=80 r1";
    let pcm = render(src);
    assert!(pcm
        .iter()
        .flatten()
        .all(|x| x.is_finite() && x.abs() <= 1.0));
    assert!(rms(&pcm) > 0.01);
}
