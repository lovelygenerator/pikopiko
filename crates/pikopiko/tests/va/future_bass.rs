//! kawaii future bass のデモ曲（`songs/va/demo_future_bass.mml`）の音質の回帰テスト。
//! 耳で聴かずに確かめられるよう、音量・音割れ・帯域の割合・広がりを数値で見張る。
//! 音を意図して変えたら、値の幅を見直す。
#![cfg(all(feature = "va", feature = "sfx-hd"))]

const SR: f32 = 48_000.0;
/// 1 小節の秒数（150BPM）。
const BAR: f32 = 1.6;

fn demo() -> Vec<[f32; 2]> {
    let src = include_str!("../../songs/va/demo_future_bass.mml");
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR as u32, 0)
}

fn bars(pcm: &[[f32; 2]], from: f32, to: f32) -> &[[f32; 2]] {
    let a = ((from * BAR * SR) as usize).min(pcm.len());
    let b = ((to * BAR * SR) as usize).min(pcm.len());
    &pcm[a..b]
}

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

fn rms_db(s: &[[f32; 2]]) -> f32 {
    db((s.iter().map(|f| ((f[0] + f[1]) * 0.5).powi(2)).sum::<f32>() / s.len() as f32).sqrt())
}

/// 2 次のフィルター（RBJ）で帯域を取り出した音の RMS（dB）。`lo`・`hi` は Hz（0 ならその側を切らない）。
fn band_db(s: &[[f32; 2]], lo: f32, hi: f32) -> f32 {
    let biquad = |x: &[f32], hz: f32, high: bool| -> Vec<f32> {
        let w = 2.0 * std::f32::consts::PI * hz / SR;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * std::f32::consts::FRAC_1_SQRT_2);
        let (b0, b1, b2) = if high {
            ((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0)
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0)
        };
        let (a0, a1, a2) = (1.0 + alpha, -2.0 * cos, 1.0 - alpha);
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        x.iter()
            .map(|&x0| {
                let y0 = (b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2) / a0;
                (x2, x1, y2, y1) = (x1, x0, y1, y0);
                y0
            })
            .collect()
    };
    let mut x: Vec<f32> = s.iter().map(|f| (f[0] + f[1]) * 0.5).collect();
    if lo > 0.0 {
        x = biquad(&biquad(&x, lo, true), lo, true);
    }
    if hi > 0.0 {
        x = biquad(&biquad(&x, hi, false), hi, false);
    }
    db((x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt())
}

#[test]
fn demo_sounds_like_the_target() {
    let pcm = demo();
    // 16 小節と余韻
    assert!(pcm.len() as f32 > 16.0 * BAR * SR);
    // 音割れなし（ショットを重ねてもリミッターの上限 0.95 を超えない）
    let peak = pcm.iter().flatten().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak <= 0.951, "peak {peak}");

    let (intro, build, drop) = (
        bars(&pcm, 0.0, 4.0),
        bars(&pcm, 4.0, 8.0),
        bars(&pcm, 8.0, 16.0),
    );
    let (i, b, d) = (rms_db(intro), rms_db(build), rms_db(drop));
    // ドロップが一番大きく、イントロは静か（展開がある）
    assert!(d > b && b > i, "intro {i} build {b} drop {d}");
    assert!((-11.5..-6.5).contains(&d), "drop {d}");
    assert!(i < d - 5.0, "intro {i} drop {d}");

    // ドロップの帯域：重低音（キック・サブ）と低音（ベース）がしっかりあり、高音（和音・リード・ハイハット）もある
    let sub = band_db(drop, 0.0, 60.0) - d;
    let low = band_db(drop, 60.0, 150.0) - d;
    let high = band_db(drop, 2000.0, 0.0) - d;
    assert!(sub > -10.0, "sub {sub}");
    assert!(low > -10.0, "low {low}");
    assert!((-24.0..-8.0).contains(&high), "high {high}");
    // イントロ（オルゴールとエレピ）は低音がほとんどない
    assert!(band_db(intro, 0.0, 150.0) - i < -20.0);

    // 左右の広がり（サイド ÷ ミッド）：和音・コーラス・リバーブで広がるが、低音は中央
    let (mut mid, mut side) = (0.0f32, 0.0f32);
    for f in drop {
        mid += ((f[0] + f[1]) * 0.5).powi(2);
        side += ((f[0] - f[1]) * 0.5).powi(2);
    }
    let width = db((side / mid).sqrt());
    assert!((-28.0..-12.0).contains(&width), "width {width}");
}
