//! AI が読む文の言語：ツールの説明・案内・誤りの文が英語・日本語になること、`--lang` と `PIKOPIKO_LANG`。

use super::*;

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
