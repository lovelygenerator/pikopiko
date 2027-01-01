//! `render`：WAV・ループ・出力の EQ・フェード・ラウドネス・ステム・報告・VGM。

use super::*;

#[test]
fn render_writes_wav() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("a.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        "A t120 c4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(bytes.len(), 44 + 4000 * 4); // 0.5 秒
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_ay_wav() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-ay-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("ay.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        "#synth ay pan=abc\nA t120 %env=1 %env_shape=10 c4\nB @1 c4\nC @2 c4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(std::fs::read(&out).unwrap().len(), 44 + 4000 * 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_with_loops() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-loop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("l.wav");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--loops",
            "2",
        ],
        "A t120 c4 * d4",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    // イントロ 0.5 秒 + ループ部 0.5 秒 × 3 = 2 秒
    assert_eq!(std::fs::read(&out).unwrap().len(), 44 + 16000 * 4);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_with_output_eq() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-eq-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let render = |name: &str, eq: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec!["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"];
        if let Some(e) = eq {
            args.extend(["--eq", e]);
        }
        let o = run(&args, "A t120 o2 @2 v15 c2");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        std::fs::read(&out).unwrap()
    };
    // 低い音（o2）を削ると、同じ長さで中身が小さくなる。flat は補正なしと同じ
    let dry = render("dry.wav", None);
    let flat = render("flat.wav", Some("flat"));
    let cut = render("cut.wav", Some("small-speaker,highshelf:3000:-3"));
    assert_eq!(dry, flat);
    assert_eq!(dry.len(), cut.len());
    let energy = |w: &[u8]| -> f64 {
        w[44..]
            .chunks(2)
            .map(|c| f64::from(i16::from_le_bytes([c[0], c[1]])).powi(2))
            .sum()
    };
    assert!(energy(&cut) < energy(&dry) * 0.5);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_rejects_bad_output_eq() {
    for (eq, want) in [
        ("loud", "--eq の「loud」が読めない"),
        ("famicom,famicom,famicom", "--eq のバンドは 6 個まで"),
    ] {
        let o = run(&["render", "-", "-o", "x.wav", "--eq", eq], "A c");
        assert_eq!(o.status.code(), Some(2));
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains(want), "{err}");
    }
}

#[test]
fn render_fade_silences_the_end_and_keeps_the_start() {
    let dir = temp_dir("fade");
    let render = |name: &str, fade: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec!["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"];
        if let Some(f) = fade {
            args.extend(["--fade", f]);
        }
        let o = run(&args, "A t120 o4 @2 v15 c1");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        wav_left(&std::fs::read(&out).unwrap())
    };
    let dry = render("dry.wav", None);
    let faded = render("faded.wav", Some("1"));
    assert_eq!(dry.len(), faded.len());
    // 頭の 1 秒より前は同じ、最後の 1 サンプルは無音、途中は小さくなる
    assert_eq!(dry[..4000], faded[..4000]);
    assert_eq!(*faded.last().unwrap(), 0);
    let tail = dry.len() - 8000;
    let mid = tail + 4000;
    assert!(faded[mid].abs() < dry[mid].abs() || dry[mid] == 0);
    std::fs::remove_dir_all(&dir).ok();
}

/// `--lufs`：書き出した音の統合ラウドネスが目標に近づく。測り直すと目標の ±0.5 LU に入り、
/// 最大値は -1 dBFS を超えない。範囲外の指定は使い方の誤り。
#[test]
fn render_lufs_reaches_the_target_without_passing_the_peak_ceiling() {
    let dir = temp_dir("lufs");
    let render = |name: &str, lufs: Option<&str>| {
        let out = dir.join(name);
        let mut args = vec![
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "48000",
        ];
        if let Some(l) = lufs {
            args.extend(["--lufs", l]);
        }
        let o = run(&args, "A t120 o4 @2 v8 c1 c1");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&o.stderr)
        );
        (
            wav_left(&std::fs::read(&out).unwrap()),
            String::from_utf8_lossy(&o.stderr).into_owned(),
        )
    };
    let measure = |pcm: &[i16]| {
        let x: Vec<f32> = pcm.iter().map(|&v| v as f32 / 32768.0).collect();
        let mut m = pikopiko_visualizer::Loudness::new(48_000);
        m.process(&x, &x);
        m.levels().integrated
    };
    let (dry, _) = render("dry.wav", None);
    let before = measure(&dry);
    // 今より 3 LU 小さい目標：ゲインが下がるだけなので、上限に当たらず目標に届く
    let target = (before - 3.0).round();
    let (wet, msg) = render("wet.wav", Some(&format!("{target}")));
    let after = measure(&wet);
    assert!(
        (after - target).abs() < 0.6,
        "{before} -> {after} (target {target})"
    );
    assert!(msg.contains("LUFS"), "{msg}");
    // 目標を高くしても、最大値は -1 dBFS（32768 × 0.891）を超えない
    let (loud, msg) = render("loud.wav", Some("-6"));
    let peak = loud.iter().map(|&v| (v as i32).abs()).max().unwrap();
    assert!(peak <= 29_200, "{peak}");
    assert!(measure(&loud) >= before - 0.1);
    assert!(msg.contains("LUFS"), "{msg}");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_lufs_rejects_out_of_range_and_skips_silence() {
    for v in ["-41", "-4", "0", "x"] {
        let o = run(&["render", "-", "-o", "x.wav", "--lufs", v], "A c");
        assert_eq!(o.status.code(), Some(2), "{v}");
    }
    let dir = temp_dir("lufs-silent");
    let out = dir.join("s.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--lufs", "-16"],
        "A r1",
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(out.exists());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_fade_rejects_out_of_range() {
    for v in ["0.05", "61", "x"] {
        let o = run(&["render", "-", "-o", "x.wav", "--fade", v], "A c");
        assert_eq!(o.status.code(), Some(2), "{v}");
        assert!(String::from_utf8_lossy(&o.stderr).contains("--fade は 0.1〜60"));
    }
}

#[test]
fn render_stems_writes_one_wav_per_track() {
    let dir = temp_dir("stems");
    let out = dir.join("song.wav");
    let stems = dir.join("stems");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--stems",
            stems.to_str().unwrap(),
        ],
        "A t120 o4 @2 v15 c2\nC t120 o2 @3 v15 g2",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let full = std::fs::read(&out).unwrap();
    let a = std::fs::read(stems.join("song_A.wav")).unwrap();
    let b = std::fs::read(stems.join("song_C.wav")).unwrap();
    // 名前を飛ばした B は空のトラックなので書き出さない
    assert!(!stems.join("song_B.wav").exists());
    // ステムの長さは曲全体と同じで、音が入っていて、トラックごとに違う
    assert_eq!(a.len(), full.len());
    assert_eq!(b.len(), full.len());
    assert!(wav_left(&a).iter().any(|s| s.abs() > 100));
    assert!(wav_left(&b).iter().any(|s| s.abs() > 100));
    assert_ne!(a, b);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_single_track_stem_equals_the_full_mix() {
    let dir = temp_dir("stem1");
    let out = dir.join("one.wav");
    let stems = dir.join("s");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--stems",
            stems.to_str().unwrap(),
        ],
        "A t120 o4 @2 v15 c2",
    );
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(
        std::fs::read(&out).unwrap(),
        std::fs::read(stems.join("one_A.wav")).unwrap()
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn render_report_prints_sections_and_json() {
    let dir = temp_dir("report");
    let out = dir.join("r.wav");
    let src = "A t120 @mark a v4 o4 l1 c c @mark b v15 c c";
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--report",
        ],
        src,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let text = String::from_utf8_lossy(&o.stdout);
    // テストは日本語の表示で走る
    assert!(text.contains("最大dB"), "{text}");
    assert!(text.contains("区間 b：前の区間より"), "{text}");
    assert!(text.contains("仕上がり：ラウドネス"), "{text}");
    let o = run(
        &[
            "render",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--rate",
            "8000",
            "--report",
            "--json",
        ],
        src,
    );
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["sections"][1]["name"], "b");
    assert_eq!(v["notes"][0]["kind"], "loud_jump");
    assert!(v["mix"]["contrast_db"].as_f64().unwrap() >= 6.0);
    assert_eq!(v["mix"]["playing"][0]["velocities"], 2);
    // トラックが 1 つなら、トラックごとの表は出さない（JSON にも `tracks` を入れない）
    assert!(v.get("tracks").is_none() || v["tracks"].as_array().is_some_and(|t| t.len() == 1));
}

#[test]
fn render_report_has_a_per_track_table() {
    let dir = temp_dir("report-tracks");
    let out = dir.join("r.wav");
    let src = "A t120 v15 o4 l1 c c\nB v6 o3 l1 e e";
    let path = out.to_str().unwrap();
    let base = ["render", "-", "-o", path, "--rate", "8000", "--report"];
    let json_args = [base.as_slice(), &["--json"]].concat();
    let o = run(&base, src);
    let text = String::from_utf8_lossy(&o.stdout);
    assert!(text.contains("トラック"), "{text}");
    let o = run(&json_args, src);
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let tracks = v["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["name"], "A");
    // 強く弾いた A のほうが B より大きい
    assert!(tracks[0]["metrics"]["loud_db"].as_f64() > tracks[1]["metrics"]["loud_db"].as_f64());
    assert!(tracks[0]["rms_db"].as_f64() > tracks[1]["rms_db"].as_f64());
}

#[cfg(feature = "vgm")]
#[test]
fn render_writes_vgm_and_vgz_for_register_synths() {
    let dir = temp_dir("vgm");
    let src = "#synth ay-3-8912\n#title demo\nA t120 o4 c2 * d2";
    let vgm = dir.join("song.vgm");
    let o = run(&["render", "-", "-o", vgm.to_str().unwrap()], src);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let plain = std::fs::read(&vgm).unwrap();
    assert_eq!(&plain[0..4], b"Vgm ");
    // .vgz は gzip（先頭 1f 8b）。--vgm-gzip なら .vgm の名前でも gzip にする
    let vgz = dir.join("song.vgz");
    assert_eq!(
        run(&["render", "-", "-o", vgz.to_str().unwrap()], src)
            .status
            .code(),
        Some(0)
    );
    assert_eq!(&std::fs::read(&vgz).unwrap()[0..2], &[0x1f, 0x8b]);
    let gz = dir.join("gz.vgm");
    assert_eq!(
        run(
            &["render", "-", "-o", gz.to_str().unwrap(), "--vgm-gzip"],
            src
        )
        .status
        .code(),
        Some(0)
    );
    assert_eq!(&std::fs::read(&gz).unwrap()[0..2], &[0x1f, 0x8b]);
    // レジスタを持たない音源はエラー
    let bad = run(
        &["render", "-", "-o", dir.join("x.vgm").to_str().unwrap()],
        "A o4 c",
    );
    assert_ne!(bad.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("VGM"));
}
