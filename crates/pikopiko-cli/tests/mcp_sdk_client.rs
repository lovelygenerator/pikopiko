//! 公式 SDK（rmcp）のクライアントで `pikopiko-mcp` につなぎ、型付きで読めることを確かめる。
//! protocol.rs は生の JSON で確かめ、こちらは別の実装（SDK のクライアント）との相互運用を確かめる。
#![cfg(feature = "mcp")]

use rmcp::model::{CallToolRequestParams, ContentBlock};
use rmcp::transport::TokioChildProcess;
use rmcp::ServiceExt;
use serde_json::{json, Value};
use tokio::process::Command;

fn args(v: Value) -> serde_json::Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[tokio::test]
async fn sdk_client_can_list_and_call_tools() {
    let dir = std::env::temp_dir().join(format!("pikopiko-mcp-sdk-{}", std::process::id()));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_pikopiko-mcp"));
    cmd.args(["--out-dir", dir.to_str().unwrap()]);
    cmd.env("PIKOPIKO_LANG", "ja");
    let transport = TokioChildProcess::new(cmd).expect("起動できない");
    let client = ().serve(transport).await.expect("初期化できない");

    let info = client.peer_info().expect("サーバーの情報");
    assert_eq!(info.server_info.as_ref().unwrap().name, "pikopiko-mcp");

    let tools = client.list_all_tools().await.unwrap();
    assert_eq!(tools.len(), 10);
    let check = tools.iter().find(|t| t.name == "check_mml").unwrap();
    assert!(check
        .description
        .as_deref()
        .unwrap()
        .contains("diagnostics"));

    let r = client
        .call_tool(
            CallToolRequestParams::new("check_mml").with_arguments(args(json!({
                "mml": "A c# d"
            }))),
        )
        .await
        .unwrap();
    assert_eq!(r.is_error, Some(false));
    let v = r.structured_content.as_ref().expect("structuredContent");
    assert_eq!(v["ok"], false);
    assert_eq!(v["diagnostics"][0]["code"], "E0104");

    let r = client
        .call_tool(CallToolRequestParams::new("get_spec"))
        .await
        .unwrap();
    let ContentBlock::Text(t) = &r.content[0] else {
        panic!("テキストのはず")
    };
    assert!(t.text.starts_with("# pikopiko MML 文法仕様"));

    let r = client
        .call_tool(
            CallToolRequestParams::new("render_mml").with_arguments(args(json!({
                "mml": "A t240 l16 c d e f", "sample_rate": 8000, "include_audio": true
            }))),
        )
        .await
        .unwrap();
    assert_eq!(r.is_error, Some(false));
    assert!(matches!(r.content[1], ContentBlock::Audio(_)));

    client.cancel().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
