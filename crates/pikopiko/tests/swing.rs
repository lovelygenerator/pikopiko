//! スウィング（`#swing 8 62`・`@swing 8 62` / `@swing off`）。
//!
//! 展開のあとで、拍の裏の音の始まりだけを後ろへずらす。組の頭と終わり（拍）は動かないので、曲の長さ・
//! テンポ・小節の位置は変わらない。

use pikopiko::{compile, EventKind, Song, WHOLE_TICKS};

/// 全音符 = `WHOLE_TICKS`。8 分音符 1 つ。
const E8: u64 = WHOLE_TICKS as u64 / 8;

fn codes(src: &str) -> Vec<&'static str> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

fn note_ons(song: &Song, track: u8) -> Vec<u64> {
    song.events
        .iter()
        .filter(|e| e.track == track && matches!(e.kind, EventKind::NoteOn { .. }))
        .map(|e| e.tick)
        .collect()
}

fn note_offs(song: &Song, track: u8) -> Vec<u64> {
    song.events
        .iter()
        .filter(|e| e.track == track && matches!(e.kind, EventKind::NoteOff))
        .map(|e| e.tick)
        .collect()
}

#[test]
fn offbeat_eighths_move_later() {
    let song = compile("#swing 8 62\nA l8 cccc").unwrap();
    let pair = E8 * 2;
    let first = pair * 62 / 100;
    // 表拍はそのまま、裏拍は組の 62% の位置へ
    assert_eq!(
        note_ons(&song, 0),
        [0, first, pair, pair + first],
        "裏拍だけが後ろへ動く"
    );
}

#[test]
fn fifty_percent_changes_nothing() {
    let plain = compile("A l8 cdefgabc").unwrap();
    let swung = compile("#swing 8 50\nA l8 cdefgabc").unwrap();
    assert_eq!(note_ons(&plain, 0), note_ons(&swung, 0));
    assert_eq!(note_offs(&plain, 0), note_offs(&swung, 0));
    assert_eq!(plain.length_ticks, swung.length_ticks);
}

#[test]
fn bar_lines_and_length_do_not_move() {
    let plain = compile("A l8 cdefgabc cdefgabc").unwrap();
    let swung = compile("#swing 8 66\nA l8 cdefgabc cdefgabc").unwrap();
    assert_eq!(plain.length_ticks, swung.length_ticks);
    // 4 分音符の頭（表拍）の音は同じ位置
    let p = note_ons(&plain, 0);
    let s = note_ons(&swung, 0);
    for i in (0..p.len()).step_by(2) {
        assert_eq!(p[i], s[i]);
    }
    for i in (1..p.len()).step_by(2) {
        assert!(s[i] > p[i]);
    }
}

#[test]
fn sixteenths_use_their_own_grid() {
    let song = compile("#swing 16 60\nA l16 cccc").unwrap();
    let e16 = E8 / 2;
    let pair = e16 * 2;
    assert_eq!(
        note_ons(&song, 0),
        [0, pair * 60 / 100, pair, pair + pair * 60 / 100]
    );
    // 8 分音符の裏拍は 16 分の組の頭なので動かない
    let eighths = compile("#swing 16 60\nA l8 cccc").unwrap();
    assert_eq!(note_ons(&eighths, 0), [0, E8, E8 * 2, E8 * 3]);
}

#[test]
fn note_off_follows_the_same_warp() {
    // 8 分の裏の音は、始まりも終わり（次の表拍）も組の中で写される。終わりは表拍なので動かない
    let song = compile("#swing 8 66\nA l8 c c").unwrap();
    assert_eq!(note_offs(&song, 0).last().copied(), Some(E8 * 2));
    let ons = note_ons(&song, 0);
    let offs = note_offs(&song, 0);
    for (on, off) in ons.iter().zip(offs.iter()) {
        assert!(off > on, "音の終わりが始まりより前に来ない");
    }
}

#[test]
fn track_command_overrides_the_song() {
    let song = compile("#swing 8 66\nA l8 cc\nB @swing off l8 cc\nC @swing 8 58 l8 cc").unwrap();
    let pair = E8 * 2;
    assert_eq!(note_ons(&song, 0), [0, pair * 66 / 100]);
    assert_eq!(
        note_ons(&song, 1),
        [0, E8],
        "off でこのトラックだけまっすぐ"
    );
    assert_eq!(note_ons(&song, 2), [0, pair * 58 / 100]);
}

#[test]
fn swing_can_change_midway() {
    let song = compile("A l8 cc @swing 8 66 cc").unwrap();
    let pair = E8 * 2;
    assert_eq!(
        note_ons(&song, 0),
        [0, E8, pair, pair + pair * 66 / 100],
        "切り替え前はまっすぐ、切り替え後は跳ねる"
    );
}

#[test]
fn tempo_is_not_moved() {
    let song = compile("#swing 8 66\nA t120 l8 cc t140 cc").unwrap();
    let tempos: Vec<u64> = song
        .events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Tempo(_)))
        .map(|e| e.tick)
        .collect();
    assert_eq!(tempos, [0, E8 * 2]);
}

#[test]
fn loop_point_on_a_beat_stays() {
    let song = compile("#swing 8 66\nA l8 cc * cc").unwrap();
    assert_eq!(song.loop_tick, Some(E8 * 2));
}

#[test]
fn bad_values_are_errors() {
    assert_eq!(codes("#swing 8 62\nA c"), Vec::<&str>::new());
    assert_eq!(codes("#swing 4 62\nA c"), ["E0228"]);
    assert_eq!(codes("#swing 8 49\nA c"), ["E0228"]);
    assert_eq!(codes("#swing 8 76\nA c"), ["E0228"]);
    assert_eq!(codes("#swing 8\nA c"), ["E0228"]);
    assert_eq!(codes("#swing\nA c"), ["E0228"]);
    assert_eq!(codes("#swing 8 62\n#swing 8 60\nA c"), ["E0218"]);
    assert_eq!(codes("A @swing 8 90 c"), ["E0228"]);
    assert_eq!(codes("A @swing c"), ["E0228"]);
    assert_eq!(codes("A c\n#swing 8 62"), ["E0217"]);
}

#[test]
fn works_in_binary() {
    // バイナリにも同じ時刻で入る（展開のあとで時刻を写すだけ）
    let song = compile("#swing 8 62\nA l8 cc").unwrap();
    assert_eq!(note_ons(&song, 0), [0, E8 * 2 * 62 / 100]);
    assert!(pikopiko::export::binary::encode(&song).is_ok());
}
