//! 起動の引数：使い方と誤りの文（英語・日本語）、終了コード。

use super::*;

#[test]
fn command_line_in_english_and_japanese() {
    let help = |lang: &str| {
        let out = Command::new(BIN)
            .arg("--help")
            .env("PIKOPIKO_LANG", lang)
            .output()
            .unwrap();
        assert!(out.status.success());
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let en = help("en");
    assert!(en.contains("Usage:") && en.contains("--out-dir"), "{en}");
    assert!(en.contains("\"mcpServers\""), "{en}");
    let ja = help("ja");
    assert!(
        ja.contains("使い方:")
            && ja.contains("ここ以外には書かない")
            && ja.contains("PIKOPIKO_MCP_LOCALIZE_SCHEMA"),
        "{ja}"
    );
    let err = |lang: &str| {
        let out = Command::new(BIN)
            .arg("--nope")
            .env("PIKOPIKO_LANG", lang)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        String::from_utf8_lossy(&out.stderr).trim().to_string()
    };
    // 使い方の誤りは clap が見つけ、lingokit が表示の言語で出す
    assert!(
        err("en").starts_with("error: unexpected argument '--nope'"),
        "{}",
        err("en")
    );
    assert!(
        err("ja").starts_with("エラー: 想定外の引数 '--nope' があります"),
        "{}",
        err("ja")
    );
}

#[test]
fn command_line() {
    let out = Command::new(BIN).arg("--help").output().unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("--out-dir"));
    let out = Command::new(BIN).arg("--version").output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("pikopiko-mcp "));
    for bad in [
        vec!["--nope"],
        vec!["--out-dir"],
        vec!["--max-seconds", "abc"],
        vec!["--max-seconds", "-3"],
    ] {
        let out = Command::new(BIN).args(&bad).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{bad:?}");
        assert!(out.stdout.is_empty(), "{bad:?}: 標準出力は使わない");
        assert!(!out.stderr.is_empty());
    }
}

/// `--http` の引数の誤りは、起動する前に使い方の誤り（終了コード 2）になり、表示の言語だけの文になる
/// （ループバックでないアドレスにトークンがない、アドレスが読めない、`mcp-http` 機能がないビルド）。
#[test]
fn http_option_errors_exit_2_in_one_language() {
    for (args, lang) in [
        (vec!["--http", "0.0.0.0:1"], "en"),
        (vec!["--http", "0.0.0.0:1"], "ja"),
        (vec!["--http", "not-an-address"], "en"),
        (
            vec!["--http", "127.0.0.1:0", "--max-concurrency", "0"],
            "en",
        ),
    ] {
        let o = Command::new(BIN)
            .args(&args)
            .env("PIKOPIKO_LANG", lang)
            .env_remove("PIKOPIKO_MCP_TOKEN")
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(err.is_ascii(), lang == "en", "{lang}: {err}");
    }
}
