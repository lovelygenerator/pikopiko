//! 曲のエネルギー曲線（`composer::energy`）：楽譜の密度・トラック・大きさ・音域から、盛り上がりが拍ごとに出ること。

use pikopiko::composer::energy::energy_curve;
use pikopiko::{compile_with, CompileOptions, SynthSpec};

/// 和音を書けるテスト用の音源。
const POLY: SynthSpec = SynthSpec {
    texts: &[],
    name: "poly",
    aliases: &[],
    polyphony: 8,
    ..pikopiko::synth::BASIC
};

fn song(src: &str) -> pikopiko::Song {
    let synths = [&pikopiko::synth::BASIC, &POLY];
    let opts = CompileOptions {
        synths: &synths,
        ..CompileOptions::default()
    };
    let (s, d) = compile_with(src, &opts);
    s.unwrap_or_else(|| panic!("{src}\n{d:?}"))
}

#[test]
fn a_build_up_rises_and_the_lookahead_sees_it_coming() {
    // 1〜2 小節は低く静かな 1 本、3〜4 小節は 3 本が高く速く大きく
    let s = song(
        "A t120 o2 v6 l1 c1\n\
         B r1 r1 o5 v15 l16 cdefgabc cdefgabc cdefgabc cdefgabc\n\
         C r1 r1 o5 v15 l16 egbegbeg egbegbeg egbegbeg egbegbeg",
    );
    let curve = energy_curve(&s, None, s.meter.num.into());
    let v = curve.values();
    assert!(v.len() >= 3, "{v:?}");
    assert!(v[2] > v[0] + 20, "後半のほうがずっと盛り上がる: {v:?}");
    assert!(v.iter().all(|&x| x <= 100));

    // 1 小節目の頭から、2 小節先を読むと盛り上がりが見える
    let bar = curve.step_ticks();
    let (peak, rise) = curve.peak_ahead(0, bar * 3);
    assert!(peak >= v[2] && rise > 20, "先読み: peak {peak} rise {rise}");
    assert_eq!(curve.ahead(0, bar * 2), v[2]);
}

#[test]
fn the_same_song_gives_the_same_curve() {
    let src = "A t140 o4 v12 l8 cdefgabc\nB o3 v10 l4 cgcg";
    let a = energy_curve(&song(src), None, 1);
    let b = energy_curve(&song(src), None, 1);
    assert_eq!(a, b, "整数だけの計算なので決定的");
}

#[test]
fn louder_notes_give_more_energy() {
    let quiet = energy_curve(&song("A o4 v3 l4 cccc"), None, 1);
    let loud = energy_curve(&song("A o4 v15 l4 cccc"), None, 1);
    assert!(loud.values()[1] > quiet.values()[1]);
}

#[test]
fn a_silent_or_empty_song_is_flat_zero() {
    let rest = energy_curve(&song("A r1 r1"), None, 1);
    assert!(rest.values().iter().all(|&v| v == 0), "{:?}", rest.values());
    let empty = energy_curve(&song("A"), None, 1);
    assert_eq!(empty.at(0), 0);
}

#[test]
fn step_size_follows_the_meter_and_a_zero_step_is_one_beat() {
    let s = song("#meter 3/4\nA o4 l4 cdefgab");
    let beat = energy_curve(&s, None, 0);
    let bar = energy_curve(&s, None, 3);
    assert_eq!(beat.step_ticks() * 3, bar.step_ticks());
    assert!(bar.values().len() <= beat.values().len());
}

#[test]
fn a_chord_gives_energy() {
    let s = song("#synth poly\nA o4 l4 'c e g'1");
    let c = energy_curve(&s, Some(&POLY), 1);
    assert!(c.values().iter().any(|&v| v > 0));
}
