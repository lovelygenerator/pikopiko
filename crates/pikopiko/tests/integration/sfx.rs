//! `sfx` の合成エンジンと音源の振る舞いを、数値で確かめる。
//! 耳で聴く代わりに、長さ・音の高さ・音量を測って比べる。
#![cfg(feature = "sfx")]

use pikopiko::synth::sfx::{
    generate, id, mutate, render, render_mono, render_vec, Category, SfxParams, Voice, PARAMS,
};

const SR: u32 = 44_100;

/// 零交差の数から、`from..to` の区間の基本周波数（Hz）を見積もる。
fn freq(pcm: &[i16], from: usize, to: usize) -> f64 {
    let w = &pcm[from..to];
    let zc = w.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
    zc as f64 / 2.0 / ((to - from) as f64 / SR as f64)
}

fn tone(freq_key: u32) -> SfxParams {
    let mut p = Category::Tone.preset();
    p.set(id::FREQ, freq_key);
    p
}

#[test]
fn every_category_makes_a_sound_within_its_length() {
    for c in Category::ALL {
        let p = c.preset();
        let pcm = render_vec(&p, SR);
        assert!(!pcm.is_empty(), "{}", c.name());
        assert!(pcm.len() <= p.length_samples(SR) as usize);
        let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap();
        assert!(peak > 3000, "{} は小さすぎる: {peak}", c.name());
        // 割れていない（上限に張り付くサンプルがほとんどない）
        let clipped = pcm.iter().filter(|s| s.unsigned_abs() >= 32767).count();
        assert!(clipped * 1000 < pcm.len(), "{} が割れている", c.name());
    }
}

#[test]
fn freq_sets_the_pitch() {
    // 60 = o4 c = 261.6Hz、69 = 440Hz
    let c4 = render_vec(&tone(60), SR);
    assert!((freq(&c4, 0, 8000) - 261.6).abs() < 6.0);
    let a4 = render_vec(&tone(69), SR);
    assert!((freq(&a4, 0, 8000) - 440.0).abs() < 6.0);
}

#[test]
fn pitch_offset_shifts_by_semitones() {
    let p = tone(60);
    let mut v = Voice::new();
    v.start(&p, SR, 12 * 256); // 1 オクターブ上
    let pcm: Vec<i16> = (0..8000).map(|_| v.next_sample()).collect();
    assert!((freq(&pcm, 0, 8000) - 523.3).abs() < 8.0);
}

#[test]
fn slide_moves_the_pitch_down_and_up() {
    let mut down = tone(84);
    down.set(id::SLIDE, 70); // -27 半音/秒
    down.set(id::SUSTAIN, 100);
    let pcm = render_vec(&down, SR);
    let first = freq(&pcm, 0, 4410);
    let last = freq(&pcm, pcm.len() - 4410, pcm.len());
    assert!(last < first * 0.6, "{first} → {last}");

    let mut up = tone(48);
    up.set(id::SLIDE, 130);
    up.set(id::SUSTAIN, 100);
    let pcm = render_vec(&up, SR);
    assert!(freq(&pcm, pcm.len() - 4410, pcm.len()) > freq(&pcm, 0, 4410) * 1.5);
}

#[test]
fn min_freq_stops_the_sound_early() {
    let mut p = tone(84);
    p.set(id::SLIDE, 30); // -343 半音/秒
    p.set(id::SUSTAIN, 100);
    let full = p.length_samples(SR) as usize;
    let n_free = render_vec(&p, SR).len();
    p.set(id::MIN_FREQ, 70);
    let n_stop = render_vec(&p, SR).len();
    assert_eq!(n_free, full);
    // 14 半音下がるのは約 0.04 秒後
    assert!(n_stop < SR as usize / 10, "{n_stop}");
}

#[test]
fn arpeggio_jumps_after_its_time() {
    let mut p = tone(60);
    p.set(id::ARP, 60); // 1 オクターブ上
    p.set(id::ARP_TIME, 10); // 0.1 秒
    p.set(id::SUSTAIN, 30);
    let pcm = render_vec(&p, SR);
    let before = freq(&pcm, 0, 4000);
    let after = freq(&pcm, 5000, 9000);
    assert!((after / before - 2.0).abs() < 0.1, "{before} → {after}");
}

#[test]
fn repeat_restarts_the_pitch() {
    let mut p = tone(72);
    p.set(id::SLIDE, 60);
    p.set(id::SUSTAIN, 60);
    p.set(id::REPEAT, 10);
    let pcm = render_vec(&p, SR);
    // 0.1 秒ごとに同じ高さから始まる
    let a = freq(&pcm, 0, 1500);
    let b = freq(&pcm, 4410, 4410 + 1500);
    assert!((a - b).abs() / a < 0.05, "{a} {b}");
}

#[test]
fn envelope_shapes_the_volume() {
    let mut p = tone(60);
    p.set(id::ATTACK, 10);
    p.set(id::SUSTAIN, 10);
    p.set(id::PUNCH, 0);
    p.set(id::DECAY, 10);
    let pcm = render_vec(&p, SR);
    assert_eq!(pcm.len(), SR as usize * 3 / 10);
    let peak = |a: usize, b: usize| pcm[a..b].iter().map(|s| s.unsigned_abs()).max().unwrap();
    assert!(peak(0, 400) < peak(4410, 8820) / 4);
    assert!(peak(pcm.len() - 400, pcm.len()) < peak(4410, 8820) / 4);
    // punch で sustain の頭が大きくなる
    p.set(id::PUNCH, 100);
    let punched = render_vec(&p, SR);
    let pk = |v: &[i16]| {
        v[4410..4900]
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .unwrap()
    };
    assert!(pk(&punched) > pk(&pcm) * 2);
}

#[test]
fn filters_take_out_highs_and_lows() {
    let energy = |v: &[i16]| v.iter().map(|&s| (s as f64).powi(2)).sum::<f64>();
    let diff = |v: &[i16]| {
        v.windows(2)
            .map(|w| ((w[1] as f64) - (w[0] as f64)).powi(2))
            .sum::<f64>()
    };
    let mut p = Category::Tone.preset();
    p.set(id::WAVE, 3); // ノイズ
    p.set(id::FREQ, 100);
    let raw = render_vec(&p, SR);
    let mut lp = p;
    lp.set(id::LPF, 40);
    let low = render_vec(&lp, SR);
    // ローパスで高い成分（差分のエネルギーの割合）が減る
    assert!(diff(&low) / energy(&low) < diff(&raw) / energy(&raw) / 4.0);
    let mut hp = Category::Tone.preset();
    hp.set(id::FREQ, 36); // 65Hz
    let plain = render_vec(&hp, SR);
    hp.set(id::HPF, 70); // 3.8kHz
    let cut = render_vec(&hp, SR);
    assert!(energy(&cut) < energy(&plain) / 3.0);
}

#[test]
fn resonant_filter_stays_stable() {
    for sr in [8_000, 22_050, 44_100, 48_000, 96_000] {
        for lpf in [0, 30, 60, 90, 99] {
            let mut p = Category::Explosion.preset();
            p.set(id::LPF, lpf);
            p.set(id::LPF_RES, 100);
            p.set(id::LPF_SWEEP, 200);
            let pcm = render_vec(&p, sr);
            let clipped = pcm.iter().filter(|s| s.unsigned_abs() >= 32767).count();
            assert!(clipped * 20 < pcm.len().max(1), "sr {sr} lpf {lpf}");
        }
    }
}

#[test]
fn extreme_values_do_not_panic() {
    for sr in [1, 8_000, 192_000] {
        for v in [0u32, 50, 100, 200, 300] {
            let mut p = SfxParams::default();
            for i in 0..PARAMS.len() {
                p.set(i, v);
            }
            let mut buf = vec![0i16; 2 * sr as usize];
            render_mono(&p, sr, &mut buf);
        }
    }
}

#[test]
fn random_generation_is_deterministic_and_audible() {
    for c in Category::ALL {
        for seed in 0..20 {
            let p = generate(c, seed);
            assert_eq!(p, generate(c, seed));
            let pcm = render_vec(&p, 22_050);
            let peak = pcm.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
            assert!(peak > 500, "{} seed {seed}: {}", c.name(), p.to_text());
        }
    }
    // シードが違えば違う音
    let a = generate(Category::Coin, 1);
    assert!((2..10).any(|s| generate(Category::Coin, s) != a));
}

#[test]
fn mutate_keeps_values_in_range_and_close() {
    let base = Category::Laser.preset();
    for seed in 0..50 {
        let m = mutate(&base, seed, 100);
        for (i, def) in PARAMS.iter().enumerate() {
            let (a, b) = (base.get(i) as i32, m.get(i) as i32);
            assert!(m.get(i) >= def.min && m.get(i) <= def.max);
            assert!((a - b).abs() <= ((def.max - def.min) as i32 / 10).max(1));
        }
        assert_eq!(m.get(id::WAVE), base.get(id::WAVE));
    }
}

#[test]
fn text_round_trips_for_generated_params() {
    for c in Category::ALL {
        for seed in 0..20 {
            let p = mutate(&generate(c, seed), seed, 30);
            let t = p.to_text();
            assert_eq!(SfxParams::parse(&t).unwrap(), p, "{t}");
        }
    }
}

// ---- 音源（#synth sfx）----

fn render_mml(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

/// MML で鳴らした音は、PC 用の書き出し（`render`。トラックのミキサーを通す）とサンプル単位で同じ（音量 v15、パン中央）。
#[test]
fn synth_matches_the_render() {
    for c in Category::ALL {
        let p = mutate(&generate(c, 3), 3, 20);
        let src = format!("#synth sfx\nA t120 v15 {} o4 c16", p.to_text());
        let pcm = render_mml(&src);
        let out = render(&p, SR);
        // 曲の終わりの余韻の見積もりはミキサーの遅れの分だけ違うことがあるので、長さは 9 割以上を求める
        let n = out.len().min(pcm.len());
        assert!(
            n * 10 >= out.len() * 9,
            "{src}: {} {}",
            pcm.len(),
            out.len()
        );
        for i in 0..n {
            assert_eq!(out[i], pcm[i], "{src} の {i} サンプル目");
        }
    }
}

/// PC 用の書き出しは、リミッターに当たらない大きさなら合成エンジンだけの音（整数・マイコンと同じ音）と
/// ほぼ同じ（ミキサーは何もしない。違いは浮動小数点の丸めだけ）。
#[test]
fn render_matches_the_engine_below_the_limiter() {
    for c in Category::ALL {
        let mut p = generate(c, 5);
        p.set(id::VOL, 30);
        let engine = render_vec(&p, SR);
        let out = render(&p, SR);
        assert!(out.len() >= engine.len());
        for (i, (&e, o)) in engine.iter().zip(&out).enumerate() {
            let e = e as f32 / 32768.0;
            assert!(
                (o[0] - e).abs() < 1e-4,
                "{c:?} の {i} サンプル目：{} と {e}",
                o[0]
            );
            assert_eq!(o[0], o[1]);
        }
    }
}

/// 短い音符でも効果音は最後まで鳴る（ワンショット）。曲の長さより長ければ余韻として鳴らす。
#[test]
fn one_shot_plays_to_the_end() {
    let pcm = render_mml("#synth sfx\nA t240 @2 %sustain=100 %decay=100 c64");
    assert!(pcm.len() >= SR as usize * 2, "{}", pcm.len());
    assert!(pcm[SR as usize..].iter().any(|f| f[0] != 0.0));
}

#[test]
fn notes_shift_the_pitch_from_o4_c() {
    let left = |v: &[[f32; 2]]| {
        v.iter()
            .map(|f| (f[0] * 32768.0) as i16)
            .collect::<Vec<_>>()
    };
    let c4 = left(&render_mml("#synth sfx\nA @7 %sustain=50 o4 c1"));
    let c5 = left(&render_mml("#synth sfx\nA @7 %sustain=50 o5 c1"));
    let g4 = left(&render_mml("#synth sfx\nA @7 %sustain=50 o4 g1"));
    let f0 = freq(&c4, 0, 8000);
    assert!((freq(&c5, 0, 8000) / f0 - 2.0).abs() < 0.05);
    assert!((freq(&g4, 0, 8000) / f0 - 1.498).abs() < 0.05);
}

#[test]
fn tone_resets_params_and_percent_overrides() {
    // @1 の後の % は効き、次の @1 でプリセットに戻る
    let a = render_mml("#synth sfx\nA v15 @1 %freq=80 c4 @1 c4");
    let b = render_mml("#synth sfx\nA v15 @1 c4 c4");
    let n = SR as usize / 2; // 1 つ目の音（t120 の 4 分音符）
    assert_ne!(a[..n], b[..n]);
    assert_eq!(a[n..], b[n..]);
}

#[test]
fn pan_moves_the_sound() {
    let pcm = render_mml("#synth sfx\nA @0 %pan=0 c4\nB @0 %pan=16 r4 c4");
    let n = SR as usize / 2;
    assert!(pcm[..n].iter().all(|f| f[1] == 0.0));
    assert!(pcm[..n].iter().any(|f| f[0] != 0.0));
    assert!(pcm[n..n * 2].iter().all(|f| f[0] == 0.0));
}

#[test]
fn retrigger_fades_out_the_old_sound() {
    // 同じトラックで鳴らし直しても、前の音は 2ms で絞られて消える（急に切れない）
    let pcm = render_mml("#synth sfx\nA v15 @2 %sustain=100 c16 c16");
    let n = SR as usize / 8; // 2 つ目の音の頭（t120 の 16 分音符）
    let jump = (n - 2..n + 2)
        .map(|i| (pcm[i + 1][0] - pcm[i][0]).abs())
        .fold(0.0f32, f32::max);
    assert!(jump < 0.6, "{jump}");
}

#[test]
fn synth_lists_its_tones_and_presets() {
    let spec = &pikopiko::synth::sfx::SFX;
    assert_eq!(spec.tones.len(), Category::ALL.len());
    // 合成エンジンのパラメータが先に並び、そのあとにトラックのミキサーのパラメータが続く。
    assert!(spec.params.len() > PARAMS.len());
    for (a, b) in spec.params.iter().zip(PARAMS) {
        assert_eq!(a.name, b.name);
    }
    for name in ["trim", "fader", "comp", "rev", "master"] {
        assert!(spec.params.iter().any(|p| p.name == name), "{name}");
    }
    for p in spec.presets {
        let src = format!("#synth sfx\n{}\nA ${} c4", p.macro_line(), p.name);
        let pcm = render_mml(&src);
        assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "{}", p.name);
    }
}
