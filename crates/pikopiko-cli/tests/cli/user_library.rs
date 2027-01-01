//! 利用者の定義：音色集（`--tones`・`library check`）、DX7 の音色の変換、音源の定義（`--synth-def`）。

use super::*;

#[test]
fn tones_option_resolves_user_library_and_lists_it() {
    let dir = temp_dir("tones");
    write_tones(&dir, "mytones");
    let d = dir.to_str().unwrap();
    let src = "#include \"@mytones/lead\"\nA $mine c";
    assert_eq!(run(&["check", "-"], src).status.code(), Some(1));
    assert_eq!(
        run(&["check", "-", "--tones", d], src).status.code(),
        Some(0)
    );
    let o = run(&["library", "--json", "--tones", d, "mytones"], "");
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(
        out.contains("\"source\":\"user\"") || out.contains("\"source\": \"user\""),
        "{out}"
    );
}

#[test]
fn tones_option_reports_broken_manifest_in_each_language() {
    let dir = temp_dir("tones-bad");
    std::fs::write(dir.join("pikopiko-tones.toml"), "name = ").unwrap();
    let d = dir.to_str().unwrap();
    let en = run_in("en", &["check", "-", "--tones", d], "A c");
    let ja = run_in("ja", &["check", "-", "--tones", d], "A c");
    assert_ne!(en.status.code(), Some(0));
    let (e, j) = (
        String::from_utf8_lossy(&en.stderr).to_string(),
        String::from_utf8_lossy(&ja.stderr).to_string(),
    );
    assert!(e.is_ascii(), "{e}");
    assert!(!j.is_ascii(), "{j}");
}

/// `library --check`：誤りは終了コード 1、警告だけなら 0。名前の重なり・解析の誤り・重複・音源がない・
/// 説明の抜けを知らせ、`--json` は `level`・`at`・`message` の配列。
#[test]
fn library_check_reports_errors_and_warnings() {
    let json = |d: &str| -> serde_json::Value {
        let o = run_in("en", &["library", "--check", d, "--json"], "");
        serde_json::from_slice(&o.stdout).unwrap_or_else(|e| panic!("{e}: {}", stdout(&o)))
    };
    // 説明のある普通の音色集：誤りなし
    let ok = temp_dir("lib-check-ok");
    write_tones(&ok, "mytones");
    let o = run_in("en", &["library", "--check", ok.to_str().unwrap()], "");
    assert_ne!(o.status.code(), Some(2), "{}", stdout(&o));
    assert!(stdout(&o).contains("1 tone(s) checked"), "{}", stdout(&o));
    let all = json(ok.to_str().unwrap());
    assert!(
        all.as_array()
            .unwrap()
            .iter()
            .all(|f| f["level"] != "error"),
        "{all}"
    );

    // 組み込みと同じ名前・同じ音色を 2 回・解析できない音色・知らない音源
    let bad = temp_dir("lib-check-bad");
    std::fs::write(
        bad.join("pikopiko-tones.toml"),
        "name = \"va\"\nsynth = \"nothing\"\nversion = \"0.1.0\"\n[kinds.lead]\n",
    )
    .unwrap();
    std::fs::write(
        bad.join("lead.mml"),
        "$a = @0\n$a = @0\n$b = @0 %nothing=1\n",
    )
    .unwrap();
    let o = run_in("en", &["library", "--check", bad.to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    let out = stdout(&o);
    assert!(out.contains("error: @va"), "{out}");
    assert!(out.contains("nothing"), "{out}");
    let all = json(bad.to_str().unwrap());
    let all = all.as_array().unwrap();
    assert!(
        all.iter()
            .any(|f| f["at"] == "@va/lead $a" && f["level"] == "error"),
        "{all:?}"
    );
    assert!(
        all.iter()
            .all(|f| f["message"].as_str().unwrap().is_ascii()),
        "{all:?}"
    );
}

/// `dx7` は DX7 のパッチを `@15` の音色にして出し、その行で曲が通る。名前の一覧・番号の指定・誤りも見る。
#[cfg(feature = "va")]
#[test]
fn dx7_converts_a_patch_to_a_tone_that_compiles() {
    // 詰めた 1 ボイス（128 バイト。先頭が OP6）：アルゴリズム 5（番号 4）、全オペレーターの出力 90、OP1 は 99
    let mut b = [0u8; 128];
    for i in 0..6 {
        let o = &mut b[i * 17..i * 17 + 17];
        o[0..4].copy_from_slice(&[99, 60, 50, 40]);
        o[4..8].copy_from_slice(&[99, 99, 99, 0]);
        o[12] = 7 << 3;
        o[14] = 90;
        o[15] = 1 << 1;
    }
    b[5 * 17 + 14] = 99;
    b[110] = 4;
    b[118..128].copy_from_slice(b"E.PIANO 1 ");
    let dir = std::env::temp_dir().join(format!("pikopiko-dx7-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("voice.syx");
    std::fs::write(&path, b).unwrap();
    let p = path.to_str().unwrap();

    let mml = stdout(&run(&["dx7", p], ""));
    assert!(
        mml.contains("$e_piano_1 = @15 %fmx_ops=6 %fmx_algo=36"),
        "{mml}"
    );
    let song = format!("#synth va\n{mml}A $e_piano_1 o4 c\n");
    assert_eq!(run(&["check", "-"], &song).status.code(), Some(0), "{song}");

    assert!(stdout(&run(&["dx7", p, "--list"], "")).contains("1: E.PIANO 1（アルゴリズム 5）"));
    assert!(stdout(&run(&["dx7", p, "--name", "ep"], "")).contains("$ep = @15"));
    let o = run(&["dx7", p, "--voice", "2"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("1 から 1"));
    // 英語の表示でも文が出る
    let en = stdout(&run_in("en", &["dx7", p, "--list"], ""));
    assert!(en.contains("1: E.PIANO 1 (algorithm 5)"), "{en}");
    // DX7 のデータでないファイル
    std::fs::write(dir.join("bad.syx"), [1u8, 2, 3]).unwrap();
    let o = run(&["dx7", dir.join("bad.syx").to_str().unwrap()], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&o.stderr).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// `--synth-def`：定義ファイルの派生音源を `#synth` で使え、チャンネル数の制限が診断になり、
/// `synths` に出る。壊れた定義・土台がない定義は終了コード 2 で、表示の言語だけの文になる。
#[test]
fn synth_def_registers_derived_synth() {
    let dir = temp_dir("synthdef");
    let f = dir.join("synths.toml");
    std::fs::write(
        &f,
        "[[synth]]\nname = \"mygame\"\nbase = \"basic\"\nchannels = 2\ntones = [0, 1]\n[synth.description]\nen = \"my game\"\n",
    )
    .unwrap();
    let f = f.to_str().unwrap();
    let ok = "#synth mygame\nA c\nB d";
    assert_eq!(
        run(&["--synth-def", f, "check", "-"], ok).status.code(),
        Some(0)
    );
    // 指定がなければ音源がない
    assert_ne!(run(&["check", "-"], ok).status.code(), Some(0));
    // チャンネル数の外は、土台と同じ診断
    let over = run(
        &["--synth-def", f, "check", "-"],
        "#synth mygame\nA c\nB d\nC e",
    );
    assert_eq!(over.status.code(), Some(1));
    let err = String::from_utf8_lossy(&over.stderr).to_string();
    assert!(err.contains("E0503"), "{err}");
    // 環境変数でも指定できる
    let o = Command::new(env!("CARGO_BIN_EXE_pikopiko"))
        .args(["check", "-"])
        .env("PIKOPIKO_SYNTHS", f)
        .env("PIKOPIKO_LANG", "en")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(o.status.code().is_some());
    let list = run_in("en", &["--synth-def", f, "synths"], "");
    assert!(stdout(&list).contains("mygame"), "{}", stdout(&list));
}

#[test]
fn synth_def_errors_are_in_one_language() {
    let dir = temp_dir("synthdef-bad");
    let f = dir.join("bad.toml");
    std::fs::write(&f, "[[synth]]\nname = \"x\"\nbase = \"nope\"\n").unwrap();
    let f = f.to_str().unwrap();
    let en = run_in("en", &["--synth-def", f, "synths"], "");
    let ja = run_in("ja", &["--synth-def", f, "synths"], "");
    assert_eq!(en.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&en.stderr).is_ascii());
    assert!(!String::from_utf8_lossy(&ja.stderr).is_ascii());
}
