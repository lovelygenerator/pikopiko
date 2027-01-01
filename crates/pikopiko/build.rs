//! ビルドの前に作るもの：
//!
//! - `locales/*.ftl`（診断の文・言葉・エラーの文・音源の説明）を静的な表にする。本体の表
//!   （`text_table::CATALOGS`）と、機能で入れる部分の表（`va`・`sfx`・`sfx-hd`・出力の `mixer`・トラックのミキサー）を分ける。
//!   機能の表はそのモジュールが持つので、機能を入れなければ文も入らない。
//! - `va` の音色集のファイルの一覧（`synth::tones::va::FILES`）と、そこから作るプリセットの一覧
//!   （`synth::va::presets::PRESETS`）。音色の正本は `tones/va/*.mml` だけにし、同じ名前で中身の違う
//!   音色を 2 か所に持たないため（プリセットは音色集の音色を Rust の定数として引ける形）。
//!   `sfx` の音色集（`tones/sfx/`、ファイル名は効果音のカテゴリ）も同じ形で作る。
//! - 音色がどの楽器かの表（`tones/<音源>/instruments.txt`。あれば）。ファイルの一覧に入れる（下の [`read_instruments`]）。
//! - 音色集の土台（`tones/<音源>/base/*.mml` の `$base_名前`）を音色に差し込んだ、埋め込む音色集のファイル
//!   （下の [`expand_bases`]）。土台は書く側の道具で、埋め込む音色集・プリセット・測定には平らな形だけが入る。
//! - 機能の組み合わせに付けた名前（cfg。下の [`FEATURE_CFGS`]）を出す。

use std::fmt::Write as _;
use std::path::Path;

/// 機能の組み合わせの名前と、その名前が立つ機能（どれか 1 つでも入っていれば立つ）。
///
/// 何のためにあるか：同じ機能の並びを `#[cfg(any(…))]` として何か所にも手で書くと、音源を足したときに一部だけ
/// 直し忘れて並びがずれる。並びをここ 1 か所に置き、コードでは名前（`#[cfg(track_mixer)]`）で書く。名前は
/// このクレートの中（本体・テスト・例・ベンチ）だけで使える（使う側のクレートには届かない）。
const FEATURE_CFGS: &[(&str, &[&str])] = &[
    // 音源によらないトラックのミキサー（`mixer::TrackMixer`）を組み込む音源
    ("track_mixer", &["va", "sfx", "sfx-hd"]),
    // チップの音源（内蔵の `basic`・`ay`・`buzzer` と、機能で入る音源）。歌う音源 `voice` は入れない
    (
        "any_chip",
        &[
            "basic", "ay", "buzzer", "sn76489", "apu2a03", "scc", "dmg", "fm4", "pcm",
        ],
    ),
];

/// [`FEATURE_CFGS`] の名前を、知っている cfg として届け（`rustc-check-cfg`）、立つものを立てる（`rustc-cfg`）。
fn feature_cfgs() {
    for (name, features) in FEATURE_CFGS {
        println!("cargo:rustc-check-cfg=cfg({name})");
        let on = features.iter().any(|f| {
            let var = format!("CARGO_FEATURE_{}", f.to_uppercase().replace('-', "_"));
            std::env::var_os(var).is_some()
        });
        if on {
            println!("cargo:rustc-cfg={name}");
        }
    }
}

/// 機能で入れる部分の文（種類）と、書き出すファイル。
const FEATURE_TABLES: &[(&[&str], &str)] = &[
    (&["synths-va", "errors-va"], "text-va.rs"),
    (&["synths-sn76489"], "text-sn76489.rs"),
    (&["synths-fm4"], "text-fm4.rs"),
    (&["synths-pcm"], "text-pcm.rs"),
    (&["synths-2a03"], "text-2a03.rs"),
    (&["synths-scc"], "text-scc.rs"),
    (&["synths-dmg"], "text-dmg.rs"),
    (&["synths-sfx"], "text-sfx.rs"),
    (&["synths-sfx-hd", "errors-sfx-hd"], "text-sfx-hd.rs"),
    (&["synths-voice"], "text-voice.rs"),
    (&["errors-mixer"], "text-mixer.rs"),
    (&["synths-mixer"], "text-track-mixer.rs"),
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
    ("brass", true),
    ("wind", true),
    ("bass", true),
    ("kick", true),
    ("snare", true),
    ("hat", true),
    ("crash", true),
    ("tom", true),
    ("perc", true),
    ("fx", true),
    ("drums", false),
    ("celtic", false),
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

/// ファイルの行頭の定義の行のうち、プリセットが持つ種類（`@wave 名前 = …`・`@wavetable 名前 = …`・
/// `@layer 名前 = …`）を、
/// `((コマンド, 名前), 行)` の形で書いた順に返す。
fn definitions(text: &str) -> Vec<((String, String), String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.split(';').next().unwrap_or("").trim();
            let rest = line.strip_prefix('@')?;
            let (head, _) = rest.split_once('=')?;
            let mut words = head.split_whitespace();
            let cmd = words.next()?;
            let name = words.next()?;
            matches!(cmd, "wave" | "wavetable" | "layer")
                .then(|| ((cmd.to_string(), name.to_string()), line.to_string()))
        })
        .collect()
}

/// 音色の中身 `body` が使う定義の行（`@wavetable 名前` とその表に並ぶ `@wave`、`@wave 名前`、
/// `@layer2 名前`・`@layer3 名前` の層の定義とその中身が使う定義）を、
/// 曲に書く順（参照される側が先、重ならない）に返す。
fn used_definitions(body: &str, defs: &[((String, String), String)]) -> Vec<String> {
    let find = |cmd: &str, name: &str| {
        defs.iter()
            .find(|((c, n), _)| c == cmd && n == name)
            .map(|(_, l)| l.clone())
    };
    let mut out: Vec<String> = Vec::new();
    let push = |l: String, out: &mut Vec<String>| {
        if !out.contains(&l) {
            out.push(l);
        }
    };
    collect_used(body, &find, &push, &mut out);
    out
}

/// [`used_definitions`] の中身。層の定義（`@layer2 名前`・`@layer3 名前`）は、その中身が使う定義を
/// 先に集めてから層の行を足す（層の中身に `@wavetable` を書ける）。
fn collect_used(
    body: &str,
    find: &dyn Fn(&str, &str) -> Option<String>,
    push: &dyn Fn(String, &mut Vec<String>),
    out: &mut Vec<String>,
) {
    let words: Vec<&str> = body.split_whitespace().collect();
    for w in words.windows(2) {
        match w[0] {
            "@layer2" | "@layer3" if w[1] != "off" => {
                let line = find("layer", w[1])
                    .unwrap_or_else(|| panic!("`@layer {}` の定義が音色集にない", w[1]));
                let inner = line.split_once('=').map(|(_, r)| r).unwrap_or("");
                collect_used(inner, find, push, out);
                push(line, out);
            }
            "@wavetable" => {
                let line = find("wavetable", w[1])
                    .unwrap_or_else(|| panic!("`@wavetable {}` の定義が音色集にない", w[1]));
                // 表に並ぶ波形（`=` の後ろ、`lofi` は名前の前なので後ろには出ない）を先に
                let names = line.split_once('=').map(|(_, r)| r).unwrap_or("");
                for n in names.split_whitespace() {
                    let wl = find("wave", n)
                        .unwrap_or_else(|| panic!("`@wave {n}` の定義が音色集にない"));
                    push(wl, out);
                }
                push(line, out);
            }
            "@wave" => {
                if let Some(l) = find("wave", w[1]) {
                    push(l, out);
                }
            }
            _ => {}
        }
    }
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
    let bases = read_bases(&dir.join("base"));
    let instruments = read_instruments(&dir.join("instruments.txt"));
    let mut grouped = 0;
    let mut used_bases: Vec<String> = Vec::new();
    let out = std::env::var("OUT_DIR").unwrap();
    let expanded_dir = Path::new(&out).join(format!("tones-{dir_name}"));
    std::fs::create_dir_all(&expanded_dir).unwrap();
    let mut files = String::from("&[\n");
    let mut presets = String::from("&[\n");
    for (name, has_kind) in list {
        let path = dir.join(format!("{name}.mml"));
        println!("cargo:rerun-if-changed={}", path.display());
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} を読めない: {e}", path.display()));
        let text = expand_bases(
            &source,
            &bases,
            &mut used_bases,
            &path.display().to_string(),
        );
        let expanded = expanded_dir.join(format!("{name}.mml"));
        std::fs::write(&expanded, &text).unwrap();
        let kind = if *has_kind {
            format!("Some({name:?})")
        } else {
            "None".into()
        };
        let pairs = if *has_kind {
            instruments_of(&tones(&text), &instruments, &path.display().to_string())
        } else {
            Vec::new()
        };
        grouped += pairs.len();
        writeln!(
            files,
            "    file({name:?}, {kind}, include_str!(concat!(env!(\"OUT_DIR\"), \"/tones-{dir_name}/{name}.mml\"))).with_instruments(&{pairs:?}),"
        )
        .unwrap();
        if *has_kind {
            let defs = definitions(&text);
            for (tone, body) in tones(&text) {
                let used = used_definitions(&body, &defs);
                writeln!(
                    presets,
                    "    preset({tone:?}, {:?}, {body:?}, &{used:?}),",
                    kind_of(name)
                )
                .unwrap();
            }
        }
    }
    for (base, _) in &bases {
        assert!(
            used_bases.contains(base),
            "土台 `${base}` はどの音色も使っていない（{dir_s}/base/）"
        );
    }
    let listed: usize = instruments.iter().map(|(_, t)| t.len()).sum();
    assert!(
        listed == grouped,
        "{dir_s}/instruments.txt に、音色集にない音色がある（表 {listed}、音色集 {grouped}）"
    );
    files.push(']');
    presets.push(']');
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

/// 音色集の楽器の表：`path`（`tones/<音源>/instruments.txt`）の `楽器 = 音色…` の行を書いた順に読む。
///
/// 表を音色のファイルと分けて置くのは、同じ楽器の音色が種類のファイルをまたぐ（フルートの物理モデルが
/// `lead` にある、など）ためと、音色の行を曲に書く MML のままに保つため。`;` から後ろはコメント。
/// 同じ楽器・同じ音色を 2 回書くと止める。ファイルがなければ空（楽器を持たない音源）。
fn read_instruments(path: &Path) -> Vec<(String, Vec<String>)> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    println!("cargo:rerun-if-changed={}", path.display());
    let at = path.display();
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (name, list) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("{at}: `楽器 = 音色…` の形で書く：{line}"));
        let name = name.trim();
        assert!(
            !out.iter().any(|(n, _)| n == name),
            "{at}: 楽器 `{name}` が 2 つある"
        );
        let list: Vec<String> = list.split_whitespace().map(str::to_string).collect();
        for (i, t) in list.iter().enumerate() {
            assert!(
                !list[..i].contains(t) && !out.iter().any(|(_, l)| l.contains(t)),
                "{at}: 音色 `{t}` が 2 回ある"
            );
        }
        out.push((name.to_string(), list));
    }
    out
}

/// ファイル `at` の音色 `tones` の楽器を `(音色, 楽器)` で返す。楽器の表があるのに入っていない音色は止める
/// （音色を足したときに表へ書き忘れると、楽器で探しても出てこないため）。
fn instruments_of(
    tones: &[(String, String)],
    instruments: &[(String, Vec<String>)],
    at: &str,
) -> Vec<(String, String)> {
    if instruments.is_empty() {
        return Vec::new();
    }
    tones
        .iter()
        .map(|(tone, _)| {
            let (name, _) = instruments
                .iter()
                .find(|(_, list)| list.contains(tone))
                .unwrap_or_else(|| panic!("{at}: 音色 `${tone}` が instruments.txt にない"));
            (tone.clone(), name.clone())
        })
        .collect()
}

/// 音色集の土台：`dir`（`tones/<音源>/base/`）の `*.mml` の行頭の `$base_名前 = 中身` を読む。
///
/// 土台は、似た音色（ヴァイオリン・ヴィオラ・チェロなど）が共有する値をまとめて 1 か所に書くためのもの。
/// 中身に書けるのは音色の番号 `@n` と `%名前=値`（時間で動かす `,音長` は書けない）だけで、同じ名前を
/// 2 回書かない。名前は `base_` で始める（音色の名前と見分け、音色の一覧に出さないため）。
/// ディレクトリがなければ空。
fn read_bases(dir: &Path) -> Vec<(String, Vec<String>)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut paths: Vec<_> = entries.map(|e| e.unwrap().path()).collect();
    paths.sort();
    let mut bases: Vec<(String, Vec<String>)> = Vec::new();
    for path in paths
        .iter()
        .filter(|p| p.extension().is_some_and(|x| x == "mml"))
    {
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(path).unwrap();
        for (name, body) in tones(&text) {
            let at = path.display();
            assert!(
                name.starts_with("base_"),
                "{at}: 土台の名前は `base_` で始める（`${name}`）"
            );
            assert!(
                !bases.iter().any(|(n, _)| *n == name),
                "{at}: 土台 `${name}` が 2 つある"
            );
            let words: Vec<String> = body.split_whitespace().map(str::to_string).collect();
            let mut keys: Vec<&str> = Vec::new();
            for w in &words {
                let ok = (w.starts_with('@')
                    && w[1..].bytes().all(|b| b.is_ascii_digit())
                    && w.len() > 1)
                    || (w.starts_with('%') && w.contains('=') && !w.contains(','));
                assert!(
                    ok,
                    "{at}: 土台 `${name}` に書けるのは `@n` と `%名前=値` だけ（`{w}`）"
                );
                let key = param_key(w);
                assert!(
                    !keys.contains(&key),
                    "{at}: 土台 `${name}` に `{key}` が 2 回ある"
                );
                keys.push(key);
            }
            bases.push((name, words));
        }
    }
    bases
}

/// 語のキー：`%名前=値` なら `%名前`、`@n` なら `@`（音色の番号は 1 つだけ）、ほかは語そのもの。
fn param_key(w: &str) -> &str {
    if w.starts_with('%') {
        w.split('=').next().unwrap()
    } else if w.starts_with('@') && w[1..].bytes().all(|b| b.is_ascii_digit()) {
        "@"
    } else {
        w
    }
}

/// 音色集のファイルの `$名前 = $base_土台 差分…` の行を、土台を差し込んだ平らな形にする（ほかの行はそのまま）。
///
/// 差し込み方：土台の語を土台の順に並べ、差分の `%名前=値`（`,音長` のないもの）と `@n` は、土台に同じキーが
/// あればその場所の値を置き換え、なければ後ろに足す（土台に番号がないときの `@n` は先頭に足す）。それ以外の差分の語（時間で動かす値・`@layer2` など）は
/// 書いた順に後ろへ足す。約束：土台の参照は中身の先頭に 1 つだけ。差分に土台と同じ値は書かない（差分を
/// 最小に保つ）。行の後ろのコメント（`;` から）は残す。使った土台の名前は `used` に足す。
fn expand_bases(
    text: &str,
    bases: &[(String, Vec<String>)],
    used: &mut Vec<String>,
    at: &str,
) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let (content, comment) = match line.split_once(';') {
            Some((c, r)) => (c, Some(r)),
            None => (line, None),
        };
        let refs: Vec<&str> = content
            .split_whitespace()
            .filter(|w| w.starts_with("$base_"))
            .collect();
        if refs.is_empty() {
            out.push_str(line);
            continue;
        }
        let rest = content.trim_start().strip_prefix('$');
        let Some((name, body)) = rest.and_then(|r| r.split_once('=')) else {
            panic!("{at}: 土台は音色の行（`$名前 = …`）の中身でだけ使う：{line}");
        };
        let name = name.trim();
        let words: Vec<&str> = body.split_whitespace().collect();
        assert!(
            refs.len() == 1 && words.first() == Some(&refs[0]),
            "{at}: `${name}`：土台の参照は中身の先頭に 1 つだけ書く"
        );
        let base_name = &refs[0][1..];
        let (_, base) = bases
            .iter()
            .find(|(n, _)| n == base_name)
            .unwrap_or_else(|| panic!("{at}: `${name}`：土台 `${base_name}` がない"));
        if !used.iter().any(|u| u == base_name) {
            used.push(base_name.to_string());
        }
        let mut merged: Vec<String> = base.clone();
        for w in &words[1..] {
            let overridable =
                (w.starts_with('%') && w.contains('=') && !w.contains(',')) || param_key(w) == "@";
            let pos = merged.iter().position(|m| param_key(m) == param_key(w));
            match (overridable, pos) {
                // 音色の番号を持たない土台に番号を足すときは先頭に置く（ほかの音色と同じく番号から書く）
                (true, None) if param_key(w) == "@" => merged.insert(0, w.to_string()),
                (true, Some(i)) => {
                    assert!(
                        merged[i] != *w,
                        "{at}: `${name}`：差分の `{w}` は土台と同じ値（書かない）"
                    );
                    merged[i] = w.to_string();
                }
                _ => merged.push(w.to_string()),
            }
        }
        let indent = &content[..content.len() - content.trim_start().len()];
        out.push_str(&format!("{indent}${name} = {}", merged.join(" ")));
        match comment {
            Some(c) => out.push_str(&format!(" ;{c}")),
            None if line.ends_with('\n') => out.push('\n'),
            None => {}
        }
    }
    out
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
    feature_cfgs();
}
