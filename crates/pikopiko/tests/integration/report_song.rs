//! 曲全体の区間ごとの数値（`pikopiko::report::song`）。

use pikopiko::report::song::{analyze, section_starts, NoteKind};
use pikopiko::{compile, render_to_vec};

const SR: u32 = 8000;

#[test]
fn sections_follow_markers_and_measure_loudness() {
    // 前半は小さく、後半（@mark loud の後）は大きく鳴らす
    let song = compile("A @mark quiet v4 o4 l1 c c @mark loud v15 c c").unwrap();
    let starts = section_starts(&song);
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0].1, "quiet");
    assert_eq!(starts[1].1, "loud");
    let samples = render_to_vec(&song, SR);
    let r = analyze(&song, &samples, SR);
    assert_eq!(r.sections.len(), 2);
    assert!(r.sections[1].metrics.loud_db > r.sections[0].metrics.loud_db + 6.0);
    assert!(r.max_loud_jump_db >= 6.0);
    assert!(r
        .notes
        .iter()
        .any(|n| n.kind == NoteKind::LoudJump && n.section == 1));
}

#[test]
fn without_markers_every_eight_bars() {
    // 4/4 で 20 小節 → 8・8・4
    let song = compile(&format!("A v10 o4 l1 {}", "c ".repeat(20))).unwrap();
    let starts = section_starts(&song);
    assert_eq!(starts.len(), 3);
    assert_eq!(starts[1].1, "bar 9");
    let samples = render_to_vec(&song, SR);
    let r = analyze(&song, &samples, SR);
    assert_eq!(r.sections.len(), 3);
    assert_eq!(r.sections[2].start_bar, 17);
    assert!(r.sections.iter().all(|s| s.metrics.loud_db.is_finite()));
}

#[test]
fn deterministic() {
    let song = compile("A v12 o4 l4 c d e f").unwrap();
    let samples = render_to_vec(&song, SR);
    assert_eq!(analyze(&song, &samples, SR), analyze(&song, &samples, SR));
}

#[test]
fn track_level_measures_one_track_and_analyze_leaves_tracks_empty() {
    use pikopiko::report::song::track_level;
    let song = compile("A v15 o4 l1 c c\nB v5 o3 l1 e e").unwrap();
    assert!(analyze(&song, &render_to_vec(&song, SR), SR)
        .tracks
        .is_empty());
    // トラックだけを鳴らしたものは、そのトラックだけの曲を鳴らしたものと同じとみなす
    let only = |src: &str| render_to_vec(&compile(src).unwrap(), SR);
    let a = track_level("A", &only("A v15 o4 l1 c c"), SR);
    let b = track_level("B", &only("A v5 o3 l1 e e"), SR);
    assert_eq!(a.name, "A");
    assert!(a.rms_db > b.rms_db + 3.0, "{} {}", a.rms_db, b.rms_db);
    assert!(a.metrics.loud_db > b.metrics.loud_db);
    // 無音は下限に収まる
    assert_eq!(track_level("-", &[[0.0, 0.0]; 100], SR).rms_db, -120.0);
}
