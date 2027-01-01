//! `va` のアンサンブル `ens`：1 つの音符を奏者の人数分で鳴らし、奏者ごとに出だし・音程・
//! ビブラート・明るさ・位置を変える。
#![cfg(feature = "va")]

use super::util::{render, SR};

fn mono(x: &[[f32; 2]]) -> Vec<f32> {
    x.iter().map(|f| 0.5 * (f[0] + f[1])).collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn secs(x: &[f32], from: f32, to: f32) -> &[f32] {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    &x[a..b]
}

/// 左右の相関（1 = 同じ）。
fn correlation(x: &[[f32; 2]]) -> f32 {
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for f in x {
        lr += (f[0] * f[1]) as f64;
        ll += (f[0] * f[0]) as f64;
        rr += (f[1] * f[1]) as f64;
    }
    (lr / (ll * rr).sqrt().max(1e-12)) as f32
}

const T: &str =
    "@0 %osc2=1 %osc2_fine=54 %osc2_mix=50 %cutoff=70 %attack=2 %decay=60 %sustain=85 %release=14";

#[test]
fn one_player_leaves_the_sound_unchanged() {
    let src = format!("#synth va\nA t120 {T} o4 v15 g2 e2");
    assert_eq!(
        render(&src),
        render(&src.replace("%release=14", "%release=14 %ens=1"))
    );
}

#[test]
fn level_stays_close_with_more_players() {
    let level = |e: &str| {
        let x = mono(&render(&format!("#synth va\nA t120 {T} {e} o4 v15 g1")));
        20.0 * rms(secs(&x, 0.3, 0.9)).log10()
    };
    let (one, eight) = (level("%poly=1"), level("%ens=8"));
    assert!((one - eight).abs() < 3.0, "{one} {eight}");
}

#[test]
fn players_spread_the_start_but_the_principal_is_on_time() {
    let attack = |e: &str| {
        let x = mono(&render(&format!(
            "#synth va\nA t120 {T} %attack=0 {e} o4 v15 g1"
        )));
        // 鳴り始めの 15ms の大きさを、全員がそろった後（0.2〜0.6 秒）と比べる
        let early = rms(secs(&x, 0.0, 0.015)) / rms(secs(&x, 0.2, 0.6));
        (
            early,
            x[..(SR as usize / 200)].iter().any(|v| v.abs() > 1e-3),
        )
    };
    // 同じ 6 人で、出だしのずれなし（全員そろう）とずれあり
    let (together, t_starts) = attack("%ens=6 %ens_time=0");
    let (spread, s_starts) = attack("%ens=6 %ens_time=50");
    assert!(t_starts && s_starts, "主席は鳴り始めからそろう");
    assert!(spread < together * 0.8, "{together} {spread}");
}

#[test]
fn spread_places_players_left_and_right() {
    let corr = |spread: u32| {
        let x = render(&format!(
            "#synth va\nA t120 {T} %ens=4 %ens_spread={spread} o4 v15 g1"
        ));
        correlation(&x[(SR as usize / 5)..(SR as usize)])
    };
    let (center, wide) = (corr(0), corr(100));
    assert!(center > 0.999, "{center}");
    assert!(wide < center - 0.02, "{center} {wide}");
}

#[test]
fn tied_notes_move_every_player() {
    // c から & で g へ。g の間に c（約 262Hz）の成分が残っていないこと（全員が g へ移る）
    let x = mono(&render(&format!(
        "#synth va\nA t120 {T} %ens=4 %ens_spread=0 o4 v15 c2&g2"
    )));
    let part = secs(&x, 1.4, 1.9);
    let amp = |hz: f32| {
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, v) in part.iter().enumerate() {
            let ph = std::f32::consts::TAU * hz * i as f32 / SR as f32;
            re += v * ph.cos();
            im += v * ph.sin();
        }
        (re * re + im * im).sqrt()
    };
    assert!(
        amp(392.0) > amp(261.6) * 10.0,
        "{} {}",
        amp(392.0),
        amp(261.6)
    );
}

#[test]
fn same_song_sounds_the_same() {
    let src = format!("#synth va\nA t120 {T} %ens=5 %ens_vib=100 %lfo_dest=0 %lfo_depth=8 o4 v15 l8 c e g > c4 < g e2");
    assert_eq!(render(&src), render(&src));
}

/// 奏者の人数 × 和音の音の数が音の枠（`poly_voices`）を超えても、和音の全部の音が鳴る（後の鍵が先の鍵の奏者を
/// 使い切らない）。
#[test]
fn every_chord_note_sounds_with_many_players() {
    let pcm = mono(&render(
        "#synth va\nA t120 @3 %ens=8 %ens_pitch=0 %ens_jitter=0 %ens_vib=0 o4 v15 'c e g >c'1",
    ));
    let part = secs(&pcm, 0.3, 1.3);
    let level = |hz: f32| {
        let w = std::f32::consts::TAU * hz / SR as f32;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, x) in part.iter().enumerate() {
            re += x * (w * i as f32).cos();
            im += x * (w * i as f32).sin();
        }
        re.hypot(im) / part.len() as f32
    };
    let levels = [261.63, 329.63, 392.0, 523.25].map(level);
    let max = levels.iter().copied().fold(0.0, f32::max);
    assert!(levels.iter().all(|l| *l > max * 0.2), "{levels:?}");
}

/// 余韻の残る和音を弾き替えて音の枠を使い回しても、つなぎ目に段差が出ない。胴の共鳴を通しても同じ。
#[test]
fn changing_chords_does_not_click() {
    for extra in ["", "%body=60", "%vbody=80", "%poly_voices=32"] {
        let pcm = mono(&render(&format!(
            "#synth va\nA t120 @3 %ens=8 %attack=20 %release=40 {extra} o4 v15 l4 'c e g' 'd f a' 'e g b' 'c e g >c'"
        )));
        let jump = |from: f32, to: f32| {
            secs(&pcm, from, to)
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max)
        };
        for i in 1..4 {
            let t = i as f32 * 0.5;
            let (edge, steady) = (jump(t - 0.002, t + 0.002), jump(t - 0.2, t - 0.01));
            assert!(edge < steady * 1.6 + 0.005, "{extra} {t}: {edge} {steady}");
        }
    }
}
