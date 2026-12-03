//! `va` の多オペレーター FM（`@15`）：アルゴリズム・本数・オペレーターごとの減衰・ユニゾン。
#![cfg(feature = "va")]

const SR: u32 = 48_000;
const HZ: f32 = 220.0; // o3 の a

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| f[0])
        .collect()
}

fn tone_at(pcm: &[f32], from: f32, to: f32, hz: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a) as f32
}

fn song(extra: &str) -> String {
    format!("#synth va\nA t120 @15 %cutoff=127 {extra} o3 l1 v15 a")
}

fn peak(p: &[f32]) -> f32 {
    p.iter().fold(0.0, |m, x| m.max(x.abs()))
}

#[test]
fn renders_audible_and_finite() {
    let pcm = render(&song(""));
    assert!(pcm.iter().all(|x| x.is_finite()));
    assert!(peak(&pcm) > 0.05);
    assert!(tone_at(&pcm, 0.2, 1.0, HZ) > 0.01);
}

#[test]
fn zero_levels_leave_a_pure_carrier() {
    // 変調の深さ 0 ならキャリアのサイン波だけ：2 倍音がほとんど出ない
    let pcm = render(&song("%fmx_ops=2 %fmx2_level=0"));
    let fund = tone_at(&pcm, 0.2, 1.0, HZ);
    assert!(fund > 0.01);
    assert!(tone_at(&pcm, 0.2, 1.0, HZ * 2.0) < fund * 0.02);
}

#[test]
fn modulation_adds_harmonics() {
    let pcm = render(&song("%fmx_ops=2 %fmx2_ratio=100 %fmx2_level=60"));
    let fund = tone_at(&pcm, 0.2, 1.0, HZ);
    assert!(tone_at(&pcm, 0.2, 1.0, HZ * 2.0) > fund * 0.05);
}

#[test]
fn algorithms_differ() {
    let a = render(&song("%fmx_ops=3 %fmx_algo=0"));
    let b = render(&song("%fmx_ops=3 %fmx_algo=1"));
    let c = render(&song("%fmx_ops=3 %fmx_algo=3"));
    assert_ne!(a, b);
    assert_ne!(b, c);
}

#[test]
fn parallel_carriers_sound_at_their_own_ratio() {
    // アルゴリズム 3（3 本とも鳴る）：2 本目を 2 倍にすると 2 倍音が現れる
    let pcm = render(&song(
        "%fmx_ops=3 %fmx_algo=3 %fmx2_ratio=200 %fmx2_level=100",
    ));
    assert!(tone_at(&pcm, 0.2, 1.0, HZ * 2.0) > 0.01);
}

#[test]
fn start_boost_decays_per_operator() {
    // 変調の深さを出だしだけ大きくすると、出だしの方が 2 倍音が強く、後では弱くなる
    let pcm = render(&song(
        "%fmx_ops=2 %fmx2_level=0 %fmx2_env=300 %fmx2_decay=10",
    ));
    let early = tone_at(&pcm, 0.0, 0.15, HZ * 2.0) / tone_at(&pcm, 0.0, 0.15, HZ);
    let late = tone_at(&pcm, 0.6, 1.0, HZ * 2.0) / tone_at(&pcm, 0.6, 1.0, HZ);
    assert!(early > late * 3.0, "early {early} late {late}");
}

#[test]
fn feedback_and_unison_stay_finite() {
    let pcm = render(&song(
        "%fmx_ops=3 %fmx_fb=100 %fm_uni=4 %fm_det=40 %fm_drift=50",
    ));
    assert!(pcm.iter().all(|x| x.is_finite()));
    assert!(peak(&pcm) < 4.0);
}

#[test]
fn chord_and_poly_render() {
    let chord = render("#synth va\nA t120 @15 %cutoff=127 o3 l1 v15 'ace'");
    assert!(chord.iter().all(|x| x.is_finite()));
    assert!(peak(&chord) > 0.05);
}

#[test]
fn is_deterministic() {
    let s = song("%fmx_ops=3 %fmx_algo=2 %fmx3_ratio=350 %fmx3_env=100");
    assert_eq!(render(&s), render(&s));
}

#[test]
fn four_operator_algorithms_all_differ_and_stay_finite() {
    let pcms: Vec<Vec<f32>> = (0..8)
        .map(|a| {
            render(&song(&format!(
                "%fmx_ops=4 %fmx_algo={a} %fmx2_level=40 %fmx3_level=40 %fmx4_level=40 %fmx2_ratio=200 %fmx3_ratio=300 %fmx4_ratio=150"
            )))
        })
        .collect();
    for (i, a) in pcms.iter().enumerate() {
        assert!(a.iter().all(|x| x.is_finite()), "algo {i}");
        assert!(peak(a) > 0.02, "algo {i}");
        for (j, b) in pcms.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "algo {i} and {j}");
        }
    }
}

#[test]
fn all_four_carriers_sound_at_their_ratios() {
    // アルゴリズム 7：4 本とも鳴る。4 本目を 3 倍にすると 3 倍音が現れる
    let pcm = render(&song(
        "%fmx_ops=4 %fmx_algo=7 %fmx4_ratio=300 %fmx4_level=100",
    ));
    assert!(tone_at(&pcm, 0.2, 1.0, HZ * 3.0) > 0.01);
}

fn algo_render(ops: usize, algo: usize) -> Vec<f32> {
    let mut extra = format!("%fmx_ops={ops} %fmx_algo={algo}");
    for n in 2..=ops {
        extra += &format!(" %fmx{n}_level=40 %fmx{n}_ratio={}", 100 + n * 50);
    }
    render(&song(&extra))
}

#[test]
fn five_operator_algorithms_all_differ_and_stay_finite() {
    let pcms: Vec<Vec<f32>> = (0..8).map(|a| algo_render(5, a)).collect();
    for (i, a) in pcms.iter().enumerate() {
        assert!(a.iter().all(|x| x.is_finite()), "algo {i}");
        assert!(peak(a) > 0.02, "algo {i}");
        for (j, b) in pcms.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "algo {i} and {j}");
        }
    }
}

#[test]
fn six_operator_algorithms_all_differ_and_stay_finite() {
    let pcms: Vec<Vec<f32>> = (0..32).map(|a| algo_render(6, a)).collect();
    for (i, a) in pcms.iter().enumerate() {
        assert!(a.iter().all(|x| x.is_finite()), "algo {i}");
        assert!(peak(a) > 0.02, "algo {i}");
        for (j, b) in pcms.iter().enumerate().skip(i + 1) {
            assert_ne!(a, b, "algo {i} and {j}");
        }
    }
}

#[test]
fn the_sixth_operator_matters_in_every_six_operator_algorithm() {
    // 6 本目の音量を 0 にすると、6 本全部使う表のどの番号でも音が変わる
    for a in 0..32 {
        let on = algo_render(6, a);
        let (song, diags) = pikopiko::synth::compile(&song(&format!(
            "%fmx_ops=6 %fmx_algo={a} %fmx2_level=40 %fmx3_level=40 %fmx4_level=40 %fmx5_level=40 %fmx6_level=0 %fmx2_ratio=150 %fmx3_ratio=200 %fmx4_ratio=250 %fmx5_ratio=300 %fmx6_ratio=350"
        )));
        assert!(diags.is_empty());
        let off: Vec<f32> = pikopiko::synth::render(&song.unwrap(), SR, 0)
            .iter()
            .map(|f| f[0])
            .collect();
        assert_ne!(on, off, "algo {a}");
    }
}

#[test]
fn six_operator_chord_and_unison_render() {
    let pcm = render(
        "#synth va\nA t120 @15 %fmx_ops=6 %fmx_algo=12 %fmx_fb=30 %fm_uni=3 %fm_det=30 %fmx3_env=100 %fmx5_ratio=350 %fmx5_level=30 o3 l2 'ace' 'bdf'",
    );
    assert!(pcm.iter().all(|x| x.is_finite()));
    assert!(peak(&pcm) > 0.05 && peak(&pcm) < 4.0);
}
