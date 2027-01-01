//! 物理モデルの弦（`waveguide.rs`）の単体テスト。

use super::bore::testing::{default_params as params, power_at};
use super::*;

/// 弦が読む口（テストではパラメータの配列から作る）。
fn v(p: &[u32; param::COUNT]) -> ParamView<'_> {
    ParamView::of::<StringBank>(p)
}

/// 基音の周波数を測る：期待する周波数 `expect` の ±20 セントを 0.05 セントずつ、ハン窓を掛けた
/// 信号の大きさ（Goertzel）で調べ、いちばん大きい周波数を返す（倍音や窓の影響を受けにくい）。
fn measure_hz(out: &[f32], sr: f32, expect: f32) -> f32 {
    measure_hz_in(out, sr, expect, 20.0)
}

/// [`measure_hz`] の、探す幅（±セント）を決められる形。
fn measure_hz_in(out: &[f32], sr: f32, expect: f32, range: f32) -> f32 {
    let n = out.len();
    let x: Vec<f64> = out
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let w = 0.5 - 0.5 * (core::f64::consts::TAU * i as f64 / n as f64).cos();
            f64::from(v) * w
        })
        .collect();
    let power = |hz: f64| {
        let coef = 2.0 * (core::f64::consts::TAU * hz / f64::from(sr)).cos();
        let (mut s1, mut s2) = (0.0, 0.0);
        for &v in &x {
            let s0 = v + coef * s1 - s2;
            s2 = s1;
            s1 = s0;
        }
        s1 * s1 + s2 * s2 - coef * s1 * s2
    };
    let steps = (range / 0.05) as i32;
    (-steps..=steps)
        .map(|c| f64::from(expect) * 2f64.powf(f64::from(c) * 0.05 / 1200.0))
        .map(|hz| (hz, power(hz)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0.0, |(hz, _)| hz as f32)
}

/// 音程：C1〜C8 で、測った基音が ±1 セント以内（端数の遅れと損失フィルターの遅れを足し合わせている）。
#[test]
fn pitch_is_within_one_cent() {
    let sr = 48_000.0;
    let mut p = params();
    p[usize::from(param::STR_DECAY)] = 255;
    p[usize::from(param::STR_DAMP)] = 100;
    p[usize::from(param::STR_BEAT)] = 0;
    for key in [24u8, 36, 48, 60, 72, 84, 96, 108] {
        let f = 440.0 * m::exp2((key as f32 - 69.0) / 12.0);
        let mut b = StringBank::new(sr);
        b.pluck(
            0,
            &Excite {
                freq: f,
                vel: 15,
                fresh: true,
                seed: 1,
            },
            v(&p),
            sr,
        );
        let out: Vec<f32> = (0..48_000)
            .map(|_| b.sample(0, f, true, v(&p), sr))
            .collect();
        // 励振が終わって落ち着いた後（0.25 秒以降）で測る
        let hz = measure_hz(&out[12_000..36_000], sr, f);
        let cents = 1200.0 * (hz / f).log2();
        assert!(
            cents.abs() < 1.0,
            "key {key}: {hz} Hz（{f}）、{cents} セント"
        );
    }
}

/// 弦を弾いて `secs` 秒鳴らす（`gate_secs` を過ぎたら離す）。
fn pluck_and_run(p: &[u32; param::COUNT], f: f32, secs: f32, gate_secs: f32) -> Vec<f32> {
    let sr = 48_000.0;
    let mut b = StringBank::new(sr);
    let pluck = Excite {
        freq: f,
        vel: 15,
        fresh: true,
        seed: 7,
    };
    b.pluck(0, &pluck, v(p), sr);
    (0..(secs * sr) as usize)
        .map(|i| b.sample(0, f, (i as f32) < gate_secs * sr, v(p), sr))
        .collect()
}

/// 区間 `[a, b)` 秒の RMS（dB）。
fn rms_db(out: &[f32], a: f32, b: f32) -> f32 {
    let s = &out[(a * 48_000.0) as usize..(b * 48_000.0) as usize];
    let ms = s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32;
    10.0 * ms.max(1e-30).log10()
}

/// 減衰：`str_decay` で決めた時間で 60dB 下がる。低い音（C2）でも高い音（C6）でも同じ（±10%）。
#[test]
fn decay_time_is_the_same_at_any_pitch() {
    let mut p = params();
    p[usize::from(param::STR_DECAY)] = 140;
    p[usize::from(param::STR_DAMP)] = 100;
    p[usize::from(param::STR_BEAT)] = 0;
    let want = decay_secs(v(&p));
    for key in [36u8, 84] {
        let f = 440.0 * m::exp2((key as f32 - 69.0) / 12.0);
        let out = pluck_and_run(&p, f, 1.5, 10.0);
        let drop = rms_db(&out, 0.2, 0.4) - rms_db(&out, 1.0, 1.2);
        let t60 = 60.0 * 0.8 / drop;
        assert!(
            (t60 / want - 1.0).abs() < 0.1,
            "key {key}: {t60} 秒（{want} 秒のはず）"
        );
    }
}

/// 高域の減衰：`str_damp` を下げると、高い倍音が先に消える（後半の音が丸くなる）。
#[test]
fn damp_makes_highs_fade_first() {
    let brightness = |damp: u32| {
        let mut p = params();
        p[usize::from(param::STR_DAMP)] = damp;
        p[usize::from(param::STR_HARD)] = 100;
        let out = pluck_and_run(&p, 220.0, 0.6, 10.0);
        let s = &out[24_000..28_800];
        // 隣どうしの差の大きさ ÷ 値の大きさ（高域が多いほど大きい）
        let d: f32 = s.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        let a: f32 = s.iter().map(|v| v.abs()).sum();
        d / a
    };
    assert!(brightness(20) < brightness(100) * 0.7);
}

/// 離すとダンパーで止まる：`release` の時間で消え、離さなければ鳴り続ける。
#[test]
fn releasing_damps_the_string() {
    let mut p = params();
    p[usize::from(param::STR_DECAY)] = 200;
    p[param::RELEASE as usize] = 10;
    let held = pluck_and_run(&p, 220.0, 1.0, 10.0);
    let released = pluck_and_run(&p, 220.0, 1.0, 0.3);
    assert!(rms_db(&held, 0.8, 1.0) > -40.0);
    assert!(rms_db(&released, 0.8, 1.0) < rms_db(&held, 0.8, 1.0) - 60.0);
}

/// 弾く位置：弦の中央（`str_pos` 100 は β = 0.5）では偶数の倍音が消える。
#[test]
fn plucking_the_middle_removes_even_partials() {
    let sr = 48_000.0;
    let mut p = params();
    p[usize::from(param::STR_POS)] = 100;
    p[usize::from(param::STR_HARD)] = 100;
    let mut b = StringBank::new(sr);
    let f = 200.0;
    b.pluck(
        0,
        &Excite {
            freq: f,
            vel: 15,
            fresh: true,
            seed: 3,
        },
        v(&p),
        sr,
    );
    let n = 240;
    // 励振の形の 1 周期について、1 倍と 2 倍の成分の大きさを比べる
    let e = &b.slots[0].exc[..n];
    let amp = |h: f32| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in e.iter().enumerate() {
            let ph = core::f32::consts::TAU * h * i as f32 / n as f32;
            re += v * m::cos(ph);
            im += v * m::sin(ph);
        }
        (re * re + im * im).sqrt()
    };
    assert!(amp(2.0) < amp(1.0) * 0.1, "{} {}", amp(2.0), amp(1.0));
}

/// 非調和性：`str_inh` を上げると 10 倍音が 10 倍より高くずれる（弦の式に近い量）。基音の音程は
/// 保つ（±1 セント）。
#[test]
fn inharmonicity_stretches_partials_and_keeps_pitch() {
    let sr = 48_000.0;
    let f = 110.0;
    let run = |inh: u32| {
        let mut p = params();
        p[usize::from(param::STR_DECAY)] = 255;
        p[usize::from(param::STR_DAMP)] = 100;
        p[usize::from(param::STR_BEAT)] = 0;
        p[usize::from(param::STR_HARD)] = 100;
        p[usize::from(param::STR_INH)] = inh;
        let mut b = StringBank::new(sr);
        let pl = Excite {
            freq: f,
            vel: 15,
            fresh: true,
            seed: 5,
        };
        b.pluck(0, &pl, v(&p), sr);
        let out: Vec<f32> = (0..36_000)
            .map(|_| b.sample(0, f, true, v(&p), sr))
            .collect();
        out[12_000..].to_vec()
    };
    let stiff = run(100);
    let f1 = measure_hz(&stiff, sr, f);
    assert!((1200.0 * (f1 / f).log2()).abs() < 1.0, "基音 {f1}");
    // 10 倍音：弦の式（B = 1e-3）では約 +36 セント。±80 セントで探し、式の半分以上ずれていればよい
    let f10 = measure_hz_in(&stiff, sr, 10.0 * f, 80.0);
    let stretch = 1200.0 * (f10 / (10.0 * f1)).log2();
    let b = inharmonicity_b(100.0);
    let want = 1200.0 * (((1.0 + b * 100.0) / (1.0 + b)).sqrt()).log2();
    assert!(
        stretch > want * 0.5,
        "10 倍音のずれ {stretch} セント（式では {want}）"
    );
    let plain = run(0);
    let p10 = measure_hz(&plain, sr, 10.0 * f);
    let p1 = measure_hz(&plain, sr, f);
    assert!((1200.0 * (p10 / (10.0 * p1)).log2()).abs() < 1.0);
}

/// 2 つの振動面：2 つ目の面がゆっくり消えるので、後半の音が 1 面だけより大きく残る（二段の減衰）。
#[test]
fn second_plane_makes_a_two_stage_decay() {
    let run = |beat: u32| {
        let mut p = params();
        p[usize::from(param::STR_DECAY)] = 120;
        p[usize::from(param::STR_BEAT)] = beat;
        pluck_and_run(&p, 220.0, 3.0, 10.0)
    };
    let one = run(0);
    let two = run(20);
    let fall = |o: &[f32]| rms_db(o, 0.1, 0.3) - rms_db(o, 2.5, 2.9);
    assert!(
        fall(&two) < fall(&one) - 3.0,
        "{} {}",
        fall(&two),
        fall(&one)
    );
}

/// 弾き方：指はピックより丸く、ハンマーも鳴る。強さが小さいほど丸い（`str_vel`）。
#[test]
fn excitation_kind_and_velocity_change_brightness() {
    let bright = |exc: u32, vel: u8| {
        let sr = 48_000.0;
        let mut p = params();
        p[usize::from(param::STR_EXC)] = exc;
        p[usize::from(param::STR_VEL)] = 60;
        let mut b = StringBank::new(sr);
        let pl = Excite {
            freq: 220.0,
            vel,
            fresh: true,
            seed: 9,
        };
        b.pluck(0, &pl, v(&p), sr);
        let out: Vec<f32> = (0..4_800)
            .map(|_| b.sample(0, 220.0, true, v(&p), sr))
            .collect();
        let d: f32 = out.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        let a: f32 = out.iter().map(|v| v.abs()).sum();
        assert!(a > 1.0, "exc {exc} が鳴らない");
        d / a
    };
    assert!(bright(EXC_FINGER, 15) < bright(EXC_PICK, 15));
    assert!(bright(EXC_HAMMER, 15) > 0.0);
    assert!(bright(EXC_PICK, 4) < bright(EXC_PICK, 15) * 0.9);
}

/// 弾いた頭に、硬さと関係のない段差（「プチッ」という音）が出ない：止まっている弦は 0 から動き始め、励振の形は
/// 巡っても（末尾から頭へ）つながる。指はどの高さ・硬さでも、隣どうしの差が三角の変位の傾きに見合う大きさに収まる。
#[test]
fn plucking_starts_from_rest_without_a_step() {
    let sr = 48_000.0;
    for exc in [EXC_PICK, EXC_FINGER] {
        for hard in [0, 30, 60, 100] {
            for key in [28u8, 40, 52, 64, 76] {
                let f = 440.0 * m::exp2((f32::from(key) - 69.0) / 12.0);
                let mut p = params();
                p[usize::from(param::STR_EXC)] = exc;
                p[usize::from(param::STR_HARD)] = hard;
                let mut b = StringBank::new(sr);
                let pl = Excite {
                    freq: f,
                    vel: 15,
                    fresh: true,
                    seed: 11,
                };
                b.pluck(0, &pl, v(&p), sr);
                let s = &b.slots[0];
                let e = &s.exc[..s.exc_len];
                let n = e.len();
                // 巡る形の、隣どうしの差のいちばん大きいもの（頭と末尾の間を含む）
                let step = (0..n)
                    .map(|i| (e[i] - e[(i + n - 1) % n]).abs())
                    .fold(0.0, f32::max);
                let tag = format!("exc {exc} hard {hard} key {key}");
                assert!(e[0].abs() <= step, "{tag}: 頭 {}（差の最大 {step}）", e[0]);
                if exc == EXC_FINGER {
                    // 三角の短い側の傾き（高さは最大値の 2 倍まで）。柔らかいほど頂点が丸まって低くなり、最大値を
                    // そろえると傾きが少し増えるので、その分の余裕を持つ
                    let beta = 0.02 + v(&p).unit(param::STR_POS) * 0.48;
                    let slope = 2.0 * EXCITE_PEAK / (beta * n as f32 - 1.0);
                    assert!(
                        step <= slope * 1.3,
                        "{tag}: 差の最大 {step}（傾き {slope}）"
                    );
                }
            }
        }
    }
}

/// 音域による減衰：`str_key` を上げると、高い音ほど早く消える。
#[test]
fn key_tracking_shortens_high_notes() {
    let mut p = params();
    p[usize::from(param::STR_BEAT)] = 0;
    p[usize::from(param::STR_DAMP)] = 100;
    p[usize::from(param::STR_KEY)] = 50;
    let hi = pluck_and_run(&p, 1046.5, 1.0, 10.0);
    let lo = pluck_and_run(&p, 261.63, 1.0, 10.0);
    let fall = |o: &[f32]| rms_db(o, 0.1, 0.2) - rms_db(o, 0.7, 0.8);
    assert!(fall(&hi) > fall(&lo) * 2.5, "{} {}", fall(&hi), fall(&lo));
}

/// ブリッジミュート：`mute` 100 では、ミュートなしより早く消え、丸く（高域が少なく）なる。
#[test]
fn mute_shortens_and_darkens() {
    let run = |mute: u32| {
        let mut p = params();
        p[param::MUTE as usize] = mute;
        pluck_and_run(&p, 110.0, 1.0, 10.0)
    };
    let open = run(0);
    let muted = run(100);
    let fall = |o: &[f32]| rms_db(o, 0.02, 0.06) - rms_db(o, 0.3, 0.34);
    assert!(
        fall(&muted) > fall(&open) + 20.0,
        "{} {}",
        fall(&muted),
        fall(&open)
    );
    let bright = |o: &[f32]| {
        let s = &o[480..4_800];
        let d: f32 = s.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
        d / s.iter().map(|v| v.abs()).sum::<f32>()
    };
    assert!(
        bright(&muted) < bright(&open),
        "{} {}",
        bright(&muted),
        bright(&open)
    );
}

/// ハーモニクス：`nharm` 1（弦の真ん中に触れる）では、指を離した後も基音が消え、2 倍の倍音が残る。
#[test]
fn touching_the_middle_leaves_the_octave() {
    let sr = 48_000.0;
    let f = 220.0;
    let run = |nharm: u32| {
        let mut p = params();
        p[param::NHARM as usize] = nharm;
        p[usize::from(param::STR_DECAY)] = 200;
        p[usize::from(param::STR_HARD)] = 90;
        p[usize::from(param::STR_POS)] = 10;
        let out = pluck_and_run(&p, f, 0.6, 10.0);
        let seg = &out[(0.15 * sr) as usize..(0.55 * sr) as usize];
        power_at(seg, sr, f) / power_at(seg, sr, 2.0 * f)
    };
    let plain = run(0);
    let harm = run(1);
    assert!(
        harm < plain * 0.01,
        "基音 ÷ 2 倍音：{harm}（触れないとき {plain}）"
    );
}

/// フィードバック：押したまま `fbk_time` のころから音が消えずに育ち、2 倍の倍音が基音より大きくなる。
/// 倍音を含み（サイン波のようにならない）、音量がゆらぐ。飽和させているので大きくなりすぎない。
/// 離すと止まる。
#[test]
fn feedback_sustains_and_moves_to_the_octave() {
    let sr = 48_000.0;
    let f = 196.0;
    let run = |fbk: u32, gate: f32| {
        let mut p = params();
        p[param::FBK as usize] = fbk;
        p[param::FBK_TIME as usize] = 300;
        p[usize::from(param::STR_DECAY)] = 120;
        pluck_and_run(&p, f, 4.0, gate)
    };
    let plain = run(0, 10.0);
    let fed = run(100, 10.0);
    assert!(
        rms_db(&fed, 3.5, 3.9) > rms_db(&plain, 3.5, 3.9) + 20.0,
        "{} {}",
        rms_db(&fed, 3.5, 3.9),
        rms_db(&plain, 3.5, 3.9)
    );
    let late = &fed[(3.0 * sr) as usize..(3.9 * sr) as usize];
    assert!(power_at(late, sr, 2.0 * f) > power_at(late, sr, f));
    // サイン波のようにならない：2 倍の倍音の倍音（4 倍音）が 40dB 以内に残る
    let rel4 = 10.0 * (power_at(late, sr, 4.0 * f) / power_at(late, sr, 2.0 * f)).log10();
    assert!(rel4 > -40.0, "4 倍音 {rel4} dB");
    // 一定の音量にならない：0.1 秒ごとの音量が 0.5dB より大きくゆらぐ
    let levels: Vec<f32> = (0..15)
        .map(|i| {
            let a = 2.4 + i as f32 * 0.1;
            rms_db(&fed, a, a + 0.1)
        })
        .collect();
    let swing = levels.iter().cloned().fold(f32::MIN, f32::max)
        - levels.iter().cloned().fold(f32::MAX, f32::min);
    assert!(swing > 0.5, "ゆらぎ {swing} dB");
    // 弦が消えきる前に育ち始める：`fbk_time` のころ、戻さないときより大きい
    assert!(rms_db(&fed, 0.3, 0.4) > rms_db(&plain, 0.3, 0.4) + 3.0);
    let peak = fed.iter().fold(0.0f32, |a, v| a.max(v.abs()));
    assert!(peak < 2.5, "最大 {peak}");
    let released = run(100, 2.0);
    assert!(rms_db(&released, 3.5, 3.9) < rms_db(&fed, 3.5, 3.9) - 40.0);
}

/// 覚えておいた `tanh(FB_BIAS)` が、その場で求めた値とビット単位で同じ（音を変えない）。
#[test]
fn tanh_fb_bias_matches_libm() {
    assert_eq!(m::tanh(FB_BIAS).to_bits(), TANH_FB_BIAS.to_bits());
}
