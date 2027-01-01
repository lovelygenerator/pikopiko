//! `pikopiko::report`（CLI の `--json` と MCP サーバーが共有する JSON の形）。
#![cfg(feature = "serde")]

use pikopiko::report::{synth_catalog, BuildSizes, CheckReport};
use pikopiko::synth::BUILTIN;
use pikopiko::{compile_with_diagnostics, export::wav};
use serde_json::{json, Value};

#[test]
fn check_report_shape() {
    let (song, diags) = compile_with_diagnostics("$u = c\nA c# v99");
    assert!(song.is_none());
    let r = CheckReport::new(diags);
    assert!(!r.ok);
    assert_eq!((r.errors, r.warnings), (2, 1));
    let v = serde_json::to_value(&r).unwrap();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["diagnostics", "errors", "ok", "warnings"]);
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], "W0101");
    assert_eq!(d["severity"], "warning");
    assert_eq!(d["span"], json!({"line": 1, "col": 1, "len": 2}));

    // 警告だけなら ok
    let (_, diags) = compile_with_diagnostics("$u = c\nA d");
    let r = CheckReport::new(diags);
    assert!(r.ok && r.warnings == 1 && r.errors == 0);
    assert!(CheckReport::new(vec![]).ok);
}

#[test]
fn synth_catalog_lists_every_builtin_synth() {
    let cat = synth_catalog(BUILTIN);
    let names: Vec<_> = cat.iter().map(|c| c.name).collect();
    assert_eq!(names, ["basic", "ay-3-8912", "ym2149", "buzzer"]);
    let bz = serde_json::to_value(&cat[3]).unwrap();
    assert_eq!(bz["max_tracks"], 4);
    assert_eq!(bz["options"][0]["name"], "slot");
    let ay = serde_json::to_value(&cat[1]).unwrap();
    assert_eq!(ay["max_tracks"], 3);
    assert_eq!(ay["polyphony"], 1);
    assert_eq!(ay["params"][0]["scope"], "track");
    assert_eq!(ay["options"][0]["name"], "clock");
    assert_eq!(ay["options"][1]["values"], "mono / abc / acb");
    assert!(ay["tones"].as_array().unwrap().len() == 3);
    assert_eq!(ay["presets"], serde_json::json!([]));
    assert_eq!(ay["knobs"], serde_json::json!([]));
    // 音色集は短い名前（`@ay/…`）で案内する
    assert_eq!(ay["library"][0]["file"], "@ay/lead");
    let ym = serde_json::to_value(&cat[2]).unwrap();
    assert_eq!(ym["library"], serde_json::json!([]));
    // キーの順序（JSON の文字列での出現順）
    let text = serde_json::to_string(&cat[1]).unwrap();
    let pos: Vec<_> = [
        "name",
        "aliases",
        "description",
        "max_tracks",
        "polyphony",
        "default_tone",
        "tones",
        "params",
        "options",
        "presets",
        "knobs",
        "library",
    ]
    .iter()
    .map(|k| text.find(&format!("\"{k}\":")).unwrap())
    .collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "{text}");
}

#[test]
fn synth_catalog_lists_presets_as_macros() {
    use pikopiko::synth::SynthPreset;
    use pikopiko::text::{Catalog, Seg};
    // 説明は音源の表から引く（ここでは BUILTIN[0] の名前のキーで、日本語だけの表）
    static TEXTS: &[Catalog] = &[Catalog::new(
        "ja",
        &[("synth-basic-preset-soft", &[Seg::Lit("やわらかい音")])],
    )];
    const P: &[SynthPreset] = &[SynthPreset::new("soft", "lead", "@1 %vol=10")];
    let spec = pikopiko::synth::BUILTIN[0]
        .with_texts(TEXTS)
        .with_presets(P)
        .with_knobs(&[])
        .with_tone_files(&[])
        .with_check_sample(None)
        .with_check_wavetable(None);
    let cat = pikopiko::report::synth_catalog_in(&[&spec], "ja");
    let v = serde_json::to_value(&cat[0].presets[0]).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"name": "soft", "kind": "lead", "description": "やわらかい音", "macro": "$soft = @1 %vol=10"})
    );
}

#[test]
fn build_sizes_adds_up() {
    let song = pikopiko::compile("@env p = 15 9\nA @env p c d\nB e").unwrap();
    let (bytes, stats) = pikopiko::export::binary::encode_with_stats(&song).unwrap();
    let s = BuildSizes::new(&song, &stats);
    assert_eq!(s.total, bytes.len());
    assert!(s.envelopes > 0 && s.header >= s.envelopes);
    assert_eq!(s.tracks.len(), 2);
    assert_eq!(
        s.header + s.tracks.iter().map(|t| t.1).sum::<usize>(),
        s.total
    );
    let v: Value = serde_json::to_value(&s).unwrap();
    assert_eq!(v["tracks"][0][0], "A");
}

#[test]
fn wav_is_16bit_stereo() {
    let w = wav::encode_pcm16(&[[0.5, -0.5]; 100], 8_000);
    assert_eq!(w.len(), 44 + 400);
    assert_eq!(u16::from_le_bytes([w[22], w[23]]), 2);
    assert_eq!(u16::from_le_bytes([w[34], w[35]]), 16);
}

/// つまみは名前・表示名・説明・動かすパラメータと 1 段の変化量・段の最大を、この順で載せる。
#[test]
fn synth_catalog_lists_knobs() {
    use pikopiko::synth::Knob;
    use pikopiko::text::{Catalog, Seg};
    static TEXTS: &[Catalog] = &[Catalog::new(
        "ja",
        &[
            ("synth-basic-knob-right", &[Seg::Lit("右へ")]),
            ("synth-basic-knob-right-help", &[Seg::Lit("右に寄せる")]),
        ],
    )];
    const K: &[Knob] = &[Knob::new("right", &[("pan", 2)])];
    let spec = pikopiko::synth::BUILTIN[0]
        .with_texts(TEXTS)
        .with_knobs(K)
        .with_tone_files(&[])
        .with_check_sample(None)
        .with_check_wavetable(None);
    let cat = pikopiko::report::synth_catalog_in(&[&spec], "ja");
    let v = serde_json::to_value(&cat[0].knobs[0]).unwrap();
    assert_eq!(
        v,
        serde_json::json!({"name": "right", "label": "右へ", "description": "右に寄せる",
            "targets": [{"param": "pan", "per_step": 2}], "steps": 5})
    );
    let text = serde_json::to_string(&cat[0].knobs[0]).unwrap();
    let pos: Vec<_> = ["name", "label", "description", "targets", "steps"]
        .iter()
        .map(|k| text.find(&format!("\"{k}\":")).unwrap())
        .collect();
    assert!(pos.windows(2).all(|w| w[0] < w[1]), "{text}");
}

/// `sfx` の音色（カテゴリ）は、選んだときのパラメータの値を持つ（ほかの音源の音色は `params` を出さない）。
#[cfg(feature = "sfx")]
#[test]
fn sfx_tones_carry_their_preset_values() {
    use pikopiko::synth::sfx::{id, Category};
    let cat = synth_catalog(&[&pikopiko::synth::sfx::SFX]);
    let v = serde_json::to_value(&cat[0]).unwrap();
    let laser = &v["tones"][1]["params"];
    let want = Category::Laser.preset();
    assert_eq!(laser.as_object().unwrap().len(), id::COUNT);
    assert_eq!(laser["wave"], want.get(id::WAVE));
    assert_eq!(laser["freq"], want.get(id::FREQ));
    let ay = serde_json::to_value(&synth_catalog(BUILTIN)[1]).unwrap();
    assert!(ay["tones"][0].get("params").is_none());
}

/// トラックごとの数値（`render --report --json` の `tracks`、MCP `render_mml` の `sections.tracks` と
/// `stems[].level`）のキーの名前と順序。CLI と MCP が同じ形を返す約束を見張る。
#[test]
fn track_level_shape() {
    use pikopiko::report::song::{analyze, track_level};
    let song = pikopiko::compile("A t240 v15 o4 c4").unwrap();
    let samples = pikopiko::render_to_vec(&song, 8_000);
    let level = serde_json::to_value(track_level("A", &samples, 8_000)).unwrap();
    let keys: Vec<&str> = level
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["metrics", "name", "rms_db"]);
    assert_eq!(level["name"], "A");
    let metrics: Vec<&str> = level["metrics"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        metrics,
        ["high", "loud_db", "low", "mono_loss_db", "peak_db", "width"]
    );
    // `tracks` は使う側が入れたときだけ出る（空なら今までと同じキー）
    let mut report = analyze(&song, &samples, 8_000);
    let without = serde_json::to_value(&report).unwrap();
    let keys: Vec<&str> = without
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["max_loud_jump_db", "notes", "sections", "total"]);
    report.tracks.push(track_level("A", &samples, 8_000));
    let with = serde_json::to_value(&report).unwrap();
    let keys: Vec<&str> = with
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        ["max_loud_jump_db", "notes", "sections", "total", "tracks"]
    );
}
