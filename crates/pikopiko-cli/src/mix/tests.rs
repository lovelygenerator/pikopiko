//! 仕上がりの測定が、直す必要のある曲で気づきを出し、直した曲では出さないこと。

use super::*;

const RATE: u32 = 44_100;

fn compile(src: &str) -> Song {
    pikopiko::compile(src).unwrap()
}

/// 振幅 `amp`・高さ `hz` のサイン波を `secs` 秒。
fn sine(hz: f32, amp: f32, secs: f32) -> impl Iterator<Item = f32> {
    let step = f64::from(hz) / f64::from(RATE);
    (0..(secs * RATE as f32) as usize)
        .map(move |i| amp * ((i as f64 * step).fract() as f32 * std::f32::consts::TAU).sin())
}

fn stereo(mono: impl Iterator<Item = f32>) -> Vec<[f32; 2]> {
    mono.map(|x| [x, x]).collect()
}

fn hint_kinds(mix: &MixReport) -> Vec<(HintKind, Option<&str>)> {
    let kind = |h: &'_ Hint| h.kind;
    mix.hints
        .iter()
        .map(|h| (kind(h), h.target.as_deref()))
        .collect()
}

#[test]
fn same_velocities_and_repeated_bars_are_counted_per_track() {
    let song = compile("A v10 [c4 d4 e4 f4]16\nB v8 [c4 v9 d4 v8 e4 v10 f4]15 g1\nC r1");
    let t = playing::analyze(&song);
    // 休みだけのトラックは数えない
    assert_eq!(t.len(), 2);
    assert_eq!(
        (t[0].notes, t[0].velocities, t[0].repeated_bars),
        (64, 1, 16)
    );
    // 1 周目の頭だけ `v8`、2 周目からは `v10` なので、同じ小節は 14 個
    assert_eq!(
        (t[1].notes, t[1].velocities, t[1].repeated_bars),
        (61, 3, 14)
    );
}

#[test]
fn bars_with_a_rest_between_do_not_count_as_repeated() {
    let song = compile("A [c1 r1]4");
    assert_eq!(playing::analyze(&song)[0].repeated_bars, 1);
}

#[test]
fn true_peak_sees_the_peak_between_samples() {
    // 4 サンプルで 1 周する波を 45 度ずらすと、どのサンプルも山の 0.707 倍になる
    let shifted: Vec<[f32; 2]> = (0..4_000)
        .map(|i| {
            let x = (std::f32::consts::TAU * (i as f32 / 4.0 + 0.125)).sin();
            [x, x]
        })
        .collect();
    let sample_peak = shifted.iter().fold(0.0f32, |m, f| m.max(f[0].abs()));
    assert!(20.0 * sample_peak.log10() < -2.9);
    let db = true_peak::true_peak_db(&shifted);
    assert!(db.abs() < 0.3, "{db}");
    assert_eq!(true_peak::true_peak_db(&[[0.0; 2]; 100]), -120.0);
}

#[test]
fn side_compares_left_right_difference_with_the_sum() {
    let mono = stereo(sine(440.0, 0.5, 0.1));
    assert_eq!(side_db(&mono), None);
    // 右を半分の大きさにすると、和 1.5・差 0.5 で約 -9.5dB
    let half: Vec<[f32; 2]> = mono.iter().map(|f| [f[0], f[0] * 0.5]).collect();
    assert!((side_db(&half).unwrap() + 9.54).abs() < 0.05);
}

#[test]
fn a_thin_tone_that_never_stops_is_found_under_louder_notes() {
    // 0.5 秒ごとに高さの変わる大きい音の後ろで、1866Hz が 40dB 小さく鳴り続ける
    let notes = (0..40).flat_map(|i| sine([523.0, 587.0, 659.0, 784.0][i % 4], 0.5, 0.5));
    let with_ring: Vec<[f32; 2]> = stereo(notes.zip(sine(1866.0, 0.005, 20.0)).map(|(a, b)| a + b));
    let lufs = crate::finish::integrated_loudness(&with_ring, RATE);
    let found = lingering::find(&with_ring, RATE, lufs);
    let ring = found.first().expect("見つかる");
    assert!((ring.hz - 1866.0).abs() < 4.0, "{found:?}");
    assert!(ring.secs > 18.0, "{found:?}");
}

#[test]
fn a_ring_only_in_the_sides_is_found() {
    let notes: Vec<f32> = (0..40)
        .flat_map(|i| sine([523.0, 587.0, 659.0, 784.0][i % 4], 0.5, 0.5))
        .collect();
    let out: Vec<[f32; 2]> = notes
        .iter()
        .zip(sine(3732.0, 0.005, 20.0))
        .map(|(n, r)| [n + r, n - r])
        .collect();
    let lufs = crate::finish::integrated_loudness(&out, RATE);
    let found = lingering::find(&out, RATE, lufs);
    assert!((found[0].hz - 3732.0).abs() < 4.0, "{found:?}");
}

#[test]
fn notes_that_come_and_go_are_not_a_lingering_tone() {
    let notes = (0..40).flat_map(|i| sine([1046.0, 1174.0, 1318.0, 1568.0][i % 4], 0.3, 0.5));
    let out = stereo(notes);
    let lufs = crate::finish::integrated_loudness(&out, RATE);
    for t in lingering::find(&out, RATE, lufs) {
        assert!(t.secs < 1.5, "{t:?}");
    }
}

#[test]
fn flat_song_gets_hints_and_a_shaped_one_does_not() {
    let analyze_src = |src: &str| {
        let song = compile(src);
        let settings = crate::finish::RenderSettings::default().with_rate(8_000);
        let samples = crate::finish::render(&song, &settings, None);
        let report = pikopiko::report::song::analyze(&song, &samples, 8_000);
        analyze(&song, &samples, 8_000, &report)
    };
    let flat = analyze_src("A t240 v10 @mark a [c4 d4 e4 f4]4 @mark b [c4 d4 e4 f4]4 @mark c [c4 d4 e4 f4]4 @mark d [c4 d4 e4 f4]4");
    let kinds = hint_kinds(&flat);
    assert!(kinds.contains(&(HintKind::FlatSections, None)), "{kinds:?}");
    assert!(
        kinds.contains(&(HintKind::FlatVelocity, Some("A"))),
        "{kinds:?}"
    );
    assert!(
        kinds.contains(&(HintKind::RepeatedBars, Some("A"))),
        "{kinds:?}"
    );

    let shaped = analyze_src("A t240 @mark a [v6 c4 v5 d4 v7 e4 v5 f4]4 @mark b [v10 c4 v8 e4 v11 g4 v8 e4]4 @mark c [v7 c4 v5 d4 v6 e4 v5 f4]4 @mark d [v13 c4 v10 e4 v14 g4 v10 e4]4");
    let kinds = hint_kinds(&shaped);
    assert!(
        !kinds.iter().any(|(k, _)| matches!(
            k,
            HintKind::FlatSections | HintKind::FlatVelocity | HintKind::RepeatedBars
        )),
        "{kinds:?}"
    );
}

#[test]
fn json_puts_the_mix_beside_the_sections() {
    let song = compile("A c1");
    let samples = stereo(sine(440.0, 0.5, 1.0));
    let report = pikopiko::report::song::analyze(&song, &samples, RATE);
    let mix = analyze(&song, &samples, RATE, &report);
    let json = report_json(&report, &mix).unwrap();
    assert!(json["sections"].is_array());
    let keys: Vec<&String> = json["mix"].as_object().unwrap().keys().collect();
    let mut keys: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "contrast_db",
            "hints",
            "lingering",
            "lufs",
            "playing",
            "side_db",
            "true_peak_db"
        ]
    );
    // モノラルは広がりを測れない
    assert!(json["mix"]["side_db"].is_null());
}
