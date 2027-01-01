//! `scc` 音源：ディレクティブと上限、波形・共有のパラメータ、`Player` とバイナリの `Sequencer` の一致、決定性、確保しないこと。
#![cfg(feature = "scc")]

#[path = "support/sound_hash.rs"]
mod sound_hash;
use sound_hash::hash;
#[path = "support/chip.rs"]
mod chip;
use chip::{codes, compile, render};
use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::player;
use pikopiko::synth::scc::{scc_config, SccSynth};
use pikopiko::Synth;
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn synth_directive_options_and_limits() {
    let s = compile("#synth scc\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "scc");
    assert_eq!(s.primary_synth().get_u32("clock"), Some(3_579_545));
    let s = compile("#synth k051649 clock=3546893\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "scc");
    assert_eq!(scc_config(s.primary_synth()).clock_hz, 3_546_893);
    assert_eq!(codes("#synth scc clock=1\nA c"), ["E0502"]);
    assert!(codes("#synth scc\nA c\nB c\nC c\nD c\nE c\nF c").contains(&"E0503"));
    assert_eq!(codes("#synth scc\nA @8 c"), ["E0505"]);
    assert_eq!(
        codes("#synth scc\nA @7 %share=1 %pan=4 c"),
        Vec::<&str>::new()
    );
    assert_eq!(codes("#synth scc\nA %share=2 c"), ["E0301"]);
}

#[test]
fn period_quantises_the_pitch_and_share_links_waves() {
    let mut s = SccSynth::new(Default::default(), 48_000, 5);
    s.note_on(0, 69, 15);
    assert_eq!(s.period(0), Some(s.period_for(440.0)));
    // 内蔵の波形は音色ごとに違い、`%share=1` では 5 チャンネル目が 4 チャンネル目の波形を使う
    s.set_tone(3, 1);
    s.set_tone(4, 2);
    assert_ne!(s.wave(3), s.wave(4));
    s.set_param(0, 0, 1);
    assert_eq!(s.wave(3), s.wave(4));
}

const SONG: &str = "#synth scc
A t150 o4 l8 @0 [c e g >c<]4
B t150 o3 l4 @1 %pan=0 [c g]4
C t150 o5 l16 @2 [c e g e]8
D t150 o4 l8 @4 [e g >c e<]4
E t150 o3 l8 @6 %share=1 [c r c c]4
";

#[test]
fn same_samples_on_every_machine() {
    let song = Arc::new(compile(SONG).unwrap());
    let pcm = render(&song, 48_000);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "音が出る");
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
}

// チャンネルごとに直流成分を除くようにして更新した（2026-11-18）
const EXPECTED: u64 = 13793857609548454297;

#[test]
fn sequencer_reproduces_the_player() {
    let song = compile(SONG).unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = SccSynth::new(scc_config(song.primary_synth()), rate, song.tracks.len());
    let mut seq = Sequencer::<5>::new(&bin, rate).unwrap();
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
