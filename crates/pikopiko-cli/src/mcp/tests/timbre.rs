//! `edit_timbre`（音色の場所の一覧と書き換え）の単体テスト。

use super::*;

fn timbre(src: &str) -> EditTimbreArgs {
    EditTimbreArgs {
        mml: src.into(),
        dialect: None,
        target: None,
        preset: None,
        knobs: None,
        params: None,
        includes: None,
    }
}

const TIMBRE_SONG: &str =
    "#synth va\n$lead = @1 %cutoff=100 %rev=40\nA $lead o5 c d e\nB @3 o3 c2\n";

#[test]
fn edit_timbre_lists_places_without_changing() {
    let r = server().do_edit_timbre(&timbre(TIMBRE_SONG));
    assert_eq!(r.is_error, Some(false));
    let v = structured(&r);
    assert_eq!(v["synth"], "va");
    let t = v["timbres"].as_array().unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(t[0]["target"], "$lead");
    assert_eq!(t[0]["params"]["cutoff"], 100);
    assert_eq!(t[1]["target"], "A");
    assert_eq!(t[1]["macros"], json!(["lead"]));
    assert!(v.get("mml").is_none());
}

#[test]
fn edit_timbre_applies_preset_then_knobs_then_params() {
    let mut a = timbre(TIMBRE_SONG);
    a.target = Some("$lead".into());
    a.knobs = Some([("bright".to_string(), 2), ("space".to_string(), -1)].into());
    a.params = Some([("drive".to_string(), 20)].into());
    let r = server().do_edit_timbre(&a);
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    let mml = v["mml"].as_str().unwrap();
    assert!(mml.contains("%cutoff=116"), "{mml}");
    assert!(mml.contains("%rev=32"), "{mml}");
    assert_eq!(v["timbre"]["params"]["drive"], 20);
    // プリセットに差し替えてから、その値を元につまみを回す
    let mut a = timbre(TIMBRE_SONG);
    a.target = Some("B".into());
    a.preset = Some("supersaw_pad".into());
    a.knobs = Some([("bright".to_string(), -1)].into());
    let v = structured(&server().do_edit_timbre(&a)).clone();
    assert_eq!(v["timbre"]["tone"], 1);
    assert_eq!(v["timbre"]["params"]["cutoff"], 77, "{v}");
}

#[test]
fn edit_timbre_reports_unknown_names_and_bad_values() {
    let call = |f: &dyn Fn(&mut EditTimbreArgs)| {
        let mut a = timbre(TIMBRE_SONG);
        a.target = Some("A".into());
        f(&mut a);
        server().do_edit_timbre(&a)
    };
    let err = |r: &CallToolResult| structured(r)["error"].as_str().unwrap_or("").to_string();
    let r = call(&|a| a.target = Some("Z".into()));
    assert_eq!(r.is_error, Some(true));
    assert!(err(&r).contains("$lead"), "{}", err(&r));
    let r = call(&|a| a.preset = Some("nope".into()));
    assert!(err(&r).contains("supersaw_pad"), "{}", err(&r));
    let r = call(&|a| a.knobs = Some([("loud".to_string(), 1)].into()));
    assert!(err(&r).contains("bright"), "{}", err(&r));
    let r = call(&|a| a.knobs = Some([("bright".to_string(), 9)].into()));
    assert_eq!(r.is_error, Some(true));
    let r = call(&|a| a.params = Some([("nope".to_string(), 1)].into()));
    assert!(err(&r).contains("cutoff"), "{}", err(&r));
    // 範囲の外の値は診断つきで返す
    let r = call(&|a| a.params = Some([("cutoff".to_string(), 999)].into()));
    assert_eq!(r.is_error, Some(true));
    assert!(structured(&r)["errors"].as_u64().unwrap() > 0);
    // MML の誤りは直す案内つき
    let mut a = timbre("#synth va\nA v99 c");
    a.target = Some("A".into());
    assert_eq!(server().do_edit_timbre(&a).is_error, Some(true));
}
