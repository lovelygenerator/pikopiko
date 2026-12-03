//! `Synth::param`：パラメータの今の値を読む。効果音の割り込みが、効果音の書き換える前の値に戻すのに使う。
#![cfg(feature = "sfx-hd")]

use pikopiko::synth::sfx_hd::{master, SfxHdSynth, COUNT, SFX_HD};
use pikopiko::Synth;

#[test]
fn reads_what_was_written() {
    let mut synth = SfxHdSynth::new(22_050, 2);
    let i = master::VOL;
    let def = SFX_HD.params[i].default;
    assert_eq!(synth.param(0, i as u8), Some(def));
    synth.set_param(0, i as u8, def / 2);
    assert_eq!(synth.param(0, i as u8), Some(def / 2));
    assert_eq!(synth.param(1, i as u8), Some(def));
    synth.set_param(0, i as u8, u32::MAX);
    assert_eq!(synth.param(0, i as u8), Some(SFX_HD.params[i].max));
    assert!(SFX_HD.params.len() > COUNT);
    assert_eq!(synth.param(0, SFX_HD.params.len() as u8), None);
    assert_eq!(synth.param(5, i as u8), None);
}
