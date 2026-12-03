//! `va` の弓で弾く弦楽器の音作り：つないだ音の移り目（`glide`・`glide_dip`）、弓の位置（`bow_pos`）、
//! 弓の圧の揺らぎ（`bow_drift`）、細かい胴の共鳴（`vbody`）、共鳴弦（`symp`）。
//! 既定値で音を変えないことと、それぞれが狙った向きに音を変えることを確かめる。
#![cfg(feature = "va")]

const SR: u32 = 48_000;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), SR, 0)
}

fn rms(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let s = &pcm[a..b];
    (s.iter().map(|f| f[0] * f[0]).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

/// `from`〜`to` 秒の左チャンネルの、`hz` の成分の大きさ（Goertzel）。
fn tone_at(pcm: &[[f32; 2]], from: f32, to: f32, hz: f32) -> f32 {
    let a = ((from * SR as f32) as usize).min(pcm.len());
    let b = ((to * SR as f32) as usize).min(pcm.len());
    let w = 2.0 * std::f32::consts::PI * hz / SR as f32;
    let k = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for f in &pcm[a..b] {
        let s0 = f[0] + k * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - k * s1 * s2).max(0.0).sqrt() / (b - a).max(1) as f32
}

/// 零交差の間隔から求めた、`from`〜`to` 秒の基本の周波数（サイン波向け）。
fn zero_cross_hz(pcm: &[[f32; 2]], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = (to * SR as f32) as usize;
    let mut first = None;
    let mut last = 0;
    let mut count = 0;
    for i in a + 1..b {
        if pcm[i - 1][0] <= 0.0 && pcm[i][0] > 0.0 {
            first.get_or_insert(i);
            last = i;
            count += 1;
        }
    }
    let first = first.unwrap_or(a);
    if count < 2 {
        return 0.0;
    }
    (count - 1) as f32 * SR as f32 / (last - first) as f32
}

/// どれも 0（既定値）なら計算を省き、音を変えない。
#[test]
fn defaults_leave_the_sound_unchanged() {
    let a = render("#synth va\nA t120 @0 %poly=0 o4 c4&e4 g4");
    let b = render(
        "#synth va\nA t120 @0 %poly=0 %glide=0 %glide_dip=0 %bow_pos=0 %bow_drift=0 %vbody=0 %symp=0 o4 c4&e4 g4",
    );
    assert_eq!(a, b);
}

/// `glide` は、つないだ音の移り目で前の高さから滑らせる（段差にしない）。新しく弾いた音では滑らせない。
#[test]
fn glide_slides_tied_notes() {
    // o4 c（約 261.6Hz）から o4 g（約 392Hz）へつなぐ。t60 の 4 分音符 = 1 秒
    let jump = render("#synth va\nA t60 @3 o4 c4&g4");
    let slide = render("#synth va\nA t60 @3 %glide=200 o4 c4&g4");
    // 移り目から 50ms のあたり：段差なら着いている、滑らせると途中
    let j = zero_cross_hz(&jump, 1.03, 1.07);
    let s = zero_cross_hz(&slide, 1.03, 1.07);
    assert!((j - 392.0).abs() < 8.0, "{j}");
    assert!(s > 270.0 && s < 380.0, "途中の高さになっていない: {s}");
    // 滑らせ終わった後は同じ高さ
    let s_end = zero_cross_hz(&slide, 1.5, 1.9);
    assert!((s_end - 392.0).abs() < 8.0, "{s_end}");
    // 新しく弾いた音（つながない）は滑らせない
    let fresh = render("#synth va\nA t60 @3 %glide=200 o4 c4 g4");
    let f = zero_cross_hz(&fresh, 1.03, 1.07);
    assert!((f - 392.0).abs() < 8.0, "{f}");
}

/// `glide_dip` は、つないだ音の移り目で音量を一瞬下げて戻す。
#[test]
fn glide_dip_eases_the_bow_at_the_change() {
    let plain = render("#synth va\nA t60 @0 %sustain=100 o4 c4&g4");
    let dip = render("#synth va\nA t60 @0 %sustain=100 %glide_dip=12 o4 c4&g4");
    // 移り目の 20〜50ms 後は小さく、200ms 後には戻っている
    let low = rms(&dip, 1.02, 1.05) / rms(&plain, 1.02, 1.05);
    let back = rms(&dip, 1.2, 1.5) / rms(&plain, 1.2, 1.5);
    assert!(low < 0.6, "{low}");
    assert!((back - 1.0).abs() < 0.05, "{back}");
    // 移り目の前は変えない
    assert_eq!(&plain[..SR as usize / 2], &dip[..SR as usize / 2]);
}

/// `bow_pos` は、弓の位置の整数倍の倍音を弱める（10% なら 10 倍音）。
#[test]
fn bow_pos_weakens_the_harmonics_at_the_bow_point() {
    // o3 a = 220Hz の鋸歯状波。フィルターは開けておく
    let src = |p: &str| format!("#synth va\nA t60 @0 %cutoff=127 %sustain=100 {p} o3 a1");
    let plain = render(&src(""));
    let bowed = render(&src("%bow_pos=10"));
    let ratio =
        |n: f32| tone_at(&bowed, 0.5, 1.5, 220.0 * n) / tone_at(&plain, 0.5, 1.5, 220.0 * n);
    // 10 倍音は 5 倍音より大きく下がる
    assert!(
        ratio(10.0) < ratio(5.0) * 0.6,
        "{} {}",
        ratio(10.0),
        ratio(5.0)
    );
}

/// `bow_drift` は、伸ばした音の大きさを不規則に少しだけ揺らす（音量の揺れが増える）。
#[test]
fn bow_drift_wavers_the_level() {
    let src = |p: &str| format!("#synth va\nA t60 @0 %sustain=100 {p} o4 a1");
    let wobble = |pcm: &[[f32; 2]]| {
        let v: Vec<f32> = (0..30)
            .map(|i| {
                rms(pcm, 1.0 + i as f32 * 0.05, 1.05 + i as f32 * 0.05)
                    .max(1e-9)
                    .log10()
                    * 20.0
            })
            .collect();
        let mean = v.iter().sum::<f32>() / v.len() as f32;
        (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / v.len() as f32).sqrt()
    };
    let plain = render(&src(""));
    let drift = render(&src("%bow_drift=100"));
    assert!(
        wobble(&drift) > wobble(&plain) + 0.2,
        "{} {}",
        wobble(&drift),
        wobble(&plain)
    );
    // 揺らすだけで、大きさはおおよそ同じ
    let r = rms(&drift, 0.5, 3.5) / rms(&plain, 0.5, 3.5);
    assert!((r - 1.0).abs() < 0.25, "{r}");
}

/// `vbody` は、大きさをおおよそ保ったまま倍音の並びを変え、胴が届かない低い所（220Hz より下）を削る。
#[test]
fn vbody_reshapes_the_harmonics() {
    let src = |p: &str| format!("#synth va\nA t60 @0 %cutoff=127 %sustain=100 {p} o3 g1");
    let plain = render(&src(""));
    let body = render(&src("%vbody=100"));
    let r = rms(&body, 0.5, 1.5) / rms(&plain, 0.5, 1.5);
    assert!(r > 0.4 && r < 2.5, "大きさが変わりすぎ: {r}");
    // o3 g（196Hz）の基音は 220Hz のハイパスで、3 倍音より大きく下がる
    let f = |pcm: &[[f32; 2]], n: f32| tone_at(pcm, 0.5, 1.5, 196.0 * n);
    let fund = f(&body, 1.0) / f(&plain, 1.0);
    let third = f(&body, 3.0) / f(&plain, 3.0);
    assert!(fund < third * 0.6, "{fund} {third}");
}

/// `symp` は、開放弦（ヴァイオリンなら A4 = 440Hz）に合う音を弾くと、離した後も響きが残る。
#[test]
fn symp_rings_after_the_note() {
    let src = |p: &str| format!("#synth va\nA t60 @0 %release=2 {p} o4 a2 r1");
    let plain = render(&src(""));
    let symp = render(&src("%symp=100"));
    // 離して（2 秒）余韻が消えた後
    let tail = |pcm: &[[f32; 2]]| rms(pcm, 2.3, 2.8);
    assert!(
        tail(&symp) > tail(&plain) * 10.0 + 1e-5,
        "{} {}",
        tail(&symp),
        tail(&plain)
    );
}
