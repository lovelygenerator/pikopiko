//! `fm4` 音源：`#synth` のオプションと上限、音程の量子化、決定性、`Player` とバイナリの `Sequencer` の一致、
//! 確保しないこと、PSG との組み合わせ。
#![cfg(feature = "fm4")]

#[path = "support/sound_hash.rs"]
mod sound_hash;
use sound_hash::hash;
#[path = "support/chip.rs"]
mod chip;
use chip::{codes, compile, render};
use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::fm4::{fm4_config, Fm4Synth};
use pikopiko::synth::player;
use pikopiko::Synth;
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn synth_directive_options_and_limits() {
    let s = compile("#synth fm4\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "fm4");
    assert_eq!(s.primary_synth().get_u32("clock"), Some(8_000_000));
    let s = compile("#synth fm4 clock=7670453\nA c").unwrap();
    assert_eq!(fm4_config(s.primary_synth()).clock_hz, 7_670_453);
    assert_eq!(codes("#synth fm4 clock=1\nA c"), ["E0502"]);
    // 6 トラックまで
    assert!(codes("#synth fm4\nA c\nF c").is_empty());
    assert!(codes("#synth fm4\nA c\nG c").contains(&"E0503"));
    // 内蔵の音色は @0〜@7
    assert!(codes("#synth fm4\nA @7 c").is_empty());
    assert_eq!(codes("#synth fm4\nA @8 c"), ["E0505"]);
    assert!(codes("#synth fm4\nA %pan=4 c").is_empty());
}

#[test]
fn pitch_is_quantized_by_the_f_number() {
    let s = Fm4Synth::new(Default::default(), 48_000, 1);
    // ラ（440Hz）は F ナンバー 1024〜2047 のどこかに入り、オクターブでブロックだけが変わる
    let (f4, b4) = s.fnum_block(440.0);
    let (f5, b5) = s.fnum_block(880.0);
    assert_eq!(b5, b4 + 1);
    assert!(f4.abs_diff(f5) <= 1);
    // クロックを変えると F ナンバーも変わる（同じ高さを違う刻みで表す）
    let slow = Fm4Synth::new(
        pikopiko::synth::fm4::Fm4Config::new().with_clock_hz(4_000_000),
        48_000,
        1,
    );
    assert_ne!(slow.fnum_block(440.0), (f4, b4));
}

/// 内蔵の音色を全部使う曲（6 トラック、和音の代わりに分散させる）。
const SONG: &str = "#synth fm4
A t150 o5 l8 @1 [c e g >c<]4
B t150 o2 l8 @2 %pan=6 [c c g c]4
C t150 o4 l2 @3 [e g]2
D t150 o6 l4 @4 %pan=12 [c r g r]2
E t150 o4 l1 @5 c @6 e
F t150 o5 l16 @7 v12 [c d e g]8
";

#[test]
fn same_samples_on_every_machine() {
    let song = Arc::new(compile(SONG).unwrap());
    let pcm = render(&song, 48_000);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "音が出る");
    assert!(pcm.iter().all(|f| f[0].abs() <= 1.0 && f[1].abs() <= 1.0));
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
}

// 最初の版（2026-12-06）。音を意図して変えたら値を更新する
const EXPECTED: u64 = 18306480138266056502;

#[test]
fn sequencer_reproduces_the_player() {
    let song = compile(SONG).unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Fm4Synth::new(fm4_config(song.primary_synth()), rate, song.tracks.len());
    let mut seq = Sequencer::<6>::new(&bin, rate).unwrap();
    for i in 0..rate as usize * 3 {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        let got = synth.next(u32::MAX);
        assert_eq!(got, want[0], "フレーム {i}");
    }
}

#[test]
fn render_does_not_allocate() {
    let song = Arc::new(compile(SONG).unwrap());
    let mut p = player(song, 48_000);
    let mut buf = [[0.0f32; 2]; 512];
    p.render(&mut buf);
    let n = allocations(|| {
        for _ in 0..50 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0);
}

/// FM と PSG の組み合わせ（16 ビット機の構成）も鳴る。
#[cfg(feature = "sn76489")]
#[test]
fn combines_with_a_psg() {
    let song = compile(
        "#synth fm4 A-F\n#synth sn76489 G-J\nA t150 o3 l8 @2 [c c g c]2\nB @1 o5 l4 [e g]2\nG o5 l8 v10 [c e g e]2\nJ l8 v8 [c r]4",
    )
    .unwrap();
    assert!(song.is_multi_synth());
    let pcm = render(&Arc::new(song.clone()), 48_000);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.05));
    // バイナリにもできる（音源の割り当て表）
    let bin = encode(&song).unwrap();
    let seq = Sequencer::<10>::new(&bin, 48_000).unwrap();
    assert_eq!(seq.synth_name(0), Some("fm4"));
    assert_eq!(seq.synth_name(1), Some("sn76489"));
}

/// `@fm` の音色（アルゴリズム 4・フィードバック 5、2 組の 2 オペレーター）。
const BELL: &str = "@fm bell = 4 5 / 31 10 0 7 4 30 0 2 3 0 / 31 12 2 6 5 0 0 1 3 0 / 31 10 0 7 4 30 0 7 3 0 / 31 14 3 6 6 0 0 1 3 0";

#[test]
fn fm_definitions_and_diagnostics() {
    let s = compile(&format!("#synth fm4\n{BELL}\nA @fm bell c")).unwrap();
    assert_eq!(s.fm_patches.len(), 1);
    assert_eq!(&s.fm_patches[0][..4], &[4, 5, 31, 10]);
    // 使わない定義は W0105、数の足りない・数でない・範囲の外は E0223・E0301
    assert_eq!(codes(&format!("#synth fm4\n{BELL}\nA c")), ["W0105"]);
    // 壊れた定義も名前は残る（`@wave` と同じ。使わなければ W0105 も出る）
    assert_eq!(codes("#synth fm4\n@fm x = 1 2 3\nA c"), ["E0223", "W0105"]);
    let mut c = codes(&format!(
        "#synth fm4\n{}\nA c",
        BELL.replace("4 5 /", "4 x /")
    ));
    c.sort();
    assert_eq!(c, ["E0223", "W0105"]);
    assert_eq!(
        codes(&format!(
            "#synth fm4\n{}\nA @fm bell c",
            BELL.replace("4 5 /", "8 5 /")
        )),
        ["E0301"]
    );
    // 定義のない名前
    assert!(!codes("#synth fm4\nA @fm none c").is_empty());
    // FM の音色を持たない音源では W0116
    assert!(codes(&format!("#synth ay\n{BELL}\nA @fm bell c")).contains(&"W0116"));
}

#[test]
fn fm_patch_changes_the_sound_and_matches_the_builtin_bytes() {
    let plain = Arc::new(compile("#synth fm4\nA t200 o5 @1 c4").unwrap());
    let fm = Arc::new(compile(&format!("#synth fm4\n{BELL}\nA t200 o5 @1 @fm bell c4")).unwrap());
    assert_ne!(render(&plain, 22_050), render(&fm, 22_050));
    // 内蔵の @4（ベル）と同じ値を書けば、内蔵の音色と同じ音になる
    let bytes = pikopiko_runtime::synth::fm4::patch::BUILTIN[4].to_bytes();
    let mut text = format!("@fm b4 = {} {} ", bytes[0], bytes[1]);
    for op in bytes[2..].chunks(10) {
        text.push_str("/ ");
        for v in op {
            text.push_str(&format!("{v} "));
        }
    }
    let by_def = Arc::new(compile(&format!("#synth fm4\n{text}\nA t200 o5 @fm b4 c4")).unwrap());
    let by_tone = Arc::new(compile("#synth fm4\nA t200 o5 @4 c4").unwrap());
    assert_eq!(render(&by_def, 22_050), render(&by_tone, 22_050));
}

#[test]
fn binary_carries_the_fm_patch_table() {
    let song = compile(&format!(
        "#synth fm4\n{BELL}\nA t160 o5 l8 @1 c e @fm bell g >c< @2 c\nB o3 @fm bell l4 c g"
    ))
    .unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut seq = Sequencer::<6>::new(&bin, rate).unwrap();
    assert_eq!(seq.header().fm_patches, 1);
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Fm4Synth::new(fm4_config(song.primary_synth()), rate, song.tracks.len());
    let mut i = 0;
    while !p.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(synth.next(u32::MAX), want[0], "フレーム {i}");
        i += 1;
    }
    assert!(i > rate as usize, "曲の終わりまで比べた");
    // @fm を使わない曲は表を持たない
    let plain = encode(&compile("#synth fm4\nA c").unwrap()).unwrap();
    assert_eq!(
        Sequencer::<6>::new(&plain, rate)
            .unwrap()
            .header()
            .fm_patches,
        0
    );
}

/// 効果音が `@fm` の音色で割り込んでも、終われば BGM の `@fm` の音色に戻る。
/// `Player` の割り込みとランタイムの `Interrupt` がサンプル単位で同じになる。
#[test]
fn interrupt_restores_the_fm_patch() {
    use pikopiko::SfxChannels;
    use pikopiko_runtime::interrupt::Interrupt;

    let rate = 22_050;
    // 音の間に鳴り終わる長さの休符を置く（続けて弾いた音は位相を続きから鳴らすので、効果音の後に
    // 同じ音へ戻ったかを比べるには、一度鳴り終わってから弾き直す）
    let bgm = compile(&format!(
        "#synth fm4\n{BELL}\nA t150 o5 @fm bell [c8 r1 r1 e8 r1 r1]2"
    ))
    .unwrap();
    let lead = "@fm lead = 0 7 / 31 5 0 7 1 20 0 1 0 0 / 31 5 0 7 1 30 0 3 0 0 / 31 5 0 7 1 25 0 1 0 0 / 31 5 0 7 1 0 0 1 0 0";
    let fx = compile(&format!("#synth fm4\n{lead}\nA t240 o6 l16 @fm lead c d e")).unwrap();

    let mut p = player(Arc::new(bgm.clone()), rate);
    let id = p.register_sfx(&fx).unwrap();
    let mut want = vec![[0.0f32; 2]; 3000];
    p.render(&mut want);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let mut rest = vec![[0.0f32; 2]; rate as usize * 6];
    for c in rest.chunks_mut(300) {
        p.render(c);
    }
    want.extend(rest);

    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut synth = Fm4Synth::new(fm4_config(bgm.primary_synth()), rate, bgm.tracks.len());
    let mut seq = Sequencer::<6>::new(&bgm_bin, rate).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, rate).unwrap();
    let mut ints = Interrupt::<6, 8>::new();
    for (i, prm) in pikopiko::synth::fm4::FM4.params.iter().enumerate() {
        ints.set_param_info(
            i as u8,
            prm.default,
            prm.scope == pikopiko::synth::Scope::Synth,
        );
    }
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 3000];
    ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut got);
    ints.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    let mut rest = vec![[0.0f32; 2]; rate as usize * 6];
    for c in rest.chunks_mut(256) {
        ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], c);
    }
    got.extend(rest);
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");

    // 戻した後は効果音の音色のままではない（効果音なしの BGM と同じ音に戻る）
    let mut alone = player(Arc::new(bgm), rate);
    let mut base = vec![[0.0f32; 2]; want.len()];
    for c in base.chunks_mut(300) {
        alone.render(c);
    }
    assert_ne!(&want[3000..5000], &base[3000..5000], "効果音が鳴った");
    // 効果音（約 0.2 秒）が終わり、BGM の次の音（3.4 秒）を鳴り終わった状態から弾いた後
    let tail = rate as usize * 7 / 2;
    assert_eq!(&want[3000 + tail..], &base[3000 + tail..]);
}

/// LFO と出力の分解能：`%` で書けて、`Player` とバイナリの `Sequencer` が同じ音になる。
#[test]
fn lfo_and_bits_through_the_binary() {
    assert_eq!(codes("#synth fm4\nA %bits=8 c"), ["E0301"]);
    assert_eq!(codes("#synth fm4\nA %lfo=9 c"), ["E0301"]);
    let src = "#synth fm4\nA t140 %lfo=5 %pms=5 o5 l4 @6 c e %bits=9 g\nB %ams=3 @5 o4 l2 c e";
    let song = compile(src).unwrap();
    let plain = compile("#synth fm4\nA t140 o5 l4 @6 c e g\nB @5 o4 l2 c e").unwrap();
    let rate = 22_050;
    assert_ne!(
        render(&Arc::new(song.clone()), rate),
        render(&Arc::new(plain), rate)
    );
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<6>::new(&bin, rate).unwrap();
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Fm4Synth::new(fm4_config(song.primary_synth()), rate, song.tracks.len());
    let mut i = 0;
    while !p.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(synth.next(u32::MAX), want[0], "フレーム {i}");
        i += 1;
    }
}

/// SSG-EG（`%ssg1`〜）とオペレーターごとの音程のずれ（`%sd1`〜）：範囲の検査、音が変わること、
/// 効かせない値は書かないのと同じ音、イベント列バイナリでも `Player` と同じ音。
#[test]
fn ssg_eg_and_operator_detune_through_the_binary() {
    assert_eq!(codes("#synth fm4\nA %ssg1=16 c"), ["E0301"]);
    assert_eq!(codes("#synth fm4\nA %sd4=4801 c"), ["E0301"]);
    let rate = 22_050;
    let plain = compile("#synth fm4\nA t140 o5 l4 @4 c e g\nB @1 o4 l2 c e").unwrap();
    let off =
        compile("#synth fm4\nA t140 %ssg4=7 %sd1=2400 o5 l4 @4 c e g\nB @1 o4 l2 c e").unwrap();
    assert_eq!(
        render(&Arc::new(off), rate),
        render(&Arc::new(plain.clone()), rate)
    );
    let src =
        "#synth fm4\nA t140 %ssg4=10 %ssg2=10 o5 l4 @4 c e g\nB %sd2=2407 %sd1=3100 @1 o4 l2 c e";
    let song = compile(src).unwrap();
    assert_ne!(
        render(&Arc::new(song.clone()), rate),
        render(&Arc::new(plain), rate)
    );
    let bin = encode(&song).unwrap();
    let mut seq = Sequencer::<6>::new(&bin, rate).unwrap();
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Fm4Synth::new(fm4_config(song.primary_synth()), rate, song.tracks.len());
    let mut i = 0;
    while !p.is_finished() {
        let mut want = [[0.0f32; 2]; 1];
        p.render(&mut want);
        seq.step(&mut synth);
        assert_eq!(synth.next(u32::MAX), want[0], "フレーム {i}");
        i += 1;
    }
}

/// 内蔵の音色 `@1`〜`@7` は、音色集の同じ名前の音色と同じ音。
#[test]
fn builtin_tones_match_the_library() {
    for (tone, name) in [
        (1, "epiano"),
        (2, "bass"),
        (3, "brass"),
        (4, "bell"),
        (5, "organ"),
        (6, "strings"),
        (7, "lead"),
    ] {
        let a = Arc::new(compile(&format!("#synth fm4\nA t150 o4 l8 @{tone} c e g4")).unwrap());
        let b = Arc::new(
            compile(&format!(
                "#synth fm4\n#include \"@fm4/all\"\nA t150 o4 l8 $fm4_{name} c e g4"
            ))
            .unwrap(),
        );
        assert_eq!(render(&a, 22_050), render(&b, 22_050), "@{tone} {name}");
    }
}

/// 取扱説明書の「FM4」の節は、音色集のファイルと音色を全部載せ、例は誤りも警告もなく通る。
#[test]
fn user_guide_lists_the_fm4_library() {
    use pikopiko::synth::tones as library;
    for (guide, next) in [
        (
            include_str!("../../../docs/guide/05-synths.md"),
            "## SN76489",
        ),
        (
            include_str!("../../../docs/en/guide/05-synths.md"),
            "## SN76489",
        ),
    ] {
        let ch = &guide[guide.find("## FM4").unwrap()..guide.find(next).unwrap()];
        for f in pikopiko::synth::fm4::FM4.tone_files {
            assert!(ch.contains(&format!("`@fm4/{}`", f.name)), "{}", f.name);
        }
        for t in library::tones(&pikopiko::synth::fm4::FM4) {
            assert!(ch.contains(&format!("`{}`", t.name)), "{}", t.name);
        }
        let start = ch.find("```text\n#synth fm4\n#include").unwrap() + 8;
        let src = &ch[start..start + ch[start..].find("```").unwrap()];
        let (song, d) = pikopiko::synth::compile(src);
        assert!(song.is_some() && d.is_empty(), "{d:?}");
    }
}
