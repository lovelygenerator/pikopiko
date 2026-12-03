//! ソフトウェアの音量エンベロープ（`~名前`）。

use std::sync::Arc;

use pikopiko::{compile, compile_with_diagnostics, describe, render_to_vec, Command, Player};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

const SR: u32 = 6_000; // 1フレーム（1/60 秒）= 100 サンプル

fn codes(src: &str) -> Vec<&'static str> {
    let (_, d) = compile_with_diagnostics(src);
    d.iter().map(|d| d.code).collect()
}

/// 100 サンプル（1フレーム）ごとの、左チャンネルの絶対値の最大。
fn levels(src: &str) -> Vec<f32> {
    let out = render_to_vec(&compile(src).unwrap(), SR);
    out.chunks(100)
        .map(|c| c.iter().fold(0.0f32, |m, f| m.max(f[0].abs())))
        .collect()
}

#[test]
fn flat_envelope_is_the_same_as_none() {
    let a = render_to_vec(&compile("A l8 v10 c d e r f4").unwrap(), 22_050);
    let b = render_to_vec(
        &compile("@env flat = 15\nA @env flat l8 v10 c d e r f4").unwrap(),
        22_050,
    );
    assert_eq!(a, b);
}

#[test]
fn values_follow_frames_and_scale_with_v() {
    // 50% の矩形波は振幅がそのまま見える。t30 の 4分音符 = 2 秒
    let lv = levels("@env d = 15 10 5:2 0\nA t30 v15 @env d c4");
    let unit = lv[0];
    assert!(unit > 0.2);
    let ratio = |i: usize| (lv[i] / unit * 15.0).round() as u32;
    assert_eq!(
        [ratio(0), ratio(1), ratio(2), ratio(3), ratio(4)],
        [15, 10, 5, 5, 0]
    );
    // v12 なら 12 × 10 ÷ 15 = 8
    let lv12 = levels("@env d = 15 10 5:2 0\nA t30 v12 @env d c4");
    assert_eq!((lv12[1] / unit * 15.0).round() as u32, 8);
}

#[test]
fn release_rings_after_note_off_and_is_cut_by_next_note() {
    // q4：4分音符（t30 で 2 秒 = 120 フレーム）の前半で離す。フレームの境目を見るので、
    // 1 サンプル遅らせる帯域制限はやめる（`%alias=1`）
    let lv = levels("@env r = 15 / 9:3 3:3\nA t30 q4 %alias=1 @env r c4 r4");
    let unit = lv[0];
    // 離した直後（60 フレーム目）から 9 が3フレーム、3 が3フレーム、その後は無音
    let r = |i: usize| (lv[i] / unit * 15.0).round() as u32;
    assert_eq!(r(59), 15);
    assert_eq!(
        [r(60), r(62), r(63), r(65), r(66), r(70)],
        [9, 9, 3, 3, 0, 0]
    );
    // 余韻がないエンベロープなら、離した瞬間に止まる
    let lv = levels("@env n = 15 9\nA t30 q4 %alias=1 @env n c4 r4");
    assert_eq!((lv[60] / unit * 15.0).round() as u32, 0);
}

#[test]
fn tie_does_not_restart_the_envelope() {
    let tied = levels("@env d = 15 12 9 6 3\nA t30 @env d c4&e4");
    let unit = tied[0];
    // つないだ e は頭から始め直さないので、最後の値（3）のまま
    assert_eq!((tied[125] / unit * 15.0).round() as u32, 3);
    let apart = levels("@env d = 15 12 9 6 3\nA t30 @env d c4 e4");
    assert_eq!((apart[120] / unit * 15.0).round() as u32, 15);
}

#[test]
fn envelope_is_chosen_per_track_and_from_the_next_note() {
    let song = compile("@env a = 15 0\n@env b = 8\nA @env a c d @env b e\nB c @env b d").unwrap();
    let info = describe(&song);
    assert_eq!(info.tracks[0].envelopes, ["a", "b"]);
    assert_eq!(info.tracks[1].envelopes, ["b"]);
    // 使ったものだけが、最初に使った順に入る
    assert_eq!(song.envelopes.len(), 2);
    assert_eq!(song.envelopes[0].name, "a");
}

#[test]
fn seek_and_loop_restore_the_selected_envelope() {
    let src = "@env q = 15 0\nA t120 @env q c4 * c4 c4";
    let song = Arc::new(compile(src).unwrap());
    // ループで戻った後も @env q が効いている（2フレーム目以降は無音）
    let mut p = Player::new(song.clone(), SR);
    p.handle(Command::SetLooping(true));
    let mut buf = vec![[0.0f32; 2]; SR as usize * 3];
    p.render(&mut buf);
    let after_loop = &buf[SR as usize * 3 / 2 + 300..SR as usize * 2 - 100];
    assert!(after_loop.iter().all(|f| f[0] == 0.0));
    // シークでも同じ
    let mut p = Player::new(song, SR);
    p.handle(Command::Seek(480 * S));
    let mut buf = vec![[0.0f32; 2]; 1000];
    p.render(&mut buf);
    assert!(buf[..100].iter().any(|f| f[0] != 0.0));
    assert!(buf[300..].iter().all(|f| f[0] == 0.0));
}

#[test]
fn ay_uses_the_envelope_too() {
    let plain = render_to_vec(&compile("#synth ay\nA v15 c4").unwrap(), SR);
    let env = render_to_vec(
        &compile("#synth ay\n@env z = 15 0\nA v15 @env z c4").unwrap(),
        SR,
    );
    assert_eq!(plain[..100], env[..100]);
    // 2フレーム目から無音になる（DC 除去の尾を除く）
    assert!(plain[300..].iter().any(|f| f[0].abs() > 0.05));
    assert!(env[300..].iter().all(|f| f[0].abs() < 0.05));
}

#[test]
fn diagnostics() {
    assert_eq!(codes("@env = 15\nA c"), ["E0220"]);
    assert_eq!(codes("A @env"), ["E0220"]);
    assert_eq!(codes("@env a 15 9\nA c"), ["E0221"]);
    assert_eq!(codes("@env a =\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 15 x\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 15 *9\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = * * 15\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 15 *\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 15 / 9 * 3\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = / 9\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 15 /\nA @env a c"), ["E0221"]);
    assert_eq!(codes("@env a = 16\nA @env a c"), ["E0301"]);
    assert_eq!(codes("@env a = 15:0\nA @env a c"), ["E0301"]);
    assert_eq!(codes("@env a = 15:256\nA @env a c"), ["E0301"]);
    assert_eq!(codes("A @env nothing c"), ["E0407"]);
    assert_eq!(codes("@env a = 15\n@env a = 9\nA @env a c"), ["E0408"]);
    assert_eq!(codes("@env a = 15\nA c"), ["W0104"]);
    // `&` の間には書けない
    assert_eq!(codes("@env a = 15\nA c4 & @env a e4"), ["E0210"]);
    // マクロの中でも使える
    assert!(codes("@env a = 15 9\n$m = @env a c d\nA $m").is_empty());
    // 修正候補
    let (_, d) = compile_with_diagnostics("@env pluck = 15 9\nA @env pluk c");
    let e = d.iter().find(|d| d.code == "E0407").unwrap();
    assert_eq!(e.suggestion.as_deref(), Some("@env pluck"));
    let (_, d) = compile_with_diagnostics("@env a = 15 *9\nA @env a c");
    assert_eq!(d[0].suggestion.as_deref(), Some("* 9"));
}

#[test]
fn long_steps_are_split() {
    let song = compile("@env l = 15:40 * 3:17 / 1\nA @env l c").unwrap();
    let e = &song.envelopes[0];
    // 40 = 16 + 16 + 8、17 = 16 + 1
    assert_eq!(e.steps.len(), 3 + 2 + 1);
    assert_eq!(e.loop_at, Some(3));
    assert_eq!(e.release_at, Some(5));
}

// ---- `@env` 記法：`~名前` と同じ `Song` になる（ソース位置は除く） ----

fn no_spans(src: &str) -> pikopiko::Song {
    let mut song = compile(src).unwrap();
    for e in &mut song.events {
        e.span = pikopiko::Span::new(0, 0, 0);
    }
    song
}

#[test]
fn old_tilde_syntax_is_an_error_with_a_suggestion() {
    let (song, d) = compile_with_diagnostics("~pad = 4 8 * 12\nA ~pad c4");
    assert!(song.is_none());
    let old: Vec<_> = d.iter().filter(|d| d.code == "E0222").collect();
    assert_eq!(old.len(), 2);
    assert_eq!(old[0].suggestion.as_deref(), Some("@env pad = 4 8 * 12"));
    assert_eq!(old[1].suggestion.as_deref(), Some("@env pad"));
    // 書き換えた形は通る
    assert!(codes("@env pad = 4 8 * 12\nA @env pad c4").is_empty());
}

#[test]
fn at_number_is_still_a_tone() {
    let song = no_spans("@env e = 15\nA @env e @1 c4 @2 d4");
    let tones: Vec<_> = song
        .events
        .iter()
        .filter_map(|e| match e.kind {
            pikopiko::EventKind::Tone(t) => Some(t),
            _ => None,
        })
        .collect();
    assert_eq!(tones, [1, 2]);
}

#[test]
fn at_env_errors_reuse_envelope_codes() {
    assert_eq!(codes("A @env"), vec!["E0220"]);
    assert_eq!(codes("@env p\nA c4"), vec!["E0221"]);
    assert_eq!(codes("@env p = 16\nA @env p c4"), vec!["E0301"]);
    assert_eq!(codes("A @env nope c4"), vec!["E0407"]);
    assert_eq!(codes("@env p = 1\n@env p = 2\nA @env p c4"), vec!["E0408"]);
    assert_eq!(codes("@env p = 1\nA c4"), vec!["W0104"]);
}

#[test]
fn unknown_at_command_is_an_error() {
    assert_eq!(codes("A @foo c4"), vec!["E0101"]);
    assert_eq!(codes("@foo bar = 1\nA c4"), vec!["E0101"]);
}
