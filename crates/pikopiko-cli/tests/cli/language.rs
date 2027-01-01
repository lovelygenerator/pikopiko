//! 表示の言語：英語・日本語の文、`--lang` と `PIKOPIKO_LANG`、文の表のキー、英語の出力に日本語が混ざらないこと。

use super::*;

#[test]
fn english_diagnostics_show_the_values_and_counts() {
    let o = run_in("en", &["check", "-"], "A v99");
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("error[E0301]: Value 99 of `v`"), "{err}");
    assert!(err.contains("--> -:1:3"), "{err}");
    assert!(!err.contains("修正候補"), "{err}");
    assert!(err.contains("1 error, 0 warnings"), "{err}");
    let ok = run_in("en", &["check", "-"], "A cde");
    assert!(stderr(&ok).contains("ok: no errors (0 warnings)"));
}

/// 使い方の誤りは clap が見つけ、lingokit が表示の言語で出す（終了コード 2）。値の範囲と書き方の
/// 誤りは、範囲や例まで書いたこのクレートの文で出す。
#[test]
fn english_usage_errors_and_help() {
    let o = run_in("en", &["check", "--bogus"], "");
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.starts_with("error: unexpected argument '--bogus'"), "{s}");
    assert!(!has_japanese(&s), "{s}");
    // render の -o は必須
    let o = run_in("en", &["render", "-"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--output <OUT.wav>"), "{}", stderr(&o));
    // そのサブコマンドに無いオプションは誤り
    let o = run_in("en", &["check", "-", "--loops", "2"], "");
    assert_eq!(o.status.code(), Some(2));
    let o = run_in("en", &["render", "-", "-o", "x.wav", "--loops", "0"], "A c");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("--loops must be an integer from 1 to 1000"));
    let help = run_in("en", &["--help"], "");
    assert_eq!(help.status.code(), Some(0));
    let h = stdout(&help);
    assert!(h.contains("Usage:") && h.contains("PIKOPIKO_LANG"), "{h}");
    assert!(!h.contains("使い方"), "{h}");
    // 引数なしは使い方を出して終了コード 2
    let o = run_in("en", &[], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("Usage:") || stdout(&o).contains("Usage:"));
}

#[test]
fn japanese_usage_errors() {
    let o = run(&["check", "--bogus"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).starts_with("エラー: 想定外の引数 '--bogus' があります"),
        "{}",
        stderr(&o)
    );
    let h = stdout(&run(&["--help"], ""));
    assert!(h.contains("使い方:") && h.contains("コマンド:"), "{h}");
    let h = stdout(&run(&["render", "--help"], ""));
    assert!(h.contains("サンプルレート"), "{h}");
}

/// `--lang` は `PIKOPIKO_LANG` より優先し、引数のどこに書いてもよい。使い方の誤りの文もその言語。
#[test]
fn lang_option_overrides_the_environment() {
    let o = run_in("ja", &["info", "-", "--lang", "en"], "A c");
    assert!(stdout(&o).contains("Duration: 0.50 s"), "{}", stdout(&o));
    let o = run_in("en", &["--lang=ja", "check", "--bogus"], "");
    assert!(
        stderr(&o).starts_with("エラー: 想定外の引数"),
        "{}",
        stderr(&o)
    );
    let help = stdout(&run_in("ja", &["--help", "--lang", "en"], ""));
    assert!(
        help.contains("Usage:") && help.contains("--lang <LANG>"),
        "{help}"
    );
}

/// 対応しない言語・値の無い `--lang` は誤り（終了コード 2）。英語に黙って戻さない。
/// 誤りの文は `--lang` を除いた決め方（環境変数・OS）の言語で出す。
#[test]
fn lang_option_errors() {
    let o = run_in("ja", &["--lang", "fr", "spec"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(
        stderr(&o).starts_with("エラー: '--lang <LANG>' の値 'fr' は不正です"),
        "{}",
        stderr(&o)
    );
    let o = run_in("en", &["spec", "--lang"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(!has_japanese(&stderr(&o)), "{}", stderr(&o));
}

#[test]
fn unsupported_languages_fall_back_to_english() {
    let o = run_in("fr-FR", &["info", "-"], "A c");
    assert!(stdout(&o).contains("Duration: 0.50 s"), "{}", stdout(&o));
}

#[test]
fn spec_follows_the_language() {
    assert_eq!(stdout(&run_in("en", &["spec"], "")), pikopiko::SPEC_EN);
    assert_eq!(stdout(&run_in("ja", &["spec"], "")), pikopiko::SPEC);
}

/// `--json` の形（キー）は言語によらず、`message` は表示の言語の文になる（`key`・`args`・`suggestion` は同じ）。
#[test]
fn json_messages_follow_the_language_and_keys_do_not() {
    let src = "A v99 c#";
    let en: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("en", &["check", "-", "--json"], src))).unwrap();
    let ja: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["check", "-", "--json"], src))).unwrap();
    let (de, dj) = (&en["diagnostics"][0], &ja["diagnostics"][0]);
    assert_eq!(de["suggestion"], "v15");
    for k in ["code", "key", "args", "suggestion", "span", "severity"] {
        assert_eq!(de[k], dj[k], "{k}");
    }
    assert_eq!(de["message"], "Value 99 of `v` is out of range (0–15)");
    assert!(has_japanese(dj["message"].as_str().unwrap()), "{dj}");
}

#[test]
fn english_synth_list_and_json_have_no_japanese() {
    let en = stdout(&run_in("en", &["synths"], ""));
    let bad: Vec<&str> = en.lines().filter(|l| has_japanese(l)).collect();
    assert!(bad.is_empty(), "{bad:#?}");
    assert!(en.contains("Square wave (12.5% duty)"), "{en}");
    // `--json` の説明も言語に合わせる（形は同じ）
    let json = stdout(&run_in("en", &["synths", "--json"], ""));
    assert!(!has_japanese(&json), "{json}");
    let en: serde_json::Value = serde_json::from_str(&json).unwrap();
    let ja: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["synths", "--json"], ""))).unwrap();
    assert_eq!(en.as_array().unwrap().len(), ja.as_array().unwrap().len());
    assert_eq!(en[0]["name"], ja[0]["name"]);
}

/// `synths-en.ftl` のキーは、拡張音源をすべて入れたビルドの音源の説明のキーとちょうど同じ（古いキーを残さない）。
/// 音色集の音色と同じプリセットは、音色集のキーだけを持つ。
#[test]
fn synth_translation_keys_match_the_synths() {
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run_in("ja", &["synths", "--json"], ""))).unwrap();
    let mut want = Vec::new();
    for c in v.as_array().unwrap() {
        let n = c["name"].as_str().unwrap();
        want.push(format!("synth-{n}"));
        for t in c["tones"].as_array().unwrap() {
            want.push(format!("synth-{n}-tone-{}", t["id"]));
        }
        for (list, kind) in [
            ("params", "param"),
            ("options", "option"),
            ("presets", "preset"),
            ("library", "library"),
        ] {
            for p in c[list].as_array().unwrap() {
                want.push(format!("synth-{n}-{kind}-{}", p["name"].as_str().unwrap()));
            }
        }
        // 音色集から作ったプリセット（`va`）の説明は音色集のキー 1 つ（`SynthSpec::preset_text_key`）
        let library: Vec<&str> = c["library"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        want.retain(|k| {
            !library
                .iter()
                .any(|t| *k == format!("synth-{n}-preset-{t}"))
        });
        // 音色集の楽器の名前（同じ楽器の音色は 1 つの名前を共有する）
        for t in c["library"].as_array().unwrap() {
            if let Some(i) = t["instrument"].as_str() {
                want.push(format!("synth-{n}-instrument-{i}"));
            }
        }
        for k in c["knobs"].as_array().unwrap() {
            let name = k["name"].as_str().unwrap();
            want.push(format!("synth-{n}-knob-{name}"));
            want.push(format!("synth-{n}-knob-{name}-help"));
        }
    }
    // トラックのミキサーのパラメータの説明は、音源ごとではなくミキサーの表（`mixer-param-<名前>`）に
    // 1 組だけある。音源の表になければそちらを引く（`SynthSpec::text`）
    let mixer: Vec<String> = include_str!("../../../pikopiko/locales/synths-mixer-en.ftl")
        .lines()
        .filter_map(|l| l.split_once(" = "))
        .filter_map(|(k, _)| k.strip_prefix("mixer-param-"))
        .map(str::to_string)
        .collect();
    assert!(!mixer.is_empty());
    want.sort();
    want.dedup();
    let mut got: Vec<String> = [
        include_str!("../../../pikopiko/locales/synths-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-va-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-sn76489-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-2a03-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-scc-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-dmg-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-fm4-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-pcm-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-sfx-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-sfx-hd-en.ftl"),
        include_str!("../../../pikopiko/locales/synths-voice-en.ftl"),
    ]
    .iter()
    .flat_map(|s| s.lines())
    .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.to_string()))
    .filter(|k| k.starts_with("synth-"))
    // 音色集のファイルのコメントの行の文は、ファイルの中身と突き合わせる（`pikopiko` の
    // `tests/tone_file_comments.rs`）。音源の一覧の JSON には出ないので、ここでは除く
    .filter(|k| !k.contains("-tonefile-"))
    .collect();
    got.sort();
    // チップの音源の `mix.pan`（音源の `pan` と重なるミキサーの値）は、ミキサーの表を引く
    want.retain(|k| !k.ends_with("-param-mix.pan"));
    want.retain(|k| {
        got.contains(k)
            || !k
                .split_once("-param-")
                .is_some_and(|(_, name)| mixer.iter().any(|m| m == name))
    });
    if cfg!(all(
        feature = "sn76489",
        feature = "apu2a03",
        feature = "scc",
        feature = "dmg",
        feature = "fm4",
        feature = "pcm",
        feature = "va",
        feature = "sfx",
        feature = "sfx-hd",
        feature = "voice"
    )) {
        assert_eq!(got, want);
    } else {
        // 拡張音源を外したビルドでは、出ている音源のキーがそろっていればよい
        let missing: Vec<&String> = want.iter().filter(|k| !got.contains(k)).collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }
}

#[test]
fn english_diagnostics_have_values_and_suggestions() {
    let o = run_in("en", &["check", "-"], "A v99");
    let err = stderr(&o);
    assert!(
        err.contains("Value 99 of `v` is out of range (0–15)"),
        "{err}"
    );
    assert!(err.contains("= suggestion: v15"), "{err}");
}

/// 音源の説明は各音源の表から言語ごとに出る（日本語は日本語、英語に日本語は混ざらない）。
#[test]
fn synth_descriptions_come_from_the_tables_in_each_language() {
    for (lang, want_ja) in [("ja", true), ("en", false)] {
        let mut n = 0;
        let o = run_in(lang, &["synths"], "");
        for line in stdout(&o)
            .lines()
            .filter(|l| l.trim_start().starts_with('@') && l.contains(':'))
        {
            n += 1;
            assert_eq!(has_japanese(line), want_ja, "{lang}: {line}");
        }
        assert!(n > 10, "{lang}: {n}");
    }
}

/// 出力・ミキサー・拡張音源のエラーは、各クレートの表から言語ごとに出る
/// （日本語は `Display` と同じ、英語に日本語は混ざらない）。
#[test]
fn cli_errors_come_from_the_tables_in_each_language() {
    use pikopiko::text::Localized;
    #[allow(dead_code)]
    fn check<E: Localized + std::fmt::Display>(e: &E) {
        let s = pikopiko::text::InLang(e, "en").to_string();
        let japanese = has_japanese(&s);
        assert!(
            !japanese && !s.contains('{') && !s.starts_with("err-"),
            "{s}"
        );
        assert_eq!(pikopiko::text::InLang(e, "en").to_string(), e.to_string());
        assert!(!e.catalogs().is_empty(), "{}", e.text_key());
    }
    #[cfg(feature = "audio")]
    {
        use pikopiko::mixer::MixerError;
        use pikopiko::output::OutputError;
        check(&OutputError::NoDevice);
        for e in [
            MixerError::QueueFull,
            MixerError::TooManySounds,
            MixerError::NotPlaying,
            MixerError::SampleRateMismatch,
        ] {
            check(&e);
        }
    }
    #[cfg(feature = "va")]
    {
        use pikopiko::synth::va::SampleError;
        for e in [
            SampleError::NotWav,
            SampleError::Unsupported { format: 2, bits: 4 },
            SampleError::NoChannels,
            SampleError::Empty,
            SampleError::TooLong,
            SampleError::BadRate,
            SampleError::NotDrum(3),
        ] {
            check(&e);
        }
        assert_eq!(
            pikopiko::text::InLang(&SampleError::NotDrum(3), "en").to_string(),
            "Tone @3 is not a drum (samples can be set on the drum tones @5–@11 and @21–@25)"
        );
    }
    #[cfg(feature = "sfx")]
    {
        use pikopiko::synth::sfx::ParseError;
        for e in [
            ParseError::BadTone("@99"),
            ParseError::UnknownParam("%x"),
            ParseError::BadValue("a"),
            ParseError::OutOfRange("999"),
            ParseError::BadToken("?"),
        ] {
            check(&e);
        }
    }
    #[cfg(feature = "sfx-hd")]
    {
        use pikopiko::synth::sfx_hd::ParseError;
        for e in [
            ParseError::BadTone("@99"),
            ParseError::UnknownParam("%x"),
            ParseError::BadValue("a"),
            ParseError::OutOfRange("999"),
            ParseError::BadToken("?"),
        ] {
            check(&e);
        }
    }
}

/// 読み書きのエラーは表示の言語の文だけで出し、OS の文（OS の言語）を混ぜない。
#[test]
fn file_errors_are_in_the_display_language_only() {
    let missing = "/no/such/dir/for/pikopiko/song.mml";
    let o = run_in("en", &["check", missing], "");
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.contains("file not found"), "{s}");
    assert!(!has_japanese(&s), "{s}");
    let o = run_in("ja", &["check", missing], "");
    let s = stderr(&o);
    assert!(s.contains("ファイルが見つからない"), "{s}");
    assert!(
        !s.contains("No such file") && !s.contains("os error"),
        "{s}"
    );
    // 書き出し先のフォルダーがない
    let o = run_in(
        "en",
        &["render", "-", "-o", "/no/such/dir/for/pikopiko/out.wav"],
        "A c",
    );
    assert_eq!(o.status.code(), Some(2));
    let s = stderr(&o);
    assert!(s.contains("file not found") && !has_japanese(&s), "{s}");
    let o = run_in(
        "ja",
        &["render", "-", "-o", "/no/such/dir/for/pikopiko/out.wav"],
        "A c",
    );
    let s = stderr(&o);
    assert!(
        !s.contains("No such file") && !s.contains("os error"),
        "{s}"
    );
    // UTF-8 でないファイル
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-utf8-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bad.mml");
    std::fs::write(&path, [0x41, 0x20, 0xff, 0xfe]).unwrap();
    let s = stderr(&run_in("ja", &["check", path.to_str().unwrap()], ""));
    assert!(
        s.contains("UTF-8 でない") && !s.contains("stream did not"),
        "{s}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

/// 英語の表示では、診断・使い方・情報のどの出力にも日本語が混ざらない。
#[test]
fn english_output_has_no_japanese() {
    for (args, input) in [
        (&["check", "-"][..], "A v99 c# @vib foo c4\nB l0 c"),
        (&["check", "-"][..], "#synth buzzer\nA 'c e g'4"),
        (&["info", "-"][..], "#title x\nA t120 l8 cdefgab"),
        (&["check", "-", "--json"][..], "A v99 c# @vib foo c4"),
        (&["--help"][..], ""),
    ] {
        let o = run_in("en", args, input);
        for s in [stdout(&o), stderr(&o)] {
            let bad: Vec<&str> = s.lines().filter(|l| has_japanese(l)).collect();
            assert!(bad.is_empty(), "{args:?}: {bad:?}");
        }
    }
}
