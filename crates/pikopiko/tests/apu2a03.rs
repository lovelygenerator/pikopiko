//! `2a03` 音源：ディレクティブと上限、ノイズ・スイープのパラメータ、`Player` とバイナリの `Sequencer` の一致、決定性、確保しないこと。
#![cfg(feature = "apu2a03")]

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::apu2a03::{apu2a03_config, Apu2a03Synth};
use pikopiko::synth::{compile as compile_all, player};
use pikopiko::{Song, Synth};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

fn codes(src: &str) -> Vec<&'static str> {
    compile_all(src).1.iter().map(|d| d.code).collect()
}

fn compile(src: &str) -> Result<Song, Vec<&'static str>> {
    match compile_all(src) {
        (Some(song), _) => Ok(song),
        (None, d) => Err(d.iter().map(|d| d.code).collect()),
    }
}

#[test]
fn synth_directive_options_and_limits() {
    let s = compile("#synth 2a03\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "2a03");
    assert_eq!(s.primary_synth().get_u32("clock"), Some(1_789_773));
    let s = compile("#synth nes clock=1662607\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "2a03");
    assert_eq!(apu2a03_config(s.primary_synth()).clock_hz, 1_662_607);
    assert_eq!(codes("#synth 2a03 clock=1\nA c"), ["E0502"]);
    assert!(codes("#synth 2a03\nA c\nB c\nC c\nD c\nE c").contains(&"E0503"));
    assert_eq!(codes("#synth 2a03\nA @4 c"), ["E0505"]);
    assert_eq!(
        codes("#synth 2a03\nA @3 %sweep_shift=2 %pan=4 c\nD %noise_mode=1 %noise_period=15 c"),
        Vec::<&str>::new()
    );
    assert_eq!(codes("#synth 2a03\nA %noise_period=16 c"), ["E0301"]);
}

#[test]
fn timer_quantises_the_pitch() {
    let mut s = Apu2a03Synth::new(Default::default(), 48_000, 4);
    s.note_on(0, 69, 15);
    assert_eq!(s.timer(0), Some(s.pulse_timer_for(440.0)));
    // set_pitch はタイマーを今すぐ変える。戻せば元に戻る
    let a4 = s.timer(0).unwrap();
    s.set_pitch(0, 1200 * 256);
    assert!(s.timer(0).unwrap() < a4);
    s.set_pitch(0, 0);
    assert_eq!(s.timer(0), Some(a4));
}

/// 2 秒分を鳴らし、サンプルのビット列を FNV-1a でまとめる。
fn hash(pcm: &[[f32; 2]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for f in pcm {
        for s in f {
            for b in s.to_bits().to_le_bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }
    h
}

const SONG: &str = "#synth 2a03
A t150 o4 l8 @1 [c e g >c<]4
B t150 o4 l8 %sweep_shift=3 %sweep_period=1 %sweep_neg=1 %pan=4 [e g >c e<]4
C t150 o3 l4 [c g]4
D t150 %noise_mode=1 %noise_period=9 l8 [c r c c]4
";

fn render(song: &Arc<Song>, rate: u32) -> Vec<[f32; 2]> {
    let mut p = player(song.clone(), rate);
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 512];
    while !p.is_finished() && out.len() < rate as usize * 20 {
        p.render(&mut buf);
        out.extend_from_slice(&buf);
    }
    out
}

#[test]
fn same_samples_on_every_machine() {
    let song = Arc::new(compile(SONG).unwrap());
    let pcm = render(&song, 48_000);
    assert!(pcm.iter().any(|f| f[0].abs() > 0.05), "音が出る");
    assert_eq!(hash(&pcm), EXPECTED, "len {}", pcm.len());
}

// 三角波を止めたとき止まった段の高さを保つようにして更新した（2026-11-18）
const EXPECTED: u64 = 9923854393765926159;

#[test]
fn sequencer_reproduces_the_player() {
    let song = compile(SONG).unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Apu2a03Synth::new(
        apu2a03_config(song.primary_synth()),
        rate,
        song.tracks.len(),
    );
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
