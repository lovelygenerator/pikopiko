//! 文の表（各クレートの `locales/*.ftl`）から、選んだ言語の文を作れること。
//! 画面に出す側は言語を渡して文を作る（`Diagnostic::message_in`、`text::InLang`）。

use pikopiko::text::InLang;

const LANGS: &[&str] = &["en", "ja"];

/// かな・漢字を含むか。
fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}')
    })
}

#[test]
fn diagnostics_render_in_the_chosen_language() {
    let (_, diags) = pikopiko::compile_with_diagnostics("A v99 c#");
    // 既定の言語（`message`、`Display`）は英語（翻訳の基準と同じ）
    assert_eq!(pikopiko::text::DEFAULT_LANG, "en");
    assert_eq!(pikopiko::text::DEFAULT_LANG, pikopiko::text::BASE_LANG);
    assert_eq!(diags[0].message_in("en"), diags[0].message());
    assert_eq!(diags[0].message_in("ja"), "`v` の値 99 は範囲外（0〜15）");
    assert_eq!(diags[0].key, "E0301-value");
    assert_eq!(
        diags[0].message_in("en"),
        "Value 99 of `v` is out of range (0–15)"
    );
    assert_eq!(
        diags[1].message_in("en"),
        "Write sharps with `+` (`#` is not allowed)"
    );
    // `Display` と JSON は `in_lang` で選んだ言語、指定しなければ英語
    assert_eq!(
        diags[1].in_lang("ja").to_string(),
        "error[E0104] 1:8: シャープは `+` で書く（`#` は使えない）（修正候補: +）"
    );
    assert_eq!(diags[1].to_string(), diags[1].in_lang("en").to_string());
    // キーのない診断（ライブラリの外で作ったもの）は、どの言語でも作った文のまま
    let d = pikopiko::Diagnostic::error("E0101", diags[1].span, "外で作った文");
    assert_eq!(d.key, "");
    assert_eq!(d.message_in("en"), "外で作った文");
    assert_eq!(d.message_in("ja"), "外で作った文");
    assert_eq!(d.message(), "外で作った文");
}

/// JSON の `message` は選んだ言語の文で、`key`・`args` とキーの順序は言語によらない。
#[cfg(feature = "serde")]
#[test]
fn json_messages_follow_the_chosen_language() {
    use pikopiko::report::CheckReport;
    let (_, diags) = pikopiko::compile_with_diagnostics("A v99 c#");
    let en = serde_json::to_value(&diags[0]).unwrap();
    let ja = serde_json::to_value(diags[0].in_lang("ja")).unwrap();
    assert_eq!(en["message"], "Value 99 of `v` is out of range (0–15)");
    assert_eq!(ja["message"], "`v` の値 99 は範囲外（0〜15）");
    assert_eq!(en["key"], ja["key"]);
    assert_eq!(en["args"], ja["args"]);
    let keys =
        |v: &serde_json::Value| -> Vec<String> { v.as_object().unwrap().keys().cloned().collect() };
    assert_eq!(keys(&en), keys(&ja));
    // 報告は `in_lang` の言語で書く（`lang` は JSON に出さない）
    let r = serde_json::to_value(CheckReport::new(diags.clone()).in_lang("ja")).unwrap();
    assert_eq!(r["diagnostics"][0]["message"], ja["message"]);
    assert!(r.get("lang").is_none());
    let r = serde_json::to_value(CheckReport::new(diags)).unwrap();
    assert_eq!(r["diagnostics"][0]["message"], en["message"]);
}

/// 仕様書のすべての例の診断を英語で出すと、値がそろい、日本語が混ざらない。
#[test]
fn every_spec_example_diagnostic_renders_in_english() {
    let mut checked = 0;
    let mut src = String::new();
    let mut inside = false;
    for line in pikopiko::SPEC_EN.lines() {
        if inside {
            if line.trim_start().starts_with("```") {
                inside = false;
                let (_, diags) = pikopiko::compile_with_diagnostics(&src);
                for d in &diags {
                    assert!(
                        !d.key.is_empty(),
                        "{} にキーがない: {}",
                        d.code,
                        d.message()
                    );
                    let s = d.message_in("en");
                    assert!(!s.contains("{$"), "{}: {s}", d.key);
                    assert!(!has_japanese(&s), "{}: {s}", d.key);
                    checked += 1;
                }
                src.clear();
            } else {
                src.push_str(line);
                src.push('\n');
            }
        } else if line.trim_start().starts_with("```mml") {
            inside = true;
        }
    }
    assert!(checked > 50, "{checked}");
}

/// 仕様書の例にない診断も、英語では文にも値（`args`）にも日本語が混ざらない。
/// 日本語では、1 音しか鳴らせない音源の和音の誤りにアルペジオを案内する。
#[test]
fn diagnostics_outside_the_spec_examples_render_in_english() {
    for (src, code) in [
        ("A @vib foo c4", "E0409"),
        ("A @detune foo c4", "E0409"),
        ("A @arp foo c4", "E0409"),
        ("#synth buzzer\nA 'c e g'4", "E0506"),
    ] {
        let (_, diags) = pikopiko::compile_with_diagnostics(src);
        let d = diags.iter().find(|d| d.code == code).expect(src);
        let s = d.message_in("en");
        assert!(!has_japanese(&s) && !s.contains("{$"), "{src}: {s}");
        // 訳さない値（`Str`）は言語によらずそのまま出るので、日本語を入れない
        for (name, v) in &d.args {
            if let pikopiko::compiler::diagnostic::DiagArg::Str(v) = v {
                assert!(!has_japanese(v), "{src}: {name} = {v}");
            }
        }
        if code == "E0506" {
            assert!(s.contains("arpeggio"), "{s}");
            assert!(
                d.message_in("ja").contains("アルペジオ"),
                "{}",
                d.message_in("ja")
            );
            assert!(d.message().contains("arpeggio"), "{}", d.message());
        }
    }
}

/// エラーの型が使うキー（`"err-…"`）と `errors-en.ftl` のキーがちょうど同じ。
#[test]
fn every_error_key_has_an_english_translation() {
    let sources = [
        include_str!("../../../pikopiko-runtime/src/binary/mod.rs"),
        include_str!("../../../pikopiko-runtime/src/interrupt/channels.rs"),
        include_str!("../../../pikopiko/src/export/binary/mod.rs"),
        include_str!("../../../pikopiko/src/export/vgm.rs"),
        include_str!("../../../pikopiko/src/player/kira.rs"),
        include_str!("../../../pikopiko/src/player/mod.rs"),
        include_str!("../../../pikopiko/src/player/render.rs"),
        include_str!("../../../pikopiko/src/player/sfx.rs"),
        include_str!("../../../pikopiko/src/player/shots.rs"),
        include_str!("../../../pikopiko/src/player/transport.rs"),
        include_str!("../../../pikopiko/src/player/voice.rs"),
        include_str!("../../../pikopiko/src/output/mod.rs"),
        include_str!("../../../pikopiko/src/mixer/game/mod.rs"),
        include_str!("../../../pikopiko/src/synth/va/dx7.rs"),
        include_str!("../../../pikopiko/src/synth/va/sample.rs"),
        include_str!("../../../pikopiko/src/synth/wavfile.rs"),
        include_str!("../../../pikopiko/src/report/song.rs"),
        include_str!("../../../pikopiko-runtime/src/synth/sfx/params.rs"),
        include_str!("../../../pikopiko/src/synth/sfx_hd/params.rs"),
        include_str!("../../../pikopiko-runtime/src/rack.rs"),
        include_str!("../../../pikopiko/src/voice/mod.rs"),
        include_str!("../../../pikopiko/src/vocoder/config.rs"),
        include_str!("../../../pikopiko/src/synth/derived.rs"),
        include_str!("../../../pikopiko/src/composer/edit/notes.rs"),
    ];
    // 文の表を持つクレートのエラーは、そのクレートの `locales/errors-en.ftl` にある
    let own = [
        include_str!("../../../pikopiko-runtime/locales/errors-en.ftl"),
        include_str!("../../../pikopiko/locales/errors-en.ftl"),
        include_str!("../../../pikopiko/locales/errors-mixer-en.ftl"),
        include_str!("../../../pikopiko/locales/errors-va-en.ftl"),
        include_str!("../../../pikopiko/locales/errors-sfx-hd-en.ftl"),
    ];
    let mut used: Vec<String> = Vec::new();
    for src in sources {
        let mut rest = src;
        while let Some(i) = rest.find("\"err-") {
            let after = &rest[i + 1..];
            used.push(after[..after.find('"').unwrap()].to_string());
            rest = after;
        }
    }
    used.sort();
    used.dedup();
    let mut got: Vec<String> = own
        .iter()
        .flat_map(|s| s.lines())
        .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.to_string()))
        .collect();
    got.sort();
    assert_eq!(got, used);
}

/// コアとランタイムのエラーを英語で出すと、値がそろい、日本語が混ざらない。
#[test]
fn core_errors_render_in_english() {
    use pikopiko::export::binary::EncodeError;
    use pikopiko::text::Localized;
    use pikopiko_runtime::binary::DecodeError;
    // 文の表を持つエラーは、表からその言語の文を出す（`Display` は既定の言語＝英語と同じ）
    fn check<E: Localized + std::fmt::Display>(e: &E) {
        let s = InLang(e, "en").to_string();
        assert!(
            !has_japanese(&s) && !s.contains('{') && !s.starts_with("err-"),
            "{s}"
        );
        assert!(has_japanese(&InLang(e, "ja").to_string()), "{e}");
        assert_eq!(InLang(e, "en").to_string(), e.to_string());
    }
    for e in [
        DecodeError::Truncated,
        DecodeError::Version(9),
        DecodeError::Tracks(0),
        DecodeError::Header,
        DecodeError::BadOp { track: 1, at: 2 },
        DecodeError::BadRef { track: 1, at: 2 },
        DecodeError::BadLoop { track: 1 },
        DecodeError::TooComplex,
    ] {
        check(&e);
    }
    for e in [
        EncodeError::NoTracks,
        EncodeError::TooManyTracks(30),
        EncodeError::TooLong,
        EncodeError::Chord,
        EncodeError::TooManyEnvelopes(300),
        EncodeError::TooManyVibratos(300),
        EncodeError::TooManyDetunes(300),
        EncodeError::TooManyArps(300),
        EncodeError::TooManyWaves(300),
        EncodeError::TooManyDuties(300),
    ] {
        check(&e);
    }
    {
        use pikopiko::SfxError;
        for e in [
            SfxError::SynthMismatch,
            SfxError::Encode,
            SfxError::BadTracks,
            SfxError::Full,
            SfxError::Unknown,
            SfxError::BadChannels,
            SfxError::Busy,
        ] {
            check(&e);
        }
    }
    assert_eq!(
        InLang(&DecodeError::BadOp { track: 1, at: 2 }, "en").to_string(),
        "Invalid instruction at byte 2 of track 1"
    );
    assert_eq!(
        InLang(&EncodeError::TooManyTracks(30), "en").to_string(),
        "There are 30 tracks (up to 26)"
    );
}

/// 英語の診断の型は、日本語の型にない値を使わない（キーがそろっていることはビルドが確かめる）。
#[test]
fn english_templates_use_only_the_values_of_the_japanese_ones() {
    use pikopiko::compiler::diagnostic::messages::{keys, template, vars};
    let mut n = 0;
    for k in keys() {
        let ja = vars(template("ja", k).unwrap());
        for v in vars(template("en", k).unwrap()) {
            assert!(ja.contains(&v), "{k}: 型にない値 ${v}");
        }
        n += 1;
    }
    assert!(n > 100, "{n}");
}

/// コアの中で使う言葉（`term("…")`）は、どの言語の表にもある。
#[test]
fn every_term_used_by_the_core_is_in_the_tables() {
    let sources = [
        include_str!("../../../pikopiko/src/compiler/parser/directive.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/effects.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/envelope.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/includes.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/item.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/lexer.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/lines.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/calls.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/mod.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/notes.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/shot.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/fm.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/wave.rs"),
        include_str!("../../../pikopiko/src/compiler/parser/wavetable.rs"),
        include_str!("../../../pikopiko/src/compiler/song/bars.rs"),
        include_str!("../../../pikopiko/src/compiler/song/expand.rs"),
        include_str!("../../../pikopiko/src/compiler/song/expander.rs"),
        include_str!("../../../pikopiko/src/compiler/song/mod.rs"),
        include_str!("../../../pikopiko/src/compiler/song/node.rs"),
        include_str!("../../../pikopiko/src/compiler/song/ramps.rs"),
        include_str!("../../../pikopiko/src/compiler/song/roll.rs"),
        include_str!("../../../pikopiko/src/compiler/song/ornament.rs"),
        include_str!("../../../pikopiko/src/compiler/song/warnings.rs"),
        include_str!("../../../pikopiko/src/compiler/song/lanes.rs"),
        include_str!("../../../pikopiko/src/compiler/song/layers.rs"),
        include_str!("../../../pikopiko/src/compiler/song/buses.rs"),
        include_str!("../../../pikopiko/src/compiler/song/lyrics.rs"),
        include_str!("../../../pikopiko/src/compiler/song/until.rs"),
        include_str!("../../../pikopiko/src/compiler/song/wavetable.rs"),
        include_str!("../../../pikopiko/src/synth/va/engine/source/wtimport/mod.rs"),
    ];
    let mut n = 0;
    for src in sources {
        let mut rest = src;
        while let Some(i) = rest.find("term(\"") {
            let after = &rest[i + 6..];
            let key = &after[..after.find('"').unwrap()];
            for tag in LANGS {
                let s = pikopiko::compiler::diagnostic::lookup(tag, &format!("term-{key}"));
                assert!(s.is_some(), "{tag} に term-{key} がない");
            }
            n += 1;
            rest = after;
        }
    }
    assert!(n > 10, "{n}");
    // 日本語の言葉は日本語、英語の言葉は英語
    assert_eq!(term("ja", "term-volume"), "音量");
    assert_eq!(term("en", "term-volume"), "volume");
}

fn term(lang: &str, key: &str) -> String {
    let mut s = String::new();
    let segs = pikopiko::compiler::diagnostic::lookup(lang, key).unwrap();
    pikopiko::text::write_segs(&mut s, segs, &mut |_, _| Ok(())).unwrap();
    s
}
