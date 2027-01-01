//! `render_mml`：書き出し先のフォルダー、CLI と同じステム、長さの上限。

use super::*;

#[test]
fn render_writes_only_into_the_out_dir() {
    let dir = temp_dir("render");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "render_mml",
        json!({"mml": "A t200 @3 v15 o5 l8 c e g >c", "sample_rate": 22050,
               "name": "proto", "include_audio": true}),
    );
    assert_eq!(r["isError"], false, "{r}");
    let render = &structured(&r)["render"];
    let path = PathBuf::from(render["path"].as_str().unwrap());
    assert_eq!(path.parent().unwrap(), std::path::absolute(&dir).unwrap());
    assert!(!path.to_str().unwrap().starts_with(r"\\?\"), "{path:?}");
    let wav = std::fs::read(&path).unwrap();
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(render["bytes"].as_u64().unwrap() as usize, wav.len());
    assert_eq!(render["stats"]["silent"], false);
    // 音声の埋め込み
    let kinds: Vec<&str> = r["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["text", "audio"]);
    assert_eq!(r["content"][1]["mimeType"], "audio/wav");
    // フォルダの外へ出る名前は断られ、何も書かれない
    let bad = c.call("render_mml", json!({"mml": "A c", "name": "../escape"}));
    assert_eq!(bad["isError"], true);
    assert!(!dir.parent().unwrap().join("escape.wav").exists());
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// MCP の `stems` とトラックごとの数値は、コマンドラインの `render --stems --report` と同じ部品で作るので、
/// 同じ曲・同じ設定なら同じファイル（バイト単位）と同じ数値になる。
#[cfg(feature = "cli")]
#[test]
fn render_stems_match_the_cli() {
    let dir = temp_dir("stems-cli");
    let cli_dir = dir.join("cli");
    std::fs::create_dir_all(&cli_dir).unwrap();
    let src = "A t120 o4 @2 v15 c2 e2\nC t120 o2 @3 v12 g2 c2";
    let out = cli_dir.join("song.wav");
    let mut cli = Command::new(env!("CARGO_BIN_EXE_pikopiko"))
        .args(["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"])
        .args(["--fade", "0.5", "--lufs", "-16", "--report", "--json"])
        .args(["--stems", cli_dir.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    cli.stdin.take().unwrap().write_all(src.as_bytes()).unwrap();
    let o = cli.wait_with_output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let report: Value = serde_json::from_slice(&o.stdout).unwrap();

    let mcp_dir = dir.join("mcp");
    let mut c = Client::start(&mcp_dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "render_mml",
        json!({"mml": src, "sample_rate": 8000, "fade": 0.5, "lufs": -16.0,
               "name": "song", "stems": true}),
    );
    assert_eq!(r["isError"], false, "{r}");
    let render = &structured(&r)["render"];
    assert_eq!(render["sections"]["tracks"], report["tracks"]);
    for file in ["song.wav", "song_A.wav", "song_C.wav"] {
        assert_eq!(
            std::fs::read(mcp_dir.join(file)).unwrap(),
            std::fs::read(cli_dir.join(file)).unwrap(),
            "{file}"
        );
    }
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn max_seconds_limits_the_render() {
    let dir = temp_dir("max");
    let mut c = Client::start_with(&dir, &["--max-seconds", "1"]);
    c.initialize("2025-06-18");
    let r = c.call("render_mml", json!({"mml": "A t60 c1"}));
    assert_eq!(r["isError"], true, "{r}");
    assert!(structured(&r)["error"].as_str().unwrap().contains("上限"));
    assert!(!dir.exists(), "断った呼び出しでは何も作らない");
    // 上限の内側なら書ける
    let r = c.call("render_mml", json!({"mml": "A t240 c4"}));
    assert_eq!(r["isError"], false, "{r}");
    assert!(dir.exists());
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}
