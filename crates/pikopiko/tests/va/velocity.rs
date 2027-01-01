//! `va` の強弱の検査：`vel_cutoff`（フィルターの開き）、`vel_tone`（どの作り方でも効く明るさ）、
//! `vel_amp`（音量の幅）、余韻の強さ。
//!
//! 生の楽器（特に金管）は強く鳴らすほど明るく、弱いとこもる。`vel_cutoff` は `v` が 15 より
//! 小さいほどフィルターを閉じる。既存の曲を変えないため、次の 2 つを約束する。
//! - `vel_cutoff` を書かない（既定 0）曲は今までと同じ音（`tests/va/determinism.rs` のハッシュが見張る）。
//! - `vel_cutoff` を足しても、`v15` の音は 1 サンプルも変わらない（ここで見張る）。
#![cfg(feature = "va")]

use super::util::{brightness, render, SOURCES, SR};

/// `v15` は `vel_cutoff` があってもなくても同じ音（フィルターが開ききっていても、閉じていても）。
#[test]
fn v15_is_unchanged() {
    for base in [
        "@1 %cutoff=90 %fenv=40 %fdecay=20",
        "@0",
        "@1 %poly=1 %cutoff=80",
        "@2 %cutoff=127 %fslope=1",
    ] {
        let plain = render(&format!(
            "#synth va\nA t120 {base} v15 o4 l4 c e 'c e g' r\n"
        ));
        let with = render(&format!(
            "#synth va\nA t120 {base} %vel_cutoff=100 v15 o4 l4 c e 'c e g' r\n"
        ));
        assert_eq!(plain, with, "{base}");
    }
}

/// `v` を下げると、`vel_cutoff` があるときだけ音がこもる（明るさが下がる）。
#[test]
fn soft_notes_get_darker() {
    let src = |vel_cutoff: u32, v: u32| {
        format!("#synth va\nA t120 @0 %cutoff=110 %vel_cutoff={vel_cutoff} v{v} o4 c1\n")
    };
    let b = |vc, v| brightness(&render(&src(vc, v)), 0.2, 1.8);
    // vel_cutoff なし：音量だけが変わり、明るさはほぼ同じ
    let (loud, soft) = (b(0, 15), b(0, 8));
    assert!((soft / loud - 1.0).abs() < 0.05, "{loud} {soft}");
    // vel_cutoff=100：v8 ははっきりこもる。途中の v12 はその間
    let (loud, mid, soft) = (b(100, 15), b(100, 12), b(100, 8));
    assert!(mid < loud * 0.8, "{loud} {mid}");
    assert!(soft < mid * 0.6, "{mid} {soft}");
}

/// 音量エンベロープ（`@env`）で鳴っている途中に音量が上がると、その場で明るくなる
/// （本体は `set_volume` で伝える。息を強めていくブラスのふくらみ）。
#[test]
fn volume_envelope_moves_the_filter() {
    let x = render(
        "#synth va\n@env up = 8:60 15\nA t120 @0 %cutoff=110 %vel_cutoff=100 @env up o4 c1\n",
    );
    let (before, after) = (brightness(&x, 0.2, 0.95), brightness(&x, 1.1, 1.9));
    assert!(after > before * 2.0, "{before} {after}");
}

/// `vel_tone` を足しても、どの作り方でも `v15` の音は 1 サンプルも変わらない（強く弾いた音が基準）。
#[test]
fn vel_tone_keeps_v15() {
    for base in SOURCES {
        let play = |extra: &str| {
            render(&format!(
                "#synth va\nA t120 {base} {extra} v15 o3 l4 c e r\n"
            ))
        };
        assert_eq!(play(""), play("%vel_tone=100"), "{base}");
    }
}

/// 同じ `vel_tone` が、どの作り方でも弱い音を段々に柔らかくする（音色によって効かないことがない）。
#[test]
fn vel_tone_softens_every_source() {
    for base in SOURCES {
        let b = |amount: u32, v: u32| {
            let src = format!("#synth va\nA t120 {base} %vel_tone={amount} v{v} o3 c1\n");
            brightness(&render(&src), 0.0, 1.0)
        };
        let (loud, mid, soft) = (b(100, 15), b(100, 10), b(100, 5));
        assert!(mid < loud * 0.9, "{base}: {loud} {mid}");
        assert!(soft < mid * 0.9, "{base}: {mid} {soft}");
        // 使わなければ、弱い音の明るさも今までどおり
        assert!(b(0, 5) > soft * 1.2, "{base}");
    }
}

/// 強く弾いた音の余韻と、ペダルで保っている音は、続けて弱い音を弾いても弾いたときの大きさのまま消えていく
/// （弱い音の音量に引きずられて急に小さくなると「ブツッ」と切れて聞こえる）。
#[test]
fn a_loud_tail_is_not_cut_by_a_soft_note() {
    let rms = |x: &[[f32; 2]], from: f32| {
        let a = (from * SR as f32) as usize;
        let part = &x[a..a + SR as usize / 50];
        (part.iter().map(|f| f64::from(f[0]).powi(2)).sum::<f64>() / part.len() as f64).sqrt()
    };
    for (base, what) in [
        ("@0 %poly=1 %release=60", "離した音"),
        ("@0 %poly=1 %pedal=1", "ペダルで保った音"),
        ("@0 %poly=1 %release=60 %vel_tone=80", "柔らかくする音色"),
    ] {
        // 次の音は 2 オクターブ上の弱い音。比べる相手は、同じ所を強く弾いた曲
        let play = |v: u32| render(&format!("#synth va\nA t120 {base} v15 o3 c4 v{v} o5 c4\n"));
        let (soft, loud) = (play(3), play(15));
        let ratio = rms(&soft, 0.52) / rms(&loud, 0.52);
        // 余韻まで v3 の音量（v15 の約 1/8）になっていれば 0.13 前後になる
        assert!(ratio > 0.45, "{what}: {ratio}");
    }
}

/// `vel_amp` は `v12` の音量を変えずに 1 段の幅だけを変える。単音・ポリフォニック・打つ力で鳴らすティンパニの
/// どの道でも同じに効く。
#[test]
fn vel_amp_scales_the_steps_around_v12() {
    let play = |base: &str, amp: u32, v: u32| {
        render(&format!(
            "#synth va\nA t120 {base} %vel_amp={amp} v{v} o3 c2\n"
        ))
    };
    let db = |x: &[[f32; 2]]| {
        let power: f64 = x[..SR as usize / 2]
            .iter()
            .map(|f| f64::from(f[0]).powi(2))
            .sum();
        10.0 * power.log10()
    };
    for (base, tolerance) in [("@0", 0.01), ("@0 %poly=1", 0.01), ("@19", 0.6)] {
        assert_eq!(play(base, 100, 12), play(base, 200, 12), "{base}");
        // 6 段の差：100 で 9dB、50 で 4.5dB、200 で 18dB、0 で 0dB
        for (amp, want) in [(0, 0.0), (50, 4.5), (100, 9.0), (200, 18.0)] {
            let got = db(&play(base, amp, 12)) - db(&play(base, amp, 6));
            assert!(
                (got - want).abs() <= tolerance,
                "{base} vel_amp={amp}: {got}"
            );
        }
    }
}

/// 弱い音の後ろに残る余韻は、`vel_amp` で幅を変えた音色でも弾いた強さのまま消える。
#[test]
fn vel_amp_keeps_the_tail_of_a_loud_note() {
    let play = |amp: u32| {
        render(&format!(
            "#synth va\nA t120 @0 %poly=1 %release=60 %vel_amp={amp} v12 o3 c4 v1 r4 v0 c4\n"
        ))
    };
    assert_eq!(play(100), play(200));
}
