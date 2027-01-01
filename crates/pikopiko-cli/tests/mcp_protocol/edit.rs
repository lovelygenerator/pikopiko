//! 曲を書き換えるツール：`edit_timbre`・`format_mml`・`transpose_mml`。

use super::*;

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

/// `transpose_mml`：全体・選んだトラックの移調、マクロの呼び出しの知らせ、範囲と名前の誤り。
#[test]
fn transpose_mml_over_the_protocol() {
    let mut c = Client::start(&temp_dir("transpose_mml"));
    c.initialize("2025-06-18");
    let song = "$m = c d\nA o4 l8 c e g $m\nB o2 c4 g4";
    let r = c.call("transpose_mml", json!({ "mml": song, "semitones": 12 }));
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(
        v["mml"], "$m = >c d<\nA o4 l8 >c e g< $m\nB o2 >c4 g4<",
        "{v}"
    );
    assert_eq!(v["notes"], 7, "{v}");
    assert_eq!(v["changed"], true, "{v}");
    assert_eq!(v["skipped_macro_refs"], json!([]), "{v}");
    // トラックを選ぶとマクロの定義は変えず、呼び出しの位置を返す
    let r = c.call(
        "transpose_mml",
        json!({ "mml": song, "semitones": 1, "tracks": ["A"] }),
    );
    let v = structured(&r);
    assert_eq!(v["mml"], "$m = c d\nA o4 l8 c+ f g+ $m\nB o2 c4 g4", "{v}");
    assert_eq!(
        v["skipped_macro_refs"],
        json!([{ "line": 2, "col": 15 }]),
        "{v}"
    );
    // 0 半音は変わらない
    let r = c.call("transpose_mml", json!({ "mml": song, "semitones": 0 }));
    let v = structured(&r);
    assert_eq!(v["changed"], false, "{v}");
    // 曲にないトラック・範囲の外・音域の外・誤りのある曲はエラー
    let r = c.call(
        "transpose_mml",
        json!({ "mml": song, "semitones": 1, "tracks": ["Z"] }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains('Z'), "{r}");
    let r = c.call("transpose_mml", json!({ "mml": song, "semitones": 60 }));
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("60"), "{r}");
    let r = c.call("transpose_mml", json!({ "mml": "A o9 b", "semitones": 12 }));
    assert_eq!(r["isError"], true, "{r}");
    let r = c.call("transpose_mml", json!({ "mml": "A v99", "semitones": 1 }));
    assert_eq!(r["isError"], true, "{r}");
    assert_eq!(c.finish(), Some(0));
}
