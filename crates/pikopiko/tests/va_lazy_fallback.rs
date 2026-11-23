//! 知らせなくても、`set_tone` が表を作る（`Player` を通さずに音源を直接使う側のための保険）。
//! 表はプロセスで共有するので、このファイルのテストは 1 つだけにする。
#![cfg(feature = "va")]

use pikopiko::synth::va::{wavetables_built, VaSynth};
use pikopiko::synth::Synth;

#[test]
fn set_tone_builds_the_tables_when_nobody_announced() {
    let mut synth = VaSynth::new(&Default::default(), 48_000, 1);
    assert!(!wavetables_built());
    synth.set_tone(0, 1);
    assert!(!wavetables_built(), "ほかの音色が表を作った");
    synth.set_tone(0, 13);
    assert!(wavetables_built());
    synth.note_on(0, 60, 100);
    let mut peak = 0.0f32;
    for _ in 0..4_800 {
        let f = synth.next(1);
        peak = peak.max(f[0].abs()).max(f[1].abs());
    }
    assert!(peak > 0.01, "音が出ていない: {peak}");
}
