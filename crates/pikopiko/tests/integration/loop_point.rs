use std::sync::Arc;

use pikopiko::{
    compile, describe, render_to_vec, render_to_vec_looped, secs_to_ticks, ticks_to_secs, Command,
    Player,
};

/// 表記上の tick（全音符 = 1920）から内部の tick への倍率。
const S: u64 = pikopiko::NOTATION_SCALE as u64;

const SR: u32 = 8_000;

fn codes(src: &str) -> Vec<&'static str> {
    pikopiko::compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn loop_point_sets_loop_tick() {
    let s = compile("A c4 * d4 e4\nB r4 * c2").unwrap();
    assert_eq!(s.loop_tick, Some(480 * S));
    assert_eq!(compile("A c").unwrap().loop_tick, None);
    // トラックの片方だけでもよい
    assert_eq!(compile("A c * d\nB c d").unwrap().loop_tick, Some(480 * S));
}

#[test]
fn loop_point_errors() {
    assert_eq!(codes("A c * d * e"), ["E0405"]);
    assert_eq!(codes("A [c * d]2"), ["E0405"]);
    assert_eq!(codes("$m = * c\nA $m $m"), ["E0405"]);
    assert_eq!(codes("A c * d\nB c d * e"), ["E0406"]);
    assert_eq!(codes("A c d *"), ["W0103"]);
}

#[test]
fn shorter_tracks_warn_only_with_a_loop_point() {
    // ループ点があると、短いトラックを警告する（位置はそのトラックの最後の要素）
    let (_, d) = pikopiko::compile_with_diagnostics("A c4 * d4 e4\nB c4 * d4");
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["W0107"]);
    assert_eq!((d[0].span.line, d[0].span.col), (2, 8));
    assert!(d[0].message().contains("`r4`"), "{}", d[0].message());
    assert!(d[0].suggestion.is_none());
    // 足す休符は 2 の累乗の音長から、残りを 3 連符などで
    let (_, d) = pikopiko::compile_with_diagnostics("A c1 * c2 c8 c12\nB c1 *");
    assert!(d[0].message().contains("`r2^8^12`"), "{}", d[0].message());
    let (_, d) = pikopiko::compile_with_diagnostics("A c4 * c1 c1 c4\nB c4 *");
    assert!(d[0].message().contains("`r1^1^4`"), "{}", d[0].message());
    // そろっていれば、休符で埋めていれば、ループ点がなければ警告しない
    assert!(codes("A c4 * d4 e4\nB c4 * d2").is_empty());
    assert!(codes("A c4 * d4 e4\nB c4 * d4 r4").is_empty());
    assert!(codes("A c4 d4 e4\nB c4").is_empty());
    // 何も鳴らさないトラックは対象外
    assert!(codes("A c4 * d4\nB v10").is_empty());
}

#[test]
fn looping_returns_to_loop_point() {
    // イントロ c4（0.5秒）、ループ部 d4（0.5秒）
    let s = compile("A t120 c4 * d4").unwrap();
    let once = render_to_vec(&s, SR);
    assert_eq!(once.len(), SR as usize);
    let looped = render_to_vec_looped(&s, SR, 2);
    // イントロ + ループ部 × 3（最初の1回 + 戻った2回）
    assert_eq!(looped.len(), SR as usize * 2);
    // 戻った後の部分は、最初のループ部と同じ高さの音（波形は音源の位相で少し違ってよい）
    let mut p = Player::new(Arc::new(s), SR);
    p.handle(Command::SetLooping(true));
    let mut buf = vec![[0.0f32; 2]; SR as usize * 3];
    p.render(&mut buf);
    assert!(!p.is_finished());
    assert!(p.loops_done() >= 4);
    assert!(p.position() >= 480);
}

#[test]
fn loop_limit_stops_playback() {
    let s = compile("A t120 c4 * d4").unwrap();
    let mut p = Player::new(Arc::new(s), SR);
    p.handle(Command::SetLooping(true));
    p.handle(Command::SetLoopLimit(Some(1)));
    let mut buf = vec![[0.0f32; 2]; SR as usize * 2];
    p.render(&mut buf);
    assert!(p.is_finished());
    assert_eq!(p.loops_done(), 1);
    p.handle(Command::Play);
    assert_eq!(p.loops_done(), 0);
}

#[test]
fn describe_reports_loop_point() {
    let info = describe(&compile("A t60 c4 * d4").unwrap());
    assert_eq!(info.loop_tick, Some(480 * S));
    assert_eq!(info.loop_secs, Some(1.0));
}

#[test]
fn seconds_and_ticks_roundtrip() {
    let s = compile("A c4 t60 c4 c4").unwrap();
    // t120 の4分 = 0.5秒、そこから t60 で1拍1秒
    assert_eq!(secs_to_ticks(&s, 0.5), 480 * S);
    assert_eq!(secs_to_ticks(&s, 1.5), 960 * S);
    assert_eq!(secs_to_ticks(&s, 0.25), 240 * S);
    assert_eq!(secs_to_ticks(&s, 100.0), s.length_ticks);
    assert_eq!(secs_to_ticks(&s, -1.0), 0);
    assert!((ticks_to_secs(&s, 960 * S) - 1.5).abs() < 1e-9);
}
