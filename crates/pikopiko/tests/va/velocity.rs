//! `va` の `vel_cutoff`（強弱でフィルターの開きを変える）の検査。
//!
//! 生の楽器（特に金管）は強く鳴らすほど明るく、弱いとこもる。`vel_cutoff` は `v` が 15 より
//! 小さいほどフィルターを閉じる。既存の曲を変えないため、次の 2 つを約束する。
//! - `vel_cutoff` を書かない（既定 0）曲は今までと同じ音（`tests/va/determinism.rs` のハッシュが見張る）。
//! - `vel_cutoff` を足しても、`v15` の音は 1 サンプルも変わらない（ここで見張る）。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// 音量によらない明るさの目安：1 サンプルの差の力 ÷ 元の力（高い成分が多いほど大きい）。
fn brightness(x: &[[f32; 2]], from: f32, to: f32) -> f64 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(x.len());
    let (mut e, mut d) = (0.0f64, 0.0f64);
    for i in a.max(1)..b {
        let s = x[i][0] as f64;
        let p = x[i - 1][0] as f64;
        e += s * s;
        d += (s - p) * (s - p);
    }
    d / e.max(1e-12)
}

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
