//! 機能で入る音源（`va`・`sfx`・`sfx-hd`）の一覧と書き出し、`list_synths` の `only`。

use super::*;

/// 音源の一覧の項目 `synth` の音色集から音色 `name` を探し、読み込みの行を返す。音色集にある音色は
/// `presets` に重ねて載せない（返事を小さくするため）ことも確かめる。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
fn include_of(synth: &Value, name: &str) -> String {
    let has = |list: &str| -> Option<Value> {
        let mut found = synth[list].as_array().unwrap().iter();
        found.find(|t| t["name"] == name).cloned()
    };
    assert!(has("presets").is_none(), "{name}");
    format!("#include {}", has("library").unwrap()["file"])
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
    // 音色集の音色は、file を `#include` で読み、トラックで $名前 と呼ぶ
    let va = &structured(&synths)["synths"][va];
    let mml = format!(
        "#synth va\n{}\n{}\nA t138 $kick o1 [a4]2\nB $trance_pluck o4 l8 [c e g >c<]2",
        include_of(va, "kick"),
        include_of(va, "trance_pluck")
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
    let mml = format!(
        "#synth sfx\n{}\n{}\nA $coin o4 c4 c4\nB $explosion_big r2 o3 c2",
        include_of(sfx, "coin"),
        include_of(sfx, "explosion_big")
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
    let mml = format!(
        "#synth sfx-hd\n{}\n{}\nA $hd_blaster o4 c4 c4\nB $hd_explosion_big r2 o3 c2",
        include_of(hd, "hd_blaster"),
        include_of(hd, "hd_explosion_big")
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
