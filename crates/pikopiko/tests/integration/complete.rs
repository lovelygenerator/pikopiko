//! 入力補助の候補（`pikopiko::composer::complete`）。

use pikopiko::composer::complete::{
    completions, completions_with, CompleteOptions, Completions, ItemKind,
};
use pikopiko::CompileOptions;

/// `|` の位置にカーソルを置いて候補を出す。
fn at(src: &str) -> (String, Completions) {
    let cursor = src.chars().position(|c| c == '|').expect("| がない");
    let text: String = src.chars().filter(|&c| c != '|').collect();
    let c = completions(&text, cursor, &CompileOptions::default());
    (text, c)
}

fn labels(src: &str) -> Vec<String> {
    at(src).1.items.into_iter().map(|i| i.label).collect()
}

const DEFS: &str = "\
@env pluck = 15 9 3
@env pad = 8 15
@vib wide = 0 55 30
@vib slow = 12 30 20
@detune up = 0 20
@arp maj = * 0 4 7
$riff = cdef
$bass = o2 c
";

#[test]
fn at_sign_in_a_track_offers_tones_then_commands() {
    assert_eq!(
        labels("A |@"),
        Vec::<String>::new(),
        "カーソルが @ の前なら出さない"
    );
    assert_eq!(
        labels("A @|"),
        [
            "@0",
            "@1",
            "@2",
            "@3",
            "@4",
            "@5",
            "@env",
            "@vib",
            "@detune",
            "@arp",
            "@duty",
            "@wave",
            "@wavetable",
            "@fm",
            "@mark",
            "@bar",
            "@swing",
            "@grace",
            "@layer2",
            "@layer3"
        ]
    );
    // 打ちかけで絞る
    assert_eq!(labels("A @d|"), ["@detune", "@duty"]);
    assert_eq!(labels("A @du|"), ["@duty"]);
    assert_eq!(labels("A @v|"), ["@vib"]);
    assert_eq!(labels("A @a|"), ["@arp"]);
    assert_eq!(labels("A @w|"), ["@wave", "@wavetable"]);
    assert_eq!(labels("A @wavet|"), ["@wavetable"]);
    assert_eq!(labels("A @f|"), ["@fm"]);
    assert_eq!(labels("A @3|"), ["@3"]);
    assert!(labels("A @x|").is_empty());
    // 音色は音源のもの
    assert_eq!(
        labels("#synth ay\nA @|"),
        [
            "@0",
            "@1",
            "@2",
            "@env",
            "@vib",
            "@detune",
            "@arp",
            "@duty",
            "@wave",
            "@wavetable",
            "@fm",
            "@mark",
            "@bar",
            "@swing",
            "@grace",
            "@layer2",
            "@layer3"
        ]
    );
    let (_, c) = at("#synth ay\nA @|");
    assert_eq!(c.items[1].kind, ItemKind::Tone);
    assert_eq!(c.items[1].detail, "Noise only");
    // コマンドは後ろに空白を付けて入れる。置き換えは `@` から
    let (text, c) = at("A c @e|");
    assert_eq!(c.replace, 4..6);
    assert_eq!(c.items[0].insert, "@env ");
    assert_eq!(c.apply(&text, 0), Some(("A c @env ".into(), 9)));
}

#[test]
fn at_line_head_offers_only_definition_commands() {
    assert_eq!(
        labels("@|"),
        [
            "@env",
            "@vib",
            "@detune",
            "@arp",
            "@duty",
            "@wave",
            "@wavetable",
            "@fm",
            "@shot",
            "@layer"
        ]
    );
    assert_eq!(labels("A c\n@v|"), ["@vib"]);
    // 定義の名前の位置と、定義の中では出さない
    assert!(labels("@env |").is_empty());
    assert!(labels("@env p|").is_empty());
    assert!(labels("@env a = 15 @|").is_empty());
}

#[test]
fn names_after_commands_and_short_forms() {
    let src = |tail: &str| format!("{DEFS}A {tail}");
    assert_eq!(labels(&src("@env |")), ["pluck", "pad"]);
    assert_eq!(labels(&src("@env pl|")), ["pluck"]);
    assert_eq!(labels(&src("@vib |")), ["wide", "slow", "off"]);
    assert_eq!(labels(&src("@vib o|")), ["off"]);
    assert_eq!(labels(&src("@detune |")), ["up", "off"]);
    // 省略記法では off を出さない（解除は mpof / epof）
    assert_eq!(labels(&src("mp |")), ["wide", "slow"]);
    assert_eq!(labels(&src("c4 ep |")), ["up"]);
    // アルペジオ
    assert_eq!(labels(&src("@arp |")), ["maj", "off"]);
    // 波形・FM の音色・ウェーブテーブルには解除がない（`@wave off`・`@fm off` は E0409）
    assert!(labels("A @wave o|").is_empty());
    assert!(labels("A @fm |").is_empty());
    assert!(labels("A @wavetable |").is_empty());
    assert_eq!(labels(&src("en |")), ["maj"]);
    assert_eq!(labels(&src("cen m|")), ["maj"]);
    let (_, c) = at(&src("@arp m|"));
    assert_eq!(c.items[0].kind, ItemKind::Arp);
    // 音符の直後の省略記法（`cmp w` は c と mp w）
    assert_eq!(labels(&src("cmp s|")), ["slow"]);
    // 空白が複数でもよい
    assert_eq!(labels(&src("@vib   w|")), ["wide"]);
    // 種類と置き換えの範囲
    let (text, c) = at(&src("@vib w|"));
    assert_eq!(c.items[0].kind, ItemKind::Vibrato);
    let n = text.chars().count();
    assert_eq!(c.replace, n - 1..n);
    assert!(c.apply(&text, 0).unwrap().0.ends_with("A @vib wide"));
    // コマンドや省略記法の後でなければ出さない
    assert!(labels(&src("c |")).is_empty());
    assert!(labels(&src("tmp |")).is_empty());
    assert!(labels(&src("@env pluck c |")).is_empty());
}

#[test]
fn macros_after_dollar() {
    let src = |tail: &str| format!("{DEFS}{tail}");
    assert_eq!(labels(&src("A $|")), ["$riff", "$bass"]);
    assert_eq!(labels(&src("A $b|")), ["$bass"]);
    // マクロの中から別のマクロを呼ぶ
    assert_eq!(labels(&src("$intro = $r|")), ["$riff"]);
    // 行頭の定義の名前では出さない
    assert!(labels(&src("$|")).is_empty());
    assert!(labels(&src("$r|")).is_empty());
    let (text, c) = at(&src("A c $r|"));
    assert_eq!(c.items[0].kind, ItemKind::Macro);
    assert!(c.apply(&text, 0).unwrap().0.ends_with("A c $riff"));
}

#[test]
fn no_candidates_in_comments_directives_or_elsewhere() {
    assert!(labels("A c ; @|").is_empty());
    assert!(labels("#synth @|").is_empty());
    assert!(labels("A c d|").is_empty());
    assert!(labels("|").is_empty());
    assert!(labels("x @|").is_empty());
}

#[test]
fn works_on_broken_sources_and_multibyte_text() {
    // 誤りのあるソースでも、読めた定義から候補を出す
    assert_eq!(labels("@vib wide = 0 55 30\nA c# @vib |"), ["wide", "off"]);
    // 位置は文字単位（日本語のコメントの後ろ）
    let (text, c) = at("; 曲\n@vib 揺れ = 0 55 30\n@vib w = 0 50 20\nA @vib |");
    assert_eq!(c.items[0].label, "w");
    let (out, cur) = c.apply(&text, 0).unwrap();
    assert!(out.ends_with("A @vib w"));
    assert_eq!(cur, out.chars().count());
    // カーソルが範囲外なら末尾として扱う
    let c = completions("A @", 100, &CompileOptions::default());
    assert!(!c.is_empty());
    assert_eq!(c.apply("A @", 99), None);
}

#[test]
fn shot_names_after_bang() {
    let src = "@shot kick = ay o2 c\n@shot snare duck = ay o3 d\nA !|";
    assert_eq!(labels(src), ["kick", "snare"]);
    assert_eq!(
        labels("@shot kick = ay o2 c\n@shot snare = ay d\nA !s|"),
        ["snare"]
    );
    assert_eq!(
        at("@shot kick = ay o2 c\nA !|").1.items[0].kind,
        ItemKind::Shot
    );
    // ショットがなければ空
    assert!(labels("A !|").is_empty());
}

#[test]
fn mark_names_across_tracks() {
    let src = "A c @mark intro d @mark verse\nB @mark |";
    assert_eq!(labels(src), ["intro", "verse"]);
    assert_eq!(labels("A @mark intro\nB @mark in|"), ["intro"]);
    // コメントの中の名前は出さない
    assert!(labels("A c ; @mark hidden\nB @mark |").is_empty());
}

fn explicit(src: &str) -> Completions {
    let cursor = src.chars().position(|c| c == '|').expect("| がない");
    let text: String = src.chars().filter(|&c| c != '|').collect();
    completions_with(
        &text,
        cursor,
        &CompileOptions::default(),
        &CompleteOptions::default().with_explicit(true),
    )
}

#[test]
fn explicit_opens_basic_commands_where_nothing_is_typed() {
    // 自動のときは出さない
    assert!(labels("A c |").is_empty());
    let c = explicit("A c |");
    let l: Vec<&str> = c.items.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(&l[..6], ["l", "o", "t", "v", "q", "k"]);
    assert!(l.contains(&"@mark"));
    assert!(c.items.iter().all(|i| i.kind == ItemKind::Command));
    assert!(!c.items[0].detail.is_empty());
    // 打ちかけの文字で絞る
    let c = explicit("A c4 v|");
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].insert, "v");
    assert_eq!(c.replace, 5..6);
}

#[test]
fn explicit_at_line_head_offers_directives_and_definitions() {
    let c = explicit("|");
    assert!(c
        .items
        .iter()
        .any(|i| i.label == "#synth" && i.kind == ItemKind::Directive));
    assert!(c.items.iter().any(|i| i.label == "@shot"));
    let c = explicit("#i|");
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.items[0].insert, "#include ");
    assert_eq!(c.replace, 0..2);
    // 自動では指令は出さない
    assert!(labels("#i|").is_empty());
    // 指令の後ろ（空白の後）は出さない
    assert!(explicit("#synth |").is_empty());
}

#[test]
fn include_lists_files_from_the_include_source() {
    use pikopiko::compiler::include::Files;
    let dir = std::env::temp_dir().join(format!("piko-complete-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("lead.mml"), "").unwrap();
    std::fs::write(dir.join("notes.txt"), "").unwrap();
    let files = Files::new(&dir);
    let opts = CompileOptions::default().with_include(Some(&files));
    let text = "#include \"";
    let c = completions(text, text.chars().count(), &opts);
    let l: Vec<&str> = c
        .items
        .iter()
        .filter(|i| i.kind == ItemKind::File)
        .map(|i| i.label.as_str())
        .collect();
    assert_eq!(l, ["lead.mml", "sub/"]);
    let text = "#include \"le";
    let c = completions(text, text.chars().count(), &opts);
    assert_eq!(c.items.len(), 1);
    assert_eq!(c.apply(text, 0).unwrap().0, "#include \"lead.mml");
    // `@` を打っているときは組み込みの音色集だけ
    let text = "#include \"@";
    let c = completions(text, text.chars().count(), &opts);
    assert!(c.items.iter().all(|i| i.kind != ItemKind::File));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `@wavetable ` の後ろには、定義したウェーブテーブルの名前を出す（`@wave` の名前は出さない）。
#[test]
fn wavetable_names_follow_the_command() {
    let src = "@wave a = 0\n@wavetable lead = a a\n@wavetable pad lofi = a a\nA @13 @wavetable |";
    assert_eq!(labels(src), ["lead", "pad"]);
    let src = "@wave a = 0\n@wavetable lead = a a\n@wavetable pad lofi = a a\nA @13 @wavetable p|";
    assert_eq!(labels(src), ["pad"]);
}

/// `opts` の音源の一覧（ミキサーを使う音源も含む）で候補を出す。
#[cfg(track_mixer)]
fn at_all(src: &str) -> Completions {
    let cursor = src.chars().position(|c| c == '|').expect("| がない");
    let text: String = src.chars().filter(|&c| c != '|').collect();
    let opts = CompileOptions::default().with_synths(pikopiko::synth::ALL);
    completions(&text, cursor, &opts)
}

#[cfg(track_mixer)]
fn all_labels(src: &str) -> Vec<String> {
    at_all(src).items.into_iter().map(|i| i.label).collect()
}

#[test]
fn percent_offers_the_synth_parameters() {
    let (text, c) = at("#synth ay\nA %en|");
    let labels: Vec<_> = c.items.iter().map(|i| i.label.as_str()).collect();
    assert!(labels.contains(&"%env"), "{labels:?}");
    assert!(labels.contains(&"%env_shape"), "{labels:?}");
    assert!(c.items.iter().all(|i| i.kind == ItemKind::Param));
    // `=` まで入れる
    let i = c.items.iter().position(|i| i.label == "%env").unwrap();
    assert_eq!(c.apply(&text, i).unwrap().0, "#synth ay\nA %env=");
    // 説明つき
    assert!(!c.items[i].detail.is_empty());
    // 音長の tick・ゲートの切り詰めでは出さない
    assert!(labels_of("A c%|").is_empty());
    assert!(labels_of("A q%1|").is_empty());
    assert!(labels_of("A c%12|").is_empty());
}

fn labels_of(src: &str) -> Vec<String> {
    labels(src)
}

#[cfg(track_mixer)]
#[test]
fn mixer_values_and_bus_names() {
    // チップの音源：`%pan` は音源のもの、`%mix.` の後はミキサーの値だけで、`mix.` を付けずに並べる
    let l = all_labels("#synth ay\nA %pa|");
    assert!(
        l.contains(&"%pan".to_string()) && !l.contains(&"%mix.pan".to_string()),
        "{l:?}"
    );
    let l = all_labels("#synth ay\nA %mix.pa|");
    assert_eq!(l, ["%mix.pan"]);
    let l = all_labels("#synth ay\nA %mix.fa|");
    assert_eq!(l, ["%mix.fader"]);
    assert!(
        all_labels("#synth ay\nA %mix.env|").is_empty(),
        "音源の値は出さない"
    );
    // `#bus`・`#out` の行ではミキサーの値だけ（`mix.` を付けない）
    let l = all_labels("#synth ay\n#bus glue %pa|");
    assert_eq!(l, ["%pan"]);
    let c = at_all("#synth ay\n#bus glue %pa|");
    assert!(
        c.items[0].detail_key.ends_with("-param-mix.pan"),
        "ミキサーのパンの説明"
    );
    // `%bus=` の後はバス・出口の名前（`#bus` の行では自分を除く）
    let src = "#synth ay\n#bus glue %comp=60\n#out drums\nA %bus=|";
    let c = at_all(src);
    assert_eq!(
        c.items.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(),
        ["glue", "drums"]
    );
    assert!(c.items.iter().all(|i| i.kind == ItemKind::Bus));
    assert_eq!(
        all_labels("#synth ay\n#bus glue %bus=|\n#out drums\nA c"),
        ["drums"]
    );
    assert_eq!(all_labels("#bus glue\n#out drums\nA %bus=d|"), ["drums"]);
    // `%out=` の後は出口だけ
    assert_eq!(
        all_labels("#synth ay\n#bus glue\n#out drums\nA %out=|"),
        ["drums"]
    );
}

#[cfg(feature = "va")]
#[test]
fn va_lists_mixer_values_after_mix() {
    let l = all_labels("#synth va\nA %mix.pa|");
    assert_eq!(l, ["%mix.pan"]);
    let l = all_labels("#synth va\nA %cutof|");
    assert!(l.contains(&"%cutoff".to_string()), "{l:?}");
}

#[test]
fn explicit_lists_bus_and_out_directives() {
    let c = explicit("#b|");
    assert!(c.items.iter().any(|i| i.label == "#bus"));
    let c = explicit("#o|");
    assert!(c.items.iter().any(|i| i.label == "#out"));
}

/// 曲の情報の指令と歌詞の指令も、行頭の候補に出る（文法の指令の一覧とそろえる）。
#[test]
fn explicit_lists_meta_and_lyrics_directives() {
    for (typed, want) in [
        ("#l|", "#lyrics"),
        ("#cop|", "#copyright"),
        ("#a|", "#artist"),
        ("#com|", "#comment"),
    ] {
        let c = explicit(typed);
        assert!(c.items.iter().any(|i| i.label == want), "{typed}: {want}");
    }
}

/// `@fm ` の後ろには、定義した FM 音色の名前を出す。
#[test]
fn fm_names_follow_the_command() {
    let src = "@fm bell = 0\n@fm bass = 0\nA @fm b|";
    assert_eq!(labels(src), ["bell", "bass"]);
    let (_, c) = at(src);
    assert_eq!(c.items[0].kind, ItemKind::Fm);
}

/// `#include` で読んだ定義と共有の定義（`prelude`）の名前も、本文の定義と同じように候補に出す。
/// 言語サービス（`Analysis::complete`）も、解析済みの結果から同じ候補を出す。
#[test]
fn names_from_included_files_and_the_prelude() {
    use pikopiko::compiler::include::{Source, Sources};
    use pikopiko::language::Analysis;
    let files = Sources::new([(
        "defs.mml",
        "@env soft = 9 6\n@vib wob = 0 50 20\n@duty pw = 0 1\n$lick = cde\n",
    )]);
    let prelude = [Source {
        name: "shared",
        text: "@env hard = 15 0\n",
    }];
    let opts = CompileOptions::default()
        .with_include(Some(&files))
        .with_prelude(&prelude);
    let comp = |src: &str| {
        let cursor = src.chars().position(|c| c == '|').expect("| がない");
        let text: String = src.chars().filter(|&c| c != '|').collect();
        let c = completions(&text, cursor, &opts);
        // 言語サービスの補完（解析済みの構文木を使う）も同じ候補
        let a = Analysis::new(&text, 0, &opts);
        let byte = text
            .char_indices()
            .nth(cursor)
            .map_or(text.len(), |(b, _)| b);
        assert_eq!(a.complete(byte, &opts, false).items, c.items, "{src}");
        c.items.into_iter().map(|i| i.label).collect::<Vec<_>>()
    };
    let head = "#include \"defs.mml\"\n";
    assert_eq!(comp(&format!("{head}A @env |")), ["hard", "soft"]);
    assert_eq!(comp(&format!("{head}A mp |")), ["wob"]);
    assert_eq!(comp(&format!("{head}A @duty p|")), ["pw"]);
    assert_eq!(comp(&format!("{head}A $l|")), ["$lick"]);
}

/// 基本のコマンド・指令・バスの補足は既定の言語（英語）の文で、訳のキーから日本語も引ける。
#[test]
fn details_are_translatable() {
    let c = explicit("A c |");
    let l = &c.items[0];
    assert_eq!(l.label, "l");
    assert_eq!(l.detail_key, "complete-command-l");
    assert_eq!(l.detail, "Default note length");
    assert_eq!(l.detail_in("ja", None), "音長の既定");
    assert_eq!(l.detail_in("en", None), l.detail);
    let head = explicit("|");
    let keyed: Vec<_> = c
        .items
        .iter()
        .chain(head.items.iter())
        .filter(|i| i.kind != ItemKind::Command || !i.label.starts_with('@'))
        .collect();
    assert_eq!(keyed.len(), 6 + 16, "基本のコマンドと指令");
    for i in keyed {
        let (ja, en) = (i.detail_in("ja", None), i.detail_in("en", None));
        assert!(!ja.is_empty() && !en.is_empty() && ja != en, "{}", i.label);
        assert_eq!(en, i.detail, "{}", i.label);
    }
    let c = at("#bus glue\n#out drums\nA %bus=|").1;
    let ja: Vec<String> = c.items.iter().map(|i| i.detail_in("ja", None)).collect();
    assert_eq!(ja, ["バス", "出口"]);
    assert_eq!(c.items[0].detail, "Bus");
    // 音色の補足は音源の表から引く
    let opts = CompileOptions::default();
    let spec = pikopiko::synth::find(opts.synths, "basic");
    let tone = at("A @0|").1.items.remove(0);
    assert_eq!(tone.detail_in("ja", spec), "矩形波（デューティ比 12.5%）");
    assert_eq!(tone.detail_in("en", spec), tone.detail);
}

/// 公開の一覧 `COMMANDS` は、補完で出す `@` のコマンドを全部含む（色付け・定義へ移動と同じ表から作る）。
#[test]
fn commands_list_every_at_command() {
    use pikopiko::composer::complete::COMMANDS;
    let track = labels("A @|");
    let head = labels("@|");
    for c in COMMANDS {
        let l = format!("@{c}");
        assert!(track.contains(&l) || head.contains(&l), "{c}");
    }
    for l in track
        .iter()
        .chain(&head)
        .filter(|l| !l[1..].starts_with(|c: char| c.is_ascii_digit()))
    {
        assert!(COMMANDS.contains(&&l[1..]), "{l}");
    }
    for c in [
        "fm", "mark", "bar", "swing", "grace", "layer2", "layer3", "shot", "layer",
    ] {
        assert!(COMMANDS.contains(&c), "{c}");
    }
}
