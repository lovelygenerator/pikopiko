//! 内蔵音源 `basic` と AY / YM の組み込みの音色集（`#include "@basic/…"`・`"@ay/…"`）の約束：
//! 読み込める、名前が重ならない、説明がある、試聴フレーズで測った時間の形と倍音が目安に入る、
//! 似すぎない、取扱説明書の表と一致する。
//!
//! 音量（`loud_db`・`peak_db`）と帯域の割合（`low`・`high`）は見ない：この 2 つの音源には `%gain` が
//! なく、音量は曲の `v` で決める（音色集の音色は `v` を書かない）。矩形波のベースや LFSR のノイズは
//! 帯域の分かれ方が `va` 向けの目安と違い、音色のパラメータでは動かせない。`%gain` のない音源では
//! 測る道具（`report::tone::report`）がこれらを外れに入れないので、外れが空であることを確かめる。

use pikopiko::report::tone;
use pikopiko::synth::tones as library;
use pikopiko::synth::{SynthSpec, AY_3_8912, BASIC, BUZZER};

/// 音色集を持つチップの音源（`fm4` は機能があるときだけ）。
fn chips() -> Vec<&'static SynthSpec> {
    #[allow(unused_mut)]
    let mut v: Vec<&'static SynthSpec> = vec![&BASIC, &AY_3_8912, &BUZZER];
    #[cfg(feature = "fm4")]
    v.push(&pikopiko::synth::fm4::FM4);
    v
}

#[test]
fn chip_library_files_compile_and_names_are_unique() {
    for spec in chips() {
        let tones = library::tones(spec);
        assert!(!tones.is_empty(), "{}", spec.name);
        let mut names: Vec<&str> = tones.iter().map(|t| t.name).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "{}: 名前が重なっている", spec.name);
        // まとめて読むファイルで全部読め、警告も出ない
        let all = tones[0].include_line().replace(tones[0].file, "all");
        let calls: String = tones.iter().map(|t| format!(" ${} c", t.name)).collect();
        let src = format!("#synth {}\n{all}\nA t120 o4 l16{calls}\n", spec.name);
        let (song, d) = pikopiko::synth::compile(&src);
        assert!(song.is_some() && d.is_empty(), "{}: {d:?}", spec.name);
        for t in &tones {
            assert!(t.category().is_some(), "{t:?}");
            for lang in ["ja", "en"] {
                assert!(
                    !spec.library_description(t.name, lang).is_empty(),
                    "{t:?} {lang}"
                );
            }
        }
    }
}

#[test]
fn ay_library_is_usable_from_ym2149() {
    let src = "#synth ym2149\n#include \"@ay/lead\"\nA t120 $ay_lead v12 o5 c4";
    let (song, d) = pikopiko::synth::compile(src);
    assert!(song.is_some() && d.is_empty(), "{d:?}");
}

#[test]
fn chip_library_tones_fit_the_shape_targets_and_are_not_too_close() {
    for spec in chips() {
        // `buzzer` は音量が変わらず、離すと音が止まるので、余韻（`TailS`）・立ち上がりなど、
        // 時間の形の目安に合わない（音源の仕組みの限界）。ここでは測らず、音色集に入れるのは
        // 読めて・説明があって・名前が重ならないことだけを見る。
        if spec.name == "buzzer" {
            continue;
        }
        let mut measured = Vec::new();
        for t in library::tones(spec) {
            let r = library::report(&t, 44_100)
                .expect("種類が測る種類にある")
                .unwrap_or_else(|d| panic!("{}: {d:?}", t.name));
            assert!(
                r.deviations.is_empty(),
                "{} {}: {:?}",
                spec.name,
                t.name,
                r.deviations
            );
            assert!(
                r.gain.is_none(),
                "{}: %gain のない音源には音量の直し方を返さない",
                t.name
            );
            measured.push((t.name, r.category, r.metrics));
        }
        for (i, (name, c, m)) in measured.iter().enumerate() {
            let others = measured
                .iter()
                .enumerate()
                .filter(|(j, (_, c2, _))| *j != i && c2 == c)
                .map(|(_, (n, _, m))| (*n, m));
            let close: Vec<_> = tone::similar(m, others)
                .into_iter()
                .filter(|s| s.too_close)
                .collect();
            assert!(close.is_empty(), "{} {name}: {close:?}", spec.name);
        }
    }
}

#[test]
fn user_guide_lists_the_chip_libraries() {
    let guide = include_str!("../../../../docs/guide/05-synths.md");
    let ch =
        &guide[guide.find("### 音色集").unwrap()..guide.find("## AY-3-8912 / YM2149").unwrap()];
    // `fm4` の音色集は「FM4」の節に書く（`tests/fm4.rs` が見張る）
    for spec in chips().into_iter().filter(|s| s.name != "fm4") {
        let prefix = match spec.name {
            "basic" => "basic",
            "buzzer" => "buzzer",
            _ => "ay",
        };
        for f in spec.tone_files {
            assert!(
                ch.contains(&format!("`@{prefix}/{}`", f.name)),
                "{}",
                f.name
            );
        }
        for t in library::tones(spec) {
            assert!(ch.contains(&format!("`{}`", t.name)), "{}", t.name);
        }
    }
    // 取扱説明書の例は誤りも警告もなく通る
    let start = ch.find("```text\n").unwrap() + 8;
    let src = &ch[start..start + ch[start..].find("```").unwrap()];
    let (song, d) = pikopiko::synth::compile(src);
    assert!(song.is_some() && d.is_empty(), "{d:?}");
}

/// 音色集の音色は名前だけで測れる（読み込みの行を足す）。手本の数値を見るため。
#[test]
fn chip_library_tone_can_be_measured_by_name() {
    let mml = library::audition_mml_for(&BASIC, tone::Category::Pluck, "$pulse_pluck");
    assert!(mml.contains("#include \"@basic/pluck\""), "{mml}");
    let (song, diags) = pikopiko::synth::compile(&mml);
    assert!(song.is_some(), "{diags:?}");
    // 曲の中で定義した名前は読み込まない
    assert!(library::includes_for(&BASIC, "$pulse_pluck = @1\n$pulse_pluck").is_empty());
    // 同じファイルは 1 回だけ
    assert_eq!(
        library::includes_for(&AY_3_8912, "$a = $ay_pluck $ay_octave_pluck"),
        ["#include \"@ay/pluck\""]
    );
}

/// 音色集の音色を読み込まずに呼んだら、E0401 の修正候補に読み込みの行を出す。
#[test]
fn undefined_library_tone_suggests_the_include() {
    let (_, diags) = pikopiko::synth::compile("#synth basic\nA $pulse_pluck c\n");
    let d = diags.iter().find(|d| d.code == "E0401").expect("E0401");
    assert_eq!(d.suggestion.as_deref(), Some("#include \"@basic/pluck\""));
    // 音色集にない名前は、今までどおり綴りの近い名前
    let (_, diags) = pikopiko::synth::compile("#synth basic\n$lead = @1\nA $leed c\n");
    let d = diags.iter().find(|d| d.code == "E0401").expect("E0401");
    assert_eq!(d.suggestion.as_deref(), Some("$lead"));
}

/// YM2149 は音色集を AY のものを `@ay/…` で読む。名前だけの音色（`$ay_lead`）でも、読み込みの行を
/// 足して測れ、読み込み忘れの E0401 は読み込みの行を案内する。音色集の一覧は 2 重にしない。
#[test]
fn ym2149_finds_tones_in_the_ay_library() {
    use pikopiko::synth::YM2149;
    assert!(YM2149.tone_files.is_empty());
    assert_eq!(library::library_spec(&YM2149).unwrap().name, AY_3_8912.name);
    assert_eq!(
        library::includes_for(&YM2149, "$ay_lead"),
        ["#include \"@ay/lead\""]
    );
    let mml = library::audition_mml_for(&YM2149, tone::Category::Lead, "$ay_lead");
    let (song, d) = pikopiko::synth::compile(&mml);
    assert!(song.is_some(), "{d:?}");
    let d = pikopiko::compile("#synth ym2149\nA $ay_lead c").unwrap_err();
    assert_eq!(d[0].code, "E0401");
    assert_eq!(d[0].suggestion.as_deref(), Some("#include \"@ay/lead\""));
    // 音色集を持たず、同じ音色とパラメータの音源もない音源では探さない
    // buzzer の音色集は `@buzzer/…` で、`$ay_lead` は含まない。
    assert!(library::includes_for(&pikopiko::synth::BUZZER, "$ay_lead").is_empty());
}

/// まとめて読むファイルは、中の `#include` を短い名前（`@ay/…`）で書いていても全部をたどる。
#[test]
fn tones_in_follows_includes_written_with_the_short_name() {
    for spec in chips() {
        let all = library::tones_in(spec, "all").unwrap();
        assert_eq!(all.len(), library::tones(spec).len(), "{}", spec.name);
    }
}
