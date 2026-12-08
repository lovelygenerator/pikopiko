//! MCP サーバーの単体テスト（ツールの処理を同期の関数として直接呼ぶ）。

use super::*;
use crate::inline::hex;

fn server() -> PikoServer {
    let dir = std::env::temp_dir().join(format!("pikopiko-mcp-test-{}", std::process::id()));
    PikoServer::new(Config {
        out_dir: dir,
        lang: "ja",
        ..Config::default()
    })
}

fn structured(r: &CallToolResult) -> &Value {
    r.structured_content.as_ref().expect("structured_content")
}

fn check_args(src: &str) -> CheckArgs {
    CheckArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
        peak: None,
    }
}

fn mml(src: &str) -> MmlArgs {
    MmlArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
    }
}

#[cfg(feature = "va")]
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

#[cfg(feature = "va")]
const TIMBRE_SONG: &str =
    "#synth va\n$lead = @1 %cutoff=100 %rev=40\nA $lead o5 c d e\nB @3 o3 c2\n";

#[cfg(feature = "va")]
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

#[cfg(feature = "va")]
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

#[cfg(feature = "va")]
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

#[test]
fn base64_matches_known_values() {
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foo"), "Zm9v");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
}

#[test]
fn check_reports_diagnostics_without_failing() {
    let r = server().do_check(&check_args("A c# v99"));
    assert_eq!(r.is_error, Some(false));
    let v = structured(&r);
    assert_eq!(v["ok"], false);
    assert_eq!(v["errors"], 2);
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], "E0104");
    assert_eq!(d["suggestion"], "+");
    assert_eq!(d["span"]["line"], 1);
    assert_eq!(d["severity"], "error");
}

#[test]
fn check_ok_has_warnings_only() {
    let r = server().do_check(&check_args("$unused = c\nA d"));
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    assert_eq!(v["warnings"], 1);
    assert_eq!(v["diagnostics"][0]["code"], "W0101");
}

/// `peak: true` で書き出して、音割れしている区間を W0124 にする（書き出さないときは出ない）。
#[cfg(feature = "fm4")]
#[test]
fn check_with_peak_warns_about_clipping() {
    let src = "#synth fm4\nA t120 @7 v15 c1\nB @7 v15 c1\nC @7 v15 c1\nD @7 v15 c1\nE @7 v15 c1";
    let codes = |r: &CallToolResult| -> Vec<String> {
        structured(r)["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["code"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(codes(&server().do_check(&check_args(src))).is_empty());
    let r = server().do_check(&CheckArgs {
        peak: Some(true),
        ..check_args(src)
    });
    assert_eq!(codes(&r), ["W0124"]);
    assert_eq!(structured(&r)["ok"], true);
}

#[test]
fn dialect_and_size_are_validated() {
    let r = server().do_check(&CheckArgs {
        mml: "A C D".into(),
        dialect: Some("classic".into()),
        includes: None,
        peak: None,
    });
    assert_eq!(structured(&r)["ok"], true);
    let r = server().do_check(&CheckArgs {
        mml: "A c".into(),
        dialect: Some("clasic".into()),
        includes: None,
        peak: None,
    });
    assert_eq!(r.is_error, Some(true));
    assert!(structured(&r)["error"]
        .as_str()
        .unwrap()
        .contains("classic-reversed"));
    let r = server().do_check(&check_args(&"A c\n".repeat(MAX_SOURCE_BYTES)));
    assert_eq!(r.is_error, Some(true));
}

#[test]
fn describe_returns_numbers_or_fails_with_diagnostics() {
    let r = server().do_describe(&mml("@env p = 15 9\nA t60 @env p o4 c e g\nB @3 o2 c2."));
    assert_eq!(r.is_error, Some(false));
    let v = structured(&r);
    assert_eq!(v["ok"], true);
    let info = &v["info"];
    assert_eq!(info["tracks"][0]["note_count"], 3);
    assert_eq!(info["tracks"][0]["lowest_note"], "o4c");
    assert_eq!(info["tracks"][0]["envelopes"][0], "p");
    assert_eq!(info["tracks"][1]["tones"][0], 3);
    assert_eq!(info["duration_secs"], 3.0);
    assert_eq!(info["key"]["name"], "C major");
    assert_eq!(info["key"]["mode"], "major");

    let r = server().do_describe(&mml("A C"));
    assert_eq!(r.is_error, Some(true));
    let v = structured(&r);
    assert_eq!(v["ok"], false);
    assert_eq!(v["diagnostics"][0]["code"], "E0102");
    assert!(v["error"].as_str().unwrap().contains("check_mml"));
    assert!(v.get("info").is_none());
}

#[test]
fn build_returns_sizes_and_optional_hex() {
    let src = "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2";
    let r = server().do_build(&BuildArgs {
        mml: src.into(),
        dialect: None,
        includes: None,
        include_hex: Some(true),
        inline: None,
    });
    let v = structured(&r);
    let b = &v["binary"];
    assert_eq!(b["format"], 1);
    let total = b["sizes"]["total"].as_u64().unwrap() as usize;
    assert_eq!(b["hex"].as_str().unwrap().len(), total * 2);
    assert!(b["sizes"]["uncompressed"].as_u64().unwrap() > total as u64);
    // 16進数は実際の encode と同じ
    let song = pikopiko::compile(src).unwrap();
    assert_eq!(
        b["hex"].as_str().unwrap(),
        hex(&pikopiko::export::binary::encode(&song).unwrap())
    );
    // 形式の版はいつも 1
    let r = server().do_build(&BuildArgs {
        mml: "@env p = 15 9\nA @env p c".into(),
        dialect: None,
        includes: None,
        include_hex: None,
        inline: None,
    });
    assert_eq!(structured(&r)["binary"]["format"], 1);
    assert!(structured(&r)["binary"].get("hex").is_none());
    // 大きすぎる 16 進数は省く
    // 後方参照で縮まない、疑似乱数の長い曲
    let mut x: u32 = 12345;
    let mut long = String::from("A l32 ");
    for _ in 0..80_000 {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        long.push(['c', 'd', 'e', 'f', 'g', 'a', 'b'][(x >> 24) as usize % 7]);
        long.push_str(["32", "16", "8"][(x >> 16) as usize % 3]);
    }
    let r = server().do_build(&BuildArgs {
        mml: long,
        dialect: None,
        includes: None,
        include_hex: Some(true),
        inline: None,
    });
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let b = &structured(&r)["binary"];
    assert!(b["sizes"]["total"].as_u64().unwrap() > INLINE_LIMIT as u64);
    assert!(b.get("hex").is_none() && b.get("hex_omitted").is_some());
}

#[test]
fn render_writes_a_wav_inside_the_out_dir_and_reports_stats() {
    let s = server();
    let args = RenderArgs {
        eq: None,
        mml: "A t120 @2 v15 o5 l4 c e g".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(22_050),
        loops: None,
        name: Some("unit-test".into()),
        include_audio: None,
        format: None,
    };
    let r = s.do_render(&args);
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let render = &structured(&r)["render"];
    let path = std::path::PathBuf::from(render["path"].as_str().unwrap());
    assert!(path.starts_with(std::path::absolute(&s.config().out_dir).unwrap()));
    assert_eq!(path.file_name().unwrap(), "unit-test.wav");
    let wav = std::fs::read(&path).unwrap();
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(render["bytes"].as_u64().unwrap() as usize, wav.len());
    assert_eq!(render["frames"], 22_050 * 3 / 2);
    let st = &render["stats"];
    assert_eq!(st["silent"], false);
    assert!(st["peak"].as_f64().unwrap() > 0.1);
    assert_eq!(st["clipped_frames"], 0);
    assert!(st["silent_head_secs"].as_f64().unwrap() < 0.01);
    assert_eq!(render["audio_embedded"], false);
    assert_eq!(r.content.len(), 1);
    // 同じ入力は同じ内容
    assert_eq!(s.do_render(&args), r);
}

#[test]
fn render_default_name_is_stable_and_audio_can_be_embedded() {
    let s = server();
    let mk = |loops| RenderArgs {
        eq: None,
        mml: "A t240 l16 c d e f".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops,
        name: None,
        include_audio: Some(true),
        format: None,
    };
    let a = s.do_render(&mk(None));
    let b = s.do_render(&mk(None));
    let c = s.do_render(&mk(Some(1)));
    let p = |r: &CallToolResult| structured(r)["render"]["path"].clone();
    assert_eq!(p(&a), p(&b));
    assert_ne!(p(&a), p(&c));
    assert_eq!(structured(&a)["render"]["audio_embedded"], true);
    assert_eq!(a.content.len(), 2);
    let ContentBlock::Audio(audio) = &a.content[1] else {
        panic!("2つ目は音声のはず: {:?}", a.content[1]);
    };
    assert_eq!(audio.mime_type, "audio/wav");
    // 無音の曲
    let r = s.do_render(&RenderArgs {
        eq: None,
        mml: "A r1".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
    });
    assert_eq!(structured(&r)["render"]["stats"]["silent"], true);
    // 区間ごとの数値：マーカーで区間が分かれ、音量差の注意が付く
    let r = s.do_render(&RenderArgs {
        eq: None,
        mml: "A @mark quiet v4 o4 l1 c c @mark loud v15 c c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
    });
    let sections = &structured(&r)["render"]["sections"];
    assert_eq!(sections["sections"][0]["name"], "quiet");
    assert_eq!(sections["sections"][1]["name"], "loud");
    assert_eq!(sections["notes"][0]["kind"], "loud_jump");
    assert!(sections["max_loud_jump_db"].as_f64().unwrap() >= 6.0);
}

/// 書き出せなかったときの文は、選んだ言語の文だけで、OS の文（OS の言語）を混ぜない。
#[test]
fn write_errors_are_in_the_chosen_language_only() {
    let base = std::env::temp_dir().join(format!("pikopiko-mcp-werr-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    // 書き出し先のフォルダーの名前で、ふつうのファイルを置いておく
    let file = base.join("not-a-dir");
    std::fs::write(&file, b"x").unwrap();
    let args = RenderArgs {
        eq: None,
        mml: "A c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: Some("x".into()),
        include_audio: None,
        format: None,
    };
    for (lang, want) in [("en", "already exists"), ("ja", "すでにある")] {
        let s = PikoServer::new(Config {
            out_dir: file.clone(),
            lang,
            ..Config::default()
        });
        let r = s.do_render(&args);
        let err = structured(&r)["error"].as_str().unwrap().to_string();
        assert!(err.contains(want), "{lang}: {err}");
        assert!(
            !err.contains("os error") && !err.contains("File exists"),
            "{lang}: {err}"
        );
        let japanese = err.chars().any(|c| {
            ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{4e00}'..='\u{9fff}').contains(&c)
        });
        assert_eq!(japanese, lang == "ja", "{lang}: {err}");
    }
    std::fs::remove_dir_all(&base).ok();
}

#[test]
fn render_rejects_bad_arguments_and_long_songs() {
    let s = server();
    let base = || RenderArgs {
        eq: None,
        mml: "A c".into(),
        dialect: None,
        includes: None,
        sample_rate: None,
        loops: None,
        name: None,
        include_audio: None,
        format: None,
    };
    for bad in [
        RenderArgs {
            sample_rate: Some(100),
            ..base()
        },
        RenderArgs {
            sample_rate: Some(96_000),
            ..base()
        },
        RenderArgs {
            loops: Some(99),
            ..base()
        },
        RenderArgs {
            name: Some("../evil".into()),
            ..base()
        },
        RenderArgs {
            name: Some("a/b".into()),
            ..base()
        },
        RenderArgs {
            name: Some(String::new()),
            ..base()
        },
    ] {
        assert_eq!(s.do_render(&bad).is_error, Some(true), "{bad:?}");
    }
    // 1 BPM の全音符 8 個 = 32 分 > 上限
    let r = s.do_render(&RenderArgs {
        mml: "A t1 c1 c1 c1 c1 c1 c1 c1 c1".into(),
        ..base()
    });
    assert_eq!(r.is_error, Some(true));
    assert!(structured(&r)["error"].as_str().unwrap().contains("上限"));
    // MML のエラーは診断つき
    let r = s.do_render(&RenderArgs {
        mml: "A C".into(),
        ..base()
    });
    assert_eq!(r.is_error, Some(true));
    assert_eq!(structured(&r)["diagnostics"][0]["code"], "E0102");
    // loops を足すと長さの見積もりも増える（ループ部 4 秒 × 9 回 > 上限 20 秒）
    let s2 = server_with_limit(20.0);
    let r = s2.do_render(&RenderArgs {
        mml: "A t60 c4 * c4 c4 c4".into(),
        loops: Some(8),
        ..base()
    });
    assert_eq!(r.is_error, Some(true));
}

/// 長さの上限を変えたサーバー。
fn server_with_limit(max: f64) -> PikoServer {
    PikoServer::new(Config {
        max_render_secs: max,
        ..server().config().clone()
    })
}

#[test]
fn stats_detect_clipping_and_silence() {
    let st = audio_stats(&[[0.0; 2], [0.0; 2], [1.0, 0.0], [0.5, 0.5], [0.0; 2]], 4);
    assert_eq!(st.peak, 1.0);
    assert_eq!(st.clipped_frames, 1);
    assert_eq!(st.silent_head_secs, 0.5);
    assert_eq!(st.silent_tail_secs, 0.25);
    assert!(!st.silent);
    assert!(audio_stats(&[], 44_100).silent);
}

#[test]
fn spec_and_synths_tools() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let s = server();
    let spec = rt.block_on(s.get_spec()).unwrap();
    let ContentBlock::Text(t) = &spec.content[0] else {
        panic!("テキストのはず");
    };
    assert_eq!(t.text, pikopiko::SPEC);
    let synths = rt
        .block_on(s.list_synths(Parameters(ListSynthsArgs::default())))
        .unwrap();
    let v = structured(&synths);
    let names: Vec<&str> = v["synths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["name"].as_str().unwrap())
        .collect();
    // 機能で入れた拡張音源が、内蔵の4つの後に va・sfx・sfx-hd の順で並ぶ
    let mut expected = vec!["basic", "ay-3-8912", "ym2149", "buzzer"];
    if cfg!(feature = "sn76489") {
        expected.push("sn76489");
    }
    if cfg!(feature = "apu2a03") {
        expected.push("2a03");
    }
    if cfg!(feature = "scc") {
        expected.push("scc");
    }
    if cfg!(feature = "dmg") {
        expected.push("dmg");
    }
    if cfg!(feature = "fm4") {
        expected.push("fm4");
    }
    if cfg!(feature = "pcm") {
        expected.push("pcm");
    }
    if cfg!(feature = "va") {
        expected.push("va");
    }
    if cfg!(feature = "sfx") {
        expected.push("sfx");
    }
    if cfg!(feature = "sfx-hd") {
        expected.push("sfx-hd");
    }
    assert_eq!(names, expected);
    assert_eq!(v["synths"][1]["params"][0]["name"], "env");
}

#[test]
fn render_applies_the_output_eq_and_reports_it() {
    let s = server();
    let base = || RenderArgs {
        eq: None,
        mml: "A t120 @2 v15 o2 l2 c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
    };
    let dry = s.do_render(&base());
    let cut = s.do_render(&RenderArgs {
        eq: Some("small-speaker".into()),
        ..base()
    });
    assert_eq!(cut.is_error, Some(false), "{cut:?}");
    let (d, c) = (&structured(&dry)["render"], &structured(&cut)["render"]);
    // 補正した音は別のファイルに書き、stats は補正の後で測る
    assert_ne!(d["path"], c["path"]);
    assert_eq!(c["eq"], "small-speaker");
    assert!(d.get("eq").is_none());
    assert!(c["stats"]["rms"].as_f64().unwrap() < d["stats"]["rms"].as_f64().unwrap() * 0.7);
    for bad in ["loud", "famicom,famicom,famicom"] {
        let r = s.do_render(&RenderArgs {
            eq: Some(bad.into()),
            ..base()
        });
        assert_eq!(r.is_error, Some(true), "{bad}");
    }
}

#[test]
fn build_inline_formats_and_limits() {
    let src = "#synth ay\nA t140 l8 o4 cdefgab>c";
    let bin = pikopiko::export::binary::encode(&pikopiko::compile(src).unwrap()).unwrap();
    let go = |inline: Option<&str>, server: &PikoServer| {
        server.do_build(&BuildArgs {
            mml: src.into(),
            dialect: None,
            includes: None,
            include_hex: None,
            inline: inline.map(str::to_string),
        })
    };
    let r = go(Some("base64"), &server());
    let i = &structured(&r)["binary"]["inline"];
    assert_eq!(i["format"], "base64");
    assert_eq!(i["bytes"].as_u64().unwrap() as usize, bin.len());
    assert_eq!(i["text"].as_str().unwrap(), crate::inline::base64(&bin));
    let r = go(Some("rust"), &server());
    let text = structured(&r)["binary"]["inline"]["text"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(text.starts_with(&format!("pub static SONG: [u8; {}]", bin.len())));
    // 知らない書き方は誤り（使える名前つき）
    let r = go(Some("octal"), &server());
    assert_eq!(r.is_error, Some(true));
    // 上限（--max-inline）を超えると返さず、理由を添える
    let small = PikoServer::new(Config {
        max_inline: 4,
        ..Config::default()
    });
    let r = go(Some("hex"), &small);
    let b = &structured(&r)["binary"];
    assert!(b.get("inline").is_none() && b.get("hex").is_none());
    assert!(b["inline_omitted"].is_string() && b["hex_omitted"].is_string());
}

#[cfg(feature = "vgm")]
#[test]
fn render_writes_vgm_and_vgz_for_register_synths_only() {
    let s = server();
    let args = |mml: &str, format: &str| RenderArgs {
        mml: mml.into(),
        dialect: None,
        includes: None,
        sample_rate: None,
        loops: None,
        name: None,
        include_audio: None,
        eq: None,
        format: Some(format.into()),
    };
    let ay = "#synth ay\nA t120 @2 v15 o4 l4 c d e f";
    let vgm = s.do_render(&args(ay, "vgm"));
    assert_eq!(vgm.is_error, Some(false), "{vgm:?}");
    let r = &structured(&vgm)["render"];
    assert_eq!(r["format"], "vgm");
    assert!(r.get("stats").is_none());
    let path = r["path"].as_str().unwrap().to_string();
    assert!(path.ends_with(".vgm"));
    let bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..4], b"Vgm ");
    assert_eq!(r["bytes"].as_u64().unwrap() as usize, bytes.len());

    // vgz は gzip（先頭 2 バイトが 1f 8b）。同じ曲でも別のファイル名
    let vgz = s.do_render(&args(ay, "vgz"));
    let z = &structured(&vgz)["render"];
    assert_eq!(z["format"], "vgz");
    let zbytes = std::fs::read(z["path"].as_str().unwrap()).unwrap();
    assert_eq!(&zbytes[..2], &[0x1f, 0x8b]);
    assert_ne!(z["path"], r["path"]);

    // レジスタを持たない音源（既定の basic）はツールのエラー
    let basic = s.do_render(&args("A t120 @2 v15 o4 l4 c", "vgm"));
    assert_eq!(basic.is_error, Some(true), "{basic:?}");

    // 知らない形式もツールのエラー
    let bad = s.do_render(&args(ay, "flac"));
    assert_eq!(bad.is_error, Some(true));
}
