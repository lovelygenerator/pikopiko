//! `check`・`info`・`spec` と、使い方の誤り・方言・`#include` の読み込み。

use super::*;

#[test]
fn check_ok_and_error_exit_codes() {
    assert_eq!(run(&["check", "-"], "A cde").status.code(), Some(0));
    let o = run(&["check", "-"], "A v99");
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("E0301"), "{err}");
    assert!(err.contains("修正候補: v15"), "{err}");
}

/// `check --peak`：書き出して、音割れしている区間を W0124 にする。
#[test]
fn check_peak_renders_and_warns() {
    if !cfg!(feature = "fm4") {
        return;
    }
    let src = "#synth fm4\nA t120 @7 v15 c1\nB @7 v15 c1\nC @7 v15 c1\nD @7 v15 c1\nE @7 v15 c1";
    let o = run(&["check", "-"], src);
    assert!(!String::from_utf8_lossy(&o.stderr).contains("W0124"));
    let o = run(&["check", "-", "--peak"], src);
    assert_eq!(o.status.code(), Some(0));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(
        err.contains("W0124") && err.contains("1 小節目からの区間"),
        "{err}"
    );
}

#[test]
fn check_json() {
    let o = run(&["check", "-", "--json"], "A c#\ncdef");
    assert_eq!(o.status.code(), Some(1));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["ok"], false);
    assert_eq!(v["errors"], 2);
    assert_eq!(v["diagnostics"][0]["code"], "E0104");
    assert_eq!(v["diagnostics"][1]["code"], "E0201");
    assert_eq!(v["diagnostics"][1]["span"]["line"], 2);
}

#[test]
fn info_json() {
    let o = run(&["info", "-", "--json"], "A t60 o4 c e g\nB @3 o2 c2.");
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["duration_secs"], 3.0);
    assert_eq!(v["tracks"][0]["note_count"], 3);
    assert_eq!(v["tracks"][0]["highest_note"], "o4g");
    assert_eq!(v["tracks"][1]["tones"][0], 3);
    // 和音（拍ごと）と盛り上がりの曲線（1 小節ごと）
    assert_eq!(v["chords"][0]["name"], "C");
    assert_eq!(v["chords"][0]["beats"], 1);
    assert!(v["energy"]["values"].as_array().unwrap().len() == 1);
}

#[test]
fn info_text() {
    let o = run(&["info", "-"], "A c");
    assert!(stdout(&o).contains("演奏時間: 0.50 秒"));
}

#[test]
fn spec_prints_grammar() {
    let o = run(&["spec"], "");
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(stdout(&o), pikopiko::SPEC);
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(run(&["frobnicate"], "").status.code(), Some(2));
    assert_eq!(run(&["check"], "").status.code(), Some(2));
    assert_eq!(run(&["render", "-"], "A c").status.code(), Some(2));
    assert_eq!(
        run(&["check", "/nonexistent/x.mml"], "").status.code(),
        Some(2)
    );
}

#[test]
fn dialect_option() {
    assert_eq!(run(&["check", "-"], "A C D").status.code(), Some(1));
    assert_eq!(
        run(&["check", "-", "--dialect", "classic"], "A C D")
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        run(&["check", "-", "--dialect", "nope"], "A c")
            .status
            .code(),
        Some(2)
    );
}

#[test]
fn info_shows_synth() {
    let o = run(&["info", "-"], "#synth ay pan=abc\nA c");
    assert!(
        stdout(&o).contains("音源: ay-3-8912 clock=1773400 pan=abc"),
        "{}",
        stdout(&o)
    );
    let o = run(&["info", "-", "--json"], "#synth ay\nA c");
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["synth"], "ay-3-8912");
}

#[test]
fn include_reads_files_beside_the_song() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-include-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("lib.mml"), "$riff = c d e\n@env bad = 99\n").unwrap();
    std::fs::write(dir.join("song.mml"), "#include \"lib.mml\"\nA $riff").unwrap();
    let song = dir.join("song.mml");
    let o = run(&["check", song.to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    // 読み込んだファイルの中の誤りは、そのファイルの位置で出る
    assert!(err.contains("E0301") && err.contains("lib.mml:2:"), "{err}");
    std::fs::write(dir.join("lib.mml"), "$riff = c d e\n").unwrap();
    assert_eq!(
        run(&["check", song.to_str().unwrap()], "").status.code(),
        Some(0)
    );
    std::fs::remove_dir_all(&dir).ok();
}
