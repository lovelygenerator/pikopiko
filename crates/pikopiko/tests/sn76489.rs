//! `sn76489` 音源：レジスタの量子化、ノイズ、`Player` とバイナリの `Sequencer` の一致、決定性、確保しないこと。
#![cfg(feature = "sn76489")]

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::sn76489::{sn76489_config, Sn76489Synth};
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
    let s = compile("#synth sn76489\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "sn76489");
    assert_eq!(s.primary_synth().get_u32("clock"), Some(3_579_545));
    let s = compile("#synth psg clock=4000000\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "sn76489");
    assert_eq!(sn76489_config(s.primary_synth()).clock_hz, 4_000_000);
    assert_eq!(codes("#synth sn76489 clock=1\nA c"), ["E0502"]);
    assert!(codes("#synth sn76489\nA c\nB c\nC c\nD c\nE c").contains(&"E0503"));
    assert_eq!(codes("#synth sn76489\nA @1 c"), ["E0505"]);
    assert_eq!(
        codes("#synth sn76489\nA %noise_rate=3 %pan=4 c"),
        Vec::<&str>::new()
    );
    assert_eq!(codes("#synth sn76489\nA %noise_rate=4 c"), ["E0301"]);
}

#[test]
fn low_notes_outside_the_ten_bit_divider_are_reported() {
    // 10 ビットの分周では 110Hz（a2）付近より低い音は出ない
    assert!(!codes("#synth sn76489\nA o1 c").is_empty());
    assert!(codes("#synth sn76489\nA o4 c").is_empty());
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

const SONG: &str = "#synth sn76489
A t150 o4 l8 [c e g >c<]4
B t150 o3 l4 %pan=0 [c g]4
C t150 o5 l16 [c e g e]8
D t150 %noise_mode=0 %noise_rate=3 l8 [c r c c]4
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

const EXPECTED: u64 = 18147817271582956171;

#[test]
fn sequencer_reproduces_the_player() {
    let song = compile(SONG).unwrap();
    let bin = encode(&song).unwrap();
    let rate = 22_050;
    let mut p = player(Arc::new(song.clone()), rate);
    let mut synth = Sn76489Synth::new(
        sn76489_config(song.primary_synth()),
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
fn divider_quantises_the_pitch() {
    let mut s = Sn76489Synth::new(Default::default(), 48_000, 4);
    s.note_on(0, 69, 15);
    assert_eq!(s.tone_divider(0), Some(254));
    // set_pitch は分周値を今すぐ変える
    s.set_pitch(0, 1200 * 256);
    assert_eq!(s.tone_divider(0), Some(127));
    s.set_pitch(0, 0);
    assert_eq!(s.tone_divider(0), Some(254));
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
