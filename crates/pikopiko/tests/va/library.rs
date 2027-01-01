//! `va` の組み込みの音色集（`#include "@va/…"`）：読み込み・一覧・約束（名前を重ねない、説明がある、
//! 試聴フレーズで測った音量が目安の真ん中にある、プリセットは音色集から作る）。
#![cfg(feature = "va")]

use pikopiko::report::tone::{Metric, ToneReport};
use pikopiko::synth::tones as library;
use pikopiko::synth::{self, va::VA};
use pikopiko::{compile_with, CompileOptions};
use std::sync::OnceLock;

fn errors(src: &str) -> Vec<String> {
    let (_, d) = synth::compile(src);
    d.iter()
        .map(|d| format!("{} {}", d.code, d.message()))
        .collect()
}

#[test]
fn library_files_are_included_without_a_loader() {
    // 読み込みの口（CompileOptions::include）を渡さなくても読める
    let src = "#synth va\n#include \"@va/bass\"\nA $pluck_bass o2 l8 c c >c< c";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
    // 入れ子の #include で全部を読む
    let all: Vec<String> = library::tones(&VA)
        .iter()
        .map(|t| format!("${}", t.name))
        .collect();
    let src = format!("#synth va\n#include \"@va/all\"\nA {} c", all.join(" c "));
    assert!(errors(&src).is_empty(), "{:?}", errors(&src));
    // 同じものを 2 回読んでも重複にならない
    let src = "#synth va\n#include \"@va/all\"\n#include \"@va/bass\"\nA $pluck_bass c";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
}

#[test]
fn library_works_in_other_dialects_and_reports_unknown_names() {
    // 音色集は標準の方言で読む（読み込む側が classic でも）
    let src = "#dialect classic\n#synth va\n#include \"@va/bass\"\nA $pluck_bass c";
    assert!(errors(src).is_empty(), "{:?}", errors(src));
    let e = errors("#synth va\n#include \"@va/nothing\"\nA c");
    assert!(
        e[0].starts_with("E0601") && e[0].contains("@va/bass"),
        "{e:?}"
    );
    let e = errors("#synth va\n#include \"@nosynth/bass\"\nA c");
    assert!(e[0].starts_with("E0601") && e[0].contains("@va"), "{e:?}");
    // 内蔵の音源だけの一覧（既定）では、`va` の音色集はなく、読める音色集を案内する
    let (_, d) = compile_with("#include \"@va/bass\"\nA c", &CompileOptions::default());
    assert_eq!(d[0].code, "E0601");
    assert!(d[0].message().contains("@basic, @ay, @beep"), "{d:?}");
    // 音色集を持つ音源がない一覧では、その旨を知らせる
    #[cfg(feature = "voice")]
    {
        let opts = CompileOptions::default().with_synths(&[&pikopiko::synth::voice::VOICE]);
        let (_, d) = compile_with("#include \"@va/bass\"\nA c", &opts);
        assert_eq!(d[0].code, "E0601");
        assert!(d[0].message().contains("built-in tone library"), "{d:?}");
    }
}

#[test]
fn library_files_are_flat_without_bases() {
    // 土台（`tones/va/base/` の `$base_…`）はビルドのときに音色へ差し込む書く側の道具なので、埋め込んだ音色集には
    // 残らず、土台の名前が音色の一覧に出ることもない（利用者の曲のマクロの名前とぶつからない）
    for f in VA.tone_files {
        assert!(!f.text.contains("$base_"), "{}: 土台が残っている", f.name);
    }
    assert!(library::tones(&VA)
        .iter()
        .all(|t| !t.name.starts_with("base_")));
    // 土台を使った音色も、ほかの音色と同じく平らな `%名前=値` の並びになっている
    let violin = library::find(&VA, "violin").unwrap();
    assert!(
        violin.body.starts_with("@0 ") && violin.body.contains("%vbody=100"),
        "{violin:?}"
    );
}

#[test]
fn library_names_do_not_collide_and_have_descriptions() {
    let tones = library::tones(&VA);
    assert!(!tones.is_empty());
    let names: Vec<&str> = tones.iter().map(|t| t.name).collect();
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "名前が重なっている: {names:?}");
    for t in &tones {
        assert!(t.category().is_some(), "{t:?}");
        assert!(
            t.name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{t:?}"
        );
        for lang in ["ja", "en"] {
            assert!(
                !VA.library_description(t.name, lang).is_empty(),
                "{t:?} {lang}"
            );
        }
    }
    // まとめて読むだけのファイルは種類を持たず、音色の一覧に出ない
    assert!(VA.tone_file("all").unwrap().kind.is_none());
}

/// 音色集の全音色を、試聴フレーズ（48kHz）で鳴らして測ったもの（名前と報告）。
///
/// 音量の 2 つのテスト（目安に入る・目安の真ん中）は同じ音色を同じ条件で測るので、1 度だけ測って
/// 共有する（音色集の全音色を鳴らすのはこのファイルでいちばん重い仕事で、2 回測ると pre-commit の
/// 時間がその分延びる）。測れなかった音色は、ここでその名前と診断を出して落とす。
fn reports() -> &'static [(&'static str, ToneReport)] {
    static REPORTS: OnceLock<Vec<(&'static str, ToneReport)>> = OnceLock::new();
    REPORTS.get_or_init(|| {
        let tones = library::tones(&VA);
        tones
            .iter()
            .zip(library::reports(&tones, 48_000))
            .map(|(t, r)| {
                let r = r
                    .expect("種類が測る種類にある")
                    .unwrap_or_else(|d| panic!("{}: {d:?}", t.name));
                (t.name, r)
            })
            .collect()
    })
}

#[test]
fn library_tones_are_within_the_loudness_target() {
    // 試聴フレーズで鳴らして測り、音量（lufs）と最大値（peak_db）が種類の目安に入る。
    // 音色集の音量は「混ぜたときの出発点」なので、そろっていることを約束にする
    for (name, r) in reports() {
        let bad: Vec<_> = r
            .deviations
            .iter()
            .filter(|d| matches!(d.metric, Metric::Lufs | Metric::PeakDb))
            .collect();
        assert!(bad.is_empty(), "{name}: {bad:?}（gain_db {:?}）", r.gain_db);
    }
}

#[test]
fn library_tones_sit_at_the_center_of_the_loudness_target() {
    // 音量は目安の真ん中にそろえる（差し替えても音量が大きく変わらないように）。届かないのは、
    // 最大値の余裕（-1dB）で止めたときだけ
    for (name, r) in reports() {
        let gain_db = r.gain_db.expect("va には %gain がある");
        let peak_limited = r.metrics.peak_db > -2.0 && gain_db > 0.0;
        assert!(
            gain_db.abs() < 0.5 || peak_limited,
            "{name}：目安の真ん中まで {} dB（最大値 {} dB）",
            gain_db,
            r.metrics.peak_db
        );
    }
}

#[test]
fn presets_are_the_library_tones() {
    // プリセットは音色集の音色をそのまま並べたもの（音色の正本は音色集のファイルだけ）。
    // 種類はファイルの種類で、ドラムのファイルは `drum` にまとめる
    use pikopiko::synth::va::presets::PRESETS;
    let tones = library::tones(&VA);
    assert_eq!(PRESETS.len(), tones.len());
    for (p, t) in PRESETS.iter().zip(&tones) {
        assert_eq!((p.name, p.body), (t.name, t.body));
        let kind = match t.kind {
            "kick" | "snare" | "hat" | "crash" | "tom" => "drum",
            k => k,
        };
        assert_eq!(p.kind, kind, "{}", p.name);
        // 説明は音色集の説明と同じ文
        for lang in ["ja", "en"] {
            assert_eq!(
                VA.preset_description(p.name, lang),
                VA.library_description(t.name, lang)
            );
        }
    }
}

#[test]
fn completion_offers_library_files_and_their_tones() {
    use pikopiko::composer::complete::{completions, ItemKind};
    let opts = synth::options();
    let src = "#synth va\n#include \"@va/ba";
    let c = completions(src, src.chars().count(), &opts);
    assert_eq!(c.items.len(), 1, "{c:?}");
    assert_eq!(c.items[0].insert, "@va/bass");
    assert_eq!(c.items[0].kind, ItemKind::Library);
    assert!(c.items[0].detail.contains("pluck_bass"));
    let (text, _) = c.apply(src, 0).unwrap();
    assert!(text.ends_with("#include \"@va/bass"), "{text}");
    // 読み込んだ音色集の音色は、説明つきで `$` の候補に出る
    let src = "#synth va\n#include \"@va/bass\"\nA $plu";
    let c = completions(src, src.chars().count(), &opts);
    assert_eq!(c.items[0].insert, "$pluck_bass");
    assert_eq!(c.items[0].detail_key, "synth-va-library-pluck_bass");
    assert!(!c.items[0].detail.is_empty());
}

#[test]
fn library_tones_are_not_too_close_to_other_tones() {
    // 音色集の音色は、同じ種類の音色集の音色とプリセットのどれとも似すぎない（同じ音を 2 つ持たない）
    // （プリセットは音色集から作るので、音色集どうしを比べれば足りる。`presets_are_the_library_tones`）
    use pikopiko::report::tone;
    for (name, r) in reports() {
        let others = reports()
            .iter()
            .filter(|(n, o)| n != name && o.category == r.category)
            .map(|(n, o)| (*n, &o.metrics));
        let close: Vec<_> = tone::similar(&r.metrics, others)
            .into_iter()
            .filter(|s| s.too_close)
            .collect();
        assert!(close.is_empty(), "{name}: {close:?}");
    }
}

/// 音色集の音色を名前だけで鳴らした曲は、音色集の音色の試聴と同じ数値になる（手本の数値を見るため）。
#[test]
fn library_tone_measured_by_name_matches_its_report() {
    let t = library::find(&VA, "kawaii_pluck").unwrap();
    let by_report = library::report(&t, 48_000).unwrap().unwrap();
    let category = t.category().unwrap();
    let mml = library::audition_mml_for(&VA, category, "$kawaii_pluck");
    let (song, diags) = synth::compile(&mml);
    let song = song.unwrap_or_else(|| panic!("{diags:?}"));
    let by_name = pikopiko::report::tone::report(category, &song, mml, 48_000);
    assert_eq!(by_name.metrics, by_report.metrics);
    // 書いてある %gain がほぼそのまま提案になる（音色集は目安の真ん中に ±0.5dB で合わせてある）
    let written = t.body.split("%gain=").nth(1).expect("%gain が書いてある");
    let written: f32 = written.split(' ').next().unwrap().parse().unwrap();
    let gain = by_name.gain.expect("va には %gain がある") as f32;
    assert!((gain / written - 1.0).abs() < 0.06, "{written} → {gain}");
}
