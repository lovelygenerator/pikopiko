//! `sfx` の組み込みの音色集（`#include "@sfx/<カテゴリ>"`）の約束：読み込める、名前が重ならない、
//! 説明が全言語にある、プリセットが音色集と同じ並び・同じ中身で、決めた一覧（音色集に移す前の 19 個と、あとから足した音色）と変わらない。
//!
//! 音の目安（`report::tone` の測る種類）は、楽器の種類を前提にしていて効果音のカテゴリにはないので、
//! 今は見ない（効果音の目安の値は別に決める）。
#![cfg(feature = "sfx")]

use pikopiko::synth::sfx::presets;
use pikopiko::synth::sfx::SFX;
use pikopiko::synth::tones as library;

/// 決めたプリセットの一覧（名前・種類・中身）。音色集に移す前の 19 個に、あとから足した音色を各カテゴリの最後に加えたもの。
/// 音色集の正本を直すときは、音が変わることを
/// わかったうえでここも直す（`sfx_determinism.rs` のハッシュも変わる）。
const BEFORE: &[(&str, &str, &str)] = &[
    ("coin", "pickup", "@0"),
    ("coin_double", "pickup", "@0 %arp=60 %arp_time=8 %decay=34"),
    ("item_get", "pickup", "@0 %wave=4 %freq=79 %arp=55 %arp_time=7 %punch=20 %decay=40 %vol=70"),
    ("heart", "pickup", "@0 %wave=4 %freq=72 %arp=60 %arp_time=5 %sustain=8 %decay=30"),
    ("laser", "shoot", "@1"),
    ("laser_heavy", "shoot", "@1 %wave=1 %freq=92 %slide=58 %min_freq=30 %sustain=20 %decay=30 %flange=25 %flange_sweep=70"),
    ("shot", "shoot", "@1 %freq=96 %slide=40 %duty=15 %sustain=4 %decay=10 %hpf=25"),
    ("laser_rapid", "shoot", "@1 %freq=100 %slide=30 %duty=25 %sustain=2 %decay=6 %hpf=30"),
    ("explosion", "explosion", "@2"),
    ("explosion_big", "explosion", "@2 %freq=40 %slide=85 %sustain=40 %decay=120 %punch=90 %lpf=85 %lpf_sweep=80 %flange=40 %flange_sweep=90 %vol=70"),
    ("explosion_small", "explosion", "@2 %freq=64 %slide=70 %sustain=8 %decay=30 %punch=50 %lpf=100 %lpf_sweep=100"),
    ("explosion_far", "explosion", "@2 %freq=36 %slide=90 %sustain=20 %decay=90 %lpf=60 %vol=50"),
    ("powerup", "powerup", "@3"),
    ("levelup", "powerup", "@3 %wave=1 %freq=55 %slide=135 %repeat=0 %sustain=40 %decay=50 %vib_depth=5"),
    ("powerup_fast", "powerup", "@3 %freq=60 %slide=150 %repeat=0 %sustain=14 %decay=22"),
    ("powerdown", "powerup", "@3 %wave=0 %freq=72 %slide=65 %repeat=0 %sustain=30 %decay=40"),
    ("hit", "hit", "@4"),
    ("hit_noise", "hit", "@4 %wave=3 %freq=70 %slide=60 %decay=18 %hpf=20"),
    ("hit_heavy", "hit", "@4 %wave=3 %freq=40 %slide=40 %decay=30 %sustain=20 %lpf=70"),
    ("hit_soft", "hit", "@4 %wave=0 %freq=55 %slide=70 %decay=12 %lpf=80"),
    ("jump", "jump", "@5"),
    ("jump_high", "jump", "@5 %freq=58 %slide=152 %sustain=18 %decay=26 %vib_depth=3 %vib_speed=20"),
    ("jump_low", "jump", "@5 %freq=30 %slide=120 %sustain=22 %decay=30"),
    ("jump_double", "jump", "@5 %freq=48 %slide=140 %arp=60 %arp_time=6 %sustain=14 %decay=24"),
    ("select", "ui", "@6"),
    ("confirm", "ui", "@6 %freq=84 %arp=55 %arp_time=4 %sustain=6 %decay=12"),
    ("cancel", "ui", "@6 %freq=76 %slide=55 %sustain=5 %decay=10"),
    ("cursor", "ui", "@6 %wave=4 %freq=91 %sustain=2 %decay=3 %vol=60"),
    ("error_buzz", "ui", "@6 %wave=0 %freq=40 %duty=30 %sustain=12 %decay=8"),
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
    let src = format!("#synth sfx\n#include \"@sfx/all\"{calls}\n");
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
    let (song, d) =
        pikopiko::synth::compile("#synth sfx\n#include \"@sfx/shoot\"\nA $laser_heavy o4 c4");
    assert!(song.is_some() && d.is_empty(), "{d:?}");
}
