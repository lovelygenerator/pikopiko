//! `sfx-hd` の合成エンジンと音源の振る舞いを、数値で確かめる。
//! 耳で聴く代わりに、長さ・音の高さ・音量・帯域を測って比べる。
#![cfg(feature = "sfx-hd")]

use pikopiko::synth::sfx_hd::{
    generate, layer, layer_param, master, mutate, render, render_mono, source, Category, HdParams,
    Voice, LAYERS, PARAMS,
};

const SR: u32 = 44_100;

fn freq(pcm: &[f32], from: usize, to: usize) -> f64 {
    let w = &pcm[from..to];
    let zc = w
        .windows(2)
        .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
        .count();
    zc as f64 / 2.0 / ((to - from) as f64 / SR as f64)
}

fn peak(v: &[f32]) -> f32 {
    v.iter().fold(0.0, |a, s| a.max(s.abs()))
}

/// 正弦波 1 層だけの素の音（リバーブなし）。
fn sine(pitch: u32, pend: u32) -> HdParams {
    let mut p = HdParams::neutral();
    let q = |x| layer_param(0, x);
    p.set(q(layer::SRC), source::SINE as u32);
    p.set(q(layer::PITCH), pitch);
    p.set(q(layer::PEND), pend);
    p.set(q(layer::PTIME), 300);
    p.set(q(layer::DECAY), 1000);
    p
}

#[test]
fn every_category_makes_a_sound_without_clipping() {
    for c in Category::ALL {
        let p = c.preset();
        let pcm = render(&p, SR);
        let l: Vec<f32> = pcm.iter().map(|f| f[0]).collect();
        let pk = peak(&l);
        assert!(pk > 0.15, "{} は小さすぎる: {pk}", c.name());
        assert!(pk <= 0.95 + 1e-6, "{}: {pk}", c.name());
        assert!(pcm.iter().all(|f| f[0].is_finite() && f[1].is_finite()));
    }
}

#[test]
fn pitch_and_sweep() {
    let pcm = render_mono(&sine(69, 69), SR);
    assert!((freq(&pcm, 2000, 10_000) - 440.0).abs() < 6.0);
    let pcm = render_mono(&sine(84, 60), SR);
    // 0.3 秒かけて 2 オクターブ下がる
    assert!(freq(&pcm, 0, 1500) > 700.0);
    assert!((freq(&pcm, 15_000, 25_000) - 261.6).abs() < 6.0);
}

#[test]
fn note_offset_moves_the_pitch() {
    let p = sine(60, 60);
    let mut v = Voice::new();
    v.start(&p, SR, 12.0);
    let pcm: Vec<f32> = (0..10_000).map(|_| v.next_sample()).collect();
    assert!((freq(&pcm, 2000, 10_000) - 523.3).abs() < 8.0);
}

#[test]
fn delay_and_decay_shape_the_layer() {
    let mut p = sine(69, 69);
    p.set(layer_param(0, layer::DELAY), 100);
    p.set(layer_param(0, layer::DECAY), 200);
    let pcm = render_mono(&p, SR);
    assert!(peak(&pcm[..4000]) == 0.0);
    assert!(peak(&pcm[4500..5500]) > 0.1);
    // 200ms で -60dB
    let end = 4410 + 8820;
    assert!(
        peak(&pcm[end - 200..end]) < 0.002,
        "{}",
        peak(&pcm[end - 200..end])
    );
    // length で時間が伸びる
    p.set(master::LENGTH, 200);
    assert!(render_mono(&p, SR).len() > pcm.len() * 19 / 10);
}

#[test]
fn filter_sweeps_change_the_brightness() {
    let hf = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>();
    let e = |v: &[f32]| v.iter().map(|s| s * s).sum::<f32>();
    let mut p = HdParams::neutral();
    let q = |x| layer_param(0, x);
    p.set(q(layer::SRC), source::NOISE as u32);
    p.set(q(layer::DECAY), 500);
    let open = render_mono(&p, SR);
    p.set(q(layer::CUT), 70);
    p.set(q(layer::CEND), 70);
    let dark = render_mono(&p, SR);
    assert!(hf(&dark) / e(&dark) < hf(&open) / e(&open) / 10.0);
    // ハイパスは低い成分を削る
    let mut s = sine(36, 36);
    let low = render_mono(&s, SR);
    s.set(layer_param(0, layer::FTYPE), 1);
    s.set(layer_param(0, layer::CUT), 90);
    s.set(layer_param(0, layer::CEND), 90);
    assert!(e(&render_mono(&s, SR)) < e(&low) / 20.0);
}

#[test]
fn reverb_adds_a_tail_in_stereo() {
    let mut p = sine(72, 72);
    p.set(layer_param(0, layer::DECAY), 50);
    let dry = render(&p, SR);
    p.set(master::REV, 60);
    let wet = render(&p, SR);
    assert!(wet.len() > dry.len() + SR as usize / 2);
    let tail = &wet[dry.len() + 2000..dry.len() + 6000];
    assert!(tail.iter().any(|f| f[0].abs() > 1e-3));
    // 左右で違う（広がる）
    assert!(tail.iter().any(|f| (f[0] - f[1]).abs() > 1e-4));
}

#[test]
fn every_source_and_filter_is_finite_at_many_rates() {
    for sr in [8_000, 22_050, 48_000, 96_000] {
        for src in 1..=6u32 {
            for ftype in 0..3u32 {
                let mut p = HdParams::neutral();
                for l in 0..LAYERS {
                    let q = |x| layer_param(l, x);
                    p.set(q(layer::SRC), src);
                    p.set(q(layer::FTYPE), ftype);
                    p.set(q(layer::CUT), 40 + 20 * l as u32);
                    p.set(q(layer::CEND), 135);
                    p.set(q(layer::RES), 100);
                    p.set(q(layer::DECAY), 100);
                    p.set(q(layer::PITCH), 127);
                    p.set(q(layer::PEND), 0);
                }
                p.set(master::DRIVE, 100);
                p.set(master::REV, 100);
                p.set(master::REV_SIZE, 100);
                let pcm = render(&p, sr);
                assert!(
                    pcm.iter().all(|f| f[0].is_finite() && f[0].abs() <= 1.0),
                    "sr {sr} src {src} ftype {ftype}"
                );
            }
        }
    }
}

#[test]
fn random_generation_is_deterministic_and_audible() {
    for c in Category::ALL {
        for seed in 0..10 {
            let p = generate(c, seed);
            assert_eq!(p, generate(c, seed));
            for (i, d) in PARAMS.iter().enumerate() {
                assert!(p.get(i) >= d.min && p.get(i) <= d.max);
            }
            let pcm = render_mono(&p, 22_050);
            assert!(
                peak(&pcm) > 0.05,
                "{} seed {seed}: {}",
                c.name(),
                p.to_text()
            );
        }
    }
}

#[test]
fn mutate_keeps_values_close_and_layers_intact() {
    let base = Category::Explosion.preset();
    for seed in 0..50 {
        let m = mutate(&base, seed, 100);
        for (i, d) in PARAMS.iter().enumerate() {
            let (a, b) = (base.get(i) as i32, m.get(i) as i32);
            assert!(
                (a - b).abs() <= ((d.max - d.min) as i32 / 10).max(1),
                "{}",
                d.name
            );
        }
        for l in 0..LAYERS {
            assert_eq!(
                m.layer(l, layer::SRC),
                base.layer(l, layer::SRC),
                "層の音源は変えない"
            );
        }
    }
}

#[test]
fn text_round_trips() {
    for c in Category::ALL {
        for seed in 0..10 {
            let p = mutate(&generate(c, seed), seed, 40);
            let t = p.to_text();
            assert_eq!(HdParams::parse(&t).unwrap(), p, "{t}");
        }
    }
}

// ---- 音源（#synth sfx-hd）----

fn render_mml(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// MML で鳴らした音は、合成エンジンの `render` とサンプル単位で同じ（音量 v15）。
#[test]
fn synth_matches_the_engine() {
    for c in Category::ALL {
        let p = mutate(&generate(c, 5), 5, 20);
        let src = format!("#synth sfx-hd\nA t120 v15 {} o4 c16", p.to_text());
        let pcm = render_mml(&src);
        let engine = render(&p, SR);
        let n = engine.len().min(pcm.len());
        assert!(
            n * 10 >= engine.len() * 9,
            "{src}: {} {}",
            pcm.len(),
            engine.len()
        );
        for i in 0..n {
            assert_eq!(pcm[i], engine[i], "{src} の {i} サンプル目");
        }
    }
}

#[test]
fn one_shot_plays_to_the_end_with_the_reverb_tail() {
    let pcm = render_mml("#synth sfx-hd\nA t240 @2 c64");
    assert!(pcm.len() > SR as usize * 3, "{}", pcm.len());
    assert!(pcm[SR as usize * 2..].iter().any(|f| f[0].abs() > 1e-4));
}

#[test]
fn notes_shift_pitch_from_o4_c() {
    let mono = |v: Vec<[f32; 2]>| v.iter().map(|f| f[0]).collect::<Vec<_>>();
    let base = "#synth sfx-hd\nA @4 %l1_src=1 %l2_src=0 %l3_src=0 %l1_pitch=60 %l1_pend=60 %l1_decay=1000 %rev=0";
    let c4 = mono(render_mml(&format!("{base} o4 c1")));
    let c5 = mono(render_mml(&format!("{base} o5 c1")));
    let f0 = freq(&c4, 2000, 12_000);
    assert!((f0 - 261.6).abs() < 5.0, "{f0}");
    assert!((freq(&c5, 2000, 12_000) / f0 - 2.0).abs() < 0.05);
}

#[test]
fn many_tracks_are_limited() {
    let src = "#synth sfx-hd\nA v15 @2 %vol=100 o3 c4\nB v15 @2 %vol=100 o3 c4\nC v15 @1 %vol=100 c4\nD v15 @3 %vol=100 c4\nE v15 @9 %vol=100 c4";
    let pcm = render_mml(src);
    assert!(pcm.iter().all(|f| f[0].abs() <= 1.0 && f[1].abs() <= 1.0));
    assert!(pcm.iter().any(|f| f[0].abs() > 0.8));
}

#[test]
fn synth_lists_its_tones_and_presets() {
    let spec = &pikopiko::synth::sfx_hd::SFX_HD;
    assert_eq!(spec.tones.len(), Category::ALL.len());
    // 音源の自分のパラメータが先に並び、そのあとにトラックのミキサーのパラメータが続く。
    assert!(spec.params.len() > PARAMS.len());
    for (a, b) in spec.params.iter().zip(PARAMS) {
        assert_eq!(a.name, b.name);
    }
    for name in ["trim", "fader", "comp", "dly", "master"] {
        assert!(spec.params.iter().any(|p| p.name == name), "{name}");
    }
    for p in spec.presets {
        let src = format!("#synth sfx-hd\n{}\nA ${} c4", p.macro_line(), p.name);
        let pcm = render_mml(&src);
        assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "{}", p.name);
    }
}
