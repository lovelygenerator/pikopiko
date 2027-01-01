//! `fm4` の単体テスト（音源の本体が 1,000 行を超えたので分けた）。

use super::*;

fn render(s: &mut Fm4Synth, n: usize) -> ([f32; 2], f32) {
    let mut peak = 0.0f32;
    let mut last = [0.0; 2];
    for _ in 0..n {
        last = s.next(u32::MAX);
        peak = peak.max(last[0].abs());
    }
    (last, peak)
}

/// 音域は、F ナンバーとブロックで表せる高さ（`f64` で求めた境目）と一致する。
#[test]
fn key_range_matches_the_float_bounds() {
    for clock in [DEFAULT_CLOCK_HZ, 4_000_000, 8_000_000, 3_579_545] {
        let s = Fm4Synth::new(Fm4Config::new().with_clock_hz(clock), 48_000, 1);
        let fits = |key: u8| {
            let two_inc = crate::key_to_hz(key) * (1u64 << 21) as f64 * 144.0 / f64::from(clock);
            (1.0..=(2047u64 << 7) as f64).contains(&two_inc)
        };
        let lo = (0..=127u8).find(|&k| fits(k)).unwrap();
        let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap();
        assert_eq!(s.key_range(0), (lo, hi), "クロック {clock}");
    }
}

#[test]
fn fnum_block_follows_the_octave() {
    let s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    let (f1, b1) = s.fnum_block(440.0);
    let (f2, b2) = s.fnum_block(880.0);
    // 1 オクターブ上はブロックが 1 つ上がり、F ナンバーはほぼ同じ
    assert_eq!(b2, b1 + 1);
    assert!(f1.abs_diff(f2) <= 1, "{f1} {f2}");
    assert!((1024..2048).contains(&f1));
}

#[test]
fn every_builtin_tone_sounds_and_releases() {
    for tone in 0..TONES as u8 {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_tone(0, tone);
        s.note_on(0, 60, 15);
        let (_, peak) = render(&mut s, 24_000);
        assert!(peak > 0.05, "@{tone} の大きさ {peak}");
        assert!(peak <= CHANNEL_GAIN + 1e-6);
        s.note_off(0);
        let (_, _) = render(&mut s, 48_000 * 4);
        let (_, tail) = render(&mut s, 4_800);
        assert!(tail < 1e-3, "@{tone} が離した後も鳴る {tail}");
        assert_eq!(s.tail_frames(), 0);
    }
}

#[test]
fn volume_scales_only_carriers() {
    let mut loud = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    let mut soft = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    loud.note_on(0, 69, 15);
    soft.note_on(0, 69, 11);
    let (_, a) = render(&mut loud, 4_800);
    let (_, b) = render(&mut soft, 4_800);
    // 4 段 = 12dB（約 1/4）
    let ratio = b / a;
    assert!((0.2..0.3).contains(&ratio), "{ratio}");
    let mut mute = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    mute.note_on(0, 69, 0);
    assert_eq!(render(&mut mute, 480).1, 0.0);
}

#[test]
fn sine_tone_has_the_right_pitch() {
    // @0（サイン波）を 1 秒鳴らし、ゼロを上へ横切る回数で周波数を測る
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.note_on(0, 69, 15);
    let mut prev = 0.0f32;
    let mut crossings = 0;
    for _ in 0..48_000 {
        let x = s.next(1)[0];
        if prev <= 0.0 && x > 0.0 {
            crossings += 1;
        }
        prev = x;
    }
    assert!((438..=442).contains(&crossings), "{crossings}");
}

#[test]
fn patch_bytes_round_trip() {
    for p in patch::BUILTIN {
        assert_eq!(Patch::from_bytes(&p.to_bytes()), Some(p));
    }
    assert_eq!(Patch::from_bytes(&[0; 41]), None);
    // 範囲の外は収める
    let p = Patch::from_bytes(&[255; crate::PATCH_LEN]).unwrap();
    assert_eq!((p.alg, p.fb, p.ops[0].ar, p.ops[0].tl), (7, 7, 31, 127));
    // バイト列で入れた音色は、構造体で入れたものと同じ音
    let mut a = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    let mut b = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    a.load_patch(0, &patch::BUILTIN[4]);
    b.set_patch(0, &patch::BUILTIN[4].to_bytes());
    a.note_on(0, 60, 15);
    b.note_on(0, 60, 15);
    for _ in 0..4800 {
        assert_eq!(a.next(1), b.next(1));
    }
}

#[test]
fn pan_moves_the_channel() {
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.set_param(0, param::PAN, 0);
    s.note_on(0, 69, 15);
    let mut r = 0.0f32;
    for _ in 0..2_000 {
        r = r.max(s.next(1)[1].abs());
    }
    assert_eq!(r, 0.0);
}

/// 10ms ごとの最大の大きさを並べる。
fn peaks(s: &mut Fm4Synth, windows: usize) -> ([f32; 64], usize) {
    let mut out = [0.0f32; 64];
    let n = windows.min(64);
    for p in out.iter_mut().take(n) {
        for _ in 0..480 {
            *p = p.max(s.next(1)[0].abs());
        }
    }
    (out, n)
}

#[test]
fn lfo_off_or_depth_zero_changes_nothing() {
    let run = |lfo: u32, ams: u32, pms: u32| {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        let mut p = patch::BUILTIN[1];
        for o in &mut p.ops {
            o.am = 1;
        }
        s.load_patch(0, &p);
        s.set_param(0, param::LFO, lfo);
        s.set_param(0, param::AMS, ams);
        s.set_param(0, param::PMS, pms);
        s.note_on(0, 64, 15);
        (0..9_600).map(|_| s.next(1)).collect::<std::vec::Vec<_>>()
    };
    let plain = run(0, 0, 0);
    // LFO が止まっていれば深さを選んでも揺れない、深さが 0 なら LFO が動いても揺れない
    assert_eq!(run(0, 3, 7), plain);
    assert_eq!(run(8, 0, 0), plain);
    assert_ne!(run(8, 3, 0), plain);
    assert_ne!(run(8, 0, 7), plain);
}

#[test]
fn ams_wobbles_only_am_operators() {
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    let mut p = patch::BUILTIN[0];
    for o in &mut p.ops {
        o.am = 1;
    }
    s.load_patch(0, &p);
    s.set_param(0, param::LFO, 6); // 約 9.6Hz：10ms の窓で山と谷を拾える
    s.set_param(0, param::AMS, 3);
    s.note_on(0, 69, 15);
    let _ = render(&mut s, 4_800);
    let (w, n) = peaks(&mut s, 40);
    let (lo, hi) = w[..n]
        .iter()
        .fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
    // 11.8dB（約 3.9 倍）の揺れ：大きい窓と小さい窓が 3 倍より離れる
    assert!(hi / lo > 3.0, "{hi} {lo}");
    // AM が 0 の音色は揺れない
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.set_param(0, param::LFO, 6);
    s.set_param(0, param::AMS, 3);
    s.note_on(0, 69, 15);
    let _ = render(&mut s, 4_800);
    let (w, n) = peaks(&mut s, 40);
    let (lo, hi) = w[..n]
        .iter()
        .fold((f32::MAX, 0.0f32), |(a, b), &x| (a.min(x), b.max(x)));
    assert!(hi / lo < 1.05, "{hi} {lo}");
}

#[test]
fn pms_wobbles_the_pitch() {
    // ゆっくりの LFO（約 4Hz）と深い揺れ（80 セント）：1/8 秒ごとのゼロ交差の数が上下する
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.set_param(0, param::LFO, 1);
    s.set_param(0, param::PMS, 7);
    s.note_on(0, 81, 15); // 880Hz
    let mut counts = [0u32; 16];
    let mut prev = 0.0f32;
    for c in &mut counts {
        for _ in 0..6_000 {
            let x = s.next(1)[0];
            if prev <= 0.0 && x > 0.0 {
                *c += 1;
            }
            prev = x;
        }
    }
    let lo = *counts.iter().min().unwrap();
    let hi = *counts.iter().max().unwrap();
    // 80 セント ≒ ±4.7%：110 回の前後で 6 回以上の差
    assert!(hi - lo >= 6, "{counts:?}");
    assert!(
        (100..=120).contains(&lo) && (100..=120).contains(&hi),
        "{counts:?}"
    );
}

#[test]
fn bits_coarsen_the_output() {
    // チャンネルの値（±8191）に戻し、落とした下の桁が 0 か（9 ビットなら 32 の倍数）を数える
    let off_grid = |bits: u32| {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::BITS, bits);
        s.note_on(0, 69, 15);
        (0..4_800)
            .map(|_| {
                let x = s.next(1)[0] / CHANNEL_GAIN * (OUT_MAX + 1) as f32;
                (x + 0.5 * x.signum()) as i32
            })
            .filter(|v| v % 32 != 0)
            .count()
    };
    assert_eq!(off_grid(9), 0);
    assert!(off_grid(14) > 1_000);
    // 範囲の外は収める
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.set_param(0, param::BITS, 3);
    assert_eq!(s.param(0, param::BITS), Some(9));
    s.reset();
    assert_eq!(s.param(0, param::BITS), Some(14));
}

/// 続けて弾いた音（前の音のリリースの途中）で、波形が飛ばない（プチノイズにならない）。
#[test]
fn retrigger_does_not_click() {
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.note_on(0, 45, 15);
    let mut prev = [0.0f32; 2];
    let mut max_body = 0.0f32;
    for _ in 0..4_800 {
        let x = s.next(1);
        max_body = max_body.max((x[0] - prev[0]).abs());
        prev = x;
    }
    // 同じ高さ・別の高さで弾き直す（離してすぐ）
    let mut max_edge = 0.0f32;
    for key in [45, 52] {
        s.note_off(0);
        s.note_on(0, key, 15);
        for _ in 0..480 {
            let x = s.next(1);
            max_edge = max_edge.max((x[0] - prev[0]).abs());
            prev = x;
        }
    }
    assert!(max_edge < max_body * 2.0, "{max_edge} {max_body}");
    // 止まった状態から弾いた音は、毎回同じ（位相を 0 から）
    let first = |s: &mut Fm4Synth| (0..480).map(|_| s.next(1)).collect::<std::vec::Vec<_>>();
    let mut a = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    a.note_on(0, 60, 15);
    let one = first(&mut a);
    a.note_off(0);
    for _ in 0..48_000 * 2 {
        a.next(1);
    }
    a.note_on(0, 60, 15);
    assert_eq!(first(&mut a), one);
}

/// SSG-EG を試す音色：サイン波（オペレーター 4 だけ）で、速いディケイが境目を越えて下がり続ける。
fn ssg_patch() -> Patch {
    let mut p = patch::BUILTIN[0];
    p.ops[3] = patch::op(31, 20, 0, 15, 15, 0, 0, 1, 0, 0);
    p
}

/// 10ms ごとの最大の大きさ（`ssg` の形で、0.5 秒）。
fn ssg_peaks(ssg: u32) -> [f32; 64] {
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.load_patch(0, &ssg_patch());
    s.set_param(0, param::SSG1 + 3, ssg);
    s.note_on(0, 69, 15);
    peaks(&mut s, 50).0
}

#[test]
fn ssg_off_and_center_detune_change_nothing() {
    let run = |ssg: u32, sd: u32| {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.load_patch(0, &patch::BUILTIN[1]);
        for op in 0..4 {
            s.set_param(0, param::SSG1 + op, ssg);
            s.set_param(0, param::SD1 + op, sd);
        }
        s.note_on(0, 64, 15);
        (0..9_600).map(|_| s.next(1)).collect::<std::vec::Vec<_>>()
    };
    let plain = {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.load_patch(0, &patch::BUILTIN[1]);
        s.note_on(0, 64, 15);
        (0..9_600).map(|_| s.next(1)).collect::<std::vec::Vec<_>>()
    };
    // 0〜7 は効かせない、2400 は 0 セント
    assert_eq!(run(7, param::SD_CENTER), plain);
    assert_ne!(run(8, param::SD_CENTER), plain);
    assert_ne!(run(0, param::SD_CENTER + 5), plain);
}

#[test]
fn ssg_repeat_keeps_the_note_going() {
    // SSG-EG なしは下がりきって消える。くり返し（8）・往復（10）は下がっては戻るので、後半も鳴る
    let plain = ssg_peaks(0);
    assert!(plain[45] < 1e-3, "{plain:?}");
    for ssg in [8, 10, 12, 14] {
        let w = ssg_peaks(ssg);
        let late = &w[25..50];
        let hi = late.iter().fold(0.0f32, |a, &b| a.max(b));
        let lo = late.iter().fold(f32::MAX, |a, &b| a.min(b));
        assert!(hi > 0.1, "{ssg}: {w:?}");
        // 大きさが揺れる（一定ではない）
        assert!(hi > lo * 2.0, "{ssg}: {w:?}");
    }
}

#[test]
fn ssg_hold_stops_low_or_high() {
    // 保持の形：小さいまま止まる（9・15）と、大きいまま止まる（11・13）
    for (ssg, loud) in [(9, false), (15, false), (11, true), (13, true)] {
        let w = ssg_peaks(ssg);
        let tail = w[40..50].iter().fold(0.0f32, |a, &b| a.max(b));
        if loud {
            assert!(tail > 0.3, "{ssg}: {w:?}");
        } else {
            assert!(tail < 1e-3, "{ssg}: {w:?}");
        }
    }
    // 大きいまま止めた音も、離せばリリースで消える
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.load_patch(0, &ssg_patch());
    s.set_param(0, param::SSG1 + 3, 11);
    s.note_on(0, 69, 15);
    let _ = render(&mut s, 24_000);
    s.note_off(0);
    let _ = render(&mut s, 48_000 * 2);
    assert!(render(&mut s, 4_800).1 < 1e-3);
}

#[test]
fn operator_detune_moves_only_that_operator() {
    // @0 はオペレーター 4 だけが鳴る：4 を 1 オクターブ上げると 880Hz、1 を上げても変わらない
    let crossings = |op: u8, sd: u32| {
        let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
        s.set_param(0, param::SD1 + op, sd);
        assert_eq!(s.param(0, param::SD1 + op), Some(sd));
        s.note_on(0, 69, 15);
        let mut prev = 0.0f32;
        let mut n = 0;
        for _ in 0..48_000 {
            let x = s.next(1)[0];
            if prev <= 0.0 && x > 0.0 {
                n += 1;
            }
            prev = x;
        }
        n
    };
    assert!((876..=884).contains(&crossings(3, 3600)));
    assert!((218..=222).contains(&crossings(3, 1200)));
    assert!((438..=442).contains(&crossings(0, 3600)));
    // 範囲の外は収める
    let mut s = Fm4Synth::new(Fm4Config::default(), 48_000, 1);
    s.set_param(0, param::SD1, 9_999);
    assert_eq!(s.param(0, param::SD1), Some(4800));
    s.set_param(0, param::SSG1, 99);
    assert_eq!(s.param(0, param::SSG1), Some(15));
}
