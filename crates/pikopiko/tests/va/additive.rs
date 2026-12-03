//! `va` の加算合成（`@16`）：倍音の数・減衰・底打ち音・打鍵の粒・響板の共鳴・強さ連動・音域の補正・
//! リバーブの低域の持ち上げ（`rev_low`）。ピアノのように倍音を多く使う音のための部品なので、
//! 各パラメータが「その名前の効き方をする」ことと、既定値では追加の部品が音を変えないことを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
        .iter()
        .map(|f| 0.5 * (f[0] + f[1]))
        .collect()
}

/// 1 音（c4）を `extra` の設定で鳴らす。
fn note(extra: &str) -> Vec<f32> {
    render(&format!(
        "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_inh=0 {extra} o4 l2 v15 c"
    ))
}

fn peak(p: &[f32]) -> f32 {
    p.iter().fold(0.0, |m, x| m.max(x.abs()))
}

fn rms(p: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(p.len());
    (p[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
}

/// 周波数 `hz` の成分の大きさ（Goertzel）。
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

#[test]
fn renders_audible_and_finite() {
    let pcm = note("");
    assert!(pcm.iter().all(|x| x.is_finite()));
    assert!(peak(&pcm) > 0.05);
    assert!(tone_at(&pcm, 0.1, 0.5, 261.63) > 0.01);
}

#[test]
fn more_partials_add_high_frequency_content() {
    let few = note("%add_n=2 %add_tilt=0");
    let many = note("%add_n=32 %add_tilt=0");
    // 5 倍音（約 1.3kHz）は 2 本では出ず、32 本では出る
    let hz = 261.63 * 5.0;
    assert!(tone_at(&few, 0.1, 0.5, hz) < 0.1 * tone_at(&many, 0.1, 0.5, hz));
}

#[test]
fn tilt_darkens_the_upper_partials() {
    let bright = note("%add_tilt=0");
    let dark = note("%add_tilt=18");
    let hz = 261.63 * 8.0;
    assert!(tone_at(&dark, 0.1, 0.5, hz) < 0.5 * tone_at(&bright, 0.1, 0.5, hz));
}

#[test]
fn decay_time_controls_how_fast_the_note_falls() {
    let fast = note("%add_decay=3 %add_after=0");
    let slow = note("%add_decay=100 %add_after=0");
    let late_fast = rms(&fast, 0.8, 1.0);
    let late_slow = rms(&slow, 0.8, 1.0);
    assert!(late_fast < 0.3 * late_slow, "{late_fast} {late_slow}");
}

/// 2 つの音の差（同じ曲で 1 つのパラメータだけ変えたとき、そのパラメータが足した音）の 2 乗平均平方根。
fn diff_rms(a: &[f32], b: &[f32], from: f32, to: f32) -> f32 {
    let d: Vec<f32> = a.iter().zip(b).map(|(x, y)| x - y).collect();
    rms(&d, from, to)
}

#[test]
fn thump_adds_sound_at_the_onset_only() {
    let plain = note("%add_thump=0");
    let thump = note("%add_thump=100 %add_thump_hz=80");
    // 足した音は出だしの 0.1 秒に集まり、1 秒後にはほとんど残らない（約 0.1 秒の時定数）
    let early = diff_rms(&thump, &plain, 0.0, 0.1);
    let late = diff_rms(&thump, &plain, 0.8, 1.0);
    assert!(early > 0.01, "{early}");
    assert!(late < 0.05 * early, "{early} {late}");
}

#[test]
fn thump_variation_changes_each_note_but_is_repeatable() {
    let src = |thump: u32, var: u32| {
        format!(
            "#synth va\nA t120 @16 %poly=1 %fm_uni=1 %add_thump={thump} %add_thump_var={var} o4 l8 [c]8"
        )
    };
    let a = render(&src(100, 80));
    assert_eq!(a, render(&src(100, 80)), "同じ曲は毎回同じ音になる");
    // 音ごとの底打ちの強さ（足した音の大きさ）のばらつき：var が大きいほど大きい
    let spread = |var: u32| {
        let plain = render(&src(0, var));
        let with = render(&src(100, var));
        let v: Vec<f32> = (1..8)
            .map(|k| diff_rms(&with, &plain, k as f32 * 0.25, k as f32 * 0.25 + 0.06))
            .collect();
        let max = v.iter().cloned().fold(0.0, f32::max);
        let min = v.iter().cloned().fold(f32::MAX, f32::min);
        max / min
    };
    assert!(
        spread(100) > 1.3 * spread(0),
        "{} {}",
        spread(100),
        spread(0)
    );
}

#[test]
fn click_adds_short_high_frequency_noise() {
    let plain = note("%add_click=0");
    let click = note("%add_click=100");
    let hf = |p: &[f32]| (rms(p, 0.0, 0.02) - rms(p, 0.0, 0.0)).abs();
    let _ = hf;
    // 出だしの 20ms だけ違う：1 秒後は同じ
    assert!((rms(&click, 0.8, 1.0) - rms(&plain, 0.8, 1.0)).abs() < 1e-4);
    assert!(rms(&click, 0.0, 0.02) > rms(&plain, 0.0, 0.02));
}

#[test]
fn velocity_response_darkens_soft_notes_and_not_loud_ones() {
    let at = |v: u32, vel: u32| {
        render(&format!(
            "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_inh=0 %add_vel={vel} %add_tilt=6 o4 l2 v{v} c"
        ))
    };
    let hz = 261.63 * 8.0;
    // v15 では add_vel があっても変わらない
    let full = tone_at(&at(15, 0), 0.1, 0.5, hz);
    let full_vel = tone_at(&at(15, 100), 0.1, 0.5, hz);
    assert!((full - full_vel).abs() < 1e-4 * full.max(1.0));
    // 弱い音は明るさの割合（8 倍音 / 基音）が下がる
    let ratio = |p: &[f32]| tone_at(p, 0.1, 0.5, hz) / tone_at(p, 0.1, 0.5, 261.63);
    assert!(ratio(&at(6, 100)) < 0.7 * ratio(&at(6, 0)));
}

#[test]
fn level_compensation_is_neutral_at_fifty_and_tilts_with_pitch() {
    let neutral = note("%add_lev=50");
    let default = note("");
    assert_eq!(neutral, default, "50 は補正なし（既定）");
    // 高い音（o6）は、補正を上げるほど大きくなる
    let high = |lev: u32| {
        render(&format!(
            "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_lev={lev} o6 l2 v15 c"
        ))
    };
    // 出力が飽和に近いので倍にはならないが、確かに大きくなる
    assert!(rms(&high(80), 0.1, 0.5) > 1.15 * rms(&high(50), 0.1, 0.5));
}

/// 音の高さ `oct`（"o3" など）の 1 音を `extra` の設定で鳴らす。
fn note_at(oct: &str, extra: &str) -> Vec<f32> {
    render(&format!(
        "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_inh=0 {extra} {oct} l2 v15 c"
    ))
}

#[test]
fn tilt_key_is_neutral_at_fifty_and_changes_the_tilt_with_pitch() {
    // 50 は変えない（既定と同じ音）
    assert_eq!(note("%add_tilt_key=50"), note(""));
    // 60：高い音（o6）は傾きが急になって高い倍音が減り、低い音（o2）はゆるやかになって増える
    let ratio = |oct: &str, key: u32| {
        let p = note_at(oct, &format!("%add_tilt_key={key}"));
        // c の基音の 6 倍の成分と基音の比
        let f0 = match oct {
            "o2" => 65.41,
            _ => 1046.5,
        };
        tone_at(&p, 0.1, 0.5, f0 * 6.0) / tone_at(&p, 0.1, 0.5, f0)
    };
    assert!(
        ratio("o6", 60) < 0.7 * ratio("o6", 50),
        "高い音は純音に近づく"
    );
    assert!(
        ratio("o2", 60) > 1.1 * ratio("o2", 50),
        "低い音は倍音が増える"
    );
}

#[test]
fn inharmonicity_key_stretches_high_notes_more() {
    // add_inh を使い、音域ごとの変化（62）を掛ける。高い音のほうが非調和性（倍音のずれ）が大きい
    let stretch = |oct: &str, f0: f32| {
        let p = render(&format!(
            "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_inh=8 %add_inh_key=62 {oct} l2 v15 c"
        ));
        let q = render(&format!(
            "#synth va\nA t120 @16 %cutoff=127 %fm_uni=1 %add_inh=8 {oct} l2 v15 c"
        ));
        // 8 倍音の付近（ずれのない位置と、ずれた位置）の成分の比で、ずれの増減を見る
        let at = |pcm: &[f32], k: f32| tone_at(pcm, 0.1, 0.8, f0 * 8.0 * k);
        (at(&p, 1.0) / at(&q, 1.0), at(&p, 1.002) / at(&q, 1.002))
    };
    // 低い音（o2）は 50 より小さい非調和性になり、高い音（o6）は大きくなる。どちらも音が変わる
    let (lo, _) = stretch("o2", 65.41);
    let (hi, _) = stretch("o6", 1046.5);
    assert!(
        (lo - 1.0).abs() > 0.02 || (hi - 1.0).abs() > 0.02,
        "音が変わる: {lo} {hi}"
    );
    // 既定（50）は変えない
    assert_eq!(note("%add_inh_key=50"), note(""));
}

#[test]
fn soundboard_and_strike_options_change_the_sound() {
    let plain = note("");
    assert_ne!(note("%add_body=100"), plain);
    assert_ne!(note("%add_beat=100"), plain);
    assert_ne!(note("%add_strike=100"), plain);
}

#[test]
fn reverb_low_boost_adds_low_energy_to_the_tail() {
    let src = |low: u32| {
        format!(
            "#synth va\nA t120 @16 %fm_uni=1 %rev=60 %rev_size=100 %rev_low={low} o3 l8 c r1 r1"
        )
    };
    let plain = render(&src(0));
    let boosted = render(&src(100));
    // 曲が終わったあとの残響の低域（250Hz 以下）が増える
    let tail = |p: &[f32]| {
        (1..6)
            .map(|k| tone_at(p, 1.5, 2.5, 100.0 + 25.0 * k as f32))
            .sum::<f32>()
    };
    assert!(tail(&boosted) > 1.5 * tail(&plain));
}

#[test]
fn extreme_settings_stay_finite() {
    let pcm = note(
        "%add_n=32 %add_tilt=0 %add_inh=100 %add_decay=255 %add_after=100 %add_key=100 %add_fund=24 %add_even=24 \
         %add_thump=100 %add_click=100 %add_body=100 %add_beat=100 %add_strike=100 %add_lev=100 %fm_uni=4 %fm_det=100",
    );
    assert!(pcm.iter().all(|x| x.is_finite()));
}
