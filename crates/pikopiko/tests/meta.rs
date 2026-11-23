//! 曲の情報の指令（`#title` `#composer` `#copyright` `#artist` `#comment`）。

use pikopiko::{compile, compile_with, describe, CompileOptions, Dialect, SongMeta};

fn codes(src: &str) -> Vec<&'static str> {
    match compile(src) {
        Ok(_) => Vec::new(),
        Err(d) => d.iter().map(|d| d.code).collect(),
    }
}

#[test]
fn reads_the_five_directives() {
    let song = compile(
        "#title  Stage 1 ; コメントは入らない\n#composer 作曲者\n#copyright (c) 2026 X\n#artist 編曲者\n#comment 1 行目\n#comment 2 行目\nA c",
    )
    .unwrap();
    assert_eq!(
        song.meta,
        SongMeta {
            title: Some("Stage 1".into()),
            composer: Some("作曲者".into()),
            copyright: Some("(c) 2026 X".into()),
            artist: Some("編曲者".into()),
            comment: Some("1 行目\n2 行目".into()),
        }
    );
    assert_eq!(describe(&song).meta, song.meta);
}

#[test]
fn meta_does_not_change_the_sound() {
    let a = compile("A t150 l8 cdefg").unwrap();
    let mut b = compile("#title x\nA t150 l8 cdefg").unwrap();
    assert!(a.meta.is_empty());
    b.meta = SongMeta::default();
    // 位置（行番号）以外は同じ
    assert_eq!(a.events.len(), b.events.len());
    for (x, y) in a.events.iter().zip(&b.events) {
        assert_eq!((x.tick, x.track, x.kind), (y.tick, y.track, y.kind));
    }
}

#[test]
fn errors() {
    assert_eq!(codes("#title\nA c"), ["E0228"]);
    assert_eq!(codes("#title   ; 空\nA c"), ["E0228"]);
    assert_eq!(codes("#title a\n#title b\nA c"), ["E0218"]);
    assert_eq!(codes("A c\n#title a"), ["E0217"]);
    // 標準方言では大文字は知らない指令
    assert_eq!(codes("#TITLE a\nA c"), ["E0215"]);
}

#[test]
fn classic_reads_uppercase_and_skips_others() {
    let opts = CompileOptions {
        dialect: Dialect::CLASSIC,
        ..Default::default()
    };
    let (song, diags) = compile_with("#TITLE Old Song\n#Composer X\n#PROGRAMER Y\nA C D", &opts);
    let song = song.unwrap();
    assert_eq!(song.meta.title.as_deref(), Some("Old Song"));
    assert_eq!(song.meta.composer.as_deref(), Some("X"));
    let codes: Vec<_> = diags.iter().map(|d| d.code).collect();
    assert_eq!(codes, ["W0102"]);
}

#[cfg(feature = "serde")]
#[test]
fn json_has_meta_only_when_written() {
    let plain = serde_json::to_value(describe(&compile("A c").unwrap())).unwrap();
    assert!(plain.get("meta").is_none());
    let with = serde_json::to_value(describe(&compile("#title T\nA c").unwrap())).unwrap();
    assert_eq!(with["meta"], serde_json::json!({ "title": "T" }));
}
