//! 音色を測る `pikopiko::report::tone`。作った波形で数値の意味を確かめ、
//! 試聴フレーズ・目安・音量の提案がそろっていることを確かめる。

use pikopiko::report::tone::{self, band_hz, measure, Category, Metric, BANDS};

const SR: u32 = 48_000;

/// `secs` 秒のサイン波（左右に `l`・`r` 倍）。`env(t)` で大きさを変える。
fn sine(hz: f64, secs: f64, l: f32, r: f32, env: impl Fn(f64) -> f64) -> Vec<[f32; 2]> {
    let n = (secs * f64::from(SR)) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(SR);
            let x = ((std::f64::consts::TAU * hz * t).sin() * env(t)) as f32;
            [x * l, x * r]
        })
        .collect()
}

#[test]
fn sine_wave_numbers() {
    // 振幅 0.5 のサイン波（左右同じ）：力は 0.125 → -9.0dB、最大は -6.0dB、広がりなし
    let s = sine(1000.0, 1.0, 0.5, 0.5, |_| 1.0);
    let m = measure(&s, SR, s.len(), Some(1000.0));
    assert!((m.loud_db + 9.0).abs() < 0.2, "{}", m.loud_db);
    // 1kHz の正弦波は、左右同じなら最大値の dB とほぼ同じ LUFS になる（BS.1770 の基準）
    assert!((m.lufs + 6.0).abs() < 0.2, "{}", m.lufs);
    assert!((m.peak_db + 6.0).abs() < 0.1, "{}", m.peak_db);
    assert_eq!((m.mono_loss_db, m.width), (0.0, 0.0));
    assert_eq!((m.low, m.high), (0.0, 0.0));
    assert!((m.harm.unwrap() - 1.0).abs() < 0.1, "{:?}", m.harm);
    // 力のいちばん大きい帯域は 1kHz
    let top = (0..BANDS)
        .max_by(|a, b| m.bands[*a].total_cmp(&m.bands[*b]))
        .unwrap();
    assert!((band_hz(top) - 1000.0).abs() < 1.0);
    assert!((m.bands.iter().sum::<f32>() - 1.0).abs() < 0.01);
    // 基音を渡さなければ倍音の目安はない
    assert_eq!(measure(&s, SR, s.len(), None).harm, None);
}

#[test]
fn low_and_high_share() {
    let low = sine(80.0, 1.0, 0.5, 0.5, |_| 1.0);
    assert!(measure(&low, SR, low.len(), None).low > 0.9);
    let high = sine(9000.0, 1.0, 0.5, 0.5, |_| 1.0);
    assert!(measure(&high, SR, high.len(), None).high > 0.9);
}

#[test]
fn attack_sustain_and_tail() {
    // 0.3 秒かけて上がり、1 秒で離して 1 秒あたり 60dB で下がる
    let env = |t: f64| {
        if t < 0.3 {
            t / 0.3
        } else if t < 1.0 {
            1.0
        } else {
            10f64.powf(-3.0 * (t - 1.0))
        }
    };
    let s = sine(440.0, 2.5, 0.5, 0.5, env);
    let m = measure(&s, SR, SR as usize, Some(440.0));
    // 90% に届くのは約 0.27 秒
    assert!((250..=290).contains(&m.attack_ms), "{}", m.attack_ms);
    assert!(m.sustain > 0.95, "{}", m.sustain);
    // -40dB まで約 0.67 秒
    assert!((m.tail_s - 0.67).abs() < 0.05, "{}", m.tail_s);
}

#[test]
fn width_and_mono_loss() {
    // 左右が逆相：モノラルにすると消える
    let s = sine(440.0, 0.5, 0.5, -0.5, |_| 1.0);
    let m = measure(&s, SR, s.len(), None);
    assert!(m.mono_loss_db < -60.0, "{}", m.mono_loss_db);
    assert_eq!(m.width, 100.0);
    // 片側だけ：モノラルで -3dB、広がり 1
    let s = sine(440.0, 0.5, 0.5, 0.0, |_| 1.0);
    let m = measure(&s, SR, s.len(), None);
    assert!((m.mono_loss_db + 3.0).abs() < 0.1, "{}", m.mono_loss_db);
    assert!((m.width - 1.0).abs() < 0.01, "{}", m.width);
}

#[test]
fn silence_is_safe() {
    let m = measure(&[[0.0; 2]; 1000], SR, 500, Some(440.0));
    assert_eq!((m.loud_db, m.lufs), (-120.0, -120.0));
    assert_eq!(m.harm, None);
    assert!(measure(&[], SR, 0, None).bands.iter().all(|b| *b == 0.0));
}

#[test]
fn categories_have_names_phrases_and_rules() {
    for c in tone::ALL {
        assert_eq!(Category::from_name(c.name()), Some(c));
        let rules = c.rules();
        // どの種類にも音量の目安と、最大値 -1dB 以下の目安がある
        assert!(
            rules.iter().any(|r| r.metric == Metric::Lufs),
            "{}",
            c.name()
        );
        assert!(rules
            .iter()
            .any(|r| r.metric == Metric::PeakDb && r.max == Some(-1.0)));
        assert!(!c.phrase().is_empty());
    }
    assert_eq!(Category::from_name("piano"), None);
}

#[test]
fn audition_mml_accepts_a_macro_line() {
    let a = tone::audition_mml(Category::Lead, "basic", "@1");
    let b = tone::audition_mml(Category::Lead, "basic", "$my_lead = @1");
    assert_eq!(a, b);
    assert!(a.starts_with("#synth basic\n$tone = @1\nA t120 $tone "));
}

/// 複数の行なら、最後の行が音色で、その前の行（定義・読み込み）は `#synth` の後ろにそのまま置く。
#[test]
fn audition_mml_puts_definition_lines_before_the_tone() {
    let a = tone::audition_mml(
        Category::Pluck,
        "basic",
        "@env p = 15 12 9 6 3 0\n\n  $my = @1 @env p  ",
    );
    assert!(
        a.starts_with("#synth basic\n@env p = 15 12 9 6 3 0\n$tone = @1 @env p\nA t120 $tone "),
        "{a}"
    );
    let r = tone::audition(
        Category::Pluck,
        "basic",
        "@env p = 15 12 9 6 3 0\n@1 @env p",
        SR,
    )
    .unwrap();
    assert!(r.metrics.sustain < 0.2, "{:?}", r.metrics);
}

/// `%gain` のない音源（basic・AY）では、音量の直し方を返さず、音量・最大値・帯域の割合は外れに入れない
/// （音量は曲の `v` で決める）。
#[test]
fn synths_without_gain_get_no_loudness_advice() {
    for synth in ["basic", "ay"] {
        // v15 の素の矩形波のプラックは、音量の目安から外れ、伸びも目安から外れる
        let r = tone::audition(Category::Pluck, synth, "@1", SR).unwrap();
        assert_eq!((r.gain_db, r.gain_factor, r.gain), (None, None, None));
        assert!(
            r.deviations
                .iter()
                .all(|d| !tone::NOT_FOR_FIXED_LEVEL.contains(&d.metric)),
            "{synth}: {:?}",
            r.deviations
        );
        assert!(
            r.deviations.iter().any(|d| d.metric == Metric::Sustain),
            "{synth}: 形の外れは残す {:?}",
            r.deviations
        );
    }
}

#[test]
fn audition_reports_and_is_repeatable() {
    let a = tone::audition(Category::Lead, "basic", "@1", SR).unwrap();
    // 曲の長さ（最後の音を離すまで）は 3 秒
    assert_eq!(a.release, 3 * SR as usize);
    assert!(a.metrics.loud_db < 0.0 && a.metrics.harm.is_some());
    assert!(a
        .deviations
        .iter()
        .all(|d| { d.min.is_some_and(|lo| d.value < lo) || d.max.is_some_and(|hi| d.value > hi) }));
    let b = tone::audition(Category::Lead, "basic", "@1", SR).unwrap();
    assert_eq!(a, b);
    // 誤りのある音色は診断を返す
    assert!(tone::audition(Category::Lead, "basic", "@1 %nope=3", SR).is_err());
}

#[cfg(feature = "va")]
mod va {
    use super::*;

    /// どの種類の試聴フレーズも、`va` の音色で鳴って測れる（和音は同時発音のある音源で）。
    #[test]
    fn every_category_auditions_with_va() {
        for c in tone::ALL {
            let timbre = match c {
                Category::Kick => "@11",
                Category::Snare => "@8",
                Category::Hat | Category::Crash => "@10",
                Category::Tom => "@9",
                Category::Pad => "@1 %attack=40 %release=60",
                _ => "@1",
            };
            let r = tone::audition(c, "va", timbre, SR).unwrap_or_else(|d| panic!("{c:?}: {d:?}"));
            assert!(
                r.metrics.loud_db > -60.0,
                "{}: {}",
                c.name(),
                r.metrics.loud_db
            );
            assert_eq!(r.metrics.harm.is_some(), c.fundamental_hz().is_some());
        }
    }

    /// 提案の倍率を `%gain` に掛けると、目安の音量の真ん中に近づく（`va` の `%gain` は 100 で等倍）。
    #[test]
    fn gain_factor_brings_loudness_to_target() {
        let before = tone::audition(Category::Pad, "va", "@1 %attack=40 %release=60", SR).unwrap();
        let before_db = before.gain_db.unwrap();
        assert!(before_db.abs() > 1.0, "{before_db}");
        // 提案の値は、書いていない %gain（既定 100）に倍率を掛けたもの
        let gain = before.gain.unwrap();
        assert_eq!(
            gain,
            (100.0 * before.gain_factor.unwrap())
                .round()
                .clamp(0.0, 400.0) as u32
        );
        let after = tone::audition(
            Category::Pad,
            "va",
            &format!("@1 %attack=40 %release=60 %gain={gain}"),
            SR,
        )
        .unwrap();
        let after_db = after.gain_db.unwrap();
        assert!(
            after_db.abs() < before_db.abs() && after_db.abs() < 1.5,
            "{before_db} → {after_db}"
        );
        // 書いた %gain に倍率を掛ける：そろった音色の提案は今の値のまま近く
        let again = after.gain.unwrap();
        assert!(again.abs_diff(gain) <= gain / 10, "{gain} → {again}");
    }

    /// 層のある音色は、層ごとの `%gain` の提案も返す。トラックと層の `%gain` を提案の値に
    /// 書き換えると、音色全体が目安の真ん中に近づく（トラックの `%gain` は層 1 にだけ効くので、
    /// トラックだけを直しても届かない）。
    #[test]
    fn layered_tone_suggests_the_gain_of_each_layer() {
        let tone_lines = |g1: u32, g2: u32, g3: u32| {
            format!(
                "@layer warm = @3 %attack=40 %release=60 %gain={g2}\n\
                 @layer air = @4 %hpf=90 %attack=40 %release=60 %gain={g3}\n\
                 @1 %attack=40 %release=60 %gain={g1} @layer2 warm @layer3 air"
            )
        };
        let before = tone::audition(Category::Pad, "va", &tone_lines(30, 40, 20), SR).unwrap();
        assert!(before.gain_db.unwrap() > 3.0, "{:?}", before.gain_db);
        let layers: Vec<(u8, u32)> = before
            .layer_gains
            .iter()
            .map(|l| (l.layer, l.gain))
            .collect();
        let f = f64::from(before.gain_factor.unwrap());
        let expect = |g: u32| (f64::from(g) * f).round() as u32;
        assert_eq!(layers.len(), 2, "{layers:?}");
        assert_eq!(layers[0].0, 2);
        assert_eq!(layers[1].0, 3);
        assert!(layers[0].1.abs_diff(expect(40)) <= 1, "{layers:?}");
        assert!(layers[1].1.abs_diff(expect(20)) <= 1, "{layers:?}");
        let after = tone::audition(
            Category::Pad,
            "va",
            &tone_lines(before.gain.unwrap(), layers[0].1, layers[1].1),
            SR,
        )
        .unwrap();
        assert!(after.gain_db.unwrap().abs() < 1.0, "{:?}", after.gain_db);
        // 層のない音色では空
        let plain = tone::audition(Category::Pad, "va", "@1 %attack=40", SR).unwrap();
        assert!(plain.layer_gains.is_empty());
    }

    /// 提案の `%gain` は音源の範囲（0〜400）に収める。
    #[test]
    fn gain_suggestion_stops_at_the_range_of_gain() {
        // 小さすぎる音色は、上限（400）で止める
        let r = tone::audition(Category::Bass, "va", "@3 %gain=380 %cutoff=10", SR).unwrap();
        assert!(r.gain_factor.unwrap() > 1.1, "{r:?}");
        assert_eq!(r.gain, Some(400));
    }

    /// JSON の小数は f32 の最後の桁を出さない（`2.5999999046` ではなく `2.6`）。
    #[cfg(feature = "serde")]
    #[test]
    fn json_numbers_are_short() {
        let r =
            tone::audition(Category::Pluck, "va", "@12 %fm_ratio=350 %fm_index=40", SR).unwrap();
        let text = serde_json::to_string(&r).unwrap();
        assert!(!text.contains("99999") && !text.contains("00000"), "{text}");
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["metrics"]["loud_db"].as_f64().unwrap(),
            (f64::from(r.metrics.loud_db) * 10.0).round() / 10.0
        );
    }

    /// パッドとプラックの違いが数値に出る（立ち上がりと伸び）。
    #[test]
    fn pad_and_pluck_differ() {
        let pad = tone::audition(Category::Pad, "va", "@1 %attack=100 %release=80", SR).unwrap();
        let pluck = tone::audition(
            Category::Pluck,
            "va",
            "@2 %decay=15 %sustain=0 %release=10",
            SR,
        )
        .unwrap();
        assert!(pad.metrics.attack_ms > 200, "{}", pad.metrics.attack_ms);
        assert!(pluck.metrics.attack_ms <= 20, "{}", pluck.metrics.attack_ms);
        assert!(pluck.metrics.sustain < 0.2, "{}", pluck.metrics.sustain);
        assert!(pad.metrics.sustain > 0.4, "{}", pad.metrics.sustain);
    }
}

#[test]
fn distance_is_zero_for_the_same_tone_and_grows_with_changes() {
    let a = tone::audition(Category::Lead, "basic", "@1", SR)
        .unwrap()
        .metrics;
    assert_eq!(tone::distance(&a, &a), 0.0);
    let b = tone::audition(Category::Lead, "basic", "@0", SR)
        .unwrap()
        .metrics;
    let d = tone::distance(&a, &b);
    assert!(d > 0.0);
    assert_eq!(d, tone::distance(&b, &a), "向きによらない");
    let s = tone::similar(&a, [("same", &a), ("other", &b)]);
    assert_eq!(s[0].name, "same");
    assert!(s[0].too_close);
    assert_eq!(s[1].too_close, d < tone::TOO_CLOSE);
    // report は似すぎを埋めない（比べる相手を持つ使う側が埋める）
    let r = tone::audition(Category::Lead, "basic", "@1", SR).unwrap();
    assert!(r.similar.is_empty());
}

/// 聞こえる大きさ（`lufs`）は耳の感度で重みを付ける：同じ力（`loud_db`）でも、低い音は小さく、明るい音は大きい。
/// サンプルレートが違っても同じ値になる。
#[test]
fn lufs_follows_the_ear_not_the_waveform() {
    let lufs = |hz: f64| {
        let s = sine(hz, 1.0, 0.5, 0.5, |_| 1.0);
        measure(&s, SR, s.len(), None).lufs
    };
    let (low, mid, high) = (lufs(40.0), lufs(1000.0), lufs(4000.0));
    assert!(low < mid - 4.0, "{low} {mid}");
    assert!(high > mid + 2.0, "{high} {mid}");
}
