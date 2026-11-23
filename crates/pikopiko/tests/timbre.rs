//! 音色を手で直す口：音色の置き場所の一覧、`%` の書き換え、候補への差し替え、大まかなつまみ。
#![cfg(feature = "va")]

use pikopiko::composer::edit::{replace_timbre, set_timbre_params, timbres, TimbreTarget};
use pikopiko::synth::va::VA;
use pikopiko::synth::{self, KNOB_STEPS};

fn opts() -> pikopiko::CompileOptions<'static> {
    synth::options()
}

fn track(name: &str) -> TimbreTarget {
    TimbreTarget::Track(name.into())
}

fn mac(name: &str) -> TimbreTarget {
    TimbreTarget::Macro(name.into())
}

const SONG: &str = "#synth va\n$lead = @1 %cutoff=100 %rev=40\nA t138 $lead %rev=20 o5 l8 c e g\nB @3 o3 c4 %cutoff=60 c4\n";

#[test]
fn lists_macros_and_track_heads_with_resolved_values() {
    let list = timbres(SONG, &opts());
    assert_eq!(list.len(), 3, "{list:#?}");
    assert_eq!(list[0].target, mac("lead"));
    assert_eq!(list[0].tone, Some(1));
    assert_eq!(
        list[0].params,
        vec![("cutoff".into(), 100), ("rev".into(), 40)]
    );
    // トラックはマクロの値の上に自分の値を重ねる
    assert_eq!(list[1].target, track("A"));
    assert_eq!(list[1].tone, Some(1));
    assert_eq!(
        list[1].params,
        vec![("cutoff".into(), 100), ("rev".into(), 20)]
    );
    assert_eq!(list[1].macros, vec!["lead".to_string()]);
    // 頭は最初の音符まで（途中の %cutoff=60 は入らない）
    assert_eq!(list[2].tone, Some(3));
    assert!(list[2].params.is_empty());
}

#[test]
fn macros_with_notes_or_from_includes_are_not_targets() {
    let src = "#synth va\n$riff = c d e\nA $riff\n";
    assert_eq!(timbres(src, &opts()).len(), 1);
}

#[test]
fn rewrites_existing_param_and_appends_missing_one() {
    let out = set_timbre_params(
        SONG,
        &mac("lead"),
        &[("cutoff", 80), ("drive", 30)],
        &opts(),
    )
    .unwrap();
    assert!(
        out.contains("$lead = @1 %cutoff=80 %rev=40 %drive=30\n"),
        "{out}"
    );
    // トラックに書くと、マクロの値を上書きする（マクロの定義は変えない）
    let out = set_timbre_params(SONG, &track("A"), &[("cutoff", 50)], &opts()).unwrap();
    assert!(out.contains("A t138 $lead %rev=20 %cutoff=50 o5"), "{out}");
    assert!(out.contains("$lead = @1 %cutoff=100 %rev=40"), "{out}");
    let a = &timbres(&out, &opts())[1];
    assert!(a.params.contains(&("cutoff".into(), 50)), "{a:?}");
    // 音色のないトラックは名前の後ろに足す
    let src = "#synth va\nA o4 c\n";
    let out = set_timbre_params(src, &track("A"), &[("rev", 10)], &opts()).unwrap();
    assert_eq!(out, "#synth va\nA %rev=10 o4 c\n");
}

#[test]
fn does_not_touch_ramps_or_notes_after_the_head() {
    let out = set_timbre_params(SONG, &track("B"), &[("cutoff", 90)], &opts()).unwrap();
    assert_eq!(
        out,
        SONG.replace("B @3 o3", "B @3 %cutoff=90 o3"),
        "途中の %cutoff=60 はそのまま"
    );
}

#[test]
fn replaces_timbre_with_a_preset_body() {
    let body = synth::va::presets::find("supersaw_pad").unwrap().body;
    let out = replace_timbre(SONG, &track("A"), body, &opts()).unwrap();
    assert!(out.contains(&format!("A t138 {body} o5 l8 c e g")), "{out}");
    let out = replace_timbre(SONG, &mac("lead"), "@2 %pw=25", &opts()).unwrap();
    assert!(out.contains("$lead = @2 %pw=25\n"), "{out}");
    // 音色のないトラックは名前の後ろに入れる
    let out = replace_timbre("#synth va\nA c\n", &track("A"), "@3", &opts()).unwrap();
    assert_eq!(out, "#synth va\nA @3 c\n");
    // 音色の間にある音色でないものは残し、空白を重ねない
    let src = "#synth va\n$x = @1 v12 %rev=1 %cho=2\nA $x c\n";
    let out = replace_timbre(src, &mac("x"), "@3", &opts()).unwrap();
    assert!(out.contains("$x = @3 v12\n"), "{out:?}");
}

#[test]
fn reports_errors_and_unknown_targets() {
    assert!(set_timbre_params(SONG, &mac("nope"), &[("cutoff", 1)], &opts()).is_err());
    // 範囲の外の値は結果の誤りとして返す
    let e = set_timbre_params(SONG, &mac("lead"), &[("cutoff", 999)], &opts()).unwrap_err();
    assert!(!e.is_empty());
    // 元のテキストに誤りがあれば書き換えない
    assert!(set_timbre_params("#synth va\nA v99 c", &track("A"), &[], &opts()).is_err());
}

#[test]
fn knobs_move_params_relative_to_base_and_clamp() {
    let bright = VA.knob("bright").unwrap();
    let base = vec![("cutoff".to_string(), 100)];
    // 0 段は元のまま（cutoff は元の値、fenv は既定値）
    assert_eq!(
        bright.values(&VA, 0, &base),
        vec![("cutoff", 100), ("fenv", 0)]
    );
    assert_eq!(
        bright.values(&VA, 2, &base),
        vec![("cutoff", 116), ("fenv", 8)]
    );
    // 範囲の端で止める（cutoff は 0〜127、fenv は 0 より下にならない）
    assert_eq!(
        bright.values(&VA, KNOB_STEPS, &base),
        vec![("cutoff", 127), ("fenv", 20)]
    );
    assert_eq!(
        bright.values(&VA, -9, &base),
        bright.values(&VA, -KNOB_STEPS, &base)
    );
    assert_eq!(bright.values(&VA, -KNOB_STEPS, &base)[1], ("fenv", 0));
}

/// どのつまみも、音源のパラメータだけを動かし、どの言語でも名前と説明を持つ。
/// 端まで回して書き戻しても、曲は誤りにならない。
#[test]
fn every_knob_is_well_formed_and_usable() {
    for spec in synth::ALL {
        for k in spec.knobs {
            assert!(!k.targets.is_empty(), "{}:{}", spec.name, k.name);
            for (p, _) in k.targets {
                assert!(
                    spec.param_index(p).is_some(),
                    "{}:{}:{p}",
                    spec.name,
                    k.name
                );
            }
            for lang in ["en", "ja"] {
                assert!(
                    !spec.knob_label(k.name, lang).is_empty(),
                    "{lang}:{}",
                    k.name
                );
                assert!(
                    !spec.knob_description(k.name, lang).is_empty(),
                    "{lang}:{}",
                    k.name
                );
            }
        }
    }
    assert_eq!(VA.knobs.len(), 10);
    let base = &timbres(SONG, &opts())[0].params;
    for k in VA.knobs {
        for steps in [-KNOB_STEPS, KNOB_STEPS] {
            let values = k.values(&VA, steps, base);
            let changes: Vec<(&str, u32)> = values.iter().map(|&(n, v)| (n, v)).collect();
            set_timbre_params(SONG, &mac("lead"), &changes, &opts())
                .unwrap_or_else(|e| panic!("{}:{steps}: {e:?}", k.name));
        }
    }
}
