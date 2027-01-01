//! `sfx-hd` の組み込みの音色集（`#include "@sfx-hd/<カテゴリ>"`）の約束：読み込める、名前が重ならない、
//! 説明が全言語にある、プリセットが音色集と同じ並び・同じ中身で、決めた一覧（音色集に移す前の 19 個と、あとから足した音色）と変わらない。
//!
//! 音の目安（`report::tone` の測る種類）は、楽器の種類を前提にしていて効果音のカテゴリにはないので、
//! 今は見ない（効果音の目安の値は別に決める）。
//!
//! 並びは音色集のファイルの順（カテゴリごと）。移す前は `hd_zap`（hit）が最後にあったが、hit のファイルに入れた。
#![cfg(feature = "sfx-hd")]

use pikopiko::synth::sfx_hd::presets;
use pikopiko::synth::sfx_hd::SFX_HD as SFX;
use pikopiko::synth::tones as library;

/// 決めたプリセットの一覧（名前・種類・中身）。音色集に移す前の 19 個に、あとから足した音色を各カテゴリの最後に加えたもの。
/// 音色集の正本を直すときは、音が変わることを
/// わかったうえでここも直す（`sfx_hd_determinism.rs` のハッシュも変わる）。
const BEFORE: &[(&str, &str, &str)] = &[
    ("hd_laser", "shoot", "@0"),
    ("hd_laser_heavy", "shoot", "@0 %l1_pend=52 %l1_decay=350 %l4_src=1 %l4_level=70 %l4_pitch=64 %l4_pend=40 %l4_ptime=200 %l4_decay=300 %drive=45 %rev=30"),
    ("hd_blaster", "shoot", "@1"),
    ("hd_shotgun", "shoot", "@1 %l1_decay=300 %l1_cend=70 %l2_pitch=64 %l2_pend=30 %l2_decay=280 %drive=60 %rev=30 %rev_size=60"),
    ("hd_explosion", "explosion", "@2"),
    ("hd_explosion_big", "explosion", "@2 %length=160 %l2_pend=24 %drive=60 %rev=50 %rev_size=90"),
    ("hd_explosion_small", "explosion", "@2 %length=45 %l2_pitch=55 %l2_pend=36 %rev=25 %rev_size=40"),
    ("hd_impact", "hit", "@3"),
    ("hd_hit_metal", "hit", "@3 %l3_level=70 %l3_decay=600 %l3_cut=90 %l3_cend=90 %l1_level=60 %rev=30"),
    ("hd_zap", "hit", "@9"),
    ("hd_pickup", "pickup", "@4"),
    ("hd_coin", "pickup", "@4 %l1_pitch=91 %l1_pend=91 %l1_decay=120 %l2_pitch=96 %l2_pend=96 %l2_delay=60 %l2_decay=350 %l3_src=0"),
    ("hd_ding", "pickup", "@4 %l1_pitch=98 %l1_pend=98 %l1_decay=200 %l2_pitch=105 %l2_pend=105 %l2_delay=90 %l2_decay=500 %l3_src=0"),
    ("hd_click", "ui", "@5"),
    ("hd_confirm", "ui", "@6"),
    ("hd_cancel", "ui", "@6 %l1_pitch=86 %l1_pend=86 %l2_pitch=79 %l2_pend=79 %l3_pitch=91 %l3_pend=91"),
    ("hd_error", "ui", "@6 %l1_src=4 %l1_pitch=55 %l1_pend=55 %l1_decay=120 %l1_level=50 %l2_src=4 %l2_pitch=55 %l2_pend=55 %l2_delay=150 %l2_decay=150 %l2_level=50 %l3_src=0 %rev=10"),
    ("hd_whoosh", "move", "@7"),
    ("hd_dash", "move", "@7 %length=45 %l1_cut=80 %l1_cend=118"),
    ("hd_swipe", "move", "@7 %length=25 %l1_cut=100 %l1_cend=40"),
    ("hd_charge", "powerup", "@8"),
    ("hd_boost", "powerup", "@8 %length=40"),
    ("hd_levelup", "powerup", "@4 %l1_pitch=84 %l1_pend=84 %l1_decay=150 %l2_pitch=88 %l2_pend=88 %l2_delay=90 %l2_decay=150 %l3_src=2 %l3_level=80 %l3_pitch=91 %l3_pend=91 %l3_delay=180 %l3_decay=500 %rev=30"),
];

#[test]
fn presets_are_the_library_tones_and_match_the_old_list() {
    let got: Vec<(&str, &str, &str)> = presets::PRESETS
        .iter()
        .map(|p| (p.name, p.kind, p.body))
        .collect();
    assert_eq!(got, BEFORE);
    // 音色集の音色と同じ並び・同じ中身
    let lib: Vec<(&str, &str, &str)> = library::tones(&SFX)
        .iter()
        .map(|t| (t.name, t.kind, t.body))
        .collect();
    assert_eq!(lib, BEFORE);
}

#[test]
fn library_files_compile_and_have_descriptions() {
    let tones = library::tones(&SFX);
    let mut names: Vec<&str> = tones.iter().map(|t| t.name).collect();
    names.sort();
    let n = names.len();
    names.dedup();
    assert_eq!(names.len(), n, "名前が重なっている");
    // まとめて読むファイルで全部読め、警告も出ない（効果音は 1 音符で 1 回鳴らす）
    let calls: String = tones
        .iter()
        .map(|t| format!("\nA ${} c4", t.name))
        .collect();
    let src = format!("#synth sfx-hd\n#include \"@sfx-hd/all\"{calls}\n");
    let (song, d) = pikopiko::synth::compile(&src);
    assert!(song.is_some(), "{d:?}");
    for t in &tones {
        for lang in ["ja", "en"] {
            assert!(
                !SFX.library_description(t.name, lang).is_empty(),
                "{t:?} {lang}"
            );
        }
    }
    // 種類ごとのファイルを 1 つだけ読んでも使える
    let (song, d) = pikopiko::synth::compile(
        "#synth sfx-hd\n#include \"@sfx-hd/shoot\"\nA $hd_laser_heavy o4 c4",
    );
    assert!(song.is_some() && d.is_empty(), "{d:?}");
}
