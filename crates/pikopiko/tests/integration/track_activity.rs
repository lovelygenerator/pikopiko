//! `Player::track_activity`：トラックごとの発音の状態（音の高さ・音量・回数・ミュート）。

use std::sync::Arc;

use pikopiko::{compile, Command, Player, TrackActivity};

const SR: u32 = 8_000;

fn player(src: &str) -> Player {
    Player::new(Arc::new(compile(src).unwrap()), SR)
}

fn run(p: &mut Player, frames: usize) {
    let mut out = vec![[0.0f32; 2]; frames];
    p.render(&mut out);
}

#[test]
fn counts_notes_and_tracks_the_key() {
    let mut p = player("A o4 l4 cdef\nB o3 l4 gggg");
    assert_eq!(p.track_count(), 2);
    assert_eq!(p.track_activity(0), TrackActivity::default());
    run(&mut p, 200);
    let (a, b) = (p.track_activity(0), p.track_activity(1));
    assert!(a.sounding && b.sounding);
    assert_eq!(a.note_ons, 1);
    assert_eq!(a.key, 60, "o4 c");
    assert_eq!(b.key, 55, "o3 g");
    assert!(a.volume > 0);
    // 次の音で回数が増え、高さが変わる（4 分音符 = 0.5 秒）
    run(&mut p, SR as usize / 2);
    let a = p.track_activity(0);
    assert_eq!(a.note_ons, 2);
    assert_eq!(a.key, 62, "o4 d");
}

#[test]
fn muted_tracks_are_not_sounding_but_still_counted() {
    let mut p = player("A o4 l4 cdef\nB o3 l4 gggg");
    p.handle(Command::SetMute {
        track: 1,
        muted: true,
    });
    run(&mut p, 200);
    assert!(p.track_activity(0).sounding);
    let b = p.track_activity(1);
    assert!(!b.sounding);
    assert_eq!(b.volume, 0);
    // ソロにすると、ほかは鳴っていない扱い
    p.handle(Command::SetMute {
        track: 1,
        muted: false,
    });
    p.handle(Command::SetSolo(Some(1)));
    run(&mut p, 10);
    assert!(!p.track_activity(0).sounding);
    assert!(p.track_activity(1).sounding);
}

#[cfg(feature = "va")]
#[test]
fn chords_count_once_with_the_first_key() {
    let (song, diags) = pikopiko::synth::compile("#synth va\nA o4 l4 'ceg'1");
    assert!(diags.is_empty(), "{diags:?}");
    let mut p = pikopiko::synth::player(Arc::new(song.unwrap()), SR);
    run(&mut p, 200);
    let a = p.track_activity(0);
    assert_eq!(a.note_ons, 1);
    assert_eq!(a.key, 60);
    // 和音の厚みと構成音の音名（C・E・G）も読める
    assert_eq!(a.chord_len, 3);
    assert_eq!(a.chord_pcs, 1 << 0 | 1 << 4 | 1 << 7);
}

#[test]
fn out_of_range_track_is_silent() {
    let p = player("A c4");
    assert_eq!(p.track_activity(99), TrackActivity::default());
}

#[test]
fn single_notes_report_one_note_and_count_note_offs() {
    // 8 分音符を 2 つ、間に休符（音の長さを短くする q で、音を離す回数が増える）
    let mut p = player("A o4 l8 q4 cd");
    assert_eq!(p.track_activity(0).chord_len, 0, "鳴らす前は 0");
    run(&mut p, 100);
    let a = p.track_activity(0);
    assert_eq!(a.note_ons, 1);
    assert_eq!(a.chord_len, 1);
    assert_eq!(a.chord_pcs, 1 << 0, "c");
    // 1 つ目の音が終わるまで進める（8 分音符 = 0.25 秒）
    run(&mut p, SR as usize / 4);
    let a = p.track_activity(0);
    assert!(a.note_offs >= 1, "音を離した回数が増える: {a:?}");
    assert_eq!(a.chord_pcs, 1 << 2, "d");
}

#[test]
fn transposition_moves_the_pitch_classes() {
    let mut p = player("A o4 l4 c");
    p.handle(Command::SetTranspose(2));
    run(&mut p, 100);
    let a = p.track_activity(0);
    assert_eq!(a.key, 62);
    assert_eq!(a.chord_pcs, 1 << 2);
}
