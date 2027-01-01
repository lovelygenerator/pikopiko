//! `play`：出力デバイスを開く前に確かめる引数の誤り（実際に鳴らすことはテストしない）。

use super::*;

#[test]
fn play_validates_options_before_opening_the_device() {
    let o = run(&["play", "-", "--track", "Z"], "A c\nB d");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("トラック Z はない（A, B）"));
    let o = run(&["play", "-", "--from", "10"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("曲の長さ"));
    assert_eq!(
        run(&["play", "-", "--from", "1:99"], "A c").status.code(),
        Some(2)
    );
    assert_eq!(
        run(&["play", "-", "--loops", "0"], "A c").status.code(),
        Some(2)
    );
    assert_eq!(run(&["play", "-"], "A v99").status.code(), Some(1));
    let o = run(&["play", "-", "--buffer", "8"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--buffer は 16〜16384"));
}

#[test]
fn play_device_options() {
    // --list-devices は曲を読まない（FILE を省ける）。デバイスのない環境でも FILE を求めない
    let o = run(&["play", "--list-devices"], "");
    assert!(
        !String::from_utf8_lossy(&o.stderr).contains("<FILE>"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    // 曲を鳴らすときは FILE が要る
    assert_eq!(run(&["play"], "").status.code(), Some(2));
    // 鳴らすためのオプションとは一緒に使えない
    assert_eq!(
        run(&["play", "--list-devices", "--track", "A"], "")
            .status
            .code(),
        Some(2)
    );
    let o = run(&["play", "-", "--rate", "5"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("--rate"));
    let o = run(
        &["play", "-", "--device", "そんな名前のデバイスはない"],
        "A c",
    );
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn play_watch_rejects_stdin_and_bad_interval() {
    let out = run(&["play", "--watch", "-"], "A c\n");
    assert!(!out.status.success());
    let out = run(&["play", "--watch", "--watch-interval", "1", "x.mml"], "");
    assert!(!out.status.success());
    let out = run(&["play", "--watch-interval", "100", "x.mml"], "");
    assert!(!out.status.success()); // --watch が要る
}
