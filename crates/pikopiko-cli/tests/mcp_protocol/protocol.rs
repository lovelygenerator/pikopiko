//! MCP の約束そのもの：版の取り決め、ツール・資料・プロンプトの一覧と読み出し、誤った要求でも落ちないこと。

use super::*;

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
            "render_mml",
            "transpose_mml"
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
    let guide = include_str!("../../../../docs/guide/10-ai.md");
    for name in &names {
        assert!(
            guide.contains(&format!("`{name}`")),
            "取扱説明書（docs/guide/10-ai.md）に {name} がない"
        );
    }
    assert_eq!(c.finish(), Some(0));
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
        "pikopiko://guide/finishing",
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
