//! C の側の試験：ヘッダー `include/pikopiko_runtime.h` が cbindgen で作り直した中身と同じこと（`cbindgen` が
//! なければ飛ばす）と、ヘッダーを使う C の試験（`tests/smoke.c`）を静的ライブラリにリンクして走らせること
//! （C のコンパイラ `cc` か静的ライブラリがなければ飛ばす）。

use std::path::PathBuf;
use std::process::Command;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// リポジトリに置いたヘッダーは、cbindgen で作り直した中身と同じ（作り直すときは
/// `cbindgen --config cbindgen.toml --output include/pikopiko_runtime.h` をクレートのフォルダーで）。
#[test]
fn header_is_up_to_date() {
    let dir = crate_dir();
    let out = match Command::new("cbindgen")
        .current_dir(&dir)
        .args(["--config", "cbindgen.toml", "--quiet"])
        .output()
    {
        Ok(o) if o.status.success() => o.stdout,
        _ => {
            eprintln!("skipped: cbindgen is not installed");
            return;
        }
    };
    let made = String::from_utf8(out).unwrap();
    let kept = std::fs::read_to_string(dir.join("include/pikopiko_runtime.h")).unwrap();
    assert!(
        made == kept,
        "include/pikopiko_runtime.h is stale: run cbindgen --config cbindgen.toml --output include/pikopiko_runtime.h"
    );
}

/// `staticlib`（`libpikopiko_runtime_ffi.a`）の置き場所：試験の実行ファイルの 2 つ上（`target/<profile>/`）。
fn staticlib() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let lib = exe.parent()?.parent()?.join("libpikopiko_runtime_ffi.a");
    lib.exists().then_some(lib)
}

#[test]
fn c_program_plays_a_binary() {
    if Command::new("cc").arg("--version").output().is_err() {
        eprintln!("skipped: no C compiler");
        return;
    }
    let Some(lib) = staticlib() else {
        eprintln!("skipped: libpikopiko_runtime_ffi.a is not built");
        return;
    };
    let tmp = std::env::temp_dir().join(format!("pikopiko-runtime-ffi-{}", std::process::id()));
    std::fs::create_dir_all(&tmp).unwrap();
    let (song, _) = pikopiko::synth::compile("#synth ay\nA t240 o4 l16 c d e f g a b > c");
    let bytes = pikopiko::export::binary::encode(&song.unwrap()).unwrap();
    let bin = tmp.join("song.bin");
    std::fs::write(&bin, bytes).unwrap();
    let exe = tmp.join("smoke");
    let out = Command::new("cc")
        .arg("-std=c11")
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
        "exit {:?} {}{}",
        run.status.code(),
        String::from_utf8_lossy(&run.stdout),
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(String::from_utf8_lossy(&run.stdout).starts_with("ok"));
    let _ = std::fs::remove_dir_all(&tmp);
}
