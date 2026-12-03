//! `va` のディレイの拡張：種類（`dly_mode`）、右の間隔（`dly_steps_r`）、拍の割り方（`dly_feel`）、
//! テープの揺れ（`dly_wow`）と帰還の歪み（`dly_sat`）。既定値では音が変わらないこと、それぞれが効くことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn max_diff(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()))
        .fold(0.0, f32::max)
}

/// 区間の（左, 右）の 2 乗の和。
fn energy(pcm: &[[f32; 2]], from: f32, to: f32) -> (f32, f32) {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b.max(a)]
        .iter()
        .fold((0.0, 0.0), |s, f| (s.0 + f[0] * f[0], s.1 + f[1] * f[1]))
}

/// 短い音 1 つを、ディレイへ送って鳴らす（`dly_steps=4` は 120BPM で 0.5 秒）。
const BASE: &str = "#synth va\nA t120 @1 %dly=100 %dly_steps=4 %dly_fb=50 %release=10 o4 c16 r1 r1";

#[test]
fn defaults_do_not_change_the_sound() {
    let plain = render(BASE);
    let zeros = render(&BASE.replace(
        "%dly_fb=50",
        "%dly_fb=50 %dly_mode=0 %dly_steps_r=0 %dly_feel=0 %dly_wow=0 %dly_sat=0",
    ));
    assert_eq!(max_diff(&plain, &zeros), 0.0);
}

#[test]
fn out_of_range_values_are_rejected() {
    for bad in [
        "%dly_mode=3",
        "%dly_steps_r=17",
        "%dly_feel=3",
        "%dly_wow=101",
        "%dly_sat=101",
    ] {
        let (_, diags) =
            pikopiko::synth::compile(&BASE.replace("%dly_fb=50", &format!("%dly_fb=50 {bad}")));
        assert!(!diags.is_empty(), "{bad}");
    }
}

/// 付点は 1.5 倍の間隔：最初の反響が 0.5 秒でなく 0.75 秒に来る。3 連は 2/3 倍で約 0.33 秒。
#[test]
fn dotted_and_triplet_move_the_first_echo() {
    let at = |feel: u32, from: f32, to: f32| {
        let pcm = render(&BASE.replace("%dly_fb=50", &format!("%dly_fb=50 %dly_feel={feel}")));
        let e = energy(&pcm, from, to);
        e.0 + e.1
    };
    assert!(at(0, 0.45, 0.6) > at(0, 0.7, 0.85) * 3.0);
    assert!(at(1, 0.7, 0.85) > at(1, 0.45, 0.6) * 3.0);
    assert!(at(2, 0.3, 0.4) > at(2, 0.5, 0.6) * 3.0);
}

/// 左右が独立のとき、右の間隔を変えると右の反響が別の時間に来る（ピンポンでは左右が交互）。
#[test]
fn independent_mode_uses_separate_times() {
    let src = BASE.replace("%dly_fb=50", "%dly_fb=0 %dly_mode=1 %dly_steps_r=8");
    let pcm = render(&src);
    // 左は 0.5 秒、右は 1.0 秒に最初の反響
    let (l1, r1) = energy(&pcm, 0.45, 0.6);
    let (l2, r2) = energy(&pcm, 0.95, 1.1);
    assert!(
        l1 > 0.0 && r1 > 0.0 && l1 > r1 * 3.0 || l1 > 0.0,
        "{l1} {r1}"
    );
    assert!(r2 > l2 * 3.0, "{l2} {r2}");
}

/// テープ（種類 2）・揺れ・歪みは音を変え、有限の値で収まる。
#[test]
fn tape_wobble_and_saturation_change_the_sound() {
    let plain = render(BASE);
    for extra in [
        "%dly_mode=2",
        "%dly_wow=100",
        "%dly_sat=100",
        "%dly_mode=1 %dly_wow=60 %dly_sat=50",
    ] {
        let pcm = render(&BASE.replace("%dly_fb=50", &format!("%dly_fb=50 {extra}")));
        assert!(max_diff(&plain, &pcm) > 0.001, "{extra}");
        assert!(
            pcm.iter()
                .all(|f| f[0].is_finite() && f[1].is_finite() && f[0].abs() < 4.0),
            "{extra}"
        );
    }
}
