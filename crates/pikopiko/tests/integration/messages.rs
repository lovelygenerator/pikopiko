//! 診断の文の型（`locales/msg-*.ftl`、`diagnostic::messages`）と、ソースで使うキーがそろっていることを確かめる。

use pikopiko::compiler::diagnostic::messages::{keys, template, vars};

const SOURCES: &[&str] = &[
    include_str!("../../src/compiler/parser/directive.rs"),
    include_str!("../../src/compiler/parser/effects.rs"),
    include_str!("../../src/compiler/parser/envelope.rs"),
    include_str!("../../src/compiler/parser/includes.rs"),
    include_str!("../../src/compiler/parser/item.rs"),
    include_str!("../../src/compiler/parser/lexer.rs"),
    include_str!("../../src/compiler/parser/lines.rs"),
    include_str!("../../src/compiler/parser/calls.rs"),
    include_str!("../../src/compiler/parser/mod.rs"),
    include_str!("../../src/compiler/parser/notes.rs"),
    include_str!("../../src/compiler/parser/shot.rs"),
    include_str!("../../src/compiler/parser/fm.rs"),
    include_str!("../../src/compiler/parser/wave.rs"),
    include_str!("../../src/compiler/parser/wavetable.rs"),
    include_str!("../../src/compiler/song/bars.rs"),
    include_str!("../../src/compiler/song/expand.rs"),
    include_str!("../../src/compiler/song/expander.rs"),
    include_str!("../../src/compiler/song/mod.rs"),
    include_str!("../../src/compiler/song/node.rs"),
    include_str!("../../src/compiler/song/ramps.rs"),
    include_str!("../../src/compiler/song/roll.rs"),
    include_str!("../../src/compiler/song/ornament.rs"),
    include_str!("../../src/compiler/song/warnings.rs"),
    include_str!("../../src/compiler/song/lanes.rs"),
    include_str!("../../src/compiler/song/layers.rs"),
    include_str!("../../src/compiler/song/buses.rs"),
    include_str!("../../src/compiler/song/lyrics.rs"),
    include_str!("../../src/export/binary/mod.rs"),
    include_str!("../../src/compiler/song/until.rs"),
    include_str!("../../src/compiler/song/wavetable.rs"),
    include_str!("../../src/synth/va/engine/source/wtimport/mod.rs"),
    include_str!("../../src/compiler/include.rs"),
    include_str!("../../src/player/kira.rs"),
    include_str!("../../src/player/mod.rs"),
    include_str!("../../src/player/render.rs"),
    include_str!("../../src/player/sfx.rs"),
    include_str!("../../src/player/shots.rs"),
    include_str!("../../src/player/transport.rs"),
    include_str!("../../src/player/voice.rs"),
    include_str!("../../src/synth/va/sample.rs"),
    include_str!("../../src/synth/wavfile.rs"),
    include_str!("../../src/report/song.rs"),
];

/// ソースの `msg!("キー", 名前 = …)` のキーと値の名前。
fn used() -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    for src in SOURCES {
        let mut rest = *src;
        while let Some(i) = rest.find("msg!(") {
            let after = rest[i + 5..].trim_start();
            rest = &rest[i + 5..];
            let Some(after) = after.strip_prefix('"') else {
                continue;
            };
            let key = after[..after.find('"').unwrap()].to_string();
            // 呼び出しの終わり（対応する `)`）までの `名前 =` を集める
            let body = &after[key.len() + 1..];
            let mut depth = 1;
            let mut end = 0;
            for (j, c) in body.char_indices() {
                match c {
                    '(' | '[' | '{' => depth += 1,
                    ')' | ']' | '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = j;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let names = body[..end]
                .split(',')
                .filter_map(|p| {
                    let (n, _) = p.split_once('=')?;
                    let n = n.trim();
                    (!n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
                        .then(|| n.to_string())
                })
                .collect();
            out.push((key, names));
        }
    }
    out
}

#[test]
fn every_key_used_in_the_source_has_a_template_with_the_same_values() {
    let used = used();
    assert!(used.len() > 100, "{}", used.len());
    for (key, names) in &used {
        let t = template("ja", key).unwrap_or_else(|| panic!("{key} の型がない"));
        let mut want: Vec<&str> = vars(t);
        want.sort();
        want.dedup();
        let mut got: Vec<&str> = names.iter().map(String::as_str).collect();
        got.sort();
        assert_eq!(got, want, "{key} の値の名前が型と違う");
    }
}

#[test]
fn every_template_is_used() {
    let used = used();
    for k in keys() {
        assert!(used.iter().any(|(u, _)| u == k), "{k} が使われていない");
    }
}
