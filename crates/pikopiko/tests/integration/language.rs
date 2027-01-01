//! 言語サービスの層（`pikopiko::language`）：色付けの字句、位置の換算、補完の入口、ホバー、
//! 定義へ移動、ソースの位置と tick の対応。

use pikopiko::language::{tokens, Analysis, DefKind, Definition, HoverContext, TokenKind as Kind};
use pikopiko::{CompileOptions, PPQ};

const SAMPLE: &str = "#synth ay-3-8912\n$riff = c d\n@env p = 15 12:3 * 9\nA t120 o4 l8 @env p $riff [e f]2 ; メモ\nB r4 {c e}4\n";

/// (字句の文字列, 種類) の並びにする。
fn kinds(src: &str) -> Vec<(&str, Kind)> {
    tokens(src)
        .into_iter()
        .map(|t| (&src[t.bytes], t.kind))
        .collect()
}

fn opts() -> CompileOptions<'static> {
    CompileOptions::default()
}

fn no_override(_: &str) -> Option<String> {
    None
}

fn ctx(lang: &str) -> HoverContext<'_> {
    HoverContext::new(lang, pikopiko::synth::BUILTIN, &no_override)
}

// ---- 色付けの字句 ----

#[test]
fn classifies_commands() {
    let k = kinds("A t120 o4 l8. c+4. r8 d&e ^ >f [g|a]3 *");
    let has = |s: &str, kind| k.contains(&(s, kind));
    assert!(has("A", Kind::Track));
    assert!(has("t120", Kind::Command) && has("o4", Kind::Command) && has("l8.", Kind::Command));
    assert!(has("c+4.", Kind::Note) && has("d", Kind::Note) && has("e", Kind::Note));
    assert!(has("r8", Kind::Rest));
    assert!(has("&", Kind::Tie) && has("^", Kind::Tie));
    assert!(has(">", Kind::Command) && has("f", Kind::Note));
    assert!(
        has("[", Kind::Loop)
            && has("|", Kind::Loop)
            && has("]3", Kind::Loop)
            && has("*", Kind::Loop)
    );
}

#[test]
fn tick_lengths_and_tempo() {
    let k = kinds("A t128.5 l%90 c%120 r%45 d4^%30 t140,2. e %pan=4 f q6 q%30");
    let has = |s: &str, kind| k.contains(&(s, kind));
    assert!(has("t128.5", Kind::Command) && has("l%90", Kind::Command));
    assert!(has("c%120", Kind::Note) && has("r%45", Kind::Rest) && has("d4", Kind::Note));
    assert!(has("%30", Kind::Number) && has("t140,2.", Kind::Command));
    assert!(has("%pan=4", Kind::Param));
    assert!(has("q%30", Kind::Command) && has("q6", Kind::Command));
}

#[test]
fn chord_and_portamento() {
    let k = kinds("A 'c e+ >g'4. a {c e}4. g");
    let has = |s: &str, kind| k.contains(&(s, kind));
    assert!(has("'", Kind::Command) && has("'4.", Kind::Command) && has(">", Kind::Command));
    assert!(has("e+", Kind::Note) && has("g", Kind::Note));
    assert!(has("{", Kind::Command) && has("}4.", Kind::Command));
}

#[test]
fn directives_params_macros_envelopes_and_comments() {
    let src = "#synth ay-3-8912 pan=abc ; メモ\n$riff = cd\n@env p = 15 12:3 * 9\nAB %env=1 $riff @env p @1 ; 終わり";
    let k = kinds(src);
    let has = |s: &str, kind| k.contains(&(s, kind));
    assert!(has("#synth", Kind::Directive) && has("pan=abc", Kind::Param));
    assert!(has("; メモ", Kind::Comment) && has("; 終わり", Kind::Comment));
    assert!(has("$riff", Kind::Macro) && has("@env p", Kind::Envelope));
    assert!(has("15", Kind::Number) && has("12", Kind::Number) && has("9", Kind::Number));
    assert!(has("AB", Kind::Track) && has("%env=1", Kind::Param) && has("@1", Kind::Command));
    let k2 = kinds("@vib w = 12 55 30\nA @vib w mp w mpof @detune d ep d epof @arp m en m enof @duty u @wave x @wavetable t e4");
    let has2 = |s: &str, kind| k2.contains(&(s, kind));
    for s in [
        "@vib w",
        "mp w",
        "mpof",
        "@detune d",
        "ep d",
        "epof",
        "@arp m",
        "en m",
        "enof",
        "@duty u",
        "@wave x",
        "@wavetable t",
    ] {
        assert!(has2(s, Kind::Envelope), "{s}");
    }
    assert!(has2("e4", Kind::Note));
    let k4 = kinds("A k-3 v+2 v-1 k5 @bar @swing 8 62 @mark chorus c");
    let has4 = |s: &str, kind| k4.contains(&(s, kind));
    assert!(has4("k-3", Kind::Command) && has4("v+2", Kind::Command) && has4("v-1", Kind::Command));
    assert!(
        has4("@bar", Kind::Command) && has4("@swing", Kind::Command) && has4("62", Kind::Number)
    );
    assert!(has4("@mark chorus", Kind::Envelope));
    // コメントの中は色分けしない
    assert!(!k
        .iter()
        .any(|(s, kind)| *kind == Kind::Note && s.contains('メ')));
}

#[test]
fn shots() {
    let k = kinds("@shot hit duck = basic @1 o4 c16\nA c4 !hit !hit,10 d ! e");
    let has = |s: &str, kind| k.contains(&(s, kind));
    assert!(has("@shot hit duck", Kind::Shot));
    assert!(has("!hit", Kind::Shot) && has("!hit,10", Kind::Shot));
    // 音源の名前（`basic`）は音符と読まない
    assert!(!k.iter().any(|(s, _)| *s == "b" || *s == "a"));
    assert!(has("@1", Kind::Command) && has("c16", Kind::Note));
    // 名前のない `!` は色を付けない
    assert!(!has("!", Kind::Shot));
}

#[test]
fn ordered_non_overlapping_and_on_char_boundaries() {
    for src in [
        "",
        "A c4 x4 [[ ]] %% $$ ~~ ## ;; !! @shot",
        "A あいc4 ; ほげ\r\nB 😀 d4\r\n",
        "大文字 ABC def\n\n\n  A  c\n",
        &SAMPLE.repeat(3),
    ] {
        let t = tokens(src);
        let mut prev = 0;
        for tok in &t {
            let r = &tok.bytes;
            assert!(
                r.start >= prev && r.start < r.end && r.end <= src.len(),
                "{src:?} {r:?}"
            );
            assert!(src.is_char_boundary(r.start) && src.is_char_boundary(r.end));
            // 行・列（文字単位）と一致する
            let ix = pikopiko::language::LineIndex::new(src);
            assert_eq!(ix.range_of(src, tok.span), Some(r.clone()));
            prev = r.end;
        }
    }
}

#[test]
fn every_kind_is_listed() {
    assert_eq!(Kind::ALL.len(), 13);
    assert_eq!(Kind::ALL.last(), Some(&Kind::Shot));
}

// ---- 解析の結果 ----

#[test]
fn analysis_keeps_version_and_diagnostics() {
    let a = Analysis::new("A c4 x4", 7, &opts());
    assert_eq!(a.version(), 7);
    assert!(a.diagnostics().iter().any(|d| d.is_error()));
    // 誤りがあれば曲はなく、位置と tick の対応も空
    assert!(a.song().is_none() && a.note_times().is_empty());
    let ok = Analysis::new(SAMPLE, 8, &opts());
    assert!(
        ok.diagnostics().iter().all(|d| !d.is_error()),
        "{:?}",
        ok.diagnostics()
    );
    assert!(ok.song().is_some());
}

#[test]
fn completion_entry_uses_bytes() {
    // 日本語のコメントの後ろでも、バイトと文字の範囲がそろう
    let src = "; あいう\n@vib wide = 0 55 30\nA @vib w";
    let a = Analysis::new(src, 1, &opts());
    let c = a.complete(src.len(), &opts(), false);
    assert_eq!(c.items[0].insert, "wide");
    assert_eq!(&src[c.replace.clone()], "w");
    assert_eq!(c.replace_chars.end, src.chars().count());
}

#[test]
fn definition_of_names_and_includes() {
    let src = "$riff = c d\n@env p = 15 9\n@vib w = 0 55 30\n@shot hit = basic @1 c16\n#include \"lib.mml\"\nA @env p mp w $riff !hit @mark x c @mark x";
    let a = Analysis::new(src, 1, &opts());
    let def = |needle: &str| {
        let at = src.rfind(needle).unwrap() + 1;
        a.definition(at)
    };
    let line_of = |d: Option<Definition>| match d {
        Some(Definition::Source { location, kind }) => (kind, location.span.line),
        other => panic!("{other:?}"),
    };
    assert_eq!(line_of(def("$riff")), (DefKind::Macro, 1));
    assert_eq!(line_of(def("@env p")), (DefKind::Envelope, 2));
    assert_eq!(line_of(def("mp w")), (DefKind::Vibrato, 3));
    assert_eq!(line_of(def("!hit")), (DefKind::Shot, 4));
    // `@wavetable` の名前は、定義の行へ
    let src2 = "@wave a = 0\n@wavetable lead lofi = a a\nA @13 @wavetable lead c";
    let a2 = Analysis::new(src2, 1, &opts());
    match a2.definition(src2.rfind("@wavetable lead").unwrap() + 1) {
        Some(Definition::Source { location, kind }) => {
            assert_eq!((kind, location.span.line), (DefKind::Wavetable, 2))
        }
        other => panic!("{other:?}"),
    }
    // `@mark` は同じ名前の最初のもの
    let (kind, line) = line_of(def("@mark x"));
    assert_eq!((kind, line), (DefKind::Mark, 6));
    // 定義の位置はバイト範囲も持つ
    let d = a.definition(src.rfind("$riff").unwrap()).unwrap();
    let loc = d.location().unwrap();
    assert_eq!(&src[loc.bytes.clone().unwrap()], "$riff");
    // `#include` の行は読み込む先
    assert_eq!(
        a.definition(src.find("lib").unwrap()),
        Some(Definition::Include {
            path: "lib.mml".into()
        })
    );
    // 定義のない名前
    let b = Analysis::new("A $nope c", 1, &opts());
    assert!(b.definition(3).is_none());
}

#[test]
fn source_positions_and_ticks_both_ways() {
    let src = "$riff = c d\nA l4 $riff e\nB r2 g";
    let a = Analysis::new(src, 1, &opts());
    let q = PPQ as u64;
    // `e` は A の 3 拍目
    let e = a.notes_at(src.find(" e").unwrap() + 1);
    assert_eq!(e.len(), 1);
    assert_eq!(
        (e[0].track_name.as_str(), e[0].tick, e[0].end),
        ("A", 2 * q, 3 * q)
    );
    // マクロの中の `d` は呼んだところで鳴る
    let d = a.notes_at(src.find(" d").unwrap() + 1);
    assert_eq!(d.iter().map(|n| n.tick).collect::<Vec<_>>(), vec![q]);
    // カーソルが音符の直後でも同じ音符
    assert_eq!(a.notes_at(src.find(" d").unwrap() + 2).len(), 1);
    // 2 拍目に鳴っているのは A の `d` と B の休符の間（なし）→ A だけ。3 拍目は A の e と B の g
    let at = |t: u64| {
        let mut v: Vec<_> = a
            .sounding_at(t)
            .iter()
            .map(|n| n.track_name.clone())
            .collect();
        v.sort();
        v
    };
    assert_eq!(at(q), vec!["A"]);
    assert_eq!(at(2 * q), vec!["A", "B"]);
    // 生んだ位置は本文の位置（バイトに直せる）
    let g = &a
        .sounding_at(2 * q)
        .into_iter()
        .find(|n| n.track_name == "B")
        .unwrap();
    let r = a.location(g.span).bytes.unwrap();
    assert_eq!(&src[r], "g");
}

#[test]
fn hover_texts_in_both_languages() {
    let src = "#synth ay-3-8912\n$riff = c d\nA o4 t120 v+2 %env=1 @1 $riff [c]2 c4 ; x";
    let a = Analysis::new(src, 1, &opts());
    let md = |needle: &str, lang: &str| {
        a.hover(src.rfind(needle).unwrap(), &ctx(lang))
            .map(|h| h.markdown)
            .unwrap_or_default()
    };
    assert!(md("o4", "ja").contains("オクターブ"));
    assert!(md("o4", "en").contains("Octave"));
    assert!(md("v+2", "en").contains("Relative volume"));
    assert!(md("t120", "ja").starts_with("`t120`"));
    // パラメータは音源の説明と値の範囲
    let p = md("%env=1", "en");
    assert!(p.contains("Range") && p.contains("Default"), "{p}");
    // マクロは定義の行
    assert!(md("$riff", "ja").contains("$riff = c d"));
    // 音符は鳴る位置
    assert!(md("c4", "en").contains("Sounds at"));
    // 解除の省略記法も、その種類の説明
    let off = Analysis::new("A mpof c", 1, &opts());
    let h = off.hover(3, &ctx("en")).unwrap();
    assert!(h.markdown.contains("Vibrato"), "{}", h.markdown);
    // 歌詞の指令にも説明がある
    let lyr = Analysis::new("#lyrics A か\nA c", 1, &opts());
    let h = lyr.hover(1, &ctx("ja")).unwrap();
    assert!(h.markdown.contains("歌詞"), "{}", h.markdown);
    let h = lyr.hover(1, &ctx("en")).unwrap();
    assert!(h.markdown.contains("lyrics"), "{}", h.markdown);
    // コメントには説明がない
    assert!(a.hover(src.len() - 1, &ctx("ja")).is_none());
    // 英語の文に日本語が混ざらない
    for t in a.tokens() {
        if let Some(h) = a.hover(t.bytes.start, &ctx("en")) {
            assert!(
                !h.markdown
                    .chars()
                    .any(|c| ('\u{3040}'..='\u{30ff}').contains(&c)),
                "{}",
                h.markdown
            );
        }
    }
}

#[test]
fn hover_text_can_be_overridden() {
    let a = Analysis::new("A o4 c", 1, &opts());
    let over = |k: &str| (k == "hover-octave").then(|| "OCT".to_string());
    let h = a
        .hover(2, &HoverContext::new("en", pikopiko::synth::BUILTIN, &over))
        .unwrap();
    assert!(h.markdown.ends_with("OCT"));
    assert_eq!(h.location.bytes, Some(2..4));
}

/// 取扱説明書（`docs/guide/12-editors.md`）の例。
#[test]
fn guide_example() {
    let src = "$riff = c d\nA o4 $riff e4";
    let opts = CompileOptions::default();
    let a = Analysis::new(src, 1, &opts);
    for t in a.tokens() {
        let _ = (t.kind, &src[t.bytes.clone()], t.span);
    }
    assert!(a.diagnostics().is_empty());
    let c = a.complete(src.len(), &opts, false);
    let _ = (c.replace, c.replace_chars, c.items);
    let over = |_: &str| None;
    let ctx = HoverContext::new("ja", pikopiko::synth::BUILTIN, &over);
    let h = a.hover(src.find("o4").unwrap(), &ctx).unwrap();
    assert!(h.markdown.contains("オクターブ"));
    let def = a.definition(src.rfind("$riff").unwrap()).unwrap();
    assert_eq!(def.location().unwrap().span.line, 1);
    let e = &a.notes_at(src.find("e4").unwrap())[0];
    let _ = (e.track_name.as_str(), e.tick, e.end);
    assert!(!a.sounding_at(e.tick).is_empty());
}

/// `#bus`・`#out` の指令と、ミキサーの値（`%mix.名前`・`#bus` の行の値）の説明。
#[cfg(track_mixer)]
#[test]
fn hover_on_buses_and_mixer_values() {
    let src = "#synth ay\n#bus glue %pan=4\n#out drums\nA %bus=glue %mix.pan=4 %pan=2 c";
    let a = Analysis::new(src, 1, &opts());
    let md = |needle: &str, lang: &str| {
        a.hover(src.find(needle).unwrap(), &ctx(lang))
            .map(|h| h.markdown)
            .unwrap_or_default()
    };
    assert!(md("#bus", "ja").contains("バス"), "{}", md("#bus", "ja"));
    assert!(md("#out", "en").contains("output"), "{}", md("#out", "en"));
    // ミキサーのパン（値の範囲は 0〜16）と、音源のパン（AY は 0〜16 でも説明が違う）
    let mix = md("%mix.pan", "en");
    let bus = md("%pan=4\n", "en");
    let chip = md("%pan=2", "en");
    assert!(mix.contains("Range"), "{mix}");
    // 説明の段（`音源` `%名前`: 説明）の説明の部分を比べる
    let desc = |m: &str| {
        m.split("\n\n")
            .nth(2)
            .and_then(|l| l.split(": ").nth(1))
            .map(str::to_string)
    };
    assert_eq!(desc(&mix), desc(&bus), "#bus の行の %pan はミキサーのパン");
    assert_ne!(desc(&mix), desc(&chip));
}

/// `%bus=名前` から `#bus`・`#out` の行へ移動する。
#[test]
fn definition_of_a_bus() {
    let src = "#bus glue %comp=60\n#out drums\nA %bus=glue c\nB %bus=drums d";
    let a = Analysis::new(src, 1, &opts());
    let go = |needle: &str| {
        let d = a.definition(src.find(needle).unwrap() + 1).expect(needle);
        d.location().unwrap().span.line
    };
    assert_eq!(go("%bus=glue"), 1);
    assert_eq!(go("%bus=drums"), 2);
}
