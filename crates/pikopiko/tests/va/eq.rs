//! `va` の 4 バンドの EQ：MML から各バンドが効くこと、ワウ（LFO の行き先 8 = EQ の 1 バンド目の
//! 周波数）が音を時間で動かすこと。周波数特性そのものは `fx/eq.rs` の単体テストが見張る。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// 隣り合うサンプルの差の大きさと、音の大きさの比（高い音が多いほど大きい）。
fn brightness(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let (mut d, mut e) = (0.0f32, 0.0f32);
    for i in a + 1..b {
        d += (pcm[i][0] - pcm[i - 1][0]).abs();
        e += pcm[i][0].abs();
    }
    d / e.max(1e-9)
}

#[test]
fn later_bands_shape_the_sound() {
    let plain = render("#synth va\nA t120 @4 o4 c1");
    // 4 バンド目のローパスで高音を削ると暗くなる
    let dark = render("#synth va\nA t120 @4 %eq4_type=4 %eq4_freq=60 o4 c1");
    // 2 バンド目の高音シェルフで持ち上げると明るくなる
    let bright = render("#synth va\nA t120 @4 %eq2_type=3 %eq2_freq=90 %eq2_gain=40 o4 c1");
    let (p, d, b) = (
        brightness(&plain, 0.2, 0.8),
        brightness(&dark, 0.2, 0.8),
        brightness(&bright, 0.2, 0.8),
    );
    assert!(
        d < p * 0.7 && b > p * 1.1,
        "plain {p}, dark {d}, bright {b}"
    );
}

#[test]
fn wah_moves_the_first_band() {
    let eq = "%eq_type=1 %eq_freq=70 %eq_gain=44 %eq_q=40";
    let still = render(&format!("#synth va\nA t120 @0 {eq} o3 c1"));
    let wah = render(&format!(
        "#synth va\nA t120 @0 {eq} %lfo_dest=8 %lfo_depth=60 %lfo_sync=8 o3 c1"
    ));
    // 揺らさなければ明るさはほぼ一定、揺らすと 1/8 拍ごとの区間で明るさが変わる
    let spread = |pcm: &[[f32; 2]]| {
        let v: Vec<f32> = (0..8)
            .map(|i| {
                let t = 0.25 + i as f32 * 0.0625;
                brightness(pcm, t, t + 0.0625)
            })
            .collect();
        let max = v.iter().cloned().fold(0.0, f32::max);
        let min = v.iter().cloned().fold(f32::MAX, f32::min);
        max / min
    };
    let (s, w) = (spread(&still), spread(&wah));
    assert!(w > s * 1.2, "still {s}, wah {w}");
}

#[test]
fn wah_needs_the_first_band() {
    // 1 バンド目を使っていなければ、行き先 8 にしても音は変わらない
    let plain = render("#synth va\nA t120 @0 o3 c2");
    let wah = render("#synth va\nA t120 @0 %lfo_dest=8 %lfo_depth=60 o3 c2");
    assert_eq!(plain, wah);
}
