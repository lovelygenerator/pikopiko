//! `render_mml` のステム（トラックごとの WAV）の単体テスト。

use super::*;

/// ステムの試しに使う引数（2 トラック。名前を飛ばした B は空なのでステムを作らない）。
fn stem_args(name: Option<&str>, stems: Option<bool>) -> RenderArgs {
    RenderArgs {
        eq: None,
        fade: None,
        lufs: None,
        mml: "A t120 o4 @2 v15 c2\nC t120 o2 @3 v15 g2".into(),
        dialect: None,
        includes: None,
        sample_rate: Some(8_000),
        loops: None,
        name: name.map(Into::into),
        include_audio: Some(true),
        format: None,
        stems,
    }
}

#[test]
fn render_stems_writes_one_wav_per_track_next_to_the_song() {
    let s = server();
    let r = s.do_render(&stem_args(Some("stem-test"), Some(true)));
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let render = &structured(&r)["render"];
    let dir = std::path::absolute(&s.config().out_dir).unwrap();
    let stems = render["stems"].as_array().unwrap();
    let tracks: Vec<&str> = stems.iter().map(|t| t["track"].as_str().unwrap()).collect();
    assert_eq!(tracks, ["A", "C"]);
    for st in stems {
        let path = std::path::PathBuf::from(st["path"].as_str().unwrap());
        let file = format!("stem-test_{}.wav", st["track"].as_str().unwrap());
        assert_eq!(path, dir.join(file));
        assert_eq!(
            st["bytes"].as_u64().unwrap() as usize,
            std::fs::read(&path).unwrap().len()
        );
        // ステムの長さは曲全体と同じ。数値はそのトラックだけを鳴らしたもの
        assert_eq!(st["frames"], render["frames"]);
        assert_eq!(st["stats"]["silent"], false);
        assert_eq!(st["level"]["name"], st["track"]);
    }
    assert!(!dir.join("stem-test_B.wav").exists());
    // トラックごとの数値は `sections.tracks` にも同じものが入る
    let levels: Vec<&Value> = stems.iter().map(|t| &t["level"]).collect();
    let in_sections: Vec<&Value> = render["sections"]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .collect();
    assert_eq!(levels, in_sections);
    // 音声は曲全体、続いてステムをトラックの順に埋める（合わせて 1 MiB まで）
    assert_eq!(render["audio_embedded"], true);
    assert_eq!(r.content.len(), 4);
    assert!(r.content[1..]
        .iter()
        .all(|b| matches!(b, ContentBlock::Audio(_))));
}

#[test]
fn render_without_stems_keeps_the_name_and_adds_track_numbers() {
    let s = server();
    let plain = s.do_render(&stem_args(None, None));
    assert_eq!(plain, s.do_render(&stem_args(None, Some(false))));
    let render = &structured(&plain)["render"];
    assert!(render.get("stems").is_none() && render.get("tracks_omitted").is_none());
    assert_eq!(plain.content.len(), 2);
    let tracks = render["sections"]["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert!(tracks[0]["rms_db"].is_number() && tracks[0]["metrics"]["loud_db"].is_number());
    // `stems` はファイル名の元に入れない（曲全体の WAV の中身は変わらないため）
    let with = s.do_render(&stem_args(None, Some(true)));
    assert_eq!(structured(&with)["render"]["path"], render["path"]);
}

#[test]
fn render_stems_over_http_write_nothing_and_return_numbers_only() {
    let dir = std::env::temp_dir().join(format!("pikopiko-mcp-stems-http-{}", std::process::id()));
    let s = PikoServer::new(Config {
        out_dir: dir.clone(),
        lang: "ja",
        write_files: false,
        ..Config::default()
    });
    let r = s.do_render(&stem_args(Some("http"), Some(true)));
    assert_eq!(r.is_error, Some(false), "{r:?}");
    assert!(!dir.exists(), "HTTP ではファイルを書かない");
    let stems = structured(&r)["render"]["stems"].as_array().unwrap();
    assert_eq!(stems.len(), 2);
    for st in stems {
        assert!(st.get("path").is_none());
        assert!(st["level"]["rms_db"].is_number() && st["stats"]["peak"].is_number());
    }
    // 埋めるのは曲全体の音だけ
    assert_eq!(r.content.len(), 2);
}

#[test]
fn render_stems_reject_vgm_and_heavy_songs() {
    let s = server();
    for format in ["vgm", "vgz"] {
        let r = s.do_render(&RenderArgs {
            mml: "#synth ay-3-8912\nA c".into(),
            format: Some(format.into()),
            ..stem_args(None, Some(true))
        });
        assert_eq!(r.is_error, Some(true), "{format}");
        assert!(structured(&r)["error"].as_str().unwrap().contains("stems"));
    }
    // 4 秒 × (3 トラック + 1) = 16 秒 > 上限 15 秒
    let s = server_with_limit(15.0);
    let three = |stems| RenderArgs {
        mml: "A t60 c1\nB t60 e1\nC t60 g1".into(),
        ..stem_args(None, stems)
    };
    let r = s.do_render(&three(Some(true)));
    assert_eq!(r.is_error, Some(true));
    assert!(structured(&r)["error"].as_str().unwrap().contains("上限"));
    // `stems` なしなら書き出せて、トラックごとの数値だけを理由つきで省く
    let r = s.do_render(&three(None));
    assert_eq!(r.is_error, Some(false), "{r:?}");
    let render = &structured(&r)["render"];
    assert!(render["tracks_omitted"].as_str().unwrap().contains("上限"));
    assert!(render["sections"].get("tracks").is_none());
    // 2 トラックなら 4 秒 × 3 = 12 秒で上限の内側
    let r = s.do_render(&RenderArgs {
        mml: "A t60 c1\nB t60 e1".into(),
        ..stem_args(None, Some(true))
    });
    assert_eq!(r.is_error, Some(false), "{r:?}");
    assert_eq!(
        structured(&r)["render"]["stems"].as_array().unwrap().len(),
        2
    );
}
