//! 音色を測る道具の、時間の動き（`motion`・`flux`・`amp_mod`）・クリック（`click_db`）・
//! 折り返し（`alias_db`・`rate_diff`）。作った波形と、内蔵の音源で鳴らした試聴で意味を確かめる。

use pikopiko::report::tone::{self, measure, measure_at, AuditionOptions, Category};

const SR: u32 = 48_000;

/// `secs` 秒の波形。`f(t)` が左右同じ値を返す。
fn wave(secs: f64, f: impl Fn(f64) -> f64) -> Vec<[f32; 2]> {
    let n = (secs * f64::from(SR)) as usize;
    (0..n)
        .map(|i| {
            let x = f(i as f64 / f64::from(SR)) as f32;
            [x, x]
        })
        .collect()
}

fn sine(hz: f64, t: f64) -> f64 {
    (std::f64::consts::TAU * hz * t).sin()
}

#[test]
fn a_steady_sine_has_no_motion() {
    let s = wave(1.0, |t| 0.5 * sine(440.0, t));
    let m = measure(&s, SR, s.len(), Some(440.0));
    assert!(m.motion.unwrap() < 0.05, "{:?}", m.motion);
    assert!(m.flux.unwrap() < 0.05, "{:?}", m.flux);
    assert!(m.amp_mod.unwrap() < 0.05, "{:?}", m.amp_mod);
}

#[test]
fn a_sweep_moves_and_a_tremolo_wobbles() {
    // 1 秒で 200Hz から 3.2kHz まで上がって戻る音（位相を足していく）
    let n = SR as usize;
    let mut phase = 0.0f64;
    let sweep: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(SR);
            let oct = 4.0 * (1.0 - (2.0 * t - 1.0).abs());
            phase += std::f64::consts::TAU * 200.0 * 2f64.powf(oct) / f64::from(SR);
            let x = (0.5 * phase.sin()) as f32;
            [x, x]
        })
        .collect();
    let m = measure(&sweep, SR, sweep.len(), None);
    assert!(m.motion.unwrap() > 0.5, "{:?}", m.motion);
    assert!(m.flux.unwrap() > 0.1, "{:?}", m.flux);
    // 6Hz のトレモロ
    let trem = wave(1.0, |t| 0.5 * (0.6 + 0.4 * sine(6.0, t)) * sine(440.0, t));
    let m = measure(&trem, SR, trem.len(), None);
    assert!(m.amp_mod.unwrap() > 0.2, "{:?}", m.amp_mod);
}

#[test]
fn short_sounds_have_no_motion() {
    // 持続部が 150ms に満たない音は測らない
    let s = wave(0.1, |t| 0.5 * sine(440.0, t));
    let m = measure(&s, SR, s.len(), None);
    assert_eq!((m.motion, m.flux, m.amp_mod), (None, None, None));
    // 無音でも落ちない
    let m = measure(&[[0.0; 2]; 48_000], SR, 24_000, None);
    assert_eq!(m.click_db, None);
}

#[test]
fn a_step_at_the_edge_is_a_click() {
    // 0.5 秒ほどで音を離す。0 の交差から外れた位置（440Hz の 1/4 周期後）で急に切ると大きく、
    // 20ms かけて消すと小さい
    let edge = SR as usize / 2 + SR as usize / 1760;
    let full = wave(1.0, |t| 0.5 * sine(440.0, t));
    let hard: Vec<[f32; 2]> = full
        .iter()
        .enumerate()
        .map(|(i, f)| if i < edge { *f } else { [0.0; 2] })
        .collect();
    let end = edge as f64 / f64::from(SR);
    let soft = wave(1.0, |t| {
        0.5 * ((end - t) / 0.02).clamp(0.0, 1.0) * sine(440.0, t)
    });
    let h = measure_at(&hard, SR, edge, None, &[0, edge])
        .click_db
        .unwrap();
    let s = measure_at(&soft, SR, edge, None, &[0, edge])
        .click_db
        .unwrap();
    assert!(h > s + 6.0, "hard {h} soft {s}");
}

#[test]
fn audition_fills_the_new_numbers() {
    let r = tone::audition(Category::Lead, "basic", "@3", 44_100).unwrap();
    let m = &r.metrics;
    assert!(m.motion.is_some() && m.flux.is_some() && m.amp_mod.is_some());
    assert!(m.click_db.is_some());
    // 選ばなければ折り返しは測らない
    assert_eq!((m.alias_db, m.rate_diff), (None, None));
}

#[test]
fn alias_is_measured_only_when_asked() {
    let opts = AuditionOptions::default().with_alias(true);
    // 三角波（@3）は折り返しが小さく、矩形波（@1）を高い音で鳴らすと大きい
    let tri = tone::audition_with(Category::Lead, "basic", "@3", 44_100, opts).unwrap();
    let sq = tone::audition_with(Category::Bell, "basic", "@1", 44_100, opts).unwrap();
    let (a, b) = (tri.metrics.alias_db.unwrap(), sq.metrics.alias_db.unwrap());
    assert!(a < b, "triangle {a} square {b}");
    // 2kHz 未満はレートで変わらない
    assert!(
        tri.metrics.rate_diff.unwrap() < 0.1,
        "{:?}",
        tri.metrics.rate_diff
    );
    // 既存の項目は選ばないときと同じ
    let plain = tone::audition(Category::Lead, "basic", "@3", 44_100).unwrap();
    assert_eq!(plain.metrics.loud_db, tri.metrics.loud_db);
    assert_eq!(plain.metrics.bands, tri.metrics.bands);
}

#[cfg(feature = "va")]
#[test]
fn va_motion_follows_modulation() {
    let still = tone::audition(Category::Pad, "va", "@1 %cutoff=60", 44_100).unwrap();
    let moving = tone::audition(
        Category::Pad,
        "va",
        "@1 %cutoff=60 %lfo_rate=40 %lfo_depth=100 %lfo_dest=1",
        44_100,
    )
    .unwrap();
    let (a, b) = (
        still.metrics.motion.unwrap(),
        moving.metrics.motion.unwrap(),
    );
    assert!(b > a, "still {a} moving {b}");
}

#[cfg(feature = "serde")]
#[test]
fn new_keys_come_after_the_bands() {
    let r = tone::audition(Category::Lead, "basic", "@3", 44_100).unwrap();
    // 文字列にした順で確かめる（`Value` の中では名前の順に並び替わるため）
    let text = serde_json::to_string(&r.metrics).unwrap();
    let at = |k: &str| text.find(&format!("\"{k}\":")).unwrap_or(usize::MAX);
    let order = ["bands", "motion", "flux", "amp_mod", "click_db"];
    assert!(order.windows(2).all(|w| at(w[0]) < at(w[1])), "{text}");
    assert!(at("alias_db") == usize::MAX, "選ばなければ出さない");
}

#[test]
fn compare_with_itself_is_zero() {
    let r = tone::audition(Category::Lead, "basic", "@1", 44_100).unwrap();
    let c = tone::compare(&r.metrics, &r.metrics);
    assert_eq!(c.distance, 0.0);
    assert_eq!(c.gain_db, 0.0);
    assert!(c.bands_db.iter().all(|d| *d == 0.0));
    assert_eq!(c.bands_db.len(), tone::BANDS);
}

#[cfg(feature = "va")]
#[test]
fn compare_points_at_what_differs() {
    let measure = |t: &str| {
        tone::audition(Category::Lead, "va", t, 44_100)
            .unwrap()
            .metrics
    };
    let base = measure("@1 %cutoff=110");
    // フィルターを閉じると高域が足りない（負）
    let dark = tone::compare(&measure("@1 %cutoff=50"), &base);
    let high: f32 = dark.bands_db[24..].iter().sum();
    assert!(high < -10.0, "{:?}", dark.bands_db);
    assert!(dark.distance > 0.1, "{}", dark.distance);
    // 立ち上がりを延ばすと attack_ms の差が正で、上の方に来る
    let slow = tone::compare(&measure("@1 %cutoff=110 %attack=60"), &base);
    let a = slow.diffs.iter().find(|d| d.metric == "attack_ms").unwrap();
    assert!(a.diff > 0.0, "{a:?}");
    assert!(
        slow.diffs[..3].iter().any(|d| d.metric == "attack_ms"),
        "{:?}",
        slow.diffs
    );
    // 違いの大きい順
    assert!(slow.diffs.windows(2).all(|w| w[0].score >= w[1].score));
}

#[cfg(feature = "va")]
#[test]
fn compare_works_across_sample_rates() {
    // 44.1kHz と 48kHz で鳴らした同じ音色は近い
    let a = tone::audition(Category::Lead, "va", "@1 %cutoff=90", 44_100).unwrap();
    let b = tone::audition(Category::Lead, "va", "@1 %cutoff=90", 48_000).unwrap();
    let c = tone::compare(&a.metrics, &b.metrics);
    assert!(c.distance < 0.1, "{c:?}");
}

#[test]
fn an_audition_compared_with_its_own_wave_is_zero() {
    // 試聴の波形をそのまま参照にする（参照音は鳴り始めと離した位置だけでクリックを見るので、
    // compare_audition は試聴を同じ見方で測り直す）
    let r = tone::audition(Category::Lead, "basic", "@1", 44_100).unwrap();
    let reference = measure(
        &r.samples,
        r.sample_rate,
        r.release,
        Category::Lead.fundamental_hz(),
    );
    let c = tone::compare_audition(&r, &reference);
    assert_eq!(c.distance, 0.0, "{c:?}");
}
