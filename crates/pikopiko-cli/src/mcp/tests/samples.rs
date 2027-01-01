//! 録音のフォルダー（`sample_dir`）から `#sample` を読む道の単体テスト。

use super::*;

/// `#sample` の録音は録音のフォルダー（`sample_dir`）の中からだけ読む。
#[test]
fn samples_are_read_only_inside_the_sample_dir() {
    let root = std::env::temp_dir().join(format!("pikopiko-mcp-samples-{}", std::process::id()));
    let dir = root.join("samples");
    std::fs::create_dir_all(dir.join("drums")).unwrap();
    let wav: Vec<[f32; 2]> = (0..800)
        .map(|i| {
            let v = (i as f32 * 0.05).sin() * 0.5;
            [v, v]
        })
        .collect();
    let bytes = pikopiko::export::wav::encode_pcm16(&wav, 8_000);
    std::fs::write(dir.join("kick.wav"), &bytes).unwrap();
    std::fs::write(dir.join("drums/hat.wav"), &bytes).unwrap();
    std::fs::write(root.join("secret.wav"), &bytes).unwrap();

    let song = |path: &str| format!("#synth pcm\n#sample 0 \"{path}\"\nA @0 c");
    let codes = |s: &PikoServer, path: &str| {
        let r = s.do_check(&check_args(&song(path)));
        let v = structured(&r).clone();
        v["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| {
                (
                    d["code"].as_str().unwrap().to_string(),
                    d["message"].as_str().unwrap_or("").to_string(),
                )
            })
            .collect::<Vec<_>>()
    };

    // フォルダーの指定がなければ読めない（起動の仕方を案内する）
    let d = codes(&server(), "kick.wav");
    assert!(
        d.iter()
            .any(|(c, m)| c == "E0601" && m.contains("--sample-dir")),
        "{d:?}"
    );

    // 組み込みの録音はフォルダーなしでも読める
    assert!(codes(&server(), "@pcm/kick")
        .iter()
        .all(|(c, _)| c != "E0601"));

    let s = PikoServer::new(Config {
        out_dir: root.join("out"),
        lang: "ja",
        sample_dir: Some(dir.clone()),
        ..Config::default()
    });
    assert!(codes(&s, "kick.wav").iter().all(|(c, _)| c != "E0601"));
    assert!(codes(&s, "drums/hat.wav").iter().all(|(c, _)| c != "E0601"));
    let abs = root.join("secret.wav");
    for bad in [
        "../secret.wav",
        "drums/../../secret.wav",
        abs.to_str().unwrap(),
    ] {
        let d = codes(&s, bad);
        assert!(d.iter().any(|(c, _)| c == "E0601"), "{bad}: {d:?}");
        // サーバーのフォルダーの場所は文に出さない
        assert!(
            d.iter().all(|(_, m)| !m.contains(dir.to_str().unwrap())),
            "{bad}: {d:?}"
        );
    }
    // リンクでフォルダーの外へ出るものも読まない
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("secret.wav"), dir.join("link.wav")).unwrap();
        let d = codes(&s, "link.wav");
        assert!(d.iter().any(|(c, _)| c == "E0601"), "{d:?}");
    }
    // ないファイル
    assert!(codes(&s, "none.wav").iter().any(|(c, _)| c == "E0601"));
    std::fs::remove_dir_all(&root).ok();
}

/// 移調は、検査と同じ読み込み（録音のフォルダー `sample_dir` の `#sample`）で書き換えた曲を読み直す。
/// 読み込みが違うと、検査は通るのに書き換えた後の読み直しだけが E0601 で失敗する。
#[test]
fn transpose_reads_samples_like_the_check() {
    let root = std::env::temp_dir().join(format!(
        "pikopiko-mcp-transpose-samples-{}",
        std::process::id()
    ));
    let dir = root.join("samples");
    std::fs::create_dir_all(&dir).unwrap();
    let wav: Vec<[f32; 2]> = (0..800)
        .map(|i| {
            let v = (i as f32 * 0.05).sin() * 0.5;
            [v, v]
        })
        .collect();
    std::fs::write(
        dir.join("kick.wav"),
        pikopiko::export::wav::encode_pcm16(&wav, 8_000),
    )
    .unwrap();
    let s = PikoServer::new(Config {
        out_dir: root.join("out"),
        lang: "ja",
        sample_dir: Some(dir),
        ..Config::default()
    });
    let args = |tracks: Option<Vec<String>>| TransposeArgs {
        mml: "#synth pcm\n#sample 0 \"kick.wav\"\nA @0 o4 c d\nB @0 o4 e\n".into(),
        semitones: 2,
        tracks,
        dialect: None,
        includes: None,
    };
    for tracks in [None, Some(vec!["A".to_string()])] {
        let r = s.do_transpose(&args(tracks.clone()));
        assert_eq!(r.is_error, Some(false), "{tracks:?}: {r:?}");
        let v = structured(&r);
        assert_eq!(v["changed"], true, "{v}");
        assert!(v["mml"].as_str().unwrap().contains("A @0 o4 d e"), "{v}");
    }
    std::fs::remove_dir_all(&root).ok();
}
