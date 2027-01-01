//! `dmg` 音源：ディレクティブと上限、ノイズ・スイープのパラメータ、`Player` とバイナリの `Sequencer` の一致、決定性、確保しないこと。
#![cfg(feature = "dmg")]

#[path = "support/sound_hash.rs"]
mod sound_hash;
use sound_hash::hash;
#[path = "support/chip.rs"]
mod chip;
use chip::{codes, compile, render};
use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::dmg::{dmg_config, DmgSynth};
use pikopiko::synth::player;
use pikopiko::Synth;
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn synth_directive_options_and_limits() {
    let s = compile("#synth dmg\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "dmg");
    assert_eq!(s.primary_synth().get_u32("clock"), Some(4_194_304));
    let s = compile("#synth gameboy clock=4194304\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "dmg");
    assert_eq!(dmg_config(s.primary_synth()).clock_hz, 4_194_304);
    assert_eq!(codes("#synth dmg clock=1\nA c"), ["E0502"]);
    assert!(codes("#synth dmg\nA c\nB c\nC c\nD c\nE c").contains(&"E0503"));
    assert_eq!(codes("#synth dmg\nA @8 c"), ["E0505"]);
    assert_eq!(
        codes("#synth dmg\nA @3 %sweep_shift=2 %pan=4 c\nC @7 c\nD %noise_width=1 c"),
        Vec::<&str>::new()
    );
    assert_eq!(codes("#synth dmg\nA %noise_shift=16 c"), ["E0301"]);
}

#[test]
fn x_register_quantises_the_pitch() {
    let mut s = DmgSynth::new(Default::default(), 48_000, 4);
    s.note_on(0, 69, 15);
    assert_eq!(s.x(0), Some(s.x_for(0, 440.0)));
    // 波形チャンネルは同じ高さでパルスの半分の周波数のレジスタ値になる（X の差が 2 倍の n に対応）
    s.note_on(2, 69, 15);
    assert_ne!(s.x(0), s.x(2));
    let a4 = s.x(0).unwrap();
    s.set_pitch(0, 1200 * 256);
    assert!(s.x(0).unwrap() > a4);
    s.set_pitch(0, 0);
    assert_eq!(s.x(0), Some(a4));
}

const SONG: &str = "#synth dmg
A t150 o4 l8 @1 %sweep_shift=2 %sweep_period=2 [c e g >c<]4
B t150 o4 l8 @2 %pan=4 [e g >c e<]4
C t150 o3 l4 @1 [c g]4
D t150 %noise_shift=3 %noise_div=2 %noise_width=1 l8 [c r c c]4
";

#[test]
fn same_samples_on_every_machine() {
    let song = Arc::new(compile(SONG).unwrap());
    let pcm = render(&song, 48_000);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "音が出る");
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
}

// `%sweep_period` を実機の間隔のレジスタと同じ意味（n 回ごと、0 はしない）にして更新した（2026-11-18）
const EXPECTED: u64 = 5760761150072547226;

#[test]
fn sequencer_reproduces_the_player() {
    let song = compile(SONG).unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = DmgSynth::new(dmg_config(song.primary_synth()), rate, song.tracks.len());
    let mut seq = Sequencer::<4>::new(&bin, rate).unwrap();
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
