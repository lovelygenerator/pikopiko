//! 組み込みの音色集のファイルのコメントの行（`;` で始まる行）と、その文の表
//! （`synth-<音源>-tonefile-<ファイル>-<n>`）の約束。
//!
//! 音色集のファイルは日本語のコメントで書いてあり、MCP の `get_tones` は本文を見せるときに
//! コメントの行を表示の言語の文に差し替える（`library::file_text`）。次を確かめる：
//!
//! - どのコメントの行にも、全部の言語の文がある（ファイルにコメントを足したら文も足す）。
//! - 文の表に、ファイルにないコメントのキーが残っていない（コメントを消したら文も消す）。
//! - 日本語の文はファイルのコメントと同じ（日本語ではファイルの本文のまま見せる）。
//! - 英語の本文に日本語が混ざらず、音色の行は変わらない。

use pikopiko::synth::tones as library;
use pikopiko::synth::{text_key, SynthSpec, ToneFile};

/// 音色集を持つ音源（機能で入れた拡張音源を含む）。
fn specs() -> Vec<&'static SynthSpec> {
    pikopiko::synth::ALL
        .iter()
        .copied()
        .filter(|s| !s.tone_files.is_empty())
        .collect()
}

fn has_japanese(s: &str) -> bool {
    s.chars().any(|c| {
        matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
    })
}

#[test]
fn every_comment_line_has_text_in_every_language_and_japanese_matches_the_file() {
    for spec in specs() {
        for f in spec.tone_files {
            for (i, comment) in library::file_comments(f).enumerate() {
                let key = text_key::tone_file_comment(spec.name, f.name, i + 1);
                assert_eq!(spec.text(&key, "ja"), comment, "{key}");
                let en = spec.text(&key, "en");
                assert!(!en.is_empty(), "{key}: 英語の文がない");
                assert!(!has_japanese(en), "{key}: {en}");
            }
        }
    }
}

#[test]
fn no_text_is_left_for_comments_that_are_gone() {
    // 表のキーを、ファイルのコメントの数から作れるものと突き合わせる（`va` の表は `va` 機能の
    // あるときだけ。音源がないとキーを作れない）
    let mut sources = vec![include_str!("../../locales/synths-en.ftl")];
    if cfg!(feature = "va") {
        sources.push(include_str!("../../locales/synths-va-en.ftl"));
    }
    if cfg!(feature = "sfx-hd") {
        sources.push(include_str!("../../locales/synths-sfx-hd-en.ftl"));
    }
    if cfg!(feature = "sfx") {
        sources.push(include_str!("../../locales/synths-sfx-en.ftl"));
    }
    if cfg!(feature = "fm4") {
        sources.push(include_str!("../../locales/synths-fm4-en.ftl"));
    }
    if cfg!(feature = "sn76489") {
        sources.push(include_str!("../../locales/synths-sn76489-en.ftl"));
    }
    if cfg!(feature = "apu2a03") {
        sources.push(include_str!("../../locales/synths-2a03-en.ftl"));
    }
    if cfg!(feature = "scc") {
        sources.push(include_str!("../../locales/synths-scc-en.ftl"));
    }
    if cfg!(feature = "dmg") {
        sources.push(include_str!("../../locales/synths-dmg-en.ftl"));
    }
    if cfg!(feature = "pcm") {
        sources.push(include_str!("../../locales/synths-pcm-en.ftl"));
    }
    let mut want: Vec<String> = Vec::new();
    for spec in specs() {
        for f in spec.tone_files {
            let n = library::file_comments(f).count();
            want.extend((1..=n).map(|i| text_key::tone_file_comment(spec.name, f.name, i)));
        }
    }
    let got: Vec<&str> = sources
        .iter()
        .flat_map(|s| s.lines())
        .filter_map(|l| l.split_once(" = ").map(|(k, _)| k))
        .filter(|k| k.contains("-tonefile-"))
        .collect();
    for k in &got {
        assert!(want.iter().any(|w| w == k), "使っていないキー：{k}");
    }
    assert_eq!(got.len(), want.len());
}

#[test]
fn file_text_swaps_only_the_comment_lines() {
    for spec in specs() {
        for f in spec.tone_files {
            let ja = library::file_text(spec, f, "ja");
            let en = library::file_text(spec, f, "en");
            // 日本語は元の本文と同じ行（行末の改行だけ正規化する）
            let lines = |s: &str| s.lines().map(str::to_string).collect::<Vec<_>>();
            let norm = |s: &str| {
                s.lines()
                    .map(|l| match l.trim_start().strip_prefix(';') {
                        Some(c) => format!("; {}", c.trim()),
                        None => l.to_string(),
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(lines(&ja), norm(f.text), "{}/{}", spec.name, f.name);
            // 英語はコメントの行だけ違い、日本語が混ざらない（音色の行に日本語はない）
            assert_eq!(en.lines().count(), f.text.lines().count());
            for (a, b) in en.lines().zip(f.text.lines()) {
                if !b.trim_start().starts_with(';') {
                    assert_eq!(a, b);
                }
            }
            assert!(!has_japanese(&en), "{}/{}:\n{en}", spec.name, f.name);
        }
    }
}

/// 表を持たない音源（文がない）では本文がそのまま返る。
#[test]
fn file_text_keeps_lines_without_text() {
    let f = ToneFile::new("nothing", "; そのまま\n$x = @0\n");
    let spec = &pikopiko::synth::BASIC;
    assert_eq!(library::file_text(spec, &f, "en"), f.text);
}
