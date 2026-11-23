//! リモート MCP（`mcp-http` 機能）：トークンの検査、ツールの呼び出し、ファイルを書かないこと。

#![cfg(feature = "mcp-http")]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};

use pikopiko_cli::mcp::http::{HttpOptions, HttpServer};
use pikopiko_cli::mcp::Config;

/// サーバーを別のスレッドで動かす。止めるときは返した送り口に送る。
fn start(
    token: Option<&str>,
    out_dir: std::path::PathBuf,
) -> (SocketAddr, tokio::sync::oneshot::Sender<()>) {
    let (addr_tx, addr_rx) = std::sync::mpsc::channel();
    let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
    let token = token.map(str::to_string);
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let server = HttpServer::bind(HttpOptions {
                addr: "127.0.0.1:0".parse().unwrap(),
                token,
                allowed_hosts: vec![],
                max_concurrency: 2,
            })
            .await
            .unwrap();
            addr_tx.send(server.local_addr().unwrap()).unwrap();
            let config = Config {
                out_dir,
                lang: "en",
                ..Config::default()
            };
            server
                .serve(config, async {
                    let _ = stop_rx.await;
                })
                .await
                .unwrap();
        });
    });
    (addr_rx.recv().unwrap(), stop_tx)
}

/// POST して（状態コード、本文）を返す。接続は 1 回で閉じる。
fn post(addr: SocketAddr, token: Option<&str>, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).unwrap();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    write!(
        s,
        "POST /mcp HTTP/1.1\r\nHost: {addr}\r\nAccept: application/json, text/event-stream\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut raw = String::new();
    s.read_to_string(&mut raw).unwrap();
    let status = raw.split(' ').nth(1).unwrap().parse().unwrap();
    let body = raw
        .split_once("\r\n\r\n")
        .map(|(_, b)| b)
        .unwrap_or("")
        .to_string();
    (status, body)
}

const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"0"}}}"#;

fn render_call(mml: &str) -> String {
    serde_json::json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": "render_mml", "arguments": { "mml": mml } }
    })
    .to_string()
}

#[test]
fn token_is_required_and_checked() {
    let (addr, stop) = start(
        Some("s3cret"),
        std::env::temp_dir().join("pikopiko-http-t1"),
    );
    assert_eq!(post(addr, None, INIT).0, 401);
    assert_eq!(post(addr, Some("wrong"), INIT).0, 401);
    let (status, body) = post(addr, Some("s3cret"), INIT);
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("pikopiko-mcp"), "{body}");
    let _ = stop.send(());
}

#[test]
fn loopback_may_run_without_a_token() {
    let (addr, stop) = start(None, std::env::temp_dir().join("pikopiko-http-t2"));
    assert_eq!(post(addr, None, INIT).0, 200);
    let _ = stop.send(());
}

/// 音は結果に埋めて返り、サーバーのフォルダーには何も書かれない。
#[test]
fn render_returns_audio_and_writes_no_file() {
    let out = std::env::temp_dir().join(format!("pikopiko-http-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let (addr, stop) = start(Some("t"), out.clone());
    let (status, body) = post(addr, Some("t"), &render_call("A t120 c d e"));
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("\"type\":\"audio\""), "{body}");
    assert!(body.contains("audio_embedded"), "{body}");
    assert!(!body.contains("\\\"path\\\""), "no path: {body}");
    assert!(!out.exists(), "nothing is written");
    let _ = stop.send(());
}

/// 埋め込める大きさを超える音は、ファイルに逃がさずツールのエラーにする。
#[test]
fn too_long_audio_is_an_error_not_a_file() {
    let out = std::env::temp_dir().join(format!("pikopiko-http-big-{}", std::process::id()));
    let (addr, stop) = start(Some("t"), out.clone());
    // 1 MiB を超える（44.1kHz・16bit・ステレオで約 6 秒を超える）
    let (status, body) = post(
        addr,
        Some("t"),
        &render_call("A t60 c1 c1 c1 c1 c1 c1 c1 c1"),
    );
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("isError\":true"), "{body}");
    assert!(!out.exists());
    let _ = stop.send(());
}
