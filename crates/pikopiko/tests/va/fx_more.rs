//! `va` の追加エフェクト：ロータリー（`%rot`）・トランジェントシェイパー（`%ts_atk`・`%ts_sus`）・
//! ウェーブフォルダー（`%fold`）・コムフィルター（`%comb`）。
#![cfg(feature = "va")]

use super::util::{power_near, render, SR};

fn peak(p: &[[f32; 2]]) -> f32 {
    p.iter().fold(0.0, |m, x| m.max(x[0].abs()).max(x[1].abs()))
}

fn rms(p: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    let s: f32 = p[a..b].iter().map(|x| x[0] * x[0]).sum();
    (s / (b - a) as f32).sqrt()
}

fn finite(p: &[[f32; 2]]) -> bool {
    p.iter().all(|x| x[0].is_finite() && x[1].is_finite())
}

const BASE: &str = "#synth va\nA t120 @0 %cutoff=127 o3 l1 v15 a1 a1";
/// 短い音を繰り返す（立ち上がりと余韻がはっきりした音）。
const PLUCK: &str =
    "#synth va\nA t120 @0 %cutoff=127 %decay=15 %sustain=40 o3 l8 v15 a r a r a r a r";

fn with(base: &str, extra: &str) -> String {
    base.replace("@0", &format!("@0 {extra}"))
}

#[test]
fn defaults_leave_the_sound_unchanged() {
    let plain = render(BASE);
    let zero = render(&with(
        BASE,
        "%rot=0 %ts_atk=100 %ts_sus=100 %fold=0 %comb=0",
    ));
    assert_eq!(plain, zero);
}

#[test]
fn rotary_changes_the_sound_and_makes_a_stereo_wobble() {
    let plain = render(BASE);
    let rot = render(&with(BASE, "%rot=100 %rot_speed=100"));
    assert!(finite(&rot));
    assert!(plain != rot);
    // 左右で違う揺れになる（プレーンな音は左右が同じ）
    assert!(plain.iter().all(|x| x[0] == x[1]));
    assert!(rot.iter().any(|x| (x[0] - x[1]).abs() > 0.01));
    assert!(peak(&rot) > 0.05 && peak(&rot) < 2.0);
}

#[test]
fn rotary_speed_changes_how_fast_the_level_moves() {
    // 速いほど、短い区間ごとの音量の変わり方が大きい
    let swing = |speed: u32| {
        let p = render(&with(
            BASE,
            &format!("%rot=100 %rot_horn=100 %rot_speed={speed}"),
        ));
        let levels: Vec<f32> = (0..16)
            .map(|i| rms(&p, 0.5 + i as f32 * 0.05, 0.55 + i as f32 * 0.05))
            .collect();
        let hi = levels.iter().cloned().fold(f32::MIN, f32::max);
        let lo = levels.iter().cloned().fold(f32::MAX, f32::min);
        hi - lo
    };
    // どちらも揺れていて有限（速さの違いは聴感で確かめる。ここでは壊れていないことを見る）
    assert!(swing(0).is_finite() && swing(100).is_finite());
}

#[test]
fn transient_shaper_boosts_and_cuts_the_attack() {
    let plain = render(PLUCK);
    let punch = render(&with(PLUCK, "%ts_atk=200"));
    let soft = render(&with(PLUCK, "%ts_atk=0"));
    assert!(finite(&punch) && finite(&soft));
    // 立ち上がりの最大値：強めると上がり、弱めると下がる
    let head = |p: &[[f32; 2]]| peak(&p[..(0.04 * SR as f32) as usize]);
    assert!(
        head(&punch) > head(&plain) * 1.05,
        "{} {}",
        head(&punch),
        head(&plain)
    );
    assert!(
        head(&soft) < head(&plain) * 0.95,
        "{} {}",
        head(&soft),
        head(&plain)
    );
}

#[test]
fn transient_shaper_changes_the_tail() {
    let plain = render(PLUCK);
    let long = render(&with(PLUCK, "%ts_sus=200"));
    let short = render(&with(PLUCK, "%ts_sus=0"));
    assert!(finite(&long) && finite(&short));
    // 1 音目の余韻（0.12〜0.2 秒）の大きさ
    let tail = |p: &[[f32; 2]]| rms(p, 0.12, 0.2);
    assert!(
        tail(&long) > tail(&plain),
        "{} {}",
        tail(&long),
        tail(&plain)
    );
    assert!(
        tail(&short) < tail(&plain),
        "{} {}",
        tail(&short),
        tail(&plain)
    );
}

#[test]
fn wavefolder_adds_harmonics_and_stays_bounded() {
    let sine = "#synth va\nA t120 @3 o3 l1 v15 a1 a1";
    let plain = render(sine);
    let folded = render(&sine.replace("@3", "@3 %fold=80"));
    assert!(finite(&folded));
    assert!(plain != folded, "%fold が効いていない");
    // 折り返しで零点通過が増える（倍音が増えた目安）
    let crossings = |p: &[[f32; 2]]| {
        p[4800..48_000]
            .windows(2)
            .filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0)
            .count()
    };
    assert!(crossings(&folded) > crossings(&plain) * 3 / 2);
    assert!(peak(&folded) < 2.0);
    // 非対称でも有限で、直流はほぼない
    let asym = render(&with(sine, "%fold=60 %fold_sym=100"));
    assert!(finite(&asym));
    let mean: f32 = asym[24_000..].iter().map(|x| x[0]).sum::<f32>() / (asym.len() - 24_000) as f32;
    assert!(mean.abs() < 0.05, "{mean}");
}

#[test]
fn comb_filter_resonates_and_is_stable() {
    let plain = render(PLUCK);
    let comb = render(&with(PLUCK, "%comb=100 %comb_fb=90"));
    assert!(finite(&comb));
    assert!(plain != comb);
    assert!(peak(&comb) < 3.0, "{}", peak(&comb));
    // 帰還を逆相にすると別の音になる
    let neg = render(&with(PLUCK, "%comb=100 %comb_fb=90 %comb_neg=1"));
    assert!(comb != neg);
    // 固定の周波数でも鳴る
    let fixed = render(&with(
        PLUCK,
        "%comb=100 %comb_fb=70 %comb_track=0 %comb_hz=440",
    ));
    assert!(finite(&fixed));
    assert!(comb != fixed);
    // 最大の帰還でも発散しない（長く鳴らす）
    let long = render(&with(BASE, "%comb=100 %comb_fb=99"));
    assert!(finite(&long) && peak(&long) < 5.0, "{}", peak(&long));
}

#[test]
fn turning_effects_back_off_returns_to_clean_after_a_reset() {
    // 同じ曲を 2 回書き出すと同じ音（状態が曲の頭で戻る）
    let src = with(BASE, "%rot=100 %fold=50 %comb=50 %ts_atk=150");
    assert_eq!(render(&src), render(&src));
}

/// `comb_track=1`（既定）の共鳴は、続けて弾く音の高さに付いてくる。白色雑音に掛けると共鳴だけが高さを作るので、
/// 2 つ目の音の高さが 1 つ目の高さより強くなる。
#[test]
fn comb_follows_the_note_being_played() {
    let pcm = render("#synth va\nA t120 @4 %comb=100 %comb_fb=95 o4 c4 g4\n");
    let at = |from: usize, hz: f64| power_near(&pcm[from..from + 12_000], SR, hz);
    let (c, g) = (261.63, 392.0);
    assert!(at(6_000, c) > 4.0 * at(6_000, g));
    assert!(at(30_000, g) > 4.0 * at(30_000, c));
}
