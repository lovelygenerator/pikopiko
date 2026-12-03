//! 取り込んだ表の単体テスト。

use super::*;

fn wav(pcm: &[f32], clm: Option<usize>) -> Vec<u8> {
    let mut b = Vec::new();
    let data: Vec<u8> = pcm
        .iter()
        .flat_map(|&v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
        .collect();
    let clm_chunk: Vec<u8> = clm
        .map(|n| {
            let text = format!("<!>{n} 00000000 wavetable");
            let mut c = b"clm ".to_vec();
            c.extend((text.len() as u32).to_le_bytes());
            c.extend(text.as_bytes());
            if text.len() % 2 == 1 {
                c.push(0);
            }
            c
        })
        .unwrap_or_default();
    b.extend(b"RIFF");
    b.extend(((4 + 24 + clm_chunk.len() + 8 + data.len()) as u32).to_le_bytes());
    b.extend(b"WAVE");
    b.extend(b"fmt ");
    b.extend(16u32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(48_000u32.to_le_bytes());
    b.extend((48_000u32 * 2).to_le_bytes());
    b.extend(2u16.to_le_bytes());
    b.extend(16u16.to_le_bytes());
    b.extend(clm_chunk);
    b.extend(b"data");
    b.extend((data.len() as u32).to_le_bytes());
    b.extend(data);
    b
}

fn asset(bytes: Vec<u8>, frame: Option<u32>) -> WavetableAsset {
    WavetableAsset {
        slot: 0,
        source: WavetableSource::Wav {
            path: "t.wav".into(),
            frame,
            morph: 1,
            extract: None,
            data: bytes.into(),
        },
        norm: true,
        span: Default::default(),
    }
}

/// 列 f の波形：f 次の倍音までののこぎり波（列ごとに倍音が増える）。
fn saw_frames(frames: usize, n: usize) -> Vec<f32> {
    (0..frames * n)
        .map(|i| {
            let f = i / n + 1;
            let t = (i % n) as f32 / n as f32;
            (1..=f)
                .map(|h| (core::f32::consts::TAU * h as f32 * t).sin() / h as f32)
                .sum::<f32>()
                * 0.5
        })
        .collect()
}

#[test]
fn frame_size_comes_from_clm_then_frame_then_default() {
    assert_eq!(clm_frame(&wav(&saw_frames(2, 256), Some(256))), Some(256));
    let t = ImportedTable::build(&asset(wav(&saw_frames(3, 256), Some(256)), None)).unwrap();
    assert_eq!(t.frames(), 3);
    let t = ImportedTable::build(&asset(wav(&saw_frames(3, 256), None), Some(256))).unwrap();
    assert_eq!(t.frames(), 3);
    let t = ImportedTable::build(&asset(wav(&saw_frames(2, 2048), None), None)).unwrap();
    assert_eq!(t.frames(), 2);
}

/// 段 0 は元の波形と同じ（倍音を切らない範囲）。最大値は 0.9 にそろう。
#[test]
fn level_zero_matches_the_source() {
    let src = saw_frames(4, SIZE);
    let t = ImportedTable::build(&asset(wav(&src, None), None)).unwrap();
    for f in 0..4 {
        let s = &src[f * SIZE..(f + 1) * SIZE];
        let peak = s.iter().fold(0.0f32, |a, &b| a.max(b.abs()));
        let d = t.points(0, f);
        let err = s
            .iter()
            .zip(d)
            .map(|(a, b)| (a * 0.9 / peak - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 2e-3, "列 {f} の誤差 {err}");
    }
}

/// 2 の冪でない 1 周期も、2048 点に組み直せる（同じ波形を 2 の冪で作ったものと同じ）。
#[test]
fn non_power_of_two_frames_resample() {
    let n = 600;
    let a = ImportedTable::build(&asset(wav(&saw_frames(2, n), None), Some(n as u32))).unwrap();
    let b = ImportedTable::build(&asset(wav(&saw_frames(2, 1024), None), Some(1024))).unwrap();
    let err = a
        .points(0, 0)
        .iter()
        .zip(b.points(0, 0))
        .map(|(x, y)| (x - y).abs())
        .fold(0.0f32, f32::max);
    assert!(err < 0.02, "{err}");
}

/// 段 k の波形には、倍音の上限より高い成分がない（FFT で確かめる）。
#[test]
fn levels_are_band_limited() {
    let t = ImportedTable::build(&asset(wav(&saw_frames(1, SIZE), None), None)).unwrap();
    // 列 1 は 1 次だけなので、倍音の多い波形（矩形）で確かめる
    let sq: Vec<f32> = (0..SIZE)
        .map(|i| if i < SIZE / 2 { 0.5 } else { -0.5 })
        .collect();
    let t2 = ImportedTable::build(&asset(wav(&sq, None), None)).unwrap();
    let _ = t;
    for k in 0..MIPS {
        let size = mip_size(k);
        let d = t2.points(k, 0);
        let mut x: Vec<C> = d.iter().map(|&re| C { re, im: 0.0 }).collect();
        fft(&mut x, false);
        for (h, c) in x
            .iter()
            .enumerate()
            .take(size / 2)
            .skip(max_harmonic(k) + 1)
        {
            let mag = (c.re * c.re + c.im * c.im).sqrt() / size as f32;
            assert!(mag < 1e-4, "段 {k} の {h} 次 {mag}");
        }
    }
}

#[test]
fn errors() {
    assert!(matches!(
        ImportedTable::build(&asset(wav(&saw_frames(1, 64)[..10], None), Some(64))),
        Err(ImportError::TooShort { .. })
    ));
    assert!(matches!(
        ImportedTable::build(&asset(wav(&saw_frames(1, 64), None), Some(8))),
        Err(ImportError::BadFrame { .. })
    ));
    assert!(matches!(
        check(&asset(wav(&vec![0.1; 64 * 300], None), Some(64))),
        Err(ImportError::TooManyFrames { .. })
    ));
    assert!(matches!(
        ImportedTable::build(&asset(b"nope".to_vec(), None)),
        Err(ImportError::Wav(_))
    ));
}

/// 同じ中身と設定なら、作り直さずに同じ表を返す。
#[test]
fn cache_returns_the_same_table() {
    let a = asset(wav(&saw_frames(2, 256), None), Some(256));
    let t1 = cached(&a).unwrap();
    let t2 = cached(&a.clone()).unwrap();
    assert!(Arc::ptr_eq(&t1, &t2));
    let mut b = a.clone();
    b.norm = false;
    assert!(!Arc::ptr_eq(&t1, &cached(&b).unwrap()));
}

#[test]
fn mip_blend_is_continuous_and_alias_free() {
    let mut prev = 0.0f32;
    let mut dt = 0.0002f32;
    while dt < 0.49 {
        let (k, w) = mip_blend(mip_x(dt), dt);
        assert!(
            max_harmonic(k) as f32 <= 0.5 / dt + 1.0,
            "段 {k} は dt {dt} で折り返す"
        );
        let v = k as f32 + w;
        assert!(v + 1e-4 >= prev, "dt {dt} で戻った（{prev} → {v}）");
        assert!(v - prev < 0.05, "dt {dt} で跳んだ（{prev} → {v}）");
        prev = v;
        dt *= 1.002;
    }
}

#[test]
fn hermite_is_more_accurate_than_linear() {
    let n = 1024;
    let y = |i: usize| (core::f64::consts::TAU * (i % n) as f64 / n as f64).sin() as f32;
    let (mut lin, mut cub) = (0.0f32, 0.0f32);
    for i in 0..n {
        for k in 1..8 {
            let f = k as f32 / 8.0;
            let exact = (core::f64::consts::TAU * (i as f64 + f as f64) / n as f64).sin() as f32;
            lin = lin.max((y(i) + (y(i + 1) - y(i)) * f - exact).abs());
            cub = cub.max((hermite(y(i + n - 1), y(i), y(i + 1), y(i + 2), f) - exact).abs());
        }
    }
    assert!(cub * 10.0 < lin, "3 次 {cub} / 直線 {lin}");
}

fn waves_asset(waves: Vec<[i8; 32]>, lofi: bool) -> WavetableAsset {
    WavetableAsset {
        slot: 0,
        source: WavetableSource::Waves {
            name: "t".into(),
            waves,
            lofi,
        },
        norm: true,
        span: Default::default(),
    }
}

/// 32 点の波形：前半が 100、後半が -100 の矩形と、のこぎり。
fn square_and_saw() -> Vec<[i8; 32]> {
    let sq = core::array::from_fn(|i| if i < 16 { 100 } else { -100 });
    let saw = core::array::from_fn(|i| (i as i32 * 8 - 124) as i8);
    vec![sq, saw]
}

/// 既定の組み直しは `@wave`（`%wt=8`）と同じ形：15 次までの倍音で、最大値 0.9。
#[test]
fn smooth_frames_match_the_wave_memory_reconstruction() {
    let waves = square_and_saw();
    let t = ImportedTable::build(&waves_asset(waves.clone(), false)).unwrap();
    assert_eq!(t.frames(), 2);
    for (f, w) in waves.iter().enumerate() {
        let mut uw = UserWave::new();
        uw.set(w);
        let err = t
            .points(0, f)
            .iter()
            .enumerate()
            .map(|(i, &v)| (v - uw.read(0, i as f32 / SIZE as f32)).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 2e-3, "列 {f} の差 {err}");
    }
}

/// `lofi` は 32 段の階段の形：段の中ほどの値は、その段の値（最大値 0.9 にそろえた）に近い。
/// 既定の組み直しより高い倍音を持つ。
#[test]
fn lofi_frames_keep_the_staircase() {
    let waves = square_and_saw();
    let lofi = ImportedTable::build(&waves_asset(waves.clone(), true)).unwrap();
    let smooth = ImportedTable::build(&waves_asset(waves.clone(), false)).unwrap();
    let saw = &waves[1];
    let d = lofi.points(0, 1);
    let peak = saw.iter().map(|&v| (v as f32).abs()).fold(0.0f32, f32::max);
    // 直流を除いた階段（のこぎりの平均は 0 ではない）
    let mean = saw.iter().map(|&v| v as f32).sum::<f32>() / 32.0;
    let k = d.iter().map(|v| v.abs()).fold(0.0f32, f32::max) / (peak - mean).abs().max(peak + mean);
    for (n, &v) in saw.iter().enumerate() {
        let mid = d[n * LOFI_STEP + LOFI_STEP / 2];
        let want = (v as f32 - mean) * k;
        assert!((mid - want).abs() < 0.06, "段 {n}: {mid} / {want}");
    }
    // 高い倍音の量（隣の点との差の 2 乗の和。倍音ごとに次数の 2 乗の重みがかかる）は lofi の方が大きい
    let rough = |t: &ImportedTable| -> f32 {
        let p = t.points(0, 1);
        (0..SIZE).map(|i| (p[(i + 1) % SIZE] - p[i]).powi(2)).sum()
    };
    assert!(
        rough(&lofi) > rough(&smooth) * 4.0,
        "{} {}",
        rough(&lofi),
        rough(&smooth)
    );
}

/// 同じ波形の並びでも、組み直し方が違えば別の表として覚える。
#[test]
fn cache_distinguishes_lofi() {
    let a = cached(&waves_asset(square_and_saw(), false)).unwrap();
    let b = cached(&waves_asset(square_and_saw(), true)).unwrap();
    let a2 = cached(&waves_asset(square_and_saw(), false)).unwrap();
    assert!(!Arc::ptr_eq(&a, &b));
    assert!(Arc::ptr_eq(&a, &a2));
}

fn morph_asset(pcm: &[f32], morph: u8, norm: bool) -> WavetableAsset {
    let mut a = asset(wav(pcm, None), Some(256));
    if let WavetableSource::Wav { morph: m, .. } = &mut a.source {
        *m = morph;
    }
    a.norm = norm;
    a
}

/// 1 周期 256 点の波形を `f` で作る。
fn cycle(f: impl Fn(f32) -> f32) -> Vec<f32> {
    (0..256)
        .map(|i| f(core::f32::consts::TAU * i as f32 / 256.0))
        .collect()
}

fn peak(t: &ImportedTable, f: usize) -> f32 {
    t.points(0, f).iter().fold(0.0f32, |a, &b| a.max(b.abs()))
}

/// 位相が逆の 2 列の真ん中：波形をそのまま混ぜると消えるが、モーフでは振幅が残る。
/// 両端の列は元の列のまま。
#[test]
fn morph_keeps_level_between_opposite_phases() {
    let mut pcm = cycle(|x| 0.8 * x.sin() + 0.3 * (3.0 * x).sin());
    pcm.extend(cycle(|x| -0.8 * x.sin() - 0.3 * (3.0 * x).sin()));
    let plain = ImportedTable::build(&morph_asset(&pcm, 1, false)).unwrap();
    let t = ImportedTable::build(&morph_asset(&pcm, 4, false)).unwrap();
    assert_eq!((plain.frames(), t.frames()), (2, 5));
    // 両端は元の列と同じ形（表全体の倍率は中間の列で変わるので、列ごとにそろえて比べる）
    let plain_n = ImportedTable::build(&morph_asset(&pcm, 1, true)).unwrap();
    let t_n = ImportedTable::build(&morph_asset(&pcm, 4, true)).unwrap();
    for (f, g) in [(0, 0), (1, 4)] {
        let err = plain_n
            .points(0, f)
            .iter()
            .zip(t_n.points(0, g))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(err < 1e-4, "列 {f}: {err}");
    }
    // 真ん中（2）も、途中（1・3）も、両端と同じくらいの大きさ
    let ends = peak(&t, 0);
    for f in 1..4 {
        assert!(
            peak(&t, f) > ends * 0.95,
            "列 {f}: {} / {ends}",
            peak(&t, f)
        );
    }
    // 直線で混ぜた真ん中は消える（比べるための確認）
    let lin: f32 = plain
        .points(0, 0)
        .iter()
        .zip(plain.points(0, 1))
        .map(|(a, b)| ((a + b) * 0.5).abs())
        .fold(0.0f32, f32::max);
    assert!(lin < ends * 0.01);
}

/// 倍音の振幅は両端の間を直線で動く（位相の違う基音と、新しく現れる 2 倍音）。
#[test]
fn morph_moves_harmonic_amplitudes_linearly() {
    let mut pcm = cycle(|x| 0.8 * x.sin());
    pcm.extend(cycle(|x| 0.4 * (x + 2.0).sin() + 0.6 * (2.0 * x).sin()));
    let t = ImportedTable::build(&morph_asset(&pcm, 2, false)).unwrap();
    assert_eq!(t.frames(), 3);
    let amp = |f: usize, h: usize| {
        let c = harmonics(&t.points(0, f))[h];
        (c.re * c.re + c.im * c.im).sqrt()
    };
    // 真ん中は基音 (0.8 + 0.4) / 2 = 0.6、2 倍音 0.3（表全体の倍率は同じなので比で見る）
    assert!(
        (amp(1, 1) / amp(0, 1) - 0.75).abs() < 0.01,
        "{}",
        amp(1, 1) / amp(0, 1)
    );
    assert!(
        (amp(1, 2) / amp(0, 1) - 0.375).abs() < 0.01,
        "{}",
        amp(1, 2) / amp(0, 1)
    );
}

/// 中間の列は、直線で混ぜるとやせる組の間にだけ作る。位相のそろった組・倍音の重ならない組には
/// 作らない。`wt_pos` は元の列の上で動き、元の列の位置ではその列の値を読む。
#[test]
fn morph_frames_only_where_needed() {
    let same = |x: f32| 0.6 * x.sin() + 0.3 * (2.0 * x).sin();
    let mut pcm = cycle(same); // 0
    pcm.extend(cycle(|x| 0.3 * x.sin() + 0.6 * (2.0 * x).sin())); // 1：位相はそろっている
    pcm.extend(cycle(|x| 0.8 * (3.0 * x).sin())); // 2：倍音が重ならない
    pcm.extend(cycle(|x| -0.8 * (3.0 * x).sin())); // 3：2 と位相が逆（ここだけ要る）
    let t = ImportedTable::build(&morph_asset(&pcm, 4, true)).unwrap();
    assert_eq!(t.frames(), 4 + 3);
    assert_eq!(t.starts, [0, 1, 2, 6]);
    for (s, &start) in t.starts.iter().enumerate() {
        let want = t.points(0, start as usize);
        let pos = s as f32 / 3.0;
        for i in [0usize, 100, 700, 1500] {
            let got = t.read(t.locate(pos), (0, 0.0), i as f32 / SIZE as f32);
            assert!(
                (got - want[i]).abs() < 1e-4,
                "列 {s} 点 {i}: {got} / {}",
                want[i]
            );
        }
    }
    // 2 と 3 の組の真ん中は、作った中間の列の真ん中（列 4）
    let mid = t.read(t.locate(2.5 / 3.0), (0, 0.0), 200.0 / SIZE as f32);
    let want = t.points(0, 4)[200];
    assert!((mid - want).abs() < 1e-3, "{mid} / {want}");
}

/// 16 ビットで持っても、値の誤差は元の WAV（16 ビット）の誤差と同じくらい（最大値 0.9 に対して
/// 0.0002 未満）。
#[test]
fn sixteen_bit_storage_is_accurate() {
    let f = |x: f32| 0.7 * x.sin() + 0.2 * (5.0 * x).sin();
    let t = ImportedTable::build(&morph_asset(&cycle(f), 1, true)).unwrap();
    let grid: Vec<f32> = (0..SIZE)
        .map(|i| f(core::f32::consts::TAU * i as f32 / SIZE as f32))
        .collect();
    let peak = grid.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let err = t
        .points(0, 0)
        .iter()
        .zip(&grid)
        .map(|(got, v)| (got - v * 0.9 / peak).abs())
        .fold(0.0f32, f32::max);
    assert!(err < 2e-4, "{err}");
    assert_eq!(t.bytes(), t.data.len() * 2 + 4);
}

/// `morph` を変えると別の表として覚え、メモリの見積もりも列の数に合わせて増える。
#[test]
fn morph_is_part_of_the_cache_key_and_the_size() {
    let mut pcm = cycle(|x| x.sin() * 0.5);
    pcm.extend(cycle(|x| (2.0 * x).sin() * 0.5));
    pcm.extend(cycle(|x| (3.0 * x).sin() * 0.5));
    // 2 列目と 3 列目は位相が逆（ここにだけ中間の列ができる）
    pcm.extend(cycle(|x| -(3.0 * x).sin() * 0.5));
    let one = cached(&morph_asset(&pcm, 1, true)).unwrap();
    let eight = cached(&morph_asset(&pcm, 8, true)).unwrap();
    assert!(!Arc::ptr_eq(&one, &eight));
    assert_eq!((one.frames(), eight.frames()), (4, 4 + 7));
    // 見積もりは上限（全部の組に作ったとき）、作らないときは実際と同じ
    assert!(check(&morph_asset(&pcm, 8, true)).unwrap() > eight.bytes());
    assert_eq!(check(&morph_asset(&pcm, 1, true)).unwrap(), one.bytes());
}

/// 合成した録音（44.1kHz）：基音が `f0` から `f1` へ指数で動き、倍音の強さは 1・0.5・0.25、
/// 位相はばらばら。
fn glide(f0: f32, f1: f32, secs: f32) -> Vec<f32> {
    let rate = 44_100.0;
    let n = (secs * rate) as usize;
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let f = f0 * (f1 / f0).powf(t);
            ph += f / rate;
            let x = core::f32::consts::TAU * ph;
            0.5 * ((x + 0.3).sin() + 0.5 * (2.0 * x + 2.1).sin() + 0.25 * (3.0 * x + 4.0).sin())
        })
        .collect()
}

fn amp(c: C) -> f32 {
    (c.re * c.re + c.im * c.im).sqrt()
}

/// YIN の周期は 0.1 点より細かく合う（220Hz・44.1kHz の周期は 200.45 点）。
#[test]
fn yin_finds_the_period() {
    let pcm = glide(220.0, 220.0, 0.5);
    let tau_min = (44_100.0f32 / 2000.0) as usize;
    let p = yin_for_test(&pcm, pcm.len() / 2, tau_min, 1103).unwrap();
    assert!((p - 44_100.0 / 220.0).abs() < 0.1, "{p}");
}

/// 取り出した列は、倍音の強さの比を保ち、基音の位相が 0 にそろう。
#[test]
fn extracted_frames_keep_harmonics_and_align_phase() {
    let pcm = glide(200.0, 300.0, 1.0);
    let frames = extract_for_test(&pcm, 44_100, 8).unwrap();
    assert_eq!(frames.len(), 8 * SIZE);
    for f in 0..8 {
        let h = harmonics(&frames[f * SIZE..(f + 1) * SIZE]);
        let (a1, a2, a3) = (amp(h[1]), amp(h[2]), amp(h[3]));
        assert!((a2 / a1 - 0.5).abs() < 0.03, "列 {f}: {}", a2 / a1);
        assert!((a3 / a1 - 0.25).abs() < 0.03, "列 {f}: {}", a3 / a1);
        assert!(
            m::atan2(h[1].im, h[1].re).abs() < 0.02,
            "列 {f} の基音の位相"
        );
        // 4 次より上はほとんどない
        let rest: f32 = h[4..40].iter().map(|&c| amp(c)).sum();
        assert!(rest < a1 * 0.05, "列 {f}: {rest}");
    }
    // 位相がそろっているので、隣の列とそのまま混ぜても音がやせない
    for f in 0..7 {
        let (a, b) = (
            &frames[f * SIZE..(f + 1) * SIZE],
            &frames[(f + 1) * SIZE..(f + 2) * SIZE],
        );
        let rms = |x: &mut dyn Iterator<Item = f32>| {
            let v: Vec<f32> = x.collect();
            (v.iter().map(|s| s * s).sum::<f32>() / v.len() as f32).sqrt()
        };
        let ends = rms(&mut a.iter().copied()).min(rms(&mut b.iter().copied()));
        let mid = rms(&mut a.iter().zip(b).map(|(x, y)| (x + y) * 0.5));
        assert!(mid > ends * 0.98, "列 {f}〜{}: {mid} / {ends}", f + 1);
    }
}

/// 無音・ノイズだけの録音からは取り出せない。途中が無音なら、前後から埋める。
#[test]
fn extract_needs_a_pitch_somewhere() {
    assert_eq!(
        extract_for_test(&vec![0.0; 44_100], 44_100, 4).unwrap_err(),
        ImportError::NoPitch
    );
    let mut seed = 1u32;
    let noise: Vec<f32> = (0..44_100)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        })
        .collect();
    assert_eq!(
        extract_for_test(&noise, 44_100, 4).unwrap_err(),
        ImportError::NoPitch
    );
    // 前半と後半に音、真ん中は無音
    let mut pcm = glide(220.0, 220.0, 0.4);
    pcm.extend(vec![0.0; 17_640]);
    pcm.extend(glide(220.0, 220.0, 0.4));
    let frames = extract_for_test(&pcm, 44_100, 5).unwrap();
    for f in 0..5 {
        let h = harmonics(&frames[f * SIZE..(f + 1) * SIZE]);
        assert!(f == 2 || amp(h[1]) > 0.1, "列 {f}");
    }
}

/// 3 点の中央値で、1 か所だけのオクターブの取り違えを消す。
#[test]
fn smoothing_removes_a_single_octave_slip() {
    assert_eq!(
        smooth_for_test(&[200.0, 201.0, 100.0, 202.0, 203.0]),
        [200.0, 200.0, 201.0, 202.0, 203.0]
    );
}
