//! `va` の歪み：トラック単位の歪み `tdrive` と、歪みの種類 `drive_type`・`tdrive_type`。
//! 既定値では音を変えないこと（`tests/va/determinism.rs` のハッシュ）、`tdrive` が弾く強さ（音量）で
//! 歪み方を変えること、種類で音が変わり大きくなりすぎないこと、真空管風で直流が残らないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

/// c3 の周波数。
const C3_HZ: f32 = 130.813;

/// 3 倍音と基音の比（歪みの強さの目安）。
fn third_ratio(pcm: &[[f32; 2]]) -> f32 {
    tone_at(pcm, 0.5, 1.5, C3_HZ * 3.0) / tone_at(pcm, 0.5, 1.5, C3_HZ)
}

#[test]
fn track_drive_follows_the_playing_strength() {
    // `tdrive` は音量（`v`）のあとにかかるので、弱く弾くと歪みが減る（アンプのように）
    let loud = third_ratio(&render("#synth va\nA t120 @3 %tdrive=60 v15 o3 c1"));
    let soft = third_ratio(&render("#synth va\nA t120 @3 %tdrive=60 v5 o3 c1"));
    assert!(soft < loud * 0.5, "tdrive: loud {loud}, soft {soft}");
    // `drive` は音量の前にかかるので、強さで歪み方は変わらない
    let loud = third_ratio(&render("#synth va\nA t120 @3 %drive=60 v15 o3 c1"));
    let soft = third_ratio(&render("#synth va\nA t120 @3 %drive=60 v5 o3 c1"));
    assert!(
        (soft / loud - 1.0).abs() < 0.05,
        "drive: loud {loud}, soft {soft}"
    );
}

#[test]
fn drive_kinds_sound_different_and_stay_bounded() {
    for (name, base) in [("drive", "%drive=60"), ("tdrive", "%tdrive=60")] {
        let outs: Vec<_> = (0..4)
            .map(|k| {
                render(&format!(
                    "#synth va\nA t120 @3 {base} %{name}_type={k} %gain=200 o3 c1"
                ))
            })
            .collect();
        for (k, o) in outs.iter().enumerate() {
            let peak = o
                .iter()
                .map(|f| f[0].abs().max(f[1].abs()))
                .fold(0.0, f32::max);
            assert!(peak <= 1.0, "{name} kind {k} peak {peak}");
            for (j, p) in outs.iter().enumerate().skip(k + 1) {
                assert_ne!(o, p, "{name}: kind {k} and {j} sound the same");
            }
        }
    }
}

#[test]
fn tube_drive_leaves_no_dc() {
    for src in [
        "#synth va\nA t120 @3 %drive=80 %drive_type=2 o3 c1",
        "#synth va\nA t120 @3 %tdrive=80 %tdrive_type=2 o3 c1",
    ] {
        let pcm = render(src);
        let (a, b) = (SR as usize / 2, SR as usize * 3 / 2);
        let mean = pcm[a..b].iter().map(|f| f[0]).sum::<f32>() / (b - a) as f32;
        assert!(mean.abs() < 0.005, "{src}: dc {mean}");
    }
}

#[test]
fn zero_track_drive_changes_nothing() {
    let plain = render("#synth va\nA t120 @1 o4 'c e g'2");
    let zero = render("#synth va\nA t120 @1 %tdrive=0 %tdrive_type=3 %drive_type=1 o4 'c e g'2");
    assert_eq!(plain, zero);
}

#[test]
fn oversampling_reduces_aliasing() {
    // a7（3520Hz）を硬く歪ませると、11 倍・13 倍の音が元のレートの半分を越えて
    // 9280Hz・2240Hz に折り返す（倍音の並びにない、耳障りな音）。2 倍のレートで計算すると減る
    let plain = render("#synth va\nA t120 @3 %tdrive=100 %tdrive_type=1 o7 a1");
    let os = render("#synth va\nA t120 @3 %tdrive=100 %tdrive_type=1 %tdrive_os=1 o7 a1");
    for hz in [9280.0, 2240.0] {
        let a = tone_at(&plain, 0.5, 1.5, hz);
        let b = tone_at(&os, 0.5, 1.5, hz);
        assert!(b < a * 0.3, "{hz}Hz: plain {a}, oversampled {b}");
    }
    // 基音はほとんど変わらない
    let a = tone_at(&plain, 0.5, 1.5, 3520.0);
    let b = tone_at(&os, 0.5, 1.5, 3520.0);
    assert!((b / a - 1.0).abs() < 0.1, "fundamental {a} {b}");
}
