//! `render_mml`（WAV・VGM の書き出し・音の数値・仕上げの EQ／フェード／音量・引数の確かめ）の単体テスト。

use super::*;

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
fn render_writes_a_wav_inside_the_out_dir_and_reports_stats() {
    let s = server();
    let args = RenderArgs {
        eq: None,
        fade: None,
        lufs: None,
        mml: "A t120 @2 v15 o5 l4 c e g".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(22_050),
        loops: None,
        name: Some("unit-test".into()),
        include_audio: None,
        format: None,
        stems: None,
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
        fade: None,
        lufs: None,
        mml: "A t240 l16 c d e f".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops,
        name: None,
        include_audio: Some(true),
        format: None,
        stems: None,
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
        fade: None,
        lufs: None,
        mml: "A r1".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
        stems: None,
    });
    assert_eq!(structured(&r)["render"]["stats"]["silent"], true);
    // 区間ごとの数値：マーカーで区間が分かれ、音量差の注意が付く
    let r = s.do_render(&RenderArgs {
        eq: None,
        fade: None,
        lufs: None,
        mml: "A @mark quiet v4 o4 l1 c c @mark loud v15 c c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
        stems: None,
    });
    let sections = &structured(&r)["render"]["sections"];
    assert_eq!(sections["sections"][0]["name"], "quiet");
    assert_eq!(sections["sections"][1]["name"], "loud");
    assert_eq!(sections["notes"][0]["kind"], "loud_jump");
    assert!(sections["max_loud_jump_db"].as_f64().unwrap() >= 6.0);
    // 曲全体の仕上がりも同じ所に入る
    assert_eq!(sections["mix"]["playing"][0]["name"], "A");
    assert!(sections["mix"]["hints"].is_array());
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
        fade: None,
        lufs: None,
        mml: "A c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: Some("x".into()),
        include_audio: None,
        format: None,
        stems: None,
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
        fade: None,
        lufs: None,
        mml: "A c".into(),
        dialect: None,
        includes: None,
        sample_rate: None,
        loops: None,
        name: None,
        include_audio: None,
        format: None,
        stems: None,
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
        RenderArgs {
            fade: Some(0.0),
            ..base()
        },
        RenderArgs {
            fade: Some(61.0),
            ..base()
        },
        RenderArgs {
            lufs: Some(0.0),
            ..base()
        },
        RenderArgs {
            lufs: Some(-50.0),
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
fn render_applies_the_output_eq_and_reports_it() {
    let s = server();
    let base = || RenderArgs {
        eq: None,
        fade: None,
        lufs: None,
        mml: "A t120 @2 v15 o2 l2 c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
        stems: None,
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
fn render_applies_fade_and_lufs_like_the_cli() {
    let s = server();
    let base = || RenderArgs {
        eq: None,
        fade: None,
        lufs: None,
        mml: "A t120 @2 v15 o4 l4 c e g >c".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: None,
        include_audio: None,
        format: None,
        stems: None,
    };
    let dry = s.do_render(&base());
    let faded = s.do_render(&RenderArgs {
        fade: Some(1.0),
        ..base()
    });
    let loud = s.do_render(&RenderArgs {
        lufs: Some(-14.0),
        ..base()
    });
    for r in [&dry, &faded, &loud] {
        assert_eq!(r.is_error, Some(false), "{r:?}");
    }
    let (d, f, l) = (
        &structured(&dry)["render"],
        &structured(&faded)["render"],
        &structured(&loud)["render"],
    );
    // 指定したものは別のファイルに書き、返事に載せる（指定しなければ載せない）
    assert_ne!(d["path"], f["path"]);
    assert_ne!(d["path"], l["path"]);
    assert!(d.get("fade").is_none() && d.get("lufs").is_none());
    assert_eq!(f["fade"], 1.0);
    // フェードは最後を無音にする：末尾の無音が伸びる
    assert!(
        f["stats"]["silent_tail_secs"].as_f64().unwrap()
            >= d["stats"]["silent_tail_secs"].as_f64().unwrap()
    );
    assert!(f["stats"]["rms"].as_f64().unwrap() < d["stats"]["rms"].as_f64().unwrap());
    // ラウドネス：コマンドラインと同じ計算で倍率を決める
    let lu = &l["lufs"];
    assert_eq!(lu["target"], -14.0);
    let mut samples = {
        let song = pikopiko::compile("A t120 @2 v15 o4 l4 c e g >c").unwrap();
        let synth = pikopiko::synth::create_for_song(pikopiko::synth::all(), &song, 8_000);
        pikopiko::render_to_vec_looped_with(&song, 8_000, synth, 0)
    };
    let g = crate::finish::loudness_gain(&samples, 8_000, -14.0).unwrap();
    crate::finish::apply_gain(&mut samples, g.gain);
    assert!((lu["measured"].as_f64().unwrap() - f64::from(g.measured)).abs() < 1e-3);
    assert!((lu["gain_db"].as_f64().unwrap() - 20.0 * f64::from(g.gain).log10()).abs() < 1e-3);
    assert_eq!(lu["limited"], g.limited);
    // 最大値は -1 dBFS を超えない
    assert!(l["stats"]["peak"].as_f64().unwrap() <= 0.8913);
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
        fade: None,
        lufs: None,
        format: Some(format.into()),
        stems: None,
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
