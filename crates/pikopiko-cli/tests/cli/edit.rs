//! 曲を書き換えるコマンド：`fmt`（整形）と `transpose`（移調）。

use super::*;

#[test]
fn fmt_prints_tidied_text_and_check_reports_it() {
    let dir = temp_dir("fmt");
    let f = dir.join("a.mml");
    std::fs::write(&f, "A   c   d  \n\n\n\nB e\n").unwrap();
    let out = run(&["fmt", f.to_str().unwrap()], "");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), "A c d\n\nB e\n");
    // 整形が要るので --check は 1
    let c = run(&["fmt", "--check", f.to_str().unwrap()], "");
    assert_eq!(c.status.code(), Some(1));
    assert!(c.stdout.is_empty());
    // --write のあとは --check が通る
    let w = run(&["fmt", "--write", f.to_str().unwrap()], "");
    assert!(w.status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "A c d\n\nB e\n");
    let c = run(&["fmt", "--check", f.to_str().unwrap()], "");
    assert!(c.status.success());
}

#[test]
fn fmt_refuses_songs_with_errors_and_stdin_write() {
    let dir = temp_dir("fmt-err");
    let f = dir.join("bad.mml");
    std::fs::write(&f, "A c999\n").unwrap();
    let out = run(&["fmt", f.to_str().unwrap()], "");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "A c999\n");
    let out = run(&["fmt", "--write", "-"], "");
    assert!(!out.status.success());
}

#[test]
fn transpose_prints_writes_and_picks_tracks() {
    let dir = temp_dir("transpose");
    let f = dir.join("a.mml");
    std::fs::write(&f, "$m = c d\nA o4 l8 c e g $m\nB o2 c4 g4\n").unwrap();
    let p = f.to_str().unwrap();
    // 曲全体：マクロの定義も移調し、呼び出しの警告は出さない
    let out = run(&["transpose", p, "--by", "12"], "");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "$m = >c d<\nA o4 l8 >c e g< $m\nB o2 >c4 g4<\n"
    );
    assert!(out.stderr.is_empty());
    // 負の数も --by に書ける
    let out = run(&["transpose", p, "--by", "-1", "--tracks", "B"], "");
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "$m = c d\nA o4 l8 c e g $m\nB o2 <b4> f+4\n"
    );
    // 選んだトラックの中のマクロの呼び出しは位置を知らせる
    let out = run(&["transpose", p, "--by", "1", "--tracks", "A"], "");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("a.mml:2:15"));
    // --write で上書き
    let out = run(
        &["transpose", "--write", p, "--by", "2", "--tracks", "A,B"],
        "",
    );
    assert!(out.status.success());
    assert_eq!(
        std::fs::read_to_string(&f).unwrap(),
        "$m = c d\nA o4 l8 d f+ a $m\nB o2 d4 a4\n"
    );
}

#[test]
fn transpose_rejects_unknown_tracks_bad_amounts_and_stdin_write() {
    let dir = temp_dir("transpose-err");
    let f = dir.join("a.mml");
    std::fs::write(&f, "A o4 c\n").unwrap();
    let p = f.to_str().unwrap();
    let out = run(&["transpose", p, "--by", "1", "--tracks", "Z"], "");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Z"));
    assert!(!run(&["transpose", p, "--by", "49"], "").status.success());
    assert!(!run(&["transpose", p, "--by", "x"], "").status.success());
    assert!(!run(&["transpose", "--write", "-", "--by", "1"], "A c\n")
        .status
        .success());
    // 音域の外に出る移調は誤り（ファイルは変えない）
    std::fs::write(&f, "A o9 b\n").unwrap();
    let out = run(&["transpose", "--write", p, "--by", "12"], "");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "A o9 b\n");
    // 標準入力も読める
    let out = run(&["transpose", "-", "--by", "2"], "A o4 c\n");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "A o4 d\n");
}
