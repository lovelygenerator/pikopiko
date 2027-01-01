//! `measure_tone`：音色を試聴フレーズで鳴らして測る（折り返し雑音・参照音との比べ・音量の提案）。

use super::*;

/// `measure_tone` の折り返し（`alias`）と参照音（`reference`）。参照音は `--ref-dir` の直下だけを読む。
#[test]
fn measure_tone_with_alias_and_reference() {
    let dir = temp_dir("tone-ref");
    let refs = dir.join("refs");
    std::fs::create_dir_all(&refs).unwrap();
    // 参照音のフォルダーがなければ reference はエラー
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "a.wav" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("--ref-dir"), "{r}");
    // alias を選べば折り返しも返す（選ばなければ返さない）
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "ref_src" }),
    );
    let v = structured(&r);
    assert!(v["tone"]["metrics"]["motion"].is_number(), "{v}");
    assert!(v["tone"]["metrics"].get("alias_db").is_none(), "{v}");
    let wav = std::path::PathBuf::from(v["path"].as_str().unwrap());
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "alias": true }),
    );
    assert!(
        structured(&r)["tone"]["metrics"]["alias_db"].is_number(),
        "{r}"
    );
    // track・octave で鳴らすトラックと高さを選ぶ。範囲の外は誤り
    let r = c.call(
        "measure_tone",
        json!({ "category": "hat", "timbre": "@4", "synth": "basic", "track": "D", "octave": 1 }),
    );
    let mml = structured(&r)["tone"]["mml"].as_str().unwrap().to_string();
    assert!(mml.contains("\nD t120 k12 $tone"), "{mml}");
    for bad in [json!({ "track": "7" }), json!({ "octave": -5 })] {
        let mut args = json!({ "category": "hat", "timbre": "@4", "synth": "basic" });
        args.as_object_mut()
            .unwrap()
            .extend(bad.as_object().unwrap().clone());
        let r = c.call("measure_tone", args);
        assert_eq!(r["isError"], true, "{r}");
    }
    assert_eq!(c.finish(), Some(0));

    // 試聴の音を参照にすると、同じ音色の距離は 0
    std::fs::copy(&wav, refs.join("lead.wav")).unwrap();
    let mut c = Client::start_with(&dir, &["--ref-dir", refs.to_str().unwrap()]);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "lead.wav",
                "reference_release": 3.0, "reference_note": "e5" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["comparison"]["distance"], 0.0, "{v}");
    assert!(v["reference"]["loud_db"].is_number(), "{v}");
    // フォルダーの外は読まない
    for name in ["../refs/lead.wav", "/etc/passwd", "..", "sub/lead.wav"] {
        let r = c.call(
            "measure_tone",
            json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": name }),
        );
        assert_eq!(r["isError"], true, "{name}: {r}");
        assert!(r.to_string().contains("直下のファイル名"), "{name}: {r}");
    }
    // WAV でないもの・ないファイル・音名の誤り
    std::fs::write(refs.join("x.wav"), b"hello").unwrap();
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "x.wav" }),
    );
    assert!(r.to_string().contains("WAV ではない"), "{r}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "none.wav" }),
    );
    assert!(r.to_string().contains("読めない"), "{r}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "reference": "lead.wav",
                "reference_note": "x9" }),
    );
    assert!(r.to_string().contains("x9"), "{r}");
    assert_eq!(c.finish(), Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `measure_tone` を JSON-RPC で呼べる：音色を試聴フレーズで鳴らして測り、試聴の WAV を書く。
#[test]
fn measure_tone_over_the_protocol() {
    let dir = temp_dir("tone");
    let mut c = Client::start(&dir);
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "my_lead" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    assert_eq!(v["tone"]["category"], "lead");
    assert!(v["tone"]["metrics"]["loud_db"].as_f64().unwrap() < 0.0);
    // basic には %gain がないので、音量の直し方は返さず、音量は外れに入れない
    assert!(v["tone"].get("gain").is_none(), "{v}");
    assert!(v["tone"].get("gain_factor").is_none(), "{v}");
    assert!(
        !v["tone"]["deviations"].to_string().contains("loud_db"),
        "{v}"
    );
    assert!(std::path::Path::new(v["path"].as_str().unwrap()).exists());
    assert!(v["path"].as_str().unwrap().ends_with("my_lead.wav"));
    assert!(v["tone"]["similar"].is_array());
    // 知らない種類は、使える種類を添えたエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "piano", "timbre": "@1" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("lead, pluck"), "{r}");
    // 音色の誤りは診断つきのエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1 %nope=1", "synth": "basic" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    // 定義の行を先に置ける（basic の音色は @env を名前で呼ぶ）
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "@env p = 15 12 9 6 3 0\n$p = @1 @env p", "synth": "basic" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    // 音色集の音色は名前だけで測れる（読み込みはサーバーが足す）
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "$pulse_pluck", "synth": "basic" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    assert!(
        v["tone"]["mml"]
            .as_str()
            .unwrap()
            .contains("#include \"@basic/pluck\""),
        "{v}"
    );
    assert_eq!(v["tone"]["similar"][0]["name"], "pulse_pluck");
    assert_eq!(v["tone"]["similar"][0]["distance"], 0.0);
    // YM2149 でも AY の音色集の音色を名前だけで測れる
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "$ay_lead", "synth": "ym2149" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    assert!(structured(&r)["tone"]["mml"]
        .as_str()
        .unwrap()
        .contains("#include \"@ay/lead\""));
    // 試聴のファイルは MP3 でも書ける。知らない形式は、使える形式を添えたエラー
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "name": "my_lead", "format": "mp3" }),
    );
    if cfg!(feature = "mp3") {
        assert_eq!(r["isError"], false, "{r}");
        let path = structured(&r)["path"].as_str().unwrap().to_string();
        assert!(path.ends_with("my_lead.mp3"), "{path}");
        let b = std::fs::read(&path).unwrap();
        assert_eq!(b[0], 0xFF);
    } else {
        assert_eq!(r["isError"], true, "{r}");
    }
    let r = c.call(
        "measure_tone",
        json!({ "category": "lead", "timbre": "@1", "synth": "basic", "format": "ogg" }),
    );
    assert_eq!(r["isError"], true, "{r}");
    assert!(r.to_string().contains("wav, mp3"), "{r}");
    assert_eq!(c.finish(), Some(0));
}

/// `va` では、目安の音量にそろえる `%gain` の値（`gain`）を返す。数値は短い 10 進で書く。
#[cfg(feature = "va")]
#[test]
fn measure_tone_suggests_gain_for_va() {
    let mut c = Client::start(&temp_dir("tone_va"));
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": "@12 %fm_ratio=350 %fm_index=40 %decay=20 %sustain=0 %release=12 %cutoff=90 %rev=30 %dly=25" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    let factor = v["tone"]["gain_factor"].as_f64().unwrap();
    let gain = v["tone"]["gain"].as_u64().unwrap();
    // %gain を書いていなければ既定値 100 に掛ける
    assert_eq!(gain, (100.0 * factor).round() as u64, "{v}");
    // 書いた %gain に掛ける
    let r = c.call(
        "measure_tone",
        json!({ "category": "pluck", "timbre": format!("@12 %fm_ratio=350 %fm_index=40 %decay=20 %sustain=0 %release=12 %cutoff=90 %rev=30 %dly=25 %gain={gain}") }),
    );
    let v = structured(&r);
    assert!(v["tone"]["gain_db"].as_f64().unwrap().abs() < 0.5, "{v}");
    // 小数は f32 の最後の桁を出さない（2.5999999046 ではなく 2.6）
    let text = r["content"][0]["text"].as_str().unwrap();
    assert!(!text.contains("99999"), "{text}");
    assert!(!text.contains("00000"), "{text}");
    assert_eq!(c.finish(), Some(0));
}

/// 層のある音色（定義の行ごと渡す）では、層ごとの `%gain` の提案（`layer_gains`）も返す。
/// 層のない音色では出さない。
#[cfg(feature = "va")]
#[test]
fn measure_tone_suggests_gain_of_layers() {
    let mut c = Client::start(&temp_dir("tone_layers"));
    c.initialize("2025-06-18");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pad", "timbre": "@layer warm = @3 %attack=40 %release=60 %gain=40\n@1 %attack=40 %release=60 %gain=30 @layer2 warm" }),
    );
    assert_eq!(r["isError"], false, "{r}");
    let v = structured(&r);
    let layers = v["tone"]["layer_gains"].as_array().expect("layer_gains");
    assert_eq!(layers.len(), 1, "{v}");
    assert_eq!(layers[0]["layer"], 2, "{v}");
    let factor = v["tone"]["gain_factor"].as_f64().unwrap();
    let gain = layers[0]["gain"].as_u64().unwrap();
    assert!(gain.abs_diff((40.0 * factor).round() as u64) <= 1, "{v}");
    let r = c.call(
        "measure_tone",
        json!({ "category": "pad", "timbre": "@1 %attack=40 %release=60" }),
    );
    assert!(structured(&r)["tone"].get("layer_gains").is_none(), "{r}");
    assert_eq!(c.finish(), Some(0));
}
