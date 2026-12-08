//! `va` のグラニュラーの録音素材（`%gr_src`）と、和音の音ごとの粒（`%gr_voices`）。
#![cfg(feature = "va")]

use pikopiko::synth::va::{DrumSample, VaSynth};

const SR: u32 = 48_000;

/// 1 周期が 100 サンプル（480Hz）のサイン波を 1 秒。
fn sine() -> Vec<f32> {
    (0..SR as usize)
        .map(|i| 0.8 * (i as f32 * std::f32::consts::TAU / 100.0).sin())
        .collect()
}

fn sample(root: Option<u8>) -> DrumSample {
    let s = DrumSample::from_mono(&sine(), SR).unwrap();
    match root {
        Some(k) => s.with_root_key(k),
        None => s,
    }
}

fn render(src: &str, slot: Option<DrumSample>) -> Vec<f32> {
    let (song, diags) = pikopiko::synth::compile(src);
    // 録音は API で渡すので、`#sample` がない警告（W0115）は想定どおり
    let diags: Vec<_> = diags.iter().filter(|d| d.code != "W0115").collect();
    assert!(diags.is_empty(), "{diags:?}");
    let song = song.unwrap();
    let mut synth = VaSynth::new(song.primary_synth(), SR, song.tracks.len());
    if let Some(s) = slot {
        synth.set_sample(0, Some(s)).unwrap();
    }
    pikopiko::render_to_vec_with(&song, SR, Box::new(synth))
        .iter()
        .map(|f| f[0])
        .collect()
}

fn crossings(pcm: &[f32], from: f32, to: f32) -> usize {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    pcm[a..b]
        .windows(2)
        .filter(|w| w[0] <= 0.0 && w[1] > 0.0)
        .count()
}

fn rms(pcm: &[f32], from: f32, to: f32) -> f32 {
    let a = (from * SR as f32) as usize;
    let b = ((to * SR as f32) as usize).min(pcm.len());
    (pcm[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
}

/// 粒の音だけを聞くため、元の音を出さない（`%grain=100`）低い音のトラック。
fn song(extra: &str, notes: &str) -> String {
    format!(
        "#synth va\nA t120 @3 %grain=100 %gr_size=40 %gr_density=200 %gr_pos=20 {extra} {notes}"
    )
}

#[test]
fn grains_come_from_the_recording_not_the_track() {
    let out = render(&song("%gr_src=1", "o2 l1 c"), Some(sample(None)));
    assert!(rms(&out, 0.3, 1.5) > 0.05);
    // 480Hz の録音から読むので、トラックの音（約 65Hz）ではなく 480Hz に近い
    let n = crossings(&out, 0.3, 1.3) as f32;
    assert!((n - 480.0).abs() < 60.0, "{n}");
}

#[test]
fn an_empty_slot_plays_no_grains() {
    let out = render(&song("%gr_src=1", "o2 l1 c"), None);
    assert!(rms(&out, 0.3, 1.5) < 1e-4);
}

#[test]
fn track_mode_follows_the_root_pitch_of_the_recording() {
    let root = render(
        &song("%gr_src=1 %gr_track=1", "o4 l1 c"),
        Some(sample(Some(60))),
    );
    let up = render(
        &song("%gr_src=1 %gr_track=1", "o5 l1 c"),
        Some(sample(Some(60))),
    );
    let (a, b) = (
        crossings(&root, 0.3, 1.3) as f32,
        crossings(&up, 0.3, 1.3) as f32,
    );
    assert!(a > 100.0, "{a}");
    assert!((b / a - 2.0).abs() < 0.35, "{a} {b}");
}

#[test]
fn it_is_deterministic_and_finite() {
    let a = render(
        &song("%gr_src=1 %gr_jitter=30 %gr_spread=50", "o3 l1 c"),
        Some(sample(None)),
    );
    let b = render(
        &song("%gr_src=1 %gr_jitter=30 %gr_spread=50", "o3 l1 c"),
        Some(sample(None)),
    );
    assert!(a == b);
    assert!(a.iter().all(|x| x.is_finite()));
}

#[test]
fn voices_pick_chord_notes() {
    let notes = "o3 l1 'c e g'";
    let first = render(
        &song("%gr_track=1 %gr_src=1", notes),
        Some(sample(Some(60))),
    );
    let voices = render(
        &song("%gr_track=1 %gr_src=1 %gr_voices=1", notes),
        Some(sample(Some(60))),
    );
    assert!(first != voices);
    assert!(voices.iter().all(|x| x.is_finite()));
    // 録っている音から読むときも、有限で決まった音になる
    let rec = song("%gr_voices=1 %gr_track=1 %gr_strum=1", notes);
    let a = render(&rec, None);
    let b = render(&rec, None);
    assert!(a == b && a.iter().all(|x| x.is_finite()));
}

#[test]
fn defaults_leave_the_grain_unchanged() {
    let base = song("", "o3 l1 c");
    let explicit = song("%gr_src=0 %gr_voices=0", "o3 l1 c");
    assert!(render(&base, None) == render(&explicit, None));
}

/// 空のスロットを `%gr_src` で選ぶと W0115（スロットごとに最初の 1 か所）。登録してあれば出ない。
#[test]
fn empty_sample_slot_is_warned_once_per_slot() {
    let codes = |src: &str| -> Vec<&'static str> {
        let (_, d) = pikopiko::synth::compile(src);
        d.iter().map(|d| d.code).collect()
    };
    // スロット 0 と 2 が空。0 は 2 回書いても 1 回だけ
    let two = codes("#synth va\nA %gr_src=1 c %gr_src=3 d %gr_src=1 e");
    assert_eq!(two, ["W0115", "W0115"]);
    // 0（トラックの音）は警告しない。`%gr_src` を書かなければ出ない
    assert!(codes("#synth va\nA %gr_src=0 c").is_empty());
    assert!(codes("#synth va\nA c").is_empty());
}
