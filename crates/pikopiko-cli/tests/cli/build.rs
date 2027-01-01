//! `build`：イベント列バイナリの書き出しと、テキストでの出力（`--inline`）。

use super::*;

#[test]
fn build_writes_binary() {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-bin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("a.bin");
    let o = run(
        &["build", "-", "-o", out.to_str().unwrap(), "--json"],
        "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2",
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    let bytes = std::fs::read(&out).unwrap();
    assert_eq!(v["total"], bytes.len());
    assert_eq!(bytes[0] >> 4, 1); // 形式の版
    assert_eq!(bytes[1], 1); // ay-3-8912
    assert!(v.get("max_size").is_none());
    // 予算の内なら成功し、JSON に予算が載る。超えたら書き出したうえで 1
    let total = bytes.len();
    let max = total.to_string();
    let src = "#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2";
    let o = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--json",
            "--max-size",
            &max,
        ],
        src,
    );
    assert_eq!(o.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(v["max_size"], total);
    std::fs::remove_file(&out).unwrap();
    let small = (total - 1).to_string();
    let o = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--max-size",
            &small,
        ],
        src,
    );
    assert_eq!(o.status.code(), Some(1));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("予算を超えた"), "{err}");
    assert!(err.contains("1 バイト超過"), "{err}");
    assert_eq!(std::fs::read(&out).unwrap().len(), total);
    assert_eq!(
        run(&["build", "-", "-o", "x.bin", "--max-size", "0"], src)
            .status
            .code(),
        Some(2)
    );
    assert_eq!(run(&["build", "-"], "A c").status.code(), Some(2)); // -o がない
    assert_eq!(
        run(&["build", "-", "-o", out.to_str().unwrap()], "")
            .status
            .code(),
        Some(2)
    ); // トラックがない
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn build_inline_prints_the_binary_as_text() {
    let dir = temp_dir("inline");
    let out = dir.join("s.bin");
    let src = "#synth ay\nA t140 l8 o4 cdefgab>c\n";
    let r = run(
        &["build", "-", "-o", out.to_str().unwrap(), "--inline", "hex"],
        src,
    );
    assert!(r.status.success());
    let bytes = std::fs::read(&out).unwrap();
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(stdout(&r).trim(), hex);
    let r = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--inline",
            "rust",
        ],
        src,
    );
    assert!(stdout(&r).starts_with(&format!("pub static SONG: [u8; {}]", bytes.len())));
    let r = run(
        &[
            "build",
            "-",
            "-o",
            out.to_str().unwrap(),
            "--inline",
            "octal",
        ],
        src,
    );
    assert!(!r.status.success());
}
