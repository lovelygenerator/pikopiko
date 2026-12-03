//! 実行ファイル `pikopiko-mcp` を起動して、標準入出力で MCP（JSON-RPC）をやり取りして確かめる。
#![cfg(feature = "mcp")]

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_pikopiko-mcp");
const TIMEOUT: Duration = Duration::from_secs(30);

struct Client {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next_id: u64,
}

impl Client {
    fn start(out_dir: &Path) -> Client {
        Client::start_with(out_dir, &[])
    }

    fn start_with(out_dir: &Path, extra: &[&str]) -> Client {
        Client::start_in("ja", out_dir, extra)
    }

    /// AI が読む文の言語（`PIKOPIKO_LANG`）を決めて起動する。ほかのテストは日本語で確かめる。
    /// ツールの説明と案内も表示の言語にする（`PIKOPIKO_MCP_LOCALIZE_SCHEMA=true`）。
    fn start_in(lang: &str, out_dir: &Path, extra: &[&str]) -> Client {
        Client::spawn(lang, out_dir, extra, true)
    }

    /// `localize_schema` が偽なら、ツールの説明と案内を既定（英語）のままにして起動する。
    fn spawn(lang: &str, out_dir: &Path, extra: &[&str], localize_schema: bool) -> Client {
        let mut cmd = Command::new(BIN);
        cmd.args(["--out-dir", out_dir.to_str().unwrap()])
            .args(extra)
            .env("PIKOPIKO_LANG", lang);
        if localize_schema {
            cmd.env("PIKOPIKO_MCP_LOCALIZE_SCHEMA", "true");
        } else {
            cmd.env_remove("PIKOPIKO_MCP_LOCALIZE_SCHEMA");
        }
        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .expect("pikopiko-mcp を起動できない");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Client {
            child,
            stdin,
            lines: rx,
            next_id: 1,
        }
    }

    fn send(&mut self, v: &Value) {
        let stdin = self.stdin.as_mut().expect("stdin は閉じていない");
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}));
    }

    /// 要求を送って、同じ id の返事を待つ。標準出力の行はすべて JSON でなければならない。
    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let start = Instant::now();
        loop {
            let left = TIMEOUT.saturating_sub(start.elapsed());
            let line = self
                .lines
                .recv_timeout(left)
                .unwrap_or_else(|_| panic!("{method} の返事が来ない"));
            let v: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("標準出力に JSON でない行: {line:?} ({e})"));
            if v["id"] == json!(id) {
                return v;
            }
        }
    }

    fn initialize(&mut self, protocol: &str) -> Value {
        let r = self.request(
            "initialize",
            json!({
                "protocolVersion": protocol,
                "capabilities": {},
                "clientInfo": {"name": "test", "version": "0"}
            }),
        );
        self.notify("notifications/initialized", json!({}));
        r
    }

    /// ツールを呼んで `result` を返す。
    fn call(&mut self, name: &str, arguments: Value) -> Value {
        let r = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        assert!(r.get("error").is_none(), "{name}: {r}");
        r["result"].clone()
    }

    /// 標準入力を閉じて、終了コードを返す。
    fn finish(mut self) -> Option<i32> {
        drop(self.stdin.take());
        let start = Instant::now();
        loop {
            if let Some(st) = self.child.try_wait().unwrap() {
                return st.code();
            }
            if start.elapsed() > TIMEOUT {
                let _ = self.child.kill();
                panic!("標準入力を閉じても終了しない");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pikopiko-mcp-proto-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn structured(result: &Value) -> &Value {
    &result["structuredContent"]
}

#[test]
fn initialize_negotiates_every_protocol_version() {
    for v in ["2025-03-26", "2025-06-18", "2026-07-28"] {
        let mut c = Client::start(&temp_dir("init"));
        let r = c.initialize(v);
        let res = &r["result"];
        assert_eq!(res["serverInfo"]["name"], "pikopiko-mcp", "{v}: {r}");
        assert!(res["capabilities"]["tools"].is_object());
        assert!(res["protocolVersion"].is_string());
        let text = res["instructions"].as_str().unwrap();
        // 正規形（`@` の形と `{ }`）と和音を案内する
        for form in [
            "@env 名前",
            "@vib 名前",
            "@detune 名前",
            "{c e}4",
            "'c e g'4",
        ] {
            assert!(text.contains(form), "instructions に {form} がない");
        }
        for tool in [
            "get_spec",
            "check_mml",
            "describe_mml",
            "render_mml",
            "edit_timbre",
            "measure_tone",
            "get_tones",
        ] {
            assert!(text.contains(tool), "instructions に {tool} がない");
        }
        assert_eq!(c.finish(), Some(0));
    }
}

#[test]
fn lists_the_tools_with_schemas_and_annotations() {
    let mut c = Client::start(&temp_dir("list"));
    c.initialize("2025-06-18");
    let r = c.request("tools/list", json!({}));
    let tools = r["result"]["tools"].as_array().unwrap();
    let mut names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "build_mml",
            "check_mml",
            "describe_mml",
            "edit_timbre",
            "format_mml",
            "get_spec",
            "get_tones",
            "list_synths",
            "measure_tone",
            "render_mml"
        ]
    );
    for t in tools {
        let name = t["name"].as_str().unwrap();
        assert!(
            !t["description"].as_str().unwrap().is_empty(),
            "{name} に説明がない"
        );
        assert_eq!(t["inputSchema"]["type"], "object", "{name}");
        let needs_mml = !matches!(
            name,
            "get_spec" | "list_synths" | "measure_tone" | "get_tones"
        );
        assert_eq!(
            t["inputSchema"]["required"]
                .as_array()
                .is_some_and(|r| r.contains(&json!("mml"))),
            needs_mml,
            "{name}"
        );
        if needs_mml {
            let mml = &t["inputSchema"]["properties"]["mml"];
            assert_eq!(mml["type"], "string", "{name}");
            assert!(mml["description"].is_string(), "{name}: mml の説明");
        }
        // 書き出しをするのは render_mml と measure_tone（試聴の WAV）だけ
        assert_eq!(
            t["annotations"]["readOnlyHint"],
            json!(!matches!(name, "render_mml" | "measure_tone")),
            "{name}"
        );
    }
    // 取扱説明書がすべてのツールを説明している
    let guide = include_str!("../../../docs/guide/10-ai.md");
    for name in &names {
        assert!(
            guide.contains(&format!("`{name}`")),
            "取扱説明書（docs/guide/10-ai.md）に {name} がない"
        );
    }
    assert_eq!(c.finish(), Some(0));
}

#[test]
fn spec_and_synths() {
    let mut c = Client::start(&temp_dir("spec"));
    c.initialize("2025-06-18");
    let spec = c.call("get_spec", json!({}));
    let text = spec["content"][0]["text"].as_str().unwrap();
    assert_eq!(text, pikopiko::SPEC);
    let synths = c.call("list_synths", json!({}));
    assert_eq!(structured(&synths)["synths"][1]["name"], "ay-3-8912");
    // content のテキストと structuredContent は同じ内容
    let again: Value =
        serde_json::from_str(synths["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(&again, structured(&synths));
    assert_eq!(c.finish(), Some(0));
}

/// 診断の修正候補を MML に当てはめる（1行目からの列は1始まり、文字単位）。
/// 範囲をそのまま置き換えられる形の候補（`+`、小文字、`v15` など）だけを使う。
fn apply_suggestions(mml: &str, diagnostics: &[Value]) -> String {
    let mut lines: Vec<Vec<char>> = mml.lines().map(|l| l.chars().collect()).collect();
    let mut fixes: Vec<(usize, usize, usize, String)> = diagnostics
        .iter()
        .filter(|d| matches!(d["code"].as_str(), Some("E0102" | "E0104" | "E0301")))
        .filter_map(|d| {
            Some((
                d["span"]["line"].as_u64()? as usize - 1,
                d["span"]["col"].as_u64()? as usize - 1,
                d["span"]["len"].as_u64()? as usize,
                d["suggestion"].as_str()?.to_string(),
            ))
        })
        .collect();
    // 後ろから置き換えると、前の位置がずれない
    fixes.sort_by_key(|f| std::cmp::Reverse((f.0, f.1)));
    for (line, col, len, sug) in fixes {
        lines[line].splice(col..col + len, sug.chars());
    }
    lines
        .iter()
        .map(|l| l.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_ai_loop_write_check_fix_describe() {
    let mut c = Client::start(&temp_dir("loop"));
    c.initialize("2025-06-18");

    // 生成AIが書きがちな誤り：大文字のコマンド、`#` のシャープ、範囲外の音量
    let mut mml = String::from("A T120 L8 V99 C D E# F\nB O3 C2");
    let mut rounds = 0;
    loop {
        let r = c.call("check_mml", json!({"mml": mml}));
        assert_eq!(r["isError"], false, "check_mml は結果が答え: {r}");
        let v = structured(&r);
        if v["ok"] == true {
            break;
        }
        rounds += 1;
        assert!(rounds <= 3, "3回で直らない: {mml:?} / {v}");
        let diags = v["diagnostics"].as_array().unwrap();
        // どの診断にも code・位置・メッセージがある
        for d in diags {
            assert!(d["code"].as_str().unwrap().starts_with('E'));
            assert!(d["span"]["line"].as_u64().unwrap() >= 1);
            assert!(!d["message"].as_str().unwrap().is_empty());
        }
        let fixed = apply_suggestions(&mml, diags);
        assert_ne!(fixed, mml, "修正候補を当てても変わらない: {diags:?}");
        mml = fixed;
    }
    assert_eq!(mml, "A t120 l8 v15 c d e+ f\nB o3 c2");

    // 検査が通ったら、音域などを数値で確かめる
    let d = c.call("describe_mml", json!({"mml": mml}));
    assert_eq!(d["isError"], false);
    let info = &structured(&d)["info"];
    assert_eq!(info["tracks"][0]["note_count"], 4);
    assert_eq!(info["tracks"][0]["lowest_note"], "o4c");
    assert_eq!(info["tracks"][0]["highest_note"], "o4f");
    assert_eq!(info["tracks"][1]["name"], "B");
    assert_eq!(c.finish(), Some(0));
}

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

#[test]
fn bad_requests_do_not_kill_the_server() {
    let mut c = Client::start(&temp_dir("bad"));
    c.initialize("2025-06-18");
    // 知らないツール
    let r = c.request(
        "tools/call",
        json!({"name": "no_such_tool", "arguments": {}}),
    );
    assert!(r.get("error").is_some(), "{r}");
    // 必須の引数がない：プロトコルの誤りではなく、モデルが読んで直せるツールのエラーで返る
    let r = c.request("tools/call", json!({"name": "check_mml", "arguments": {}}));
    assert_eq!(r["result"]["isError"], true, "{r}");
    assert!(r["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("mml"));
    // 知らないメソッド
    let r = c.request("no/such/method", json!({}));
    assert_eq!(r["error"]["code"], -32601, "{r}");
    // その後も普通に使える
    let r = c.call("check_mml", json!({"mml": "A c"}));
    assert_eq!(structured(&r)["ok"], true);
    // 方言の打ち間違いは、AIが直せる文で返る
    let r = c.call("check_mml", json!({"mml": "A c", "dialect": "clasic"}));
    assert_eq!(r["isError"], true);
    assert!(structured(&r)["error"]
        .as_str()
        .unwrap()
        .contains("classic"));
    assert_eq!(c.finish(), Some(0));
}

#[test]
fn includes_are_passed_as_arguments() {
    let mut c = Client::start(&temp_dir("includes"));
    c.initialize("2025-06-18");
    let mml = "#include \"lib.mml\"\nA $riff";
    // サーバーはファイルを読まない。渡していない名前は E0601
    let r = c.call("check_mml", json!({ "mml": mml }));
    assert_eq!(structured(&r)["diagnostics"][0]["code"], "E0601");
    let r = c.call(
        "check_mml",
        json!({ "mml": mml, "includes": { "lib.mml": "$riff = c d e" } }),
    );
    assert_eq!(structured(&r)["ok"], true, "{r}");
    let r = c.call(
        "describe_mml",
        json!({ "mml": mml, "includes": { "lib.mml": "$riff = c d e" } }),
    );
    assert_eq!(structured(&r)["info"]["tracks"][0]["note_count"], 3, "{r}");
    // 読み込んだものの中の誤りには file が付く
    let r = c.call(
        "check_mml",
        json!({ "mml": mml, "includes": { "lib.mml": "$riff = c v99" } }),
    );
    assert_eq!(structured(&r)["diagnostics"][0]["file"], "lib.mml", "{r}");
    assert_eq!(c.finish(), Some(0));
}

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

/// va 機能つきのビルドでは、拡張音源 va を一覧に出し、検査・書き出しができる。
#[cfg(feature = "va")]
#[test]
fn va_synth_is_listed_and_renders() {
    let dir = temp_dir("va");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let synths = c.call("list_synths", json!({}));
    let names: Vec<&str> = structured(&synths)["synths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    assert_eq!(names[..4], ["basic", "ay-3-8912", "ym2149", "buzzer"]);
    let va = names.iter().position(|n| *n == "va").unwrap();
    // プリセットは macro の行を曲の先頭に書き、トラックで $名前 と呼ぶ
    let presets = &structured(&synths)["synths"][va]["presets"];
    let find = |name: &str| {
        presets
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["macro"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mml = format!(
        "#synth va\n{}\n{}\nA t138 $kick o1 [a4]2\nB $trance_pluck o4 l8 [c e g >c<]2",
        find("kick"),
        find("trance_pluck")
    );
    let mml = mml.as_str();
    let r = c.call("check_mml", json!({ "mml": mml }));
    assert_eq!(structured(&r)["ok"], true, "{r}");
    assert_eq!(structured(&r)["warnings"], 0, "{r}");
    let r = c.call("render_mml", json!({ "mml": mml }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(structured(&r)["render"]["stats"]["silent"], false, "{r}");
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// sfx 機能つきのビルドでは、効果音音源 sfx を一覧に出し、プリセットで検査・書き出しができる。
#[cfg(feature = "sfx")]
#[test]
fn sfx_synth_is_listed_and_renders() {
    let dir = temp_dir("sfx");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let synths = c.call("list_synths", json!({}));
    let list = structured(&synths)["synths"].as_array().unwrap().clone();
    let sfx = list.iter().find(|c| c["name"] == "sfx").expect("sfx");
    assert_eq!(sfx["tones"].as_array().unwrap().len(), 8);
    let macro_of = |name: &str| {
        sfx["presets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["macro"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mml = format!(
        "#synth sfx\n{}\n{}\nA $coin o4 c4 c4\nB $explosion_big r2 o3 c2",
        macro_of("coin"),
        macro_of("explosion_big")
    );
    let r = c.call("check_mml", json!({ "mml": mml }));
    assert_eq!(structured(&r)["ok"], true, "{r}");
    assert_eq!(structured(&r)["warnings"], 0, "{r}");
    let r = c.call("render_mml", json!({ "mml": mml }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(structured(&r)["render"]["stats"]["silent"], false, "{r}");
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// sfx-hd 機能つきのビルドでは、効果音音源 sfx-hd を一覧に出し、プリセットで検査・書き出しができる。
#[cfg(feature = "sfx-hd")]
#[test]
fn sfx_hd_synth_is_listed_and_renders() {
    let dir = temp_dir("sfx-hd");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let synths = c.call("list_synths", json!({}));
    let list = structured(&synths)["synths"].as_array().unwrap().clone();
    let hd = list.iter().find(|c| c["name"] == "sfx-hd").expect("sfx-hd");
    assert_eq!(hd["tones"].as_array().unwrap().len(), 10);
    let macro_of = |name: &str| {
        hd["presets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["name"] == name)
            .unwrap()["macro"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let mml = format!(
        "#synth sfx-hd\n{}\n{}\nA $hd_blaster o4 c4 c4\nB $hd_explosion_big r2 o3 c2",
        macro_of("hd_blaster"),
        macro_of("hd_explosion_big")
    );
    let r = c.call("check_mml", json!({ "mml": mml }));
    assert_eq!(structured(&r)["ok"], true, "{r}");
    assert_eq!(structured(&r)["warnings"], 0, "{r}");
    let r = c.call("render_mml", json!({ "mml": mml }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(structured(&r)["render"]["stats"]["silent"], false, "{r}");
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// かな・漢字を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars()
        .any(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}'))
}

#[test]
fn english_texts_for_the_ai() {
    let mut c = Client::start_in("en", &temp_dir("en"), &[]);
    let init = c.initialize("2025-06-18");
    let guide = init["result"]["instructions"].as_str().unwrap();
    assert_eq!(guide, pikopiko::report::tools::for_lang("en").guide);
    assert!(
        guide.contains("@env name") && guide.contains("'c e g'4"),
        "{guide}"
    );

    let r = c.request("tools/list", json!({}));
    for t in r["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        let d = t["description"].as_str().unwrap();
        assert!(!has_japanese(d), "{name} の説明が英語でない: {d}");
        for (prop, p) in t["inputSchema"]["properties"].as_object().unwrap() {
            let pd = p["description"].as_str().unwrap_or_default();
            assert!(!pd.is_empty() && !has_japanese(pd), "{name}.{prop}: {pd}");
        }
    }

    let spec = c.call("get_spec", json!({}));
    assert_eq!(spec["content"][0]["text"], pikopiko::SPEC_EN);

    // ツールのエラーの文は英語。診断の code と suggestion は言語によらず同じ
    let r = c.call("render_mml", json!({"mml": "A c", "loops": 99}));
    let err = r["structuredContent"]["error"].as_str().unwrap();
    assert!(err.starts_with("loops 99 is out of range"), "{err}");
    for err in tool_errors(&mut c) {
        assert!(!has_japanese(&err) && !err.contains("{ $"), "{err}");
    }
    let r = c.call("check_mml", json!({"mml": "A v99"}));
    let d = &r["structuredContent"]["diagnostics"][0];
    assert_eq!(d["code"], "E0301");
    assert_eq!(d["suggestion"], "v15");
    assert_eq!(c.finish(), Some(0));
}

/// `--lang` は `PIKOPIKO_LANG` より優先し、AI が読む文（instructions）もその言語になる。
#[test]
fn lang_option_overrides_the_environment() {
    let mut c = Client::start_in("en", &temp_dir("lang-opt"), &["--lang", "ja"]);
    let init = c.initialize("2025-06-18");
    assert_eq!(
        init["result"]["instructions"].as_str().unwrap(),
        pikopiko::report::tools::for_lang("ja").guide
    );
    assert_eq!(c.finish(), Some(0));

    let err = |args: &[&str]| {
        let out = Command::new(BIN)
            .args(args)
            .env("PIKOPIKO_LANG", "ja")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        String::from_utf8_lossy(&out.stderr).trim().to_string()
    };
    // 使い方の誤りも --lang の言語
    let e = err(&["--lang=en", "--nope"]);
    assert!(e.starts_with("error: unexpected argument '--nope'"), "{e}");
    // 対応しない言語は誤り（文は --lang を除いた決め方の言語）
    let e = err(&["--lang", "fr"]);
    assert!(
        e.starts_with("エラー: '--lang <LANG>' の値 'fr' は不正です"),
        "{e}"
    );
    let e = err(&["--max-seconds", "abc"]);
    assert_eq!(e, "pikopiko-mcp: --max-seconds の値 `abc` は正の数にする");
    assert!(!err(&["--lang"]).is_empty());
}

#[test]
fn japanese_texts_for_the_ai() {
    let mut c = Client::start(&temp_dir("ja"));
    let init = c.initialize("2025-06-18");
    assert_eq!(
        init["result"]["instructions"].as_str().unwrap(),
        pikopiko::report::tools::for_lang("ja").guide
    );
    // ツールと引数の説明も日本語（表 `tools-ja.ftl` から）
    let r = c.request("tools/list", json!({}));
    for t in r["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        let d = t["description"].as_str().unwrap();
        assert!(has_japanese(d), "{name} の説明が日本語でない: {d}");
        for (prop, p) in t["inputSchema"]["properties"].as_object().unwrap() {
            let pd = p["description"].as_str().unwrap_or_default();
            assert!(has_japanese(pd), "{name}.{prop}: {pd}");
        }
    }
    let spec = c.call("get_spec", json!({}));
    assert_eq!(spec["content"][0]["text"], pikopiko::SPEC);
    // ツールのエラーの文も日本語（`mcp-ja.ftl` から）
    for err in tool_errors(&mut c) {
        assert!(has_japanese(&err) && !err.contains("{ $"), "{err}");
    }
    assert_eq!(c.finish(), Some(0));
}

/// ツールと引数の説明・案内は、既定では表示の言語によらず英語（`PIKOPIKO_MCP_LOCALIZE_SCHEMA` が
/// 無いとき）。ツールの結果とエラーの文は表示の言語のまま。
#[test]
fn tool_descriptions_stay_in_english_by_default() {
    let mut c = Client::spawn("ja", &temp_dir("schema-en"), &[], false);
    let init = c.initialize("2025-06-18");
    assert_eq!(
        init["result"]["instructions"].as_str().unwrap(),
        pikopiko::report::tools::for_lang("en").guide
    );
    let r = c.request("tools/list", json!({}));
    for t in r["result"]["tools"].as_array().unwrap() {
        let name = t["name"].as_str().unwrap();
        let d = t["description"].as_str().unwrap();
        assert!(!has_japanese(d), "{name} の説明が英語でない: {d}");
    }
    let spec = c.call("get_spec", json!({}));
    assert_eq!(spec["content"][0]["text"], pikopiko::SPEC);
    for err in tool_errors(&mut c) {
        assert!(has_japanese(&err), "{err}");
    }
    assert_eq!(c.finish(), Some(0));
}

/// 引数や MML の誤りで、ツールが返すエラーの文（`error` の欄）をいろいろ集める。
fn tool_errors(c: &mut Client) -> Vec<String> {
    let calls = [
        ("check_mml", json!({"mml": "A c", "dialect": "nope"})),
        ("render_mml", json!({"mml": "A c", "sample_rate": 1})),
        ("render_mml", json!({"mml": "A c", "loops": 99})),
        ("render_mml", json!({"mml": "A c", "name": "a/b"})),
        ("render_mml", json!({"mml": "A v99"})),
        ("build_mml", json!({"mml": "A v99"})),
        ("describe_mml", json!({"mml": "A v99"})),
    ];
    calls
        .into_iter()
        .map(|(tool, args)| {
            let r = c.call(tool, args);
            r["structuredContent"]["error"]
                .as_str()
                .unwrap_or_else(|| panic!("{tool}: {r}"))
                .to_string()
        })
        .collect()
}

/// `edit_timbre` を JSON-RPC で呼べる：一覧を返し、つまみで書き換えた MML を返す。
#[cfg(feature = "va")]
#[test]
fn edit_timbre_over_the_protocol() {
    let mut c = Client::start(&temp_dir("timbre"));
    c.initialize("2025-06-18");
    let mml = "#synth va\nA @1 %cutoff=100 o5 c d e\n";
    let r = c.call("edit_timbre", json!({ "mml": mml }));
    assert_eq!(r["isError"], false, "{r}");
    assert_eq!(structured(&r)["timbres"][0]["target"], "A");
    let r = c.call(
        "edit_timbre",
        json!({ "mml": mml, "target": "A", "knobs": { "bright": 1 } }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    assert_eq!(v["timbre"]["params"]["cutoff"], 108);
    assert!(v["mml"].as_str().unwrap().contains("%cutoff=108"), "{v}");
    assert_eq!(c.finish(), Some(0));
}

/// `measure_tone` の折り返し（`alias`）と参照音（`reference`）。参照音は `--ref-dir` の直下だけを読む。
#[test]
fn measure_tone_with_alias_and_reference() {
    let dir = temp_dir("tone-ref");
    let refs = dir.join("refs");
    std::fs::create_dir_all(&refs).unwrap();
    // 参照音のフォルダーがなければ reference はエラー
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "a.wav" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("--ref-dir"), "{r}");
    // alias を選べば折り返しも返す（選ばなければ返さない）
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "ref_src" }),
    );
    let v = structured(&r);
    assert!(v["tone"]["metrics"]["motion"].is_number(), "{v}");
    assert!(v["tone"]["metrics"].get("alias_db").is_none(), "{v}");
    let wav = std::path::PathBuf::from(v["path"].as_str().unwrap());
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "alias": true }),
    );
    assert!(
        structured(&r)["tone"]["metrics"]["alias_db"].is_number(),
        "{r}"
    );
    assert_eq!(c.finish(), Some(0));

    // 試聴の音を参照にすると、同じ音色の距離は 0
    std::fs::copy(&wav, refs.join("lead.wav")).unwrap();
    let mut c = Client::start_with(&dir, &["--ref-dir", refs.to_str().unwrap()]);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "lead.wav",
                "reference_release": 3.0, "reference_note": "e5" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["comparison"]["distance"], 0.0, "{v}");
    assert!(v["reference"]["loud_db"].is_number(), "{v}");
    // フォルダーの外は読まない
    for name in ["../refs/lead.wav", "/etc/passwd", "..", "sub/lead.wav"] {
        let r = c.call(
            "measure_tone",
            json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": name }),
        );
        assert_eq!(r["isError"], true, "{name}: {r}");
        assert!(r.to_string().contains("直下のファイル名"), "{name}: {r}");
    }
    // WAV でないもの・ないファイル・音名の誤り
    std::fs::write(refs.join("x.wav"), b"hello").unwrap();
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "x.wav" }),
    );
    assert!(r.to_string().contains("WAV ではない"), "{r}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "none.wav" }),
    );
    assert!(r.to_string().contains("読めない"), "{r}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "lead.wav",
                "reference_note": "x9" }),
    );
    assert!(r.to_string().contains("x9"), "{r}");
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `measure_tone` を JSON-RPC で呼べる：音色を試聴フレーズで鳴らして測り、試聴の WAV を書く。
#[test]
fn measure_tone_over_the_protocol() {
    let dir = temp_dir("tone");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "my_lead" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    assert_eq!(v["tone"]["category"], "lead");
    assert!(v["tone"]["metrics"]["loud_db"].as_f64().unwrap() < 0.0);
    // basic には %gain がないので、音量の直し方は返さず、音量は外れに入れない
    assert!(v["tone"].get("gain").is_none(), "{v}");
    assert!(v["tone"].get("gain_factor").is_none(), "{v}");
    assert!(
        !v["tone"]["deviations"].to_string().contains("loud_db"),
        "{v}"
    );
    assert!(std::path::Path::new(v["path"].as_str().unwrap()).exists());
    assert!(v["path"].as_str().unwrap().ends_with("my_lead.wav"));
    assert!(v["tone"]["similar"].is_array());
    // 知らない種類は、使える種類を添えたエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "piano", "timbre": "@1" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("lead, pluck"), "{r}");
    // 音色の誤りは診断つきのエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1 %nope=1", "synth": "basic" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    // 定義の行を先に置ける（basic の音色は @env を名前で呼ぶ）
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "@env p = 15 12 9 6 3 0\n$p = @1 @env p", "synth": "basic" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    // 音色集の音色は名前だけで測れる（読み込みはサーバーが足す）
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "$pulse_pluck", "synth": "basic" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert!(
        v["tone"]["mml"]
            .as_str()
            .unwrap()
            .contains("#include \"@basic/pluck\""),
        "{v}"
    );
    assert_eq!(v["tone"]["similar"][0]["name"], "pulse_pluck");
    assert_eq!(v["tone"]["similar"][0]["distance"], 0.0);
    // YM2149 でも AY の音色集の音色を名前だけで測れる
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "$ay_lead", "synth": "ym2149" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    assert!(structured(&r)["tone"]["mml"]
        .as_str()
        .unwrap()
        .contains("#include \"@ay/lead\""));
    // 試聴のファイルは MP3 でも書ける。知らない形式は、使える形式を添えたエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "my_lead", "format": "mp3" }),
    );
    if cfg!(feature = "mp3") {
        assert_eq!(r["isError"], false, "{r}");
        let path = structured(&r)["path"].as_str().unwrap().to_string();
        assert!(path.ends_with("my_lead.mp3"), "{path}");
        let b = std::fs::read(&path).unwrap();
        assert_eq!(b[0], 0xFF);
    } else {
        assert_eq!(r["isError"], true, "{r}");
    }
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "format": "ogg" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("wav, mp3"), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `va` では、目安の音量にそろえる `%gain` の値（`gain`）を返す。数値は短い 10 進で書く。
#[cfg(feature = "va")]
#[test]
fn measure_tone_suggests_gain_for_va() {
    let mut c = Client::start(&temp_dir("tone_va"));
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "@12 %fm_ratio=350 %fm_index=40 %decay=20 %sustain=0 %release=12 %cutoff=90 %rev=30 %dly=25" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    let factor = v["tone"]["gain_factor"].as_f64().unwrap();
    let gain = v["tone"]["gain"].as_u64().unwrap();
    // %gain を書いていなければ既定値 100 に掛ける
    assert_eq!(gain, (100.0 * factor).round() as u64, "{v}");
    // 書いた %gain に掛ける
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": format!("@12 %fm_ratio=350 %fm_index=40 %decay=20 %sustain=0 %release=12 %cutoff=90 %rev=30 %dly=25 %gain={gain}") }),
    );
    let v = structured(&r);
    assert!(v["tone"]["gain_db"].as_f64().unwrap().abs() < 0.5, "{v}");
    // 小数は f32 の最後の桁を出さない（2.5999999046 ではなく 2.6）
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(!text.contains("99999"), "{text}");
    assert!(!text.contains("00000"), "{text}");
    assert_eq!(c.finish(), Some(0));
}

/// 層のある音色（定義の行ごと渡す）では、層ごとの `%gain` の提案（`layer_gains`）も返す。
/// 層のない音色では出さない。
#[cfg(feature = "va")]
#[test]
fn measure_tone_suggests_gain_of_layers() {
    let mut c = Client::start(&temp_dir("tone_layers"));
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pad", "timbre": "@layer warm = @3 %attack=40 %release=60 %gain=40\n@1 %attack=40 %release=60 %gain=30 @layer2 warm" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    let layers = v["tone"]["layer_gains"].as_array().expect("layer_gains");
    assert_eq!(layers.len(), 1, "{v}");
    assert_eq!(layers[0]["layer"], 2, "{v}");
    let factor = v["tone"]["gain_factor"].as_f64().unwrap();
    let gain = layers[0]["gain"].as_u64().unwrap();
    assert!(gain.abs_diff((40.0 * factor).round() as u64) <= 1, "{v}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pad", "timbre": "@1 %attack=40 %release=60" }),
    );
    assert!(structured(&r)["tone"].get("layer_gains").is_none(), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `list_synths` の `only` で 1 つの音源だけを返す。知らない名前は、名前の一覧を添えたエラー。
#[test]
fn list_synths_only_one_synth() {
    let mut c = Client::start(&temp_dir("only"));
    c.initialize("2025-06-18");
    let r = c.call("list_synths", json!({ "only": "ay" }));
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["synths"].as_array().unwrap().len(), 1);
    assert_eq!(v["synths"][0]["name"], "ay-3-8912");
    let r = c.call("list_synths", json!({ "only": "nope" }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("basic, ay-3-8912"), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `--tones`：利用者の音色集を `#include "@名前/種類"` で読め、`list_synths`（`user_library`）と
/// `get_tones` に出る。組み込みと同じ名前は組み込みが優先され、読めない音色集は起動できない。
#[test]
fn user_tone_library_over_the_protocol() {
    let lib = temp_dir("user-lib");
    std::fs::create_dir_all(&lib).unwrap();
    std::fs::write(
        lib.join("pikopiko-tones.toml"),
        "name = \"mytones\"\nsynth = \"basic\"\nversion = \"0.1.0\"\n[kinds.lead.description]\nen = \"my lead\"\n",
    )
    .unwrap();
    std::fs::write(lib.join("lead.mml"), "$mine = @0\n").unwrap();
    let mut c = Client::start_in(
        "en",
        &temp_dir("user-lib-out"),
        &["--tones", lib.to_str().unwrap()],
    );
    c.initialize("2025-06-18");
    // `#include` で読める
    let r = c.call(
        "check_mml",
        json!({ "mml": "#include \"@mytones/lead\"\nA $mine c" }),
    );
    assert_eq!(structured(&r)["ok"], true, "{r}");
    // 一覧
    let r = c.call("list_synths", json!({}));
    let mine = structured(&r)["user_library"].as_array().unwrap().clone();
    assert_eq!(mine.len(), 1, "{mine:?}");
    assert_eq!(mine[0]["file"], "@mytones/lead");
    assert_eq!(mine[0]["source"], "user");
    assert_eq!(mine[0]["description"], "my lead");
    // 中身
    let r = c.call("get_tones", json!({ "file": "@mytones/lead" }));
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["source"], "user");
    assert!(v["text"].as_str().unwrap().contains("$mine"), "{v}");
    assert_eq!(v["tones"][0]["body"], "@0");
    // 知らない種類は、ある種類を添えたエラー
    let r = c.call("get_tones", json!({ "file": "@mytones/nothing" }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("@mytones/lead"), "{r}");
    assert_eq!(c.finish(), Some(0));

    // 読めない音色集では起動しない（使い方の誤りと同じ終了コード 2）
    let bad = temp_dir("user-lib-bad");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("pikopiko-tones.toml"), "name = ").unwrap();
    let o = std::process::Command::new(BIN)
        .args(["--tones", bad.to_str().unwrap()])
        .env("PIKOPIKO_LANG", "en")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("not valid TOML"));
}

/// `format_mml`：整形した全文と `changed` を返す。2 回目は変わらない。誤りのある曲・幅の範囲外はエラー。
#[test]
fn format_mml_over_the_protocol() {
    let mut c = Client::start(&temp_dir("format_mml"));
    c.initialize("2025-06-18");
    let messy = "A   t120   l8   o4   c  d   e  f   g2";
    let r = c.call("format_mml", json!({ "mml": messy }));
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["changed"], true, "{v}");
    let text = v["mml"].as_str().unwrap().to_string();
    assert!(!text.contains("  "), "{text:?}");
    // 整形後を整形しても変わらない（冪等）。整形の前後で曲の中身は同じ
    let r = c.call("format_mml", json!({ "mml": text }));
    let v = structured(&r);
    assert_eq!(v["changed"], false, "{v}");
    let a = structured(&c.call("describe_mml", json!({ "mml": messy })))["info"].clone();
    let b = structured(&c.call("describe_mml", json!({ "mml": text })))["info"].clone();
    assert_eq!(a, b);
    // normalize で省略記法を @ の形に
    let r = c.call(
        "format_mml",
        json!({ "mml": "@vib slow = 0 55 30\nA t120 l8 o4 cmp slow d e", "normalize": true }),
    );
    let v = structured(&r);
    assert!(v["mml"].as_str().unwrap().contains("@vib"), "{v}");
    // 誤りのある曲は診断つきのエラー
    let r = c.call("format_mml", json!({ "mml": "A v99" }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(structured(&r)["errors"].as_u64().unwrap() >= 1, "{r}");
    // 幅が範囲の外
    let r = c.call("format_mml", json!({ "mml": "A c", "width": 5000 }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("5000"), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `get_tones`：組み込みの音色集の本文と、`#include` すると呼べる音色の中身を返す。
#[cfg(feature = "va")]
#[test]
fn get_tones_over_the_protocol() {
    let mut c = Client::start(&temp_dir("get_tones"));
    c.initialize("2025-06-18");
    let r = c.call("get_tones", json!({ "file": "@va/bass" }));
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["file"], "@va/bass");
    assert_eq!(v["kind"], "bass");
    assert!(v["text"].as_str().unwrap().contains("$pluck_bass ="));
    let tones = v["tones"].as_array().unwrap();
    assert!(tones
        .iter()
        .all(|t| t["kind"] == "bass" && t["file"] == "@va/bass"));
    let t = tones.iter().find(|t| t["name"] == "pluck_bass").unwrap();
    assert!(t["body"].as_str().unwrap().starts_with("@0 "));
    assert!(!t["description"].as_str().unwrap().is_empty());
    // まとめて読むファイルは中の全部（ドラムの 5 種類）
    let r = c.call("get_tones", json!({ "file": "@va/drums" }));
    let v = structured(&r);
    assert!(v["kind"].is_null());
    let kinds: std::collections::BTreeSet<&str> = v["tones"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["kind"].as_str().unwrap())
        .collect();
    assert_eq!(kinds.len(), 5, "{kinds:?}");
    // 知らない名前は、ある音色集を添えたエラー
    let r = c.call("get_tones", json!({ "file": "@va/nothing" }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("@va/bass"), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `get_tones` の本文のコメントの行は表示の言語（英語の表示に日本語が混ざらない）。音色の行は
/// 曲で読むものと同じ。まとめて読むファイルは、中を短い名前（`@ay/…`）で読んでいても全部を返す。
#[test]
fn get_tones_text_follows_the_language() {
    let mut c = Client::start_in("en", &temp_dir("tones_en"), &[]);
    c.initialize("2025-06-18");
    let r = c.call("get_tones", json!({ "file": "@ay/lead" }));
    assert_eq!(r["isError"], false, "{r}");
    let text = structured(&r)["text"].as_str().unwrap().to_string();
    assert!(text.starts_with("; AY / YM tone library: lead"), "{text}");
    assert!(
        !text.chars().any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)),
        "{text}"
    );
    assert!(text.contains("$ay_lead = @0 @env ay_lead"), "{text}");
    let r = c.call("get_tones", json!({ "file": "@ay/all" }));
    let v = structured(&r);
    assert!(v["tones"].as_array().unwrap().len() > 9, "{v}");
    assert_eq!(c.finish(), Some(0));
}

#[test]
fn resources_list_and_read_match_the_tools() {
    let mut c = Client::start(&temp_dir("resources"));
    let init = c.initialize("2025-06-18");
    assert!(init["result"]["capabilities"]["resources"].is_object());
    assert!(init["result"]["capabilities"]["prompts"].is_object());
    let r = c.request("resources/list", json!({}));
    let uris: Vec<&str> = r["result"]["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["uri"].as_str().unwrap())
        .collect();
    for want in [
        "pikopiko://spec",
        "pikopiko://synths",
        "pikopiko://guide/ai",
    ] {
        assert!(uris.contains(&want), "{want} がない: {uris:?}");
    }
    // `va` の音源の説明と音色集は `va` 機能があるときだけ並ぶ
    #[cfg(feature = "va")]
    for want in ["pikopiko://synths/va", "pikopiko://tones/va/bass"] {
        assert!(uris.contains(&want), "{want} がない: {uris:?}");
    }
    // 仕様はツール get_spec と同じ本文
    let spec = c.request("resources/read", json!({"uri": "pikopiko://spec"}));
    let text = spec["result"]["contents"][0]["text"].as_str().unwrap();
    let tool = c.call("get_spec", json!({}));
    assert_eq!(text, tool["content"][0]["text"].as_str().unwrap());
    // 音色集は get_tones の text と同じ（音源の説明は JSON）
    #[cfg(feature = "va")]
    {
        let tone = c.request("resources/read", json!({"uri": "pikopiko://tones/va/bass"}));
        let t = c.call("get_tones", json!({"file": "@va/bass"}));
        assert_eq!(
            tone["result"]["contents"][0]["text"].as_str().unwrap(),
            structured(&t)["text"].as_str().unwrap()
        );
        let s = c.request("resources/read", json!({"uri": "pikopiko://synths/va"}));
        let body: Value =
            serde_json::from_str(s["result"]["contents"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(body["synths"][0]["name"], "va");
    }
    // 取扱説明書のページ
    let g = c.request("resources/read", json!({"uri": "pikopiko://guide/mml"}));
    assert!(g["result"]["contents"][0]["text"]
        .as_str()
        .unwrap()
        .contains("MML"));
    // 知らない URI はエラー
    let bad = c.request("resources/read", json!({"uri": "pikopiko://nothing"}));
    assert!(bad.get("error").is_some());
    c.finish();
}

#[test]
fn prompts_list_and_get() {
    let mut c = Client::start(&temp_dir("prompts"));
    c.initialize("2025-06-18");
    let r = c.request("prompts/list", json!({}));
    let names: Vec<&str> = r["result"]["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["compose", "fix_diagnostics", "design_timbre"]);
    let g = c.request(
        "prompts/get",
        json!({"name": "compose", "arguments": {"genre": "トランス", "tempo": "140"}}),
    );
    let text = g["result"]["messages"][0]["content"]["text"]
        .as_str()
        .unwrap();
    assert!(text.contains("トランス") && text.contains("140") && text.contains("check_mml"));
    // 必須の引数がなければ誤り
    let bad = c.request("prompts/get", json!({"name": "compose", "arguments": {}}));
    assert!(bad.get("error").is_some());
    let unknown = c.request("prompts/get", json!({"name": "nope"}));
    assert!(unknown.get("error").is_some());
    c.finish();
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
