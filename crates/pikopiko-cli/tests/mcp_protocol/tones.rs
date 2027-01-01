//! 音色集：`get_tones` と、利用者の音色集（`--tones`）。

use super::*;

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
    // 楽器で絞ると、その楽器の音色だけを本文なしで返す（種類のファイルをまたぐ）
    let r = c.call(
        "get_tones",
        json!({ "file": "@va/all", "instrument": "flute" }),
    );
    let v = structured(&r);
    assert!(v.get("text").is_none(), "{v}");
    let flutes = v["tones"].as_array().unwrap();
    assert!(flutes.len() >= 2 && flutes.iter().all(|t| t["instrument"] == "flute"));
    assert!(flutes.iter().any(|t| t["file"] == "@va/lead"), "{flutes:?}");
    let r = c.call(
        "get_tones",
        json!({ "file": "@va/bass", "instrument": "flute" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("synth_bass"), "{r}");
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
    assert!(!has_japanese(&text), "{text}");
    assert!(text.contains("$ay_lead = @0 @env ay_lead"), "{text}");
    let r = c.call("get_tones", json!({ "file": "@ay/all" }));
    let v = structured(&r);
    assert!(v["tones"].as_array().unwrap().len() > 9, "{v}");
    assert_eq!(c.finish(), Some(0));
}
