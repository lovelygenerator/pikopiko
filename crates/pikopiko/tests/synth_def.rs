//! 定義から作る音源（`synth::derived`）：土台の音源の上にチャンネル数・音色・パラメータの範囲を絞る。
//!
//! 登録は一覧（`synth::all`）が使われはじめる前に行う約束なので、1 つの試験の中で最初に登録する
//! （この試験ファイルは 1 つのプロセスで動き、状態を共有する）。

use pikopiko::synth::derived::{register, DeriveError, ParamDef, SynthDef};

fn def() -> SynthDef {
    SynthDef::default()
        .with_name("mygame".into())
        .with_base("basic".into())
        .with_channels(Some(2))
        .with_tones(Some(vec![0, 2]))
        .with_params(Some(vec![ParamDef::default()
            .with_name("pan".into())
            .with_min(Some(4))
            .with_max(Some(12))
            .with_default(Some(8))]))
        .with_description(vec![("en".into(), "My game chip".into())])
}

#[test]
fn derived_synth_restricts_a_base_synth_and_sounds_like_it() {
    // 誤りは登録されない（名前の重なり・土台なし・範囲）
    let mut bad = def();
    bad.name = "basic".into();
    assert_eq!(
        register(&bad).err(),
        Some(DeriveError::NameTaken("basic".into()))
    );
    let mut bad = def();
    bad.base = "nothing".into();
    assert!(matches!(
        register(&bad).err(),
        Some(DeriveError::UnknownBase(_))
    ));
    let mut bad = def();
    bad.channels = Some(99);
    assert!(matches!(
        register(&bad).err(),
        Some(DeriveError::BadChannels { max: 26, .. })
    ));
    let mut bad = def();
    bad.tones = Some(vec![9]);
    assert_eq!(register(&bad).err(), Some(DeriveError::UnknownTone(9)));
    let mut bad = def();
    bad.params.as_mut().unwrap()[0].max = Some(99);
    assert_eq!(
        register(&bad).err(),
        Some(DeriveError::BadParamRange("pan".into()))
    );
    let mut bad = def();
    bad.name = "Bad Name".into();
    assert!(matches!(
        register(&bad).err(),
        Some(DeriveError::BadName(_))
    ));

    let spec = register(&def()).unwrap();
    assert_eq!(spec.name, "mygame");
    assert_eq!(spec.max_tracks, 2);
    assert_eq!(spec.description("en"), "My game chip");
    // 日本語の説明がなければ英語の説明
    assert_eq!(spec.description("ja"), "My game chip");
    // 同じ名前は 2 回登録できない
    assert_eq!(
        register(&def()).err(),
        Some(DeriveError::NameTaken("mygame".into()))
    );

    // 一覧に入り、検査に効く
    assert!(pikopiko::synth::all().iter().any(|s| s.name == "mygame"));
    let diag = |src: &str| -> Vec<&'static str> {
        pikopiko::synth::compile(src)
            .1
            .iter()
            .filter(|d| d.is_error())
            .map(|d| d.code)
            .collect()
    };
    assert!(diag("#synth mygame\nA @0 c\nB @2 c").is_empty());
    assert!(
        !diag("#synth mygame\nA c\nB c\nC c").is_empty(),
        "チャンネル数"
    );
    assert!(!diag("#synth mygame\nA @5 c").is_empty(), "使えない音色");
    assert!(diag("#synth mygame\nA %pan=6 c").is_empty());
    assert!(!diag("#synth mygame\nA %pan=0 c").is_empty(), "範囲の外");

    // 音は土台と同じ（名前だけが違う）
    let a = pikopiko::synth::compile("#synth mygame\nA t120 @2 c d e f")
        .0
        .unwrap();
    let b = pikopiko::synth::compile("#synth basic\nA t120 @2 c d e f")
        .0
        .unwrap();
    let (pa, pb) = (
        pikopiko::synth::render(&a, 44_100, 0),
        pikopiko::synth::render(&b, 44_100, 0),
    );
    assert!(!pa.is_empty() && pa == pb, "土台と同じ音");

    // 一覧が使われはじめたあとの登録は誤り
    let mut late = def();
    late.name = "late".into();
    assert_eq!(register(&late).err(), Some(DeriveError::TooLate));
}
