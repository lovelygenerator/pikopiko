//! `tone`：音色を試聴フレーズで鳴らして測る（折り返し雑音・参照音との比べも）。

use super::*;

/// `tone`：音色を試聴フレーズで鳴らして測る。表・JSON・誤った種類・誤った音色。
#[test]
fn tone_measures_a_timbre() {
    let o = run(
        &["tone", "lead", "-", "--synth", "basic"],
        "; リード\n$my = @1\n",
    );
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("音色の測定（種類 lead、音源 basic）"), "{out}");
    // basic には %gain がないので、音量の直し方の代わりにそのことを出す
    assert!(
        out.contains("loud_db") && out.contains("この音源には %gain がない"),
        "{out}"
    );

    // 定義の行と #include を音色の前に置ける。音色集の音色は名前だけでよい
    let o = run(
        &["tone", "pluck", "-", "--synth", "basic", "--json"],
        "; 自作\n#synth basic\n@env p = 15 12 9 6 3 0\n$my = @1 @env p\n",
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert!(
        v["mml"]
            .as_str()
            .unwrap()
            .contains("@env p = 15 12 9 6 3 0\n$tone = @1 @env p"),
        "{v}"
    );
    assert!(v.get("gain").is_none(), "{v}");
    // `pcm` の録音を選ぶ `#sample` の行も置ける（組み込みのドラムキットはファイルなしで読める）
    if cfg!(feature = "pcm") {
        let o = run(
            &["tone", "kick", "-", "--synth", "pcm", "--json"],
            "@env k = 15 15 12\n#sample 0 \"@pcm/kick\" 33\n@0 @env k\n",
        );
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        // `#sample` は定義より前に並べ直す
        assert!(
            v["mml"]
                .as_str()
                .unwrap()
                .starts_with("#synth pcm\n#sample 0"),
            "{v}"
        );
        assert!(v["metrics"]["loud_db"].as_f64().unwrap() > -60.0, "{v}");
    }
    let o = run(&["tone", "pluck", "-", "--synth", "basic"], "$pulse_pluck");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(
        stdout(&o).contains("似すぎ: pulse_pluck（距離 0.000"),
        "{}",
        stdout(&o)
    );

    // -o の名前が .mp3 で終われば MP3、ほかは WAV
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-tone-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, head) in [("a.wav", &b"RIFF"[..]), ("a.mp3", &[0xFF][..])] {
        let out = dir.join(name);
        let o = run(
            &[
                "tone",
                "lead",
                "-",
                "--synth",
                "basic",
                "-o",
                out.to_str().unwrap(),
            ],
            "@1",
        );
        if name.ends_with(".mp3") && !cfg!(feature = "mp3") {
            assert_eq!(o.status.code(), Some(2), "{}", stderr(&o));
            continue;
        }
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
        assert!(std::fs::read(&out).unwrap().starts_with(head), "{name}");
    }

    let o = run(&["tone", "lead", "-", "--synth", "basic", "--json"], "@1");
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["category"], "lead");
    assert!(v["metrics"]["loud_db"].as_f64().unwrap() < 0.0);
    assert_eq!(v["metrics"]["bands"].as_array().unwrap().len(), 30);
    assert!(v["mml"]
        .as_str()
        .unwrap()
        .starts_with("#synth basic\n$tone = @1\n"));
    assert!(v.get("samples").is_none());

    // basic では同じ種類の音色集の音色と比べる（素の 25% の矩形波は、どれとも似すぎない）
    let similar = v["similar"].as_array().unwrap();
    assert!(
        similar.iter().any(|s| s["name"] == "pulse_lead"),
        "{similar:?}"
    );
    assert!(
        similar.iter().all(|s| s["too_close"] == false),
        "{similar:?}"
    );

    // va では同じ種類のプリセットと音色集の音色と比べ、同じ中身なら「似すぎ」と出す
    #[cfg(feature = "va")]
    {
        let body = pikopiko::synth::va::presets::find("trance_lead")
            .unwrap()
            .body;
        let o = run(&["tone", "lead", "-"], body);
        assert_eq!(o.status.code(), Some(0), "似すぎでも終了コードは 0");
        let out = stdout(&o);
        assert!(out.contains("似すぎ: trance_lead（距離 0.000"), "{out}");
        assert!(out.contains("目安の音量まで"), "{out}");
        let o = run(&["tone", "lead", "-", "--json"], body);
        let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
        assert_eq!(v["similar"][0]["name"], "trance_lead");
        assert_eq!(v["similar"][0]["too_close"], true);
        assert!(v["similar"].as_array().unwrap().len() <= 3);
    }

    let o = run(&["tone", "piano", "-"], "@1");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("音色の種類 piano はない"));

    let o = run(&["tone", "lead", "-", "--synth", "basic"], "@1 %nope=1");
    assert_eq!(o.status.code(), Some(1));
}

#[test]
fn tone_with_alias_and_reference() {
    // --alias で折り返しの行が出る（選ばなければ出さない）
    let o = run(&["tone", "lead", "-", "--synth", "basic"], "@1");
    let out = stdout(&o);
    assert!(out.contains("motion") && out.contains("click_db"), "{out}");
    assert!(!out.contains("alias_db"), "{out}");
    let o = run(&["tone", "lead", "-", "--synth", "basic", "--alias"], "@1");
    assert!(stdout(&o).contains("alias_db"), "{}", stdout(&o));

    // --track・--octave で鳴らすトラックと高さを選ぶ（JSON の mml に出る）。範囲の外は誤り
    let o = run(
        &[
            "tone", "hat", "-", "--synth", "basic", "--track", "d", "--octave", "-1", "--json",
        ],
        "@4",
    );
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert!(
        v["mml"].as_str().unwrap().contains("\nD t120 k-12 $tone"),
        "{v}"
    );
    for bad in [["--track", "AB"], ["--octave", "5"]] {
        let mut args = vec!["tone", "hat", "-", "--synth", "basic"];
        args.extend(bad);
        let o = run(&args, "@4");
        assert_ne!(o.status.code(), Some(0), "{bad:?}");
    }

    // 試聴の音を参照にすると、同じ音色の距離は 0
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-ref-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("ref.wav");
    let w = wav.to_str().unwrap();
    let o = run(&["tone", "lead", "-", "--synth", "basic", "-o", w], "@1");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let args = [
        "tone",
        "lead",
        "-",
        "--synth",
        "basic",
        "--ref",
        w,
        "--ref-release",
        "3",
        "--ref-note",
        "e5",
    ];
    let mut json = args.to_vec();
    json.push("--json");
    let o = run(&json, "@1");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["comparison"]["distance"], 0.0, "{}", v["comparison"]);
    assert_eq!(v["comparison"]["bands_db"].as_array().unwrap().len(), 30);
    assert!(v["reference"]["loud_db"].is_number());
    // 違う音色なら差が出て、表と帯域の差を出す
    let o = run(&args, "@3");
    let out = stdout(&o);
    assert!(
        out.contains("参照音との距離") && out.contains("帯域ごとの差"),
        "{out}"
    );
    // 参照音だけを測る
    let o = run(&["tone", "lead", "--ref", w], "");
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    assert!(stdout(&o).contains("参照音: "), "{}", stdout(&o));

    // 誤り：WAV でない・音名・範囲（表示の言語だけ）
    let not_wav = dir.join("x.wav");
    std::fs::write(&not_wav, b"hello").unwrap();
    let o = run(&["tone", "lead", "--ref", not_wav.to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("WAV ではない"), "{}", stderr(&o));
    let o = run_in("en", &["tone", "lead", "--ref", w, "--ref-note", "x9"], "");
    assert!(
        stderr(&o).contains("cannot read the note name x9"),
        "{}",
        stderr(&o)
    );
    let o = run(
        &[
            "tone",
            "lead",
            "--ref",
            w,
            "--ref-from",
            "9",
            "--ref-to",
            "1",
        ],
        "",
    );
    assert!(stderr(&o).contains("使う部分が空"), "{}", stderr(&o));
    let _ = std::fs::remove_dir_all(&dir);
}
