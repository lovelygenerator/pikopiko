//! `get_spec`・`list_synths`・`check_mml`・`describe_mml`：書く → 検査 → 直す → 説明の流れと、共有の定義（`includes`）。

use super::*;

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
    // 拍の頭の音から推定した和音（1 拍目は c だけで和音にならない）と、1 小節ごとの盛り上がり
    assert_eq!(info["chords"][0]["name"], "F5/C", "{info}");
    assert_eq!(info["chords"][0]["beats"], 1, "{info}");
    assert!(info["energy"]["values"].is_array(), "{info}");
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
