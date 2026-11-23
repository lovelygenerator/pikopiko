//! ビルドの前に作るもの：
//!
//! - `locales/*.ftl`（診断の文・言葉・エラーの文・音源の説明）を静的な表にする。本体の表
//!   （`text_table::CATALOGS`）と、機能で入れる部分の表（`va`・`sfx`・`sfx-hd`・`mixer`）を分ける。
//!   機能の表はそのモジュールが持つので、機能を入れなければ文も入らない。
//! - `va` の音色集のファイルの一覧（`synth::tones::va::FILES`）と、そこから作るプリセットの一覧
//!   （`synth::va::presets::PRESETS`）。音色の正本は `tones/va/*.mml` だけにし、同じ名前で中身の違う
//!   音色を 2 か所に持たないため（プリセットは音色集の音色を Rust の定数として引ける形）。
//!   `sfx` の音色集（`tones/sfx/`、ファイル名は効果音のカテゴリ）も同じ形で作る。

use std::fmt::Write as _;
use std::path::Path;

/// 機能で入れる部分の文（種類）と、書き出すファイル。
const FEATURE_TABLES: &[(&[&str], &str)] = &[
    (&["synths-va", "errors-va"], "text-va.rs"),
    (&["synths-sn76489"], "text-sn76489.rs"),
    (&["synths-2a03"], "text-2a03.rs"),
    (&["synths-scc"], "text-scc.rs"),
    (&["synths-dmg"], "text-dmg.rs"),
    (&["synths-sfx"], "text-sfx.rs"),
    (&["synths-sfx-hd", "errors-sfx-hd"], "text-sfx-hd.rs"),
    (&["errors-mixer"], "text-mixer.rs"),
];

/// `va` の音色集のファイル（一覧に出す順）。種類ごとのファイルはファイル名が種類。
/// `false` はまとめて読むだけのファイル（種類を持たず、音色の一覧とプリセットに出ない）。
const VA_TONE_FILES: &[(&str, bool)] = &[
    ("lead", true),
    ("guitar", true),
    ("pluck", true),
    ("pad", true),
    ("chord", true),
    ("bell", true),
    ("keys", true),
    ("vocal", true),
    ("strings", true),
    ("bass", true),
    ("kick", true),
    ("snare", true),
    ("hat", true),
    ("crash", true),
    ("tom", true),
    ("fx", true),
    ("drums", false),
    ("all", false),
];

/// 音色集のファイルの種類から、プリセットの種類（`presets::kind`）を決める。ドラムは音色集では
/// キック・スネアなどに分けて測るが、プリセットの一覧では 1 つの種類 `drum` にまとめる
/// （`list_synths` などで案内してきた種類を変えないため）。
fn preset_kind(file: &str) -> &str {
    match file {
        "kick" | "snare" | "hat" | "crash" | "tom" => "drum",
        other => other,
    }
}

/// ファイルの行頭の `$名前 = 中身` を書いた順に返す（`synth::ToneFile::tones` と同じ読み方）。
fn tones(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix('$')?;
            let (name, body) = rest.split_once('=')?;
            let body = body.split(';').next().unwrap_or("").trim();
            Some((name.trim().to_string(), body.to_string()))
        })
        .collect()
}

/// `sfx` の音色集のファイル（一覧に出す順）。ファイル名は効果音のカテゴリ（プリセットの種類と同じ）。
const SFX_TONE_FILES: &[(&str, bool)] = &[
    ("pickup", true),
    ("shoot", true),
    ("explosion", true),
    ("powerup", true),
    ("hit", true),
    ("jump", true),
    ("ui", true),
    ("all", false),
];

fn va_tones() {
    tone_set("va", VA_TONE_FILES, preset_kind);
}

/// `sfx-hd` の音色集のファイル（一覧に出す順）。ファイル名は効果音のカテゴリ（プリセットの種類と同じ）。
const SFX_HD_TONE_FILES: &[(&str, bool)] = &[
    ("shoot", true),
    ("explosion", true),
    ("hit", true),
    ("pickup", true),
    ("ui", true),
    ("move", true),
    ("powerup", true),
    ("all", false),
];

fn sfx_tones() {
    tone_set("sfx", SFX_TONE_FILES, |file| file);
    tone_set("sfx-hd", SFX_HD_TONE_FILES, |file| file);
}

/// `tones/<dir>/` の音色集から、ファイルの一覧（`<dir>-tone-files.rs`）とプリセットの一覧
/// （`<dir>-presets.rs`）を作る。`kind_of` はファイル名からプリセットの種類を決める。
fn tone_set(dir_name: &str, list: &[(&str, bool)], kind_of: fn(&str) -> &str) {
    let dir_s = format!("tones/{dir_name}");
    let dir = Path::new(&dir_s);
    println!("cargo:rerun-if-changed={dir_s}");
    let mut files = String::from("&[\n");
    let mut presets = String::from("&[\n");
    for (name, has_kind) in list {
        let path = dir.join(format!("{name}.mml"));
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()));
        let kind = if *has_kind {
            format!("Some({name:?})")
        } else {
            "None".into()
        };
        writeln!(
            files,
            "    file({name:?}, {kind}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/tones/{dir_name}/{name}.mml\"))),"
        )
        .unwrap();
        if *has_kind {
            for (tone, body) in tones(&text) {
                writeln!(
                    presets,
                    "    preset({tone:?}, {:?}, {body:?}),",
                    kind_of(name)
                )
                .unwrap();
            }
        }
    }
    files.push(']');
    presets.push(']');
    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(
        Path::new(&out).join(format!("{dir_name}-tone-files.rs")),
        files,
    )
    .unwrap();
    std::fs::write(
        Path::new(&out).join(format!("{dir_name}-presets.rs")),
        presets,
    )
    .unwrap();
}

fn main() {
    let all: Vec<&str> = FEATURE_TABLES
        .iter()
        .flat_map(|(kinds, _)| kinds.iter().copied())
        .collect();
    pikopiko_textgen::generate_except("locales", &all, "text.rs");
    for (kinds, out) in FEATURE_TABLES {
        pikopiko_textgen::generate_only("locales", kinds, out);
    }
    va_tones();
    sfx_tones();
}
