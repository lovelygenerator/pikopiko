//! 実行ファイル `pikopiko-mcp` を起動して、標準入出力で MCP（JSON-RPC）をやり取りして確かめる。
//!
//! テストはツールや話題ごとのモジュールに分け、サーバーとやり取りする [`Client`]、結果の読み方
//! （`structured`・`tool_errors`）、作業用のフォルダー（`temp_dir`）はここに置いて共有する
//! （1 つの実行ファイルなので、リンクは 1 回で済む）。`Client` は標準出力の行がすべて JSON であることも
//! 確かめる（MCP の標準入出力に、ほかの文が混ざると相手が読めなくなる）。
#![cfg(feature = "mcp")]

mod check;
mod command_line;
mod edit;
mod language;
mod measure_tone;
mod protocol;
mod render;
mod synths;
mod tones;

#[path = "../support/ftl.rs"]
mod ftl;
use ftl::has_japanese;

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

const BIN: &str = env!("CARGO_BIN_EXE_pikopiko-mcp");
/// 返事を待つ長さの上限。固まったことに気づくためのもので、速さは見ない。音色の測定は同じ種類の音色集の音色も
/// 鳴らして比べるので時間がかかり、ほかのテストと同時に走ると 30 秒を超えることがある。
const TIMEOUT: Duration = Duration::from_secs(120);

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
