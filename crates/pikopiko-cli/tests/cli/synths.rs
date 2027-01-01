//! `synths`・`library` の一覧と、機能で入る音源（`va`・`sfx`・`sfx-hd`）の検査と書き出し。

use super::*;

#[test]
fn synths_lists_builtin_synths() {
    let o = run(&["synths", "--json"], "");
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let names: Vec<&str> = v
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
    if cfg!(feature = "voice") {
        expected.push("voice");
    }
    assert_eq!(names, expected);
    assert_eq!(v[1]["params"][0]["name"], "env");
    assert_eq!(v[1]["params"][1]["scope"], "synth");
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("%env_period=1〜65535"));
}

/// `library` は音色集の音色を `#include` の行と一緒に出し、その行と `$名前` で曲が通る。
#[cfg(feature = "va")]
#[test]
fn library_shows_tones_that_compile() {
    let text = stdout(&run(&["library"], ""));
    assert!(text.contains("#include \"@va/bass\""), "{text}");
    assert!(text.contains("[bass/synth_bass] $pluck_bass: "), "{text}");
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["library", "@va/bass", "--json"], ""))).unwrap();
    let tones = v.as_array().unwrap();
    assert!(!tones.is_empty());
    for t in tones {
        assert_eq!(t["file"], "@va/bass");
        let src = format!(
            "#synth va\n#include \"{}\"\nA ${} o2 c4\n",
            t["file"].as_str().unwrap(),
            t["name"].as_str().unwrap()
        );
        let o = run(&["check", "-"], &src);
        assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    }
    // `list_synths`（`synths --json`）の `library` と同じ形
    let synths: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["synths", "--json"], ""))).unwrap();
    let va = synths
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "va")
        .unwrap();
    assert_eq!(va["library"][0].as_object().unwrap().len(), 5);
    // 知らない音色集は使い方の誤り（あるものを案内する）
    let o = run_in("en", &["library", "@va/nothing"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("@va/bass"), "{}", stderr(&o));
}

/// `library --instrument` は、同じ楽器の音色だけを種類のファイルをまたいで出す。楽器は id でも表示名でも、
/// 名前の一部でも引ける（ちょうど同じ名前があればそれだけ）。
#[cfg(feature = "va")]
#[test]
fn library_lists_the_variations_of_an_instrument() {
    let names = |args: &[&str]| -> Vec<(String, String)> {
        let v: serde_json::Value = serde_json::from_str(&stdout(&run(args, ""))).unwrap();
        let of = |t: &serde_json::Value, k: &str| t[k].as_str().unwrap().to_string();
        let tones = v.as_array().unwrap().iter();
        tones
            .map(|t| (of(t, "name"), of(t, "instrument")))
            .collect()
    };
    let piano = names(&["library", "--instrument", "piano", "--json"]);
    assert!(piano.len() >= 5, "{piano:?}");
    assert!(piano.iter().all(|(_, i)| i == "piano"), "{piano:?}");
    assert_eq!(
        piano,
        names(&["library", "--instrument", "ピアノ", "--json"])
    );
    let guitar = names(&["library", "--instrument", "guitar", "--json"]);
    for i in ["electric_guitar", "acoustic_guitar"] {
        assert!(guitar.iter().any(|(_, g)| g == i), "{guitar:?}");
    }
    // 音色集の絞り込みと合わせられる（フルートは `lead` にも 1 つある）
    let lead = names(&["library", "@va/lead", "--instrument", "flute", "--json"]);
    assert_eq!(lead.len(), 1, "{lead:?}");
    // 知らない楽器は、使える楽器を案内する
    let o = run_in("en", &["library", "--instrument", "nothing"], "");
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("piano [piano]"), "{}", stderr(&o));
}

/// va のプリセットは、`synths --json` の `macro` の行をそのまま曲の先頭に書けば使える。
#[cfg(feature = "va")]
#[test]
fn synths_lists_va_presets_as_macros() {
    let v: serde_json::Value =
        serde_json::from_str(&stdout(&run(&["synths", "--json"], ""))).unwrap();
    let va = v
        .as_array()
        .unwrap()
        .iter()
        .position(|c| c["name"] == "va")
        .unwrap();
    let presets = v[va]["presets"].as_array().unwrap();
    assert!(presets.len() >= 10);
    assert!(v[1]["presets"].as_array().unwrap().is_empty());
    let mut src = String::from("#synth va\n");
    // 定義を使うプリセットは、その定義の行（`defs`）をマクロの行より前に書く（重ねない）
    let mut defs: Vec<&str> = Vec::new();
    for p in presets {
        for d in p["defs"].as_array().into_iter().flatten() {
            let d = d.as_str().unwrap();
            if !defs.contains(&d) {
                defs.push(d);
                src += d;
                src += "\n";
            }
        }
    }
    for p in presets {
        src += p["macro"].as_str().unwrap();
        src += "\n";
    }
    // 1 つのトラックで順に全部鳴らす（プリセットの数はトラック数の上限より多い）
    src += "A";
    for p in presets {
        src += &format!(" ${} o4 c4", p["name"].as_str().unwrap());
    }
    src += "\n";
    let o = run(&["check", "-"], &src);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$trance_lead = @1"));
}

const VA_SONG: &str = "#synth va\nA t138 @5 o1 [a4]2\nB @1 %cutoff=60 %duck=80 o4 l8 [c e g >c<]2";

#[cfg(feature = "va")]
#[test]
fn va_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], VA_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-va-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("va.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        VA_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav.len() > 44 + 8000 * 4, "{}", wav.len());
    // va で鳴っている（無音ではない）
    assert!(wav[44..].iter().any(|&b| b != 0));
    std::fs::remove_dir_all(&dir).ok();
}

const SFX_SONG: &str = "#synth sfx\nA t150 @0 o4 c8 e8 @1 c4\nB @2 o3 r4 c2";

#[cfg(feature = "sfx")]
#[test]
fn sfx_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], SFX_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-sfx-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("sfx.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        SFX_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav[44..].iter().any(|&b| b != 0));
    // 爆発は曲の終わり（0.8 秒）の後も最後まで鳴る
    assert!(wav.len() > 44 + 8000 * 4, "{}", wav.len());
    // 音源の一覧にプリセットが出る
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$laser_heavy"), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(not(feature = "sfx"))]
#[test]
fn sfx_synth_needs_the_feature() {
    let o = run(&["check", "-"], SFX_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
}

const SFX_HD_SONG: &str = "#synth sfx-hd\nA t150 @0 o4 c4 @1 c4\nB @2 o3 r4 c2";

#[cfg(feature = "sfx-hd")]
#[test]
fn sfx_hd_synth_checks_and_renders() {
    assert_eq!(run(&["check", "-"], SFX_HD_SONG).status.code(), Some(0));
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-sfx-hd-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("hd.wav");
    let o = run(
        &["render", "-", "-o", out.to_str().unwrap(), "--rate", "8000"],
        SFX_HD_SONG,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let wav = std::fs::read(&out).unwrap();
    assert!(wav[44..].iter().any(|&b| b != 0));
    // 爆発とリバーブの余韻は曲の終わり（0.8 秒）の後も鳴る
    assert!(wav.len() > 44 + 8000 * 4 * 2, "{}", wav.len());
    let text = stdout(&run(&["synths"], ""));
    assert!(text.contains("$hd_explosion_big"), "{text}");
    std::fs::remove_dir_all(&dir).ok();
}

#[cfg(not(feature = "sfx-hd"))]
#[test]
fn sfx_hd_synth_needs_the_feature() {
    let o = run(&["check", "-"], SFX_HD_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
}

#[cfg(not(feature = "va"))]
#[test]
fn va_synth_needs_the_feature() {
    let o = run(&["check", "-"], VA_SONG);
    assert_eq!(o.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0501"));
}
