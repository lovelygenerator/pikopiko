//! コマンドライン `pikopiko`（`cli` 機能）の動き。
//!
//! 何のためにあるか：実行ファイルを起動して、終了コード・標準出力・標準エラーと書き出したファイルを確かめる。
//! テストはコマンドや話題ごとのモジュールに分け、起動の仕方（`run`・`run_in`）と出力の読み方
//! （`stdout`・`stderr`・`wav_left`）、作業用のフォルダー（`temp_dir`）などの補助はここに置いて共有する
//! （1 つの実行ファイルなので、リンクは 1 回で済む）。
//!
//! 約束：表示の文言を確かめるテストは日本語の文で書いているので、`run` は日本語（`PIKOPIKO_LANG=ja`）で
//! 走らせる。英語の文を確かめるときは `run_in("en", …)`。

#![cfg(feature = "cli")]

mod build;
mod check;
mod edit;
mod language;
mod play;
mod render;
mod synths;
mod tone;
mod user_library;

#[path = "../support/ftl.rs"]
mod ftl;
use ftl::has_japanese;

use std::io::Write;
use std::process::{Command, Output, Stdio};

/// 日本語で走らせる（表示の文言を確かめるテストは日本語の文で書いている）。
fn run(args: &[&str], stdin: &str) -> Output {
    run_in("ja", args, stdin)
}

/// 言語（`PIKOPIKO_LANG`）を決めて走らせる。
fn run_in(lang: &str, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_pikopiko"))
        .args(args)
        .env("PIKOPIKO_LANG", lang)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // 誤ったオプションでは標準入力を読む前に終わるので、BrokenPipe は気にしない
    if let Err(e) = child.stdin.take().unwrap().write_all(stdin.as_bytes()) {
        assert_eq!(e.kind(), std::io::ErrorKind::BrokenPipe, "{e}");
    }
    child.wait_with_output().unwrap()
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pikopiko-cli-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// WAV の 16bit のサンプル（左チャンネルだけ）。
fn wav_left(bytes: &[u8]) -> Vec<i16> {
    bytes[44..]
        .chunks(4)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect()
}

fn write_tones(dir: &std::path::Path, name: &str) {
    std::fs::write(
        dir.join("pikopiko-tones.toml"),
        format!(
            "name = \"{name}\"\nsynth = \"basic\"\nversion = \"0.1.0\"\n[description]\nen = \"mine\"\n[kinds.lead.description]\nen = \"lead\"\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("lead.mml"), "$mine = @0\n").unwrap();
}
