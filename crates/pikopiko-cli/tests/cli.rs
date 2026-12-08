//! コマンドライン `pikopiko`（`cli` 機能）の動き。

#![cfg(feature = "cli")]

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// 日本語で走らせる（表示の文言を確かめるテストは日本語の文で書いている）。
fn run(args: &[&str], stdin: &str) -> Output {
    run_in("ja", args, stdin)
}

/// 言語（`PIKOPIKO_LANG`）を決めて走らせる。
fn run_in(lang: &str, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pikopiko"))
        .args(args)
        .env("PIKOPIKO_LANG", lang)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // 誤ったオプションでは標準入力を読む前に終わるので、BrokenPipe は気にしない
    if let Err(e) = child.stdin.take().unwrap().write_all(stdin.as_bytes()) {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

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
fn render_writes_wav() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("a.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        "A t120 c4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(bytes.len(), 44 + 4000 * 4); // 0.5 秒
    std::fs::remove_dir_all(&dir).ok();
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
fn synths_lists_builtin_synths() {
    let o = run(&["synths", "--json"], "");
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let names: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    // 機能で入れた拡張音源が、内蔵の4つの後に va・sfx・sfx-hd の順で並ぶ
    let mut expected = vec!["basic", "ay-3-8912", "ym2149", "buzzer"];
    if cfg!(feature = "sn76489") {
        expected.push("sn76489");
    }
    if cfg!(feature = "apu2a03") {
        expected.push("2a03");
    }
    if cfg!(feature = "scc") {
        expected.push("scc");
    }
    if cfg!(feature = "dmg") {
        expected.push("dmg");
    }
    if cfg!(feature = "fm4") {
        expected.push("fm4");
    }
    if cfg!(feature = "pcm") {
        expected.push("pcm");
    }
    if cfg!(feature = "va") {
        expected.push("va");
    }
    if cfg!(feature = "sfx") {
        expected.push("sfx");
    }
    if cfg!(feature = "sfx-hd") {
        expected.push("sfx-hd");
    }
    assert_eq!(names, expected);
    assert_eq!(v[1]["params"][0]["name"], "env");
    assert_eq!(v[1]["params"][1]["scope"], "synth");
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("%env_period=1〜65535"));
}

/// `library` は音色集の音色を `#include` の行と一緒に出し、その行と `$名前` で曲が通る。
#[cfg(feature = "va")]
#[test]
fn library_shows_tones_that_compile() {
    let text = stdout(&run(&["library"], ""));
    assert!(text.contains("#include \"@va/bass\""), "{text}");
    assert!(text.contains("[bass] $pluck_bass: "), "{text}");
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["library", "@va/bass", "--json"], ""))).unwrap();
    let tones = v.as_array().unwrap();
    assert!(!tones.is_empty());
    for t in tones {
        assert_eq!(t["file"], "@va/bass");
        let src = format!(
            "#synth va\n#include \"{}\"\nA ${} o2 c4\n",
            t["file"].as_str().unwrap(),
            t["name"].as_str().unwrap()
        );
        let o = run(&["check", "-"], &src);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    }
    // `list_synths`（`synths --json`）の `library` と同じ形
    let synths: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["synths", "--json"], ""))).unwrap();
    let va = synths
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "va")
        .unwrap();
    assert_eq!(va["library"][0].as_object().unwrap().len(), 4);
    // 知らない音色集は使い方の誤り（あるものを案内する）
    let o = run_in("en", &["library", "@va/nothing"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("@va/bass"), "{}", stderr(&o));
}

/// va のプリセットは、`synths --json` の `macro` の行をそのまま曲の先頭に書けば使える。
#[cfg(feature = "va")]
#[test]
fn synths_lists_va_presets_as_macros() {
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["synths", "--json"], ""))).unwrap();
    let va = v
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["name"] == "va")
        .unwrap();
    let presets = v[va]["presets"].as_array().unwrap();
    assert!(presets.len() >= 10);
    assert!(v[1]["presets"].as_array().unwrap().is_empty());
    let mut src = String::from("#synth va\n");
    // 定義を使うプリセットは、その定義の行（`defs`）をマクロの行より前に書く（重ねない）
    let mut defs: Vec<&str> = Vec::new();
    for p in presets {
        for d in p["defs"].as_array().into_iter().flatten() {
            let d = d.as_str().unwrap();
            if !defs.contains(&d) {
                defs.push(d);
                src += d;
                src += "\n";
            }
        }
    }
    for p in presets {
        src += p["macro"].as_str().unwrap();
        src += "\n";
    }
    // 1 つのトラックで順に全部鳴らす（プリセットの数はトラック数の上限より多い）
    src += "A";
    for p in presets {
        src += &format!(" ${} o4 c4", p["name"].as_str().unwrap());
    }
    src += "\n";
    let o = run(&["check", "-"], &src);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$trance_lead = @1"));
}

#[test]
fn render_ay_wav() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-ay-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("ay.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        "#synth ay pan=abc\nA t120 %env=1 %env_shape=10 c4\nB @1 c4\nC @2 c4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(std::fs::read(&out).unwrap().len(), 44 + 4000 * 4);
    std::fs::remove_dir_all(&dir).ok();
}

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
fn render_with_loops() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("l.wav");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--loops",
            "2",
        ],
        "A t120 c4 * d4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    // イントロ 0.5 秒 + ループ部 0.5 秒 × 3 = 2 秒
    assert_eq!(std::fs::read(&out).unwrap().len(), 44 + 16000 * 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn build_writes_binary() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-bin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("a.bin");
    let o = run(
        &["build", "-", "-o", out.to_str().unwrap(), "--json"],
        "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(v["total"], bytes.len());
    assert_eq!(bytes[0] >> 4, 1); // 形式の版
    assert_eq!(bytes[1], 1); // ay-3-8912
    assert!(v.get("max_size").is_none());
    // 予算の内なら成功し、JSON に予算が載る。超えたら書き出したうえで 1
    let total = bytes.len();
    let max = total.to_string();
    let src = "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2";
    let o = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--json",
            "--max-size",
            &max,
        ],
        src,
    );
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["max_size"], total);
    std::fs::remove_file(&out).unwrap();
    let small = (total - 1).to_string();
    let o = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--max-size",
            &small,
        ],
        src,
    );
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("予算を超えた"), "{err}");
    assert!(err.contains("1 バイト超過"), "{err}");
    assert_eq!(std::fs::read(&out).unwrap().len(), total);
    assert_eq!(
        run(&["build", "-", "-o", "x.bin", "--max-size", "0"], src)
            .status
            .code(),
        Some(2)
    );
    assert_eq!(run(&["build", "-"], "A c").status.code(), Some(2)); // -o がない
    assert_eq!(
        run(&["build", "-", "-o", out.to_str().unwrap()], "")
            .status
            .code(),
        Some(2)
    ); // トラックがない
    std::fs::remove_dir_all(&dir).ok();
}

const VA_SONG: &str = "#synth va\nA t138 @5 o1 [a4]2\nB @1 %cutoff=60 %duck=80 o4 l8 [c e g >c<]2";

#[cfg(feature = "va")]
#[test]
fn va_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], VA_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-va-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("va.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        VA_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav.len() > 44 + 8000 * 4, "{}", wav.len());
    // va で鳴っている（無音ではない）
    assert!(wav[44..].iter().any(|&b| b != 0));
    std::fs::remove_dir_all(&dir).ok();
}

const SFX_SONG: &str = "#synth sfx\nA t150 @0 o4 c8 e8 @1 c4\nB @2 o3 r4 c2";

#[cfg(feature = "sfx")]
#[test]
fn sfx_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], SFX_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-sfx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("sfx.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        SFX_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav[44..].iter().any(|&b| b != 0));
    // 爆発は曲の終わり（0.8 秒）の後も最後まで鳴る
    assert!(wav.len() > 44 + 8000 * 4, "{}", wav.len());
    // 音源の一覧にプリセットが出る
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$laser_heavy"), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(not(feature = "sfx"))]
#[test]
fn sfx_synth_needs_the_feature() {
    let o = run(&["check", "-"], SFX_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
}

const SFX_HD_SONG: &str = "#synth sfx-hd\nA t150 @0 o4 c4 @1 c4\nB @2 o3 r4 c2";

#[cfg(feature = "sfx-hd")]
#[test]
fn sfx_hd_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], SFX_HD_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-sfx-hd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("hd.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        SFX_HD_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav[44..].iter().any(|&b| b != 0));
    // 爆発とリバーブの余韻は曲の終わり（0.8 秒）の後も鳴る
    assert!(wav.len() > 44 + 8000 * 4 * 2, "{}", wav.len());
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$hd_explosion_big"), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(not(feature = "sfx-hd"))]
#[test]
fn sfx_hd_synth_needs_the_feature() {
    let o = run(&["check", "-"], SFX_HD_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
}

#[cfg(not(feature = "va"))]
#[test]
fn va_synth_needs_the_feature() {
    let o = run(&["check", "-"], VA_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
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

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn english_diagnostics_show_the_values_and_counts() {
    let o = run_in("en", &["check", "-"], "A v99");
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("error[E0301]: Value 99 of `v`"), "{err}");
    assert!(err.contains("--> -:1:3"), "{err}");
    assert!(!err.contains("修正候補"), "{err}");
    assert!(err.contains("1 error, 0 warnings"), "{err}");
    let ok = run_in("en", &["check", "-"], "A cde");
    assert!(stderr(&ok).contains("ok: no errors (0 warnings)"));
}

/// 使い方の誤りは clap が見つけ、lingokit が表示の言語で出す（終了コード 2）。値の範囲と書き方の
/// 誤りは、範囲や例まで書いたこのクレートの文で出す。
#[test]
fn english_usage_errors_and_help() {
    let o = run_in("en", &["check", "--bogus"], "");
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.starts_with("error: unexpected argument '--bogus'"), "{s}");
    assert!(!has_japanese(&s), "{s}");
    // render の -o は必須
    let o = run_in("en", &["render", "-"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--output <OUT.wav>"), "{}", stderr(&o));
    // そのサブコマンドに無いオプションは誤り
    let o = run_in("en", &["check", "-", "--loops", "2"], "");
    assert_eq!(o.status.code(), Some(2));
    let o = run_in("en", &["render", "-", "-o", "x.wav", "--loops", "0"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--loops must be an integer from 1 to 1000"));
    let help = run_in("en", &["--help"], "");
    assert_eq!(help.status.code(), Some(0));
    let h = stdout(&help);
    assert!(h.contains("Usage:") && h.contains("PIKOPIKO_LANG"), "{h}");
    assert!(!h.contains("使い方"), "{h}");
    // 引数なしは使い方を出して終了コード 2
    let o = run_in("en", &[], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("Usage:") || stdout(&o).contains("Usage:"));
}

#[test]
fn japanese_usage_errors() {
    let o = run(&["check", "--bogus"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).starts_with("エラー: 想定外の引数 '--bogus' があります"),
        "{}",
        stderr(&o)
    );
    let h = stdout(&run(&["--help"], ""));
    assert!(h.contains("使い方:") && h.contains("コマンド:"), "{h}");
    let h = stdout(&run(&["render", "--help"], ""));
    assert!(h.contains("サンプルレート"), "{h}");
}

/// `--lang` は `PIKOPIKO_LANG` より優先し、引数のどこに書いてもよい。使い方の誤りの文もその言語。
#[test]
fn lang_option_overrides_the_environment() {
    let o = run_in("ja", &["info", "-", "--lang", "en"], "A c");
    assert!(stdout(&o).contains("Duration: 0.50 s"), "{}", stdout(&o));
    let o = run_in("en", &["--lang=ja", "check", "--bogus"], "");
    assert!(
        stderr(&o).starts_with("エラー: 想定外の引数"),
        "{}",
        stderr(&o)
    );
    let help = stdout(&run_in("ja", &["--help", "--lang", "en"], ""));
    assert!(
        help.contains("Usage:") && help.contains("--lang <LANG>"),
        "{help}"
    );
}

/// 対応しない言語・値の無い `--lang` は誤り（終了コード 2）。英語に黙って戻さない。
/// 誤りの文は `--lang` を除いた決め方（環境変数・OS）の言語で出す。
#[test]
fn lang_option_errors() {
    let o = run_in("ja", &["--lang", "fr", "spec"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).starts_with("エラー: '--lang <LANG>' の値 'fr' は不正です"),
        "{}",
        stderr(&o)
    );
    let o = run_in("en", &["spec", "--lang"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(!has_japanese(&stderr(&o)), "{}", stderr(&o));
}

#[test]
fn unsupported_languages_fall_back_to_english() {
    let o = run_in("fr-FR", &["info", "-"], "A c");
    assert!(stdout(&o).contains("Duration: 0.50 s"), "{}", stdout(&o));
}

#[test]
fn spec_follows_the_language() {
    assert_eq!(stdout(&run_in("en", &["spec"], "")), pikopiko::SPEC_EN);
    assert_eq!(stdout(&run_in("ja", &["spec"], "")), pikopiko::SPEC);
}

/// `--json` の形（キー）は言語によらず、`message` は表示の言語の文になる（`key`・`args`・`suggestion` は同じ）。
#[test]
fn json_messages_follow_the_language_and_keys_do_not() {
    let src = "A v99 c#";
    let en: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("en", &["check", "-", "--json"], src))).unwrap();
    let ja: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["check", "-", "--json"], src))).unwrap();
    let (de, dj) = (&en["diagnostics"][0], &ja["diagnostics"][0]);
    assert_eq!(de["suggestion"], "v15");
    for k in ["code", "key", "args", "suggestion", "span", "severity"] {
        assert_eq!(de[k], dj[k], "{k}");
    }
    assert_eq!(de["message"], "Value 99 of `v` is out of range (0–15)");
    assert!(has_japanese(dj["message"].as_str().unwrap()), "{dj}");
}

/// かな・漢字を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
    })
}

#[test]
fn english_synth_list_and_json_have_no_japanese() {
    let en = stdout(&run_in("en", &["synths"], ""));
    let bad: Vec<&str> = en.lines().filter(|l| has_japanese(l)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(en.contains("Square wave (12.5% duty)"), "{en}");
    // `--json` の説明も言語に合わせる（形は同じ）
    let json = stdout(&run_in("en", &["synths", "--json"], ""));
    assert!(!has_japanese(&json), "{json}");
    let en: serde_json::Value = serde_json::from_str(&json).unwrap();
    let ja: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["synths", "--json"], ""))).unwrap();
    assert_eq!(en.as_array().unwrap().len(), ja.as_array().unwrap().len());
    assert_eq!(en[0]["name"], ja[0]["name"]);
}

/// `synths-en.ftl` のキーは、拡張音源をすべて入れたビルドの音源の説明のキーとちょうど同じ（古いキーを残さない）。
/// 音色集の音色と同じプリセットは、音色集のキーだけを持つ。
#[test]
fn synth_translation_keys_match_the_synths() {
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["synths", "--json"], ""))).unwrap();
    let mut want = Vec::new();
    for c in v.as_array().unwrap() {
        let n = c["name"].as_str().unwrap();
        want.push(format!("synth-{n}"));
        for t in c["tones"].as_array().unwrap() {
            want.push(format!("synth-{n}-tone-{}", t["id"]));
        }
        for (list, kind) in [
            ("params", "param"),
            ("options", "option"),
            ("presets", "preset"),
            ("library", "library"),
        ] {
            for p in c[list].as_array().unwrap() {
                want.push(format!("synth-{n}-{kind}-{}", p["name"].as_str().unwrap()));
            }
        }
        // 音色集から作ったプリセット（`va`）の説明は音色集のキー 1 つ（`SynthSpec::preset_text_key`）
        let library: Vec<&str> = c["library"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        want.retain(|k| {
            !library
                .iter()
                .any(|t| *k == format!("synth-{n}-preset-{t}"))
        });
        for k in c["knobs"].as_array().unwrap() {
            let name = k["name"].as_str().unwrap();
            want.push(format!("synth-{n}-knob-{name}"));
            want.push(format!("synth-{n}-knob-{name}-help"));
        }
    }
    // トラックのミキサーのパラメータの説明は、音源ごとではなくミキサーの表（`mixer-param-<名前>`）に
    // 1 組だけある。音源の表になければそちらを引く（`SynthSpec::text`）
    let mixer: Vec<String> = include_str!("../../pikopiko/locales/synths-mixer-en.ftl")
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .filter_map(|(k, _)| k.strip_prefix("mixer-param-"))
        .map(str::to_string)
        .collect();
    assert!(!mixer.is_empty());
    want.sort();
    let mut got: Vec<String> = [
        include_str!("../../pikopiko/locales/synths-en.ftl"),
        include_str!("../../pikopiko/locales/synths-va-en.ftl"),
        include_str!("../../pikopiko/locales/synths-sn76489-en.ftl"),
        include_str!("../../pikopiko/locales/synths-2a03-en.ftl"),
        include_str!("../../pikopiko/locales/synths-scc-en.ftl"),
        include_str!("../../pikopiko/locales/synths-dmg-en.ftl"),
        include_str!("../../pikopiko/locales/synths-fm4-en.ftl"),
        include_str!("../../pikopiko/locales/synths-pcm-en.ftl"),
        include_str!("../../pikopiko/locales/synths-sfx-en.ftl"),
        include_str!("../../pikopiko/locales/synths-sfx-hd-en.ftl"),
    ]
    .iter()
    .flat_map(|s| s.lines())
    .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.to_string()))
    .filter(|k| k.starts_with("synth-"))
    // 音色集のファイルのコメントの行の文は、ファイルの中身と突き合わせる（`pikopiko` の
    // `tests/tone_file_comments.rs`）。音源の一覧の JSON には出ないので、ここでは除く
    .filter(|k| !k.contains("-tonefile-"))
    .collect();
    got.sort();
    // チップの音源の `mix.pan`（音源の `pan` と重なるミキサーの値）は、ミキサーの表を引く
    want.retain(|k| !k.ends_with("-param-mix.pan"));
    want.retain(|k| {
        got.contains(k)
            || !k
                .split_once("-param-")
                .is_some_and(|(_, name)| mixer.iter().any(|m| m == name))
    });
    if cfg!(all(
        feature = "sn76489",
        feature = "apu2a03",
        feature = "scc",
        feature = "dmg",
        feature = "fm4",
        feature = "pcm",
        feature = "va",
        feature = "sfx",
        feature = "sfx-hd"
    )) {
        assert_eq!(got, want);
    } else {
        // 拡張音源を外したビルドでは、出ている音源のキーがそろっていればよい
        let missing: Vec<&String> = want.iter().filter(|k| !got.contains(k)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }
}

#[test]
fn english_diagnostics_have_values_and_suggestions() {
    let o = run_in("en", &["check", "-"], "A v99");
    let err = stderr(&o);
    assert!(
        err.contains("Value 99 of `v` is out of range (0–15)"),
        "{err}"
    );
    assert!(err.contains("= suggestion: v15"), "{err}");
}

/// 音源の説明は各音源の表から言語ごとに出る（日本語は日本語、英語に日本語は混ざらない）。
#[test]
fn synth_descriptions_come_from_the_tables_in_each_language() {
    let japanese = |s: &str| {
        s.chars().any(|c| {
            ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c)
        })
    };
    for (lang, want_ja) in [("ja", true), ("en", false)] {
        let mut n = 0;
        let o = run_in(lang, &["synths"], "");
        for line in stdout(&o)
            .lines()
            .filter(|l| l.trim_start().starts_with('@') && l.contains(':'))
        {
            n += 1;
            assert_eq!(japanese(line), want_ja, "{lang}: {line}");
        }
        assert!(n > 10, "{lang}: {n}");
    }
}

/// 出力・ミキサー・拡張音源のエラーは、各クレートの表から言語ごとに出る
/// （日本語は `Display` と同じ、英語に日本語は混ざらない）。
#[test]
fn cli_errors_come_from_the_tables_in_each_language() {
    use pikopiko::text::Localized;
    #[allow(dead_code)]
    fn check<E: Localized + std::fmt::Display>(e: &E) {
        let s = pikopiko::text::InLang(e, "en").to_string();
        let japanese = s.chars().any(|c| {
            ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c)
        });
        assert!(
            !japanese && !s.contains('{') && !s.starts_with("err-"),
            "{s}"
        );
        assert_eq!(pikopiko::text::InLang(e, "en").to_string(), e.to_string());
        assert!(!e.catalogs().is_empty(), "{}", e.text_key());
    }
    #[cfg(feature = "audio")]
    {
        use pikopiko::mixer::MixerError;
        use pikopiko::output::OutputError;
        check(&OutputError::NoDevice);
        for e in [
            MixerError::QueueFull,
            MixerError::TooManySounds,
            MixerError::NotPlaying,
            MixerError::SampleRateMismatch,
        ] {
            check(&e);
        }
    }
    #[cfg(feature = "va")]
    {
        use pikopiko::synth::va::SampleError;
        for e in [
            SampleError::NotWav,
            SampleError::Unsupported { format: 2, bits: 4 },
            SampleError::NoChannels,
            SampleError::Empty,
            SampleError::TooLong,
            SampleError::BadRate,
            SampleError::NotDrum(3),
        ] {
            check(&e);
        }
        assert_eq!(
            pikopiko::text::InLang(&SampleError::NotDrum(3), "en").to_string(),
            "Tone @3 is not a drum (samples can be set on the drum tones @5–@11 and @21–@25)"
        );
    }
    #[cfg(feature = "sfx")]
    {
        use pikopiko::synth::sfx::ParseError;
        for e in [
            ParseError::BadTone("@99"),
            ParseError::UnknownParam("%x"),
            ParseError::BadValue("a"),
            ParseError::OutOfRange("999"),
            ParseError::BadToken("?"),
        ] {
            check(&e);
        }
    }
    #[cfg(feature = "sfx-hd")]
    {
        use pikopiko::synth::sfx_hd::ParseError;
        for e in [
            ParseError::BadTone("@99"),
            ParseError::UnknownParam("%x"),
            ParseError::BadValue("a"),
            ParseError::OutOfRange("999"),
            ParseError::BadToken("?"),
        ] {
            check(&e);
        }
    }
}

/// 読み書きのエラーは表示の言語の文だけで出し、OS の文（OS の言語）を混ぜない。
#[test]
fn file_errors_are_in_the_display_language_only() {
    let missing = "/no/such/dir/for/pikopiko/song.mml";
    let o = run_in("en", &["check", missing], "");
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.contains("file not found"), "{s}");
    assert!(!has_japanese(&s), "{s}");
    let o = run_in("ja", &["check", missing], "");
    let s = stderr(&o);
    assert!(s.contains("ファイルが見つからない"), "{s}");
    assert!(
        !s.contains("No such file") && !s.contains("os error"),
        "{s}"
    );
    // 書き出し先のフォルダーがない
    let o = run_in(
        "en",
        &["render", "-", "-o", "/no/such/dir/for/pikopiko/out.wav"],
        "A c",
    );
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.contains("file not found") && !has_japanese(&s), "{s}");
    let o = run_in(
        "ja",
        &["render", "-", "-o", "/no/such/dir/for/pikopiko/out.wav"],
        "A c",
    );
    let s = stderr(&o);
    assert!(
        !s.contains("No such file") && !s.contains("os error"),
        "{s}"
    );
    // UTF-8 でないファイル
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-utf8-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bad.mml");
    std::fs::write(&path, [0x41, 0x20, 0xff, 0xfe]).unwrap();
    let s = stderr(&run_in("ja", &["check", path.to_str().unwrap()], ""));
    assert!(
        s.contains("UTF-8 でない") && !s.contains("stream did not"),
        "{s}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// 英語の表示では、診断・使い方・情報のどの出力にも日本語が混ざらない。
#[test]
fn english_output_has_no_japanese() {
    for (args, input) in [
        (&["check", "-"][..], "A v99 c# @vib foo c4\nB l0 c"),
        (&["check", "-"][..], "#synth buzzer\nA 'c e g'4"),
        (&["info", "-"][..], "#title x\nA t120 l8 cdefgab"),
        (&["check", "-", "--json"][..], "A v99 c# @vib foo c4"),
        (&["--help"][..], ""),
    ] {
        let o = run_in("en", args, input);
        for s in [stdout(&o), stderr(&o)] {
            let bad: Vec<&str> = s.lines().filter(|l| has_japanese(l)).collect();
            assert!(bad.is_empty(), "{args:?}: {bad:?}");
        }
    }
}

/// `tone`：音色を試聴フレーズで鳴らして測る。表・JSON・誤った種類・誤った音色。
#[test]
fn tone_measures_a_timbre() {
    let o = run(
        &["tone", "lead", "-", "--synth", "basic"],
        "; リード\n$my = @1\n",
    );
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("音色の測定（種類 lead、音源 basic）"), "{out}");
    // basic には %gain がないので、音量の直し方の代わりにそのことを出す
    assert!(
        out.contains("loud_db") && out.contains("この音源には %gain がない"),
        "{out}"
    );

    // 定義の行と #include を音色の前に置ける。音色集の音色は名前だけでよい
    let o = run(
        &["tone", "pluck", "-", "--synth", "basic", "--json"],
        "; 自作\n#synth basic\n@env p = 15 12 9 6 3 0\n$my = @1 @env p\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert!(
        v["mml"]
            .as_str()
            .unwrap()
            .contains("@env p = 15 12 9 6 3 0\n$tone = @1 @env p"),
        "{v}"
    );
    assert!(v.get("gain").is_none(), "{v}");
    // `pcm` の録音を選ぶ `#sample` の行も置ける（組み込みのドラムキットはファイルなしで読める）
    if cfg!(feature = "pcm") {
        let o = run(
            &["tone", "kick", "-", "--synth", "pcm", "--json"],
            "@env k = 15 15 12\n#sample 0 \"@pcm/kick\" 33\n@0 @env k\n",
        );
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        // `#sample` は定義より前に並べ直す
        assert!(
            v["mml"]
                .as_str()
                .unwrap()
                .starts_with("#synth pcm\n#sample 0"),
            "{v}"
        );
        assert!(v["metrics"]["loud_db"].as_f64().unwrap() > -60.0, "{v}");
    }
    let o = run(&["tone", "pluck", "-", "--synth", "basic"], "$pulse_pluck");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        stdout(&o).contains("似すぎ: pulse_pluck（距離 0.000"),
        "{}",
        stdout(&o)
    );

    // -o の名前が .mp3 で終われば MP3、ほかは WAV
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-tone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, head) in [("a.wav", &b"RIFF"[..]), ("a.mp3", &[0xFF][..])] {
        let out = dir.join(name);
        let o = run(
            &[
                "tone",
                "lead",
                "-",
                "--synth",
                "basic",
                "-o",
                out.to_str().unwrap(),
            ],
            "@1",
        );
        if name.ends_with(".mp3") && !cfg!(feature = "mp3") {
            assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
            continue;
        }
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        assert!(std::fs::read(&out).unwrap().starts_with(head), "{name}");
    }

    let o = run(&["tone", "lead", "-", "--synth", "basic", "--json"], "@1");
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["category"], "lead");
    assert!(v["metrics"]["loud_db"].as_f64().unwrap() < 0.0);
    assert_eq!(v["metrics"]["bands"].as_array().unwrap().len(), 30);
    assert!(v["mml"]
        .as_str()
        .unwrap()
        .starts_with("#synth basic\n$tone = @1\n"));
    assert!(v.get("samples").is_none());

    // basic では同じ種類の音色集の音色と比べる（素の 25% の矩形波は、どれとも似すぎない）
    let similar = v["similar"].as_array().unwrap();
    assert!(
        similar.iter().any(|s| s["name"] == "pulse_lead"),
        "{similar:?}"
    );
    assert!(
        similar.iter().all(|s| s["too_close"] == false),
        "{similar:?}"
    );

    // va では同じ種類のプリセットと音色集の音色と比べ、同じ中身なら「似すぎ」と出す
    #[cfg(feature = "va")]
    {
        let body = pikopiko::synth::va::presets::find("trance_lead")
            .unwrap()
            .body;
        let o = run(&["tone", "lead", "-"], body);
        assert_eq!(o.status.code(), Some(0), "似すぎでも終了コードは 0");
        let out = stdout(&o);
        assert!(out.contains("似すぎ: trance_lead（距離 0.000"), "{out}");
        assert!(out.contains("目安の音量まで"), "{out}");
        let o = run(&["tone", "lead", "-", "--json"], body);
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        assert_eq!(v["similar"][0]["name"], "trance_lead");
        assert_eq!(v["similar"][0]["too_close"], true);
        assert!(v["similar"].as_array().unwrap().len() <= 3);
    }

    let o = run(&["tone", "piano", "-"], "@1");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("音色の種類 piano はない"));

    let o = run(&["tone", "lead", "-", "--synth", "basic"], "@1 %nope=1");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn tone_with_alias_and_reference() {
    // --alias で折り返しの行が出る（選ばなければ出さない）
    let o = run(&["tone", "lead", "-", "--synth", "basic"], "@1");
    let out = stdout(&o);
    assert!(out.contains("motion") && out.contains("click_db"), "{out}");
    assert!(!out.contains("alias_db"), "{out}");
    let o = run(&["tone", "lead", "-", "--synth", "basic", "--alias"], "@1");
    assert!(stdout(&o).contains("alias_db"), "{}", stdout(&o));

    // 試聴の音を参照にすると、同じ音色の距離は 0
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-ref-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("ref.wav");
    let w = wav.to_str().unwrap();
    let o = run(&["tone", "lead", "-", "--synth", "basic", "-o", w], "@1");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let args = [
        "tone",
        "lead",
        "-",
        "--synth",
        "basic",
        "--ref",
        w,
        "--ref-release",
        "3",
        "--ref-note",
        "e5",
    ];
    let mut json = args.to_vec();
    json.push("--json");
    let o = run(&json, "@1");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["comparison"]["distance"], 0.0, "{}", v["comparison"]);
    assert_eq!(v["comparison"]["bands_db"].as_array().unwrap().len(), 30);
    assert!(v["reference"]["loud_db"].is_number());
    // 違う音色なら差が出て、表と帯域の差を出す
    let o = run(&args, "@3");
    let out = stdout(&o);
    assert!(
        out.contains("参照音との距離") && out.contains("帯域ごとの差"),
        "{out}"
    );
    // 参照音だけを測る
    let o = run(&["tone", "lead", "--ref", w], "");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(stdout(&o).contains("参照音: "), "{}", stdout(&o));

    // 誤り：WAV でない・音名・範囲（表示の言語だけ）
    let not_wav = dir.join("x.wav");
    std::fs::write(&not_wav, b"hello").unwrap();
    let o = run(&["tone", "lead", "--ref", not_wav.to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("WAV ではない"), "{}", stderr(&o));
    let o = run_in("en", &["tone", "lead", "--ref", w, "--ref-note", "x9"], "");
    assert!(
        stderr(&o).contains("cannot read the note name x9"),
        "{}",
        stderr(&o)
    );
    let o = run(
        &[
            "tone",
            "lead",
            "--ref",
            w,
            "--ref-from",
            "9",
            "--ref-to",
            "1",
        ],
        "",
    );
    assert!(stderr(&o).contains("使う部分が空"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn render_with_output_eq() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-eq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let render = |name: &str, eq: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec!["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"];
        if let Some(e) = eq {
            args.extend(["--eq", e]);
        }
        let o = run(&args, "A t120 o2 @2 v15 c2");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        std::fs::read(&out).unwrap()
    };
    // 低い音（o2）を削ると、同じ長さで中身が小さくなる。flat は補正なしと同じ
    let dry = render("dry.wav", None);
    let flat = render("flat.wav", Some("flat"));
    let cut = render("cut.wav", Some("small-speaker,highshelf:3000:-3"));
    assert_eq!(dry, flat);
    assert_eq!(dry.len(), cut.len());
    let energy = |w: &[u8]| -> f64 {
        w[44..]
            .chunks(2)
            .map(|c| f64::from(i16::from_le_bytes([c[0], c[1]])).powi(2))
            .sum()
    };
    assert!(energy(&cut) < energy(&dry) * 0.5);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_rejects_bad_output_eq() {
    for (eq, want) in [
        ("loud", "--eq の「loud」が読めない"),
        ("famicom,famicom,famicom", "--eq のバンドは 6 個まで"),
    ] {
        let o = run(&["render", "-", "-o", "x.wav", "--eq", eq], "A c");
        assert_eq!(o.status.code(), Some(2));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(want), "{err}");
    }
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// WAV の 16bit のサンプル（左チャンネルだけ）。
fn wav_left(bytes: &[u8]) -> Vec<i16> {
    bytes[44..]
        .chunks(4)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

#[test]
fn render_fade_silences_the_end_and_keeps_the_start() {
    let dir = temp_dir("fade");
    let render = |name: &str, fade: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec!["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"];
        if let Some(f) = fade {
            args.extend(["--fade", f]);
        }
        let o = run(&args, "A t120 o4 @2 v15 c1");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        wav_left(&std::fs::read(&out).unwrap())
    };
    let dry = render("dry.wav", None);
    let faded = render("faded.wav", Some("1"));
    assert_eq!(dry.len(), faded.len());
    // 頭の 1 秒より前は同じ、最後の 1 サンプルは無音、途中は小さくなる
    assert_eq!(dry[..4000], faded[..4000]);
    assert_eq!(*faded.last().unwrap(), 0);
    let tail = dry.len() - 8000;
    let mid = tail + 4000;
    assert!(faded[mid].abs() < dry[mid].abs() || dry[mid] == 0);
    std::fs::remove_dir_all(&dir).ok();
}

/// `--lufs`：書き出した音の統合ラウドネスが目標に近づく。測り直すと目標の ±0.5 LU に入り、
/// 最大値は -1 dBFS を超えない。範囲外の指定は使い方の誤り。
#[test]
fn render_lufs_reaches_the_target_without_passing_the_peak_ceiling() {
    let dir = temp_dir("lufs");
    let render = |name: &str, lufs: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec![
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "48000",
        ];
        if let Some(l) = lufs {
            args.extend(["--lufs", l]);
        }
        let o = run(&args, "A t120 o4 @2 v8 c1 c1");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        (
            wav_left(&std::fs::read(&out).unwrap()),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let measure = |pcm: &[i16]| {
        let x: Vec<f32> = pcm.iter().map(|&v| v as f32 / 32768.0).collect();
        let mut m = pikopiko_visualizer::Loudness::new(48_000);
        m.process(&x, &x);
        m.levels().integrated
    };
    let (dry, _) = render("dry.wav", None);
    let before = measure(&dry);
    // 今より 3 LU 小さい目標：ゲインが下がるだけなので、上限に当たらず目標に届く
    let target = (before - 3.0).round();
    let (wet, msg) = render("wet.wav", Some(&format!("{target}")));
    let after = measure(&wet);
    assert!(
        (after - target).abs() < 0.6,
        "{before} -> {after} (target {target})"
    );
    assert!(msg.contains("LUFS"), "{msg}");
    // 目標を高くしても、最大値は -1 dBFS（32768 × 0.891）を超えない
    let (loud, msg) = render("loud.wav", Some("-6"));
    let peak = loud.iter().map(|&v| (v as i32).abs()).max().unwrap();
    assert!(peak <= 29_200, "{peak}");
    assert!(measure(&loud) >= before - 0.1);
    assert!(msg.contains("LUFS"), "{msg}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_lufs_rejects_out_of_range_and_skips_silence() {
    for v in ["-41", "-4", "0", "x"] {
        let o = run(&["render", "-", "-o", "x.wav", "--lufs", v], "A c");
        assert_eq!(o.status.code(), Some(2), "{v}");
    }
    let dir = temp_dir("lufs-silent");
    let out = dir.join("s.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--lufs", "-16"],
        "A r1",
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(out.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_fade_rejects_out_of_range() {
    for v in ["0.05", "61", "x"] {
        let o = run(&["render", "-", "-o", "x.wav", "--fade", v], "A c");
        assert_eq!(o.status.code(), Some(2), "{v}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("--fade は 0.1〜60"));
    }
}

#[test]
fn render_stems_writes_one_wav_per_track() {
    let dir = temp_dir("stems");
    let out = dir.join("song.wav");
    let stems = dir.join("stems");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--stems",
            stems.to_str().unwrap(),
        ],
        "A t120 o4 @2 v15 c2\nC t120 o2 @3 v15 g2",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let full = std::fs::read(&out).unwrap();
    let a = std::fs::read(stems.join("song_A.wav")).unwrap();
    let b = std::fs::read(stems.join("song_C.wav")).unwrap();
    // 名前を飛ばした B は空のトラックなので書き出さない
    assert!(!stems.join("song_B.wav").exists());
    // ステムの長さは曲全体と同じで、音が入っていて、トラックごとに違う
    assert_eq!(a.len(), full.len());
    assert_eq!(b.len(), full.len());
    assert!(wav_left(&a).iter().any(|s| s.abs() > 100));
    assert!(wav_left(&b).iter().any(|s| s.abs() > 100));
    assert_ne!(a, b);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_single_track_stem_equals_the_full_mix() {
    let dir = temp_dir("stem1");
    let out = dir.join("one.wav");
    let stems = dir.join("s");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--stems",
            stems.to_str().unwrap(),
        ],
        "A t120 o4 @2 v15 c2",
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        std::fs::read(&out).unwrap(),
        std::fs::read(stems.join("one_A.wav")).unwrap()
    );
    std::fs::remove_dir_all(&dir).ok();
}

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
fn play_watch_rejects_stdin_and_bad_interval() {
    let out = run(&["play", "--watch", "-"], "A c\n");
    assert!(!out.status.success());
    let out = run(&["play", "--watch", "--watch-interval", "1", "x.mml"], "");
    assert!(!out.status.success());
    let out = run(&["play", "--watch-interval", "100", "x.mml"], "");
    assert!(!out.status.success()); // --watch が要る
}

#[test]
fn build_inline_prints_the_binary_as_text() {
    let dir = temp_dir("inline");
    let out = dir.join("s.bin");
    let src = "#synth ay\nA t140 l8 o4 cdefgab>c\n";
    let r = run(
        &["build", "-", "-o", out.to_str().unwrap(), "--inline", "hex"],
        src,
    );
    assert!(r.status.success());
    let bytes = std::fs::read(&out).unwrap();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(stdout(&r).trim(), hex);
    let r = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--inline",
            "rust",
        ],
        src,
    );
    assert!(stdout(&r).starts_with(&format!("pub static SONG: [u8; {}]", bytes.len())));
    let r = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--inline",
            "octal",
        ],
        src,
    );
    assert!(!r.status.success());
}

#[test]
fn render_report_prints_sections_and_json() {
    let dir = temp_dir("report");
    let out = dir.join("r.wav");
    let src = "A t120 @mark a v4 o4 l1 c c @mark b v15 c c";
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--report",
        ],
        src,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let text = String::from_utf8_lossy(&o.stdout);
    // テストは日本語の表示で走る
    assert!(text.contains("最大dB"), "{text}");
    assert!(text.contains("区間 b：前の区間より"), "{text}");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--report",
            "--json",
        ],
        src,
    );
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["sections"][1]["name"], "b");
    assert_eq!(v["notes"][0]["kind"], "loud_jump");
    // トラックが 1 つなら、トラックごとの表は出さない（JSON にも `tracks` を入れない）
    assert!(v.get("tracks").is_none() || v["tracks"].as_array().is_some_and(|t| t.len() == 1));
}

#[test]
fn render_report_has_a_per_track_table() {
    let dir = temp_dir("report-tracks");
    let out = dir.join("r.wav");
    let src = "A t120 v15 o4 l1 c c\nB v6 o3 l1 e e";
    let path = out.to_str().unwrap();
    let base = ["render", "-", "-o", path, "--rate", "8000", "--report"];
    let json_args = [base.as_slice(), &["--json"]].concat();
    let o = run(&base, src);
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains("トラック"), "{text}");
    let o = run(&json_args, src);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let tracks = v["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["name"], "A");
    // 強く弾いた A のほうが B より大きい
    assert!(tracks[0]["metrics"]["loud_db"].as_f64() > tracks[1]["metrics"]["loud_db"].as_f64());
    assert!(tracks[0]["rms_db"].as_f64() > tracks[1]["rms_db"].as_f64());
}

#[cfg(feature = "vgm")]
#[test]
fn render_writes_vgm_and_vgz_for_register_synths() {
    let dir = temp_dir("vgm");
    let src = "#synth ay-3-8912\n#title demo\nA t120 o4 c2 * d2";
    let vgm = dir.join("song.vgm");
    let o = run(&["render", "-", "-o", vgm.to_str().unwrap()], src);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let plain = std::fs::read(&vgm).unwrap();
    assert_eq!(&plain[0..4], b"Vgm ");
    // .vgz は gzip（先頭 1f 8b）。--vgm-gzip なら .vgm の名前でも gzip にする
    let vgz = dir.join("song.vgz");
    assert_eq!(
        run(&["render", "-", "-o", vgz.to_str().unwrap()], src)
            .status
            .code(),
        Some(0)
    );
    assert_eq!(&std::fs::read(&vgz).unwrap()[0..2], &[0x1f, 0x8b]);
    let gz = dir.join("gz.vgm");
    assert_eq!(
        run(
            &["render", "-", "-o", gz.to_str().unwrap(), "--vgm-gzip"],
            src
        )
        .status
        .code(),
        Some(0)
    );
    assert_eq!(&std::fs::read(&gz).unwrap()[0..2], &[0x1f, 0x8b]);
    // レジスタを持たない音源はエラー
    let bad = run(
        &["render", "-", "-o", dir.join("x.vgm").to_str().unwrap()],
        "A o4 c",
    );
    assert_ne!(bad.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("VGM"));
}

fn write_tones(dir: &std::path::Path, name: &str) {
    std::fs::write(
        dir.join("pikopiko-tones.toml"),
        format!(
            "name = \"{name}\"\nsynth = \"basic\"\nversion = \"0.1.0\"\n[description]\nen = \"mine\"\n[kinds.lead.description]\nen = \"lead\"\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("lead.mml"), "$mine = @0\n").unwrap();
}

#[test]
fn tones_option_resolves_user_library_and_lists_it() {
    let dir = temp_dir("tones");
    write_tones(&dir, "mytones");
    let d = dir.to_str().unwrap();
    let src = "#include \"@mytones/lead\"\nA $mine c";
    assert_eq!(run(&["check", "-"], src).status.code(), Some(1));
    assert_eq!(
        run(&["check", "-", "--tones", d], src).status.code(),
        Some(0)
    );
    let o = run(&["library", "--json", "--tones", d, "mytones"], "");
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("\"source\":\"user\"") || out.contains("\"source\": \"user\""),
        "{out}"
    );
}

#[test]
fn tones_option_reports_broken_manifest_in_each_language() {
    let dir = temp_dir("tones-bad");
    std::fs::write(dir.join("pikopiko-tones.toml"), "name = ").unwrap();
    let d = dir.to_str().unwrap();
    let en = run_in("en", &["check", "-", "--tones", d], "A c");
    let ja = run_in("ja", &["check", "-", "--tones", d], "A c");
    assert_ne!(en.status.code(), Some(0));
    let (e, j) = (
        String::from_utf8_lossy(&en.stderr).to_string(),
        String::from_utf8_lossy(&ja.stderr).to_string(),
    );
    assert!(e.is_ascii(), "{e}");
    assert!(!j.is_ascii(), "{j}");
}

/// `library --check`：誤りは終了コード 1、警告だけなら 0。名前の重なり・解析の誤り・重複・音源がない・
/// 説明の抜けを知らせ、`--json` は `level`・`at`・`message` の配列。
#[test]
fn library_check_reports_errors_and_warnings() {
    let json = |d: &str| -> serde_json::Value {
        let o = run_in("en", &["library", "--check", d, "--json"], "");
        serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(&o)))
    };
    // 説明のある普通の音色集：誤りなし
    let ok = temp_dir("lib-check-ok");
    write_tones(&ok, "mytones");
    let o = run_in("en", &["library", "--check", ok.to_str().unwrap()], "");
    assert_ne!(o.status.code(), Some(2), "{}", stdout(&o));
    assert!(stdout(&o).contains("1 tone(s) checked"), "{}", stdout(&o));
    let all = json(ok.to_str().unwrap());
    assert!(
        all.as_array()
            .unwrap()
            .iter()
            .all(|f| f["level"] != "error"),
        "{all}"
    );

    // 組み込みと同じ名前・同じ音色を 2 回・解析できない音色・知らない音源
    let bad = temp_dir("lib-check-bad");
    std::fs::write(
        bad.join("pikopiko-tones.toml"),
        "name = \"va\"\nsynth = \"nothing\"\nversion = \"0.1.0\"\n[kinds.lead]\n",
    )
    .unwrap();
    std::fs::write(
        bad.join("lead.mml"),
        "$a = @0\n$a = @0\n$b = @0 %nothing=1\n",
    )
    .unwrap();
    let o = run_in("en", &["library", "--check", bad.to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    let out = stdout(&o);
    assert!(out.contains("error: @va"), "{out}");
    assert!(out.contains("nothing"), "{out}");
    let all = json(bad.to_str().unwrap());
    let all = all.as_array().unwrap();
    assert!(
        all.iter()
            .any(|f| f["at"] == "@va/lead $a" && f["level"] == "error"),
        "{all:?}"
    );
    assert!(
        all.iter()
            .all(|f| f["message"].as_str().unwrap().is_ascii()),
        "{all:?}"
    );
}

/// `dx7` は DX7 のパッチを `@15` の音色にして出し、その行で曲が通る。名前の一覧・番号の指定・誤りも見る。
#[cfg(feature = "va")]
#[test]
fn dx7_converts_a_patch_to_a_tone_that_compiles() {
    // 詰めた 1 ボイス（128 バイト。先頭が OP6）：アルゴリズム 5（番号 4）、全オペレーターの出力 90、OP1 は 99
    let mut b = [0u8; 128];
    for i in 0..6 {
        let o = &mut b[i * 17..i * 17 + 17];
        o[0..4].copy_from_slice(&[99, 60, 50, 40]);
        o[4..8].copy_from_slice(&[99, 99, 99, 0]);
        o[12] = 7 << 3;
        o[14] = 90;
        o[15] = 1 << 1;
    }
    b[5 * 17 + 14] = 99;
    b[110] = 4;
    b[118..128].copy_from_slice(b"E.PIANO 1 ");
    let dir = std::env::temp_dir().join(format!("pikopiko-dx7-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("voice.syx");
    std::fs::write(&path, b).unwrap();
    let p = path.to_str().unwrap();

    let mml = stdout(&run(&["dx7", p], ""));
    assert!(
        mml.contains("$e_piano_1 = @15 %fmx_ops=6 %fmx_algo=36"),
        "{mml}"
    );
    let song = format!("#synth va\n{mml}A $e_piano_1 o4 c\n");
    assert_eq!(run(&["check", "-"], &song).status.code(), Some(0), "{song}");

    assert!(stdout(&run(&["dx7", p, "--list"], "")).contains("1: E.PIANO 1（アルゴリズム 5）"));
    assert!(stdout(&run(&["dx7", p, "--name", "ep"], "")).contains("$ep = @15"));
    let o = run(&["dx7", p, "--voice", "2"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("1 から 1"));
    // 英語の表示でも文が出る
    let en = stdout(&run_in("en", &["dx7", p, "--list"], ""));
    assert!(en.contains("1: E.PIANO 1 (algorithm 5)"), "{en}");
    // DX7 のデータでないファイル
    std::fs::write(dir.join("bad.syx"), [1u8, 2, 3]).unwrap();
    let o = run(&["dx7", dir.join("bad.syx").to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&o.stderr).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--synth-def`：定義ファイルの派生音源を `#synth` で使え、チャンネル数の制限が診断になり、
/// `synths` に出る。壊れた定義・土台がない定義は終了コード 2 で、表示の言語だけの文になる。
#[test]
fn synth_def_registers_derived_synth() {
    let dir = temp_dir("synthdef");
    let f = dir.join("synths.toml");
    std::fs::write(
        &f,
        "[[synth]]\nname = \"mygame\"\nbase = \"basic\"\nchannels = 2\ntones = [0, 1]\n[synth.description]\nen = \"my game\"\n",
    )
    .unwrap();
    let f = f.to_str().unwrap();
    let ok = "#synth mygame\nA c\nB d";
    assert_eq!(
        run(&["--synth-def", f, "check", "-"], ok).status.code(),
        Some(0)
    );
    // 指定がなければ音源がない
    assert_ne!(run(&["check", "-"], ok).status.code(), Some(0));
    // チャンネル数の外は、土台と同じ診断
    let over = run(
        &["--synth-def", f, "check", "-"],
        "#synth mygame\nA c\nB d\nC e",
    );
    assert_eq!(over.status.code(), Some(1));
    let err = String::from_utf8_lossy(&over.stderr).to_string();
    assert!(err.contains("E0503"), "{err}");
    // 環境変数でも指定できる
    let o = Command::new(env!("CARGO_BIN_EXE_pikopiko"))
        .args(["check", "-"])
        .env("PIKOPIKO_SYNTHS", f)
        .env("PIKOPIKO_LANG", "en")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(o.status.code().is_some());
    let list = run_in("en", &["--synth-def", f, "synths"], "");
    assert!(stdout(&list).contains("mygame"), "{}", stdout(&list));
}

#[test]
fn synth_def_errors_are_in_one_language() {
    let dir = temp_dir("synthdef-bad");
    let f = dir.join("bad.toml");
    std::fs::write(&f, "[[synth]]\nname = \"x\"\nbase = \"nope\"\n").unwrap();
    let f = f.to_str().unwrap();
    let en = run_in("en", &["--synth-def", f, "synths"], "");
    let ja = run_in("ja", &["--synth-def", f, "synths"], "");
    assert_eq!(en.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&en.stderr).is_ascii());
    assert!(!String::from_utf8_lossy(&ja.stderr).is_ascii());
}
