//! 言語サーバー `pikopiko-lsp`（`lsp` 機能）：実行ファイルを標準入出力でつないだ初期化から終わりまでの
//! 流れ、コマンドラインの引数と終了コード、文言（`locales/<言語>/lsp.ftl`）。
#![cfg(feature = "lsp")]

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use pikopiko::lang::LANGUAGES;
use pikopiko_cli::LOCALES;
use serde_json::{json, Value};

fn exe() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_pikopiko-lsp"));
    c.env("PIKOPIKO_LANG", "en");
    c
}

fn frame(v: &Value) -> Vec<u8> {
    let body = v.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// `Content-Length` の枠の 1 つのメッセージを読む。
fn read_message(r: &mut impl BufRead) -> Value {
    let mut len = 0;
    loop {
        let mut line = String::new();
        r.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(n) = line.strip_prefix("Content-Length: ") {
            len = n.parse().unwrap();
        }
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[test]
fn initialize_open_hover_and_exit_over_stdio() {
    let mut child = exe()
        .arg("--stdio")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"capabilities": {}}})))
        .unwrap();
    let init = read_message(&mut out);
    assert_eq!(init["id"], 1);
    assert_eq!(init["result"]["serverInfo"]["name"], "pikopiko-lsp");
    stdin
        .write_all(&frame(
            &json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        ))
        .unwrap();
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
            "textDocument": {"uri": "untitled:a.mml", "languageId": "mml", "version": 1, "text": "A o4 c"}
        }})))
        .unwrap();
    let diags = read_message(&mut out);
    assert_eq!(diags["method"], "textDocument/publishDiagnostics");
    stdin
        .write_all(&frame(
            &json!({"jsonrpc": "2.0", "id": 2, "method": "textDocument/hover", "params": {
                "textDocument": {"uri": "untitled:a.mml"}, "position": {"line": 0, "character": 2}
            }}),
        ))
        .unwrap();
    let hover = read_message(&mut out);
    assert!(hover["result"]["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("Octave"));
    stdin
        .write_all(&frame(
            &json!({"jsonrpc": "2.0", "id": 3, "method": "shutdown"}),
        ))
        .unwrap();
    assert_eq!(read_message(&mut out)["id"], 3);
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})))
        .unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
}

#[test]
fn help_version_and_usage_errors() {
    let help = exe().arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: pikopiko-lsp"));
    // `--lang` は `--help` の前でも後ろでも効く
    for args in [["--lang", "ja", "--help"], ["--help", "--lang", "ja"]] {
        let ja = exe().args(args).output().unwrap();
        assert!(String::from_utf8_lossy(&ja.stdout).contains("使い方"));
    }
    let bad_ja = exe().args(["--nope", "--lang=ja"]).output().unwrap();
    assert!(String::from_utf8_lossy(&bad_ja.stderr).contains("知らない引数"));
    let v = exe().arg("-V").output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&v.stdout).trim(),
        format!("pikopiko-lsp {}", env!("CARGO_PKG_VERSION"))
    );
    let bad = exe().arg("--nope").output().unwrap();
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("unknown argument `--nope`"));
    let bad_lang = exe().args(["--lang", "xx"]).output().unwrap();
    assert_eq!(bad_lang.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_lang.stderr).contains("`xx`"));
}

/// `args` で起動し、`text` を開いて最初の診断の数を返す。
fn diagnostics_count(args: &[&str], text: &str) -> usize {
    let mut child = exe()
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let init =
        json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"capabilities": {}}});
    stdin.write_all(&frame(&init)).unwrap();
    read_message(&mut out);
    stdin
        .write_all(&frame(
            &json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        ))
        .unwrap();
    let open = json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {
        "textDocument": {"uri": "untitled:a.mml", "languageId": "mml", "version": 1, "text": text}
    }});
    stdin.write_all(&frame(&open)).unwrap();
    let n = read_message(&mut out)["params"]["diagnostics"]
        .as_array()
        .unwrap()
        .len();
    stdin
        .write_all(&frame(
            &json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
        ))
        .unwrap();
    read_message(&mut out);
    stdin
        .write_all(&frame(&json!({"jsonrpc": "2.0", "method": "exit"})))
        .unwrap();
    drop(stdin);
    assert!(child.wait().unwrap().success());
    n
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pikopiko-lsp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn tones_option_reads_a_user_tone_library() {
    let d = temp_dir("tones");
    std::fs::write(
        d.join("pikopiko-tones.toml"),
        "name = \"mytones\"\nsynth = \"basic\"\nversion = \"0.1.0\"\n[kinds.lead.description]\nen = \"lead\"\n",
    )
    .unwrap();
    std::fs::write(d.join("lead.mml"), "$thump = @0\n").unwrap();
    let src = "#include \"@mytones/lead\"\nA $thump c4";
    assert!(diagnostics_count(&[], src) > 0);
    let dir = d.to_str().unwrap();
    assert_eq!(diagnostics_count(&["--tones", dir], src), 0);
    assert_eq!(diagnostics_count(&[&format!("--tones={dir}")], src), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn synth_def_option_registers_a_derived_synth() {
    let d = temp_dir("synthdef");
    let f = d.join("synths.toml");
    std::fs::write(
        &f,
        "[[synth]]\nname = \"mygame\"\nbase = \"basic\"\nchannels = 2\n",
    )
    .unwrap();
    let src = "#synth mygame\nA c4\nB e4";
    assert!(diagnostics_count(&[], src) > 0);
    let file = f.to_str().unwrap();
    assert_eq!(diagnostics_count(&["--synth-def", file], src), 0);
    // チャンネル数の上限は土台の診断になる
    assert!(diagnostics_count(&["--synth-def", file], "#synth mygame\nA c4\nB e4\nC g4") > 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn defs_option_errors_exit_with_2() {
    let missing = exe().arg("--tones").output().unwrap();
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("`--tones` needs a value"));
    let d = temp_dir("bad");
    let bad_tones = exe()
        .args(["--tones", d.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(bad_tones.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_tones.stderr).contains("tone library"));
    let bad_def = exe()
        .args(["--synth-def", d.join("none.toml").to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(bad_def.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad_def.stderr).contains("synth definition file"));
    let _ = std::fs::remove_dir_all(&d);
}

/// 埋め込んだ `.ftl`（`locales/<言語>/lsp.ftl`）の中身。
fn source(lang: &str) -> &'static str {
    LOCALES
        .resources
        .iter()
        .find(|(l, _)| *l == lang)
        .and_then(|(_, files)| files.iter().find(|(n, _)| n.ends_with("lsp.ftl")))
        .map(|(_, s)| *s)
        .unwrap_or_else(|| panic!("{lang}/lsp.ftl がない"))
}

fn keys(src: &str) -> Vec<&str> {
    let mut k: Vec<&str> = src
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with([' ', '\t']))
        .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim()))
        .filter(|k| !k.is_empty())
        .collect();
    k.sort();
    k
}

#[test]
fn every_language_has_the_same_keys_and_english_has_no_japanese() {
    let base = keys(source("en"));
    assert!(base.iter().all(|k| k.starts_with("lsp-")));
    for (tag, _) in LANGUAGES {
        assert_eq!(keys(source(tag)), base, "{tag}/lsp.ftl のキーが en と違う");
    }
    assert!(!source("en")
        .lines()
        .filter(|l| !l.starts_with('#'))
        .any(|l| l.chars().any(|c| ('\u{3040}'..='\u{9fff}').contains(&c))));
}
