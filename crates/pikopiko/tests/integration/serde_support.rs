#![cfg(feature = "serde")]

use pikopiko::{compile, compile_with_diagnostics, describe, Song};

#[test]
fn diagnostics_serialize_to_json() {
    let (_, d) = compile_with_diagnostics("A v99");
    let j = serde_json::to_value(&d).unwrap();
    assert_eq!(j[0]["code"], "E0301");
    assert_eq!(j[0]["severity"], "error");
    assert_eq!(j[0]["span"]["line"], 1);
    assert_eq!(j[0]["span"]["col"], 3);
    assert_eq!(j[0]["suggestion"], "v15");
}

#[test]
fn song_roundtrips() {
    let s = compile("A t150 @3 c d&e").unwrap();
    let j = serde_json::to_string(&s).unwrap();
    let back: Song = serde_json::from_str(&j).unwrap();
    assert_eq!(s, back);
    let info = serde_json::to_value(describe(&s)).unwrap();
    assert_eq!(info["tracks"][0]["note_count"], 2);
}
