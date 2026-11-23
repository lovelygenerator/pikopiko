//! C から呼ぶ試験：ヘッダー `include/pikopiko.h` を使う C の試験（`tests/smoke.c`）を、このクレートの
//! 静的ライブラリにリンクして走らせる。C のコンパイラ（`cc`）がなければ飛ばす。
//! ヘッダーと実装の食い違い（関数の名前）も確かめる。

use std::path::{Path, PathBuf};
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// ヘッダーに書いた関数（`piko_…(` の名前）。
fn header_functions() -> Vec<String> {
    let h = std::fs::read_to_string(crate_dir().join("include/pikopiko.h")).unwrap();
    let mut names = Vec::new();
    for line in h.lines() {
        // 関数の宣言の行だけ（コメントの中の `piko_seq_new` などは `*` や空白で始まる）
        if line.starts_with(|c: char| c.is_ascii_alphabetic()) {
            if let Some(i) = line.find("piko_") {
                let rest = &line[i..];
                if let Some(j) = rest.find('(') {
                    names.push(rest[..j].to_string());
                }
            }
        }
    }
    names
}

#[test]
fn header_declares_every_exported_function() {
    let src = std::fs::read_to_string(crate_dir().join("src/lib.rs")).unwrap();
    let mut exported: Vec<String> = src
        .lines()
        .filter_map(|l| {
            let i = l.find("extern \"C\" fn ")?;
            let rest = &l[i + "extern \"C\" fn ".len()..];
            Some(rest[..rest.find('(')?].to_string())
        })
        .collect();
    let mut declared = header_functions();
    exported.sort();
    declared.sort();
    assert_eq!(exported, declared);
}

/// `staticlib`（`libpikopiko_ffi.a`）の置き場所：テストの実行ファイルの 2 つ上（`target/<profile>/`）。
fn staticlib() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.parent()?;
    let lib = dir.join("libpikopiko_ffi.a");
    lib.exists().then_some(lib)
}

fn has_cc() -> bool {
    Command::new("cc").arg("--version").output().is_ok()
}

#[test]
fn c_program_plays_a_binary() {
    if !has_cc() {
        eprintln!("skipped: no C compiler");
        return;
    }
    let Some(lib) = staticlib() else {
        eprintln!("skipped: libpikopiko_ffi.a is not built");
        return;
    };
    let tmp = std::env::temp_dir().join(format!("pikopiko-ffi-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    // 鳴らすバイナリ：MML をこの場で翻訳して書き出す
    let song = pikopiko::compile("A t240 o4 l16 c d e f g a b > c").unwrap();
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    let bin = tmp.join("song.bin");
    std::fs::write(&bin, bytes).unwrap();
    let exe = tmp.join("smoke");
    let out = Command::new("cc")
        .arg(crate_dir().join("tests/smoke.c"))
        .arg("-I")
        .arg(crate_dir().join("include"))
        .arg(&lib)
        .args(["-lpthread", "-ldl", "-lm", "-o"])
        .arg(&exe)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).arg(&bin).output().unwrap();
    assert!(
        run.status.success(),
        "{}{}",
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).contains("ok"));
    let _ = std::fs::remove_dir_all(&tmp);
    let _: &Path = &lib;
}
