//! プリセットが使う定義の行（`SynthPreset::defs`）：`@wavetable` を使う音色集の音色は、プリセットとして
//! 1 つだけ曲に書いても鳴るように、定義の行を持つ。足りない分だけ足す口（`composer::edit`）も見る。
#![cfg(feature = "va")]

use pikopiko::composer::edit::{insert_definitions, missing_definitions, preset_lines};
use pikopiko::synth::va::presets::{find, PRESETS};

/// `@wave`・`@wavetable` を使う音色は、表とそこに並ぶ波形の定義を、参照される側を先に持つ。使わない音色は空。
#[test]
fn wavetable_tones_carry_their_definitions() {
    let mut with_defs = 0;
    for p in PRESETS {
        if p.body.contains("@layer") {
            continue; // 層の音色は下の `layer_tones_carry_their_definitions`
        }
        if !p.body.contains("@wave") {
            assert!(p.defs.is_empty(), "{}", p.name);
            continue;
        }
        with_defs += 1;
        let last = p.defs.last().unwrap();
        if p.body.contains("@wavetable") {
            assert!(last.starts_with("@wavetable "), "{}: {last}", p.name);
            // 表に並ぶ波形が全部、表より前にある
            let names = last.split_once('=').unwrap().1.split_whitespace();
            for n in names {
                let at = p
                    .defs
                    .iter()
                    .position(|d| d.starts_with(&format!("@wave {n} ")))
                    .unwrap_or_else(|| panic!("{}: @wave {n} がない", p.name));
                assert!(at + 1 < p.defs.len());
            }
        } else {
            // 波形を 1 つだけ直接呼ぶ音色は、その波形の定義だけを持つ
            assert_eq!(p.defs.len(), 1, "{}", p.name);
            assert!(last.starts_with("@wave "), "{}: {last}", p.name);
        }
        // 定義の行とマクロの行だけで、誤りも警告もなく鳴る
        let src = format!(
            "#synth va\n{}\nA t120 ${} o3 c4 r4",
            p.lines().join("\n"),
            p.name
        );
        let (song, diags) = pikopiko::synth::compile(&src);
        assert!(diags.is_empty(), "{}: {diags:?}", p.name);
        let pcm = pikopiko::synth::render(&song.unwrap(), 48_000, 0);
        assert!(pcm.iter().flatten().any(|s| s.abs() > 0.02), "{}", p.name);
    }
    assert!(with_defs >= 5);
}

/// 層を重ねる音色（`@layer2 名前`・`@layer3 名前`）は、層の定義の行を持ち、その行だけで鳴る。
/// 層の中身が使う定義（`@wavetable` など）は層の行より前に来る。曲にある層の定義は足さない。
#[test]
fn layer_tones_carry_their_definitions() {
    let mut with_layers = 0;
    for p in PRESETS.iter().filter(|p| p.body.contains("@layer")) {
        with_layers += 1;
        for w in p.body.split_whitespace().collect::<Vec<_>>().windows(2) {
            if matches!(w[0], "@layer2" | "@layer3") {
                let def = format!("@layer {} ", w[1]);
                assert!(
                    p.defs.iter().any(|d| d.starts_with(&def)),
                    "{}: {def}がない",
                    p.name
                );
            }
        }
        let src = format!(
            "#synth va\n{}\nA t120 ${} o4 c4 r4",
            p.lines().join("\n"),
            p.name
        );
        let (song, diags) = pikopiko::synth::compile(&src);
        assert!(diags.is_empty(), "{}: {diags:?}", p.name);
        let song = song.unwrap();
        // 層は隠れたトラックとして鳴る（親 1 本 + 書いた層の数。2 層の音色も 3 層の音色もある）
        let layers = p
            .body
            .split_whitespace()
            .filter(|w| matches!(*w, "@layer2" | "@layer3"))
            .count();
        assert_eq!(song.tracks.len(), 1 + layers, "{}", p.name);
        let pcm = pikopiko::synth::render(&song, 48_000, 0);
        assert!(pcm.iter().flatten().any(|s| s.abs() > 0.02), "{}", p.name);
        // 層の定義がすでにある曲には足さない
        assert!(missing_definitions(&p.lines().join("\n"), p.defs).is_empty());
    }
    assert!(with_layers >= 5);
}

/// 曲にある定義・マクロは重ねて足さない。差し替えのときの定義は最初のトラックの前に入る。
#[test]
fn only_missing_lines_are_added() {
    let p = find("wm_morph_lead").unwrap();
    // 何もない曲：定義とマクロの全部
    let all = preset_lines("#synth va\nA c", p);
    assert_eq!(all, p.lines());
    // 一部の定義と、マクロがすでにある曲
    let src = format!("#synth va\n{}\n{}\nA c", p.defs[0], p.macro_line());
    let lines = preset_lines(&src, p);
    assert_eq!(lines.len(), p.defs.len() - 1);
    assert!(!lines.contains(&p.defs[0].to_string()));
    assert_eq!(missing_definitions(&src, p.defs).len(), p.defs.len() - 1);
    // 差し替え：最初のトラックの前に、ない定義だけを入れる
    let out = insert_definitions(&src, p.defs);
    let first_track = out.lines().position(|l| l.starts_with("A ")).unwrap();
    for d in p.defs {
        let at = out.lines().position(|l| l == *d).unwrap();
        assert!(at < first_track, "{d}");
        assert_eq!(out.matches(d).count(), 1, "{d}");
    }
    // 足すものがなければそのまま
    assert_eq!(insert_definitions(&out, p.defs), out);
    // トラックのない曲は最後に足す
    assert_eq!(
        insert_definitions("#synth va", &["@wave z = 0"]),
        "#synth va\n@wave z = 0\n"
    );
}

/// JSON（`list_synths`）：定義を使う音色にだけ `defs` が出る。
#[test]
fn json_lists_defs_only_when_present() {
    let report = pikopiko::report::synth_catalog(pikopiko::synth::ALL);
    let json = serde_json::to_value(&report).unwrap();
    let va = json
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "va")
        .unwrap();
    for p in va["presets"].as_array().unwrap() {
        let body = p["macro"].as_str().unwrap();
        let uses = body.contains("@wave") || body.contains("@layer");
        assert_eq!(p.get("defs").is_some(), uses, "{}", p["name"]);
    }
}
