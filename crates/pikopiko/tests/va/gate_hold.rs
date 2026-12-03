//! `va` のノイズゲートのホールド（`gate_hold`）：0 なら従来と同じ音、値があればしきい値を下回っても
//! その時間だけ開いたままになる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b.max(a)];
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|f| f[0] * f[0] + f[1] * f[1]).sum::<f32>() / (2 * s.len()) as f32).sqrt()
}

const BASE: &str = "#synth va\nA t120 @1 %attack=0 %release=60 %gate_th=40 %gate_rel=1";

#[test]
fn zero_hold_is_the_same_as_before() {
    let a = render(&format!("{BASE} o3 c8 r2"));
    let b = render(&format!("{BASE} %gate_hold=0 o3 c8 r2"));
    assert_eq!(a, b);
}

#[test]
fn hold_keeps_the_gate_open_after_the_level_drops() {
    let none = render(&format!("{BASE} o3 c8 r2"));
    let held = render(&format!("{BASE} %gate_hold=60 o3 c8 r2"));
    // 音を離した後の減衰の途中：ホールドがあれば、閉じずに残りを通す
    let (n, h) = (rms(&none, 0.5, 1.0), rms(&held, 0.5, 1.0));
    assert!(h > n * 1.5, "{h} {n}");
}

#[test]
fn out_of_range_hold_is_rejected() {
    let (_, d) = pikopiko::synth::compile("#synth va\nA @1 %gate_hold=101 o4 c");
    assert!(!d.is_empty());
}
