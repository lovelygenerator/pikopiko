//! `2a03` の効果音の割り込み：パルスごとに持つパラメータ（スイープ）を、効果音の後に
//! 借りたチャンネルへ BGM の値で戻し、ほかのチャンネルには触らないことを確かめる。
#![cfg(feature = "apu2a03")]

use pikopiko::export::binary::encode;
use pikopiko::synth::apu2a03::Apu2a03Synth;
use pikopiko::synth::{self, compile as compile_all};
use pikopiko::{SfxChannels, Song, Synth};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::Interrupt;
use pikopiko_runtime::synth::apu2a03::param;

const SR: u32 = 22_050;

fn compile(src: &str) -> Song {
    let (song, d) = compile_all(src);
    song.unwrap_or_else(|| panic!("{d:?}"))
}

#[test]
fn sweep_is_restored_per_pulse_after_an_sfx() {
    // パルス 1 はスイープあり、パルス 2 はなし（パルス 2 が後に書くので、音源全体の 1 つの値として
    // 扱うと「最後に書いた 0」が残る）
    let bgm = compile(
        "#synth 2a03\nA t120 %sweep_shift=2 %sweep_neg=1 o4 l4 c c c c c c c c\nB t120 %sweep_shift=0 o4 l4 e e e e e e e e",
    );
    let fx = compile("#synth 2a03\nA t240 %sweep_shift=5 o5 l16 c c");
    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut synth = Apu2a03Synth::new(Default::default(), SR, 4);
    let mut seq = Sequencer::<4>::new(&bgm_bin, SR).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<4, 8>::new();
    let spec = synth::find(synth::ALL, "2a03").unwrap();
    for (i, prm) in spec.params.iter().enumerate() {
        ints.set_param_info(i as u8, prm.default, prm.scope == synth::Scope::Synth);
    }
    ints.set_default_tone(bgm.default_tone);
    let mut buf = vec![[0.0f32; 2]; 1000];
    ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut buf);
    // 効果音をパルス 2 に割り込ませる
    ints.start(&mut synth, 0, 1, SfxChannels::new(&[1]), 0, fx.default_tone)
        .unwrap();
    ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut buf);
    assert_eq!(synth.param(1, param::SWEEP_SHIFT), Some(5), "効果音の値");
    let mut rest = vec![[0.0f32; 2]; SR as usize];
    for chunk in rest.chunks_mut(256) {
        ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], chunk);
    }
    assert_eq!(ints.borrowed(), 0, "効果音は終わっている");
    assert_eq!(
        synth.param(1, param::SWEEP_SHIFT),
        Some(0),
        "パルス 2 は BGM の値に戻る"
    );
    assert_eq!(
        synth.param(0, param::SWEEP_SHIFT),
        Some(2),
        "パルス 1 は変わらない"
    );
    assert_eq!(synth.param(0, param::SWEEP_NEG), Some(1));
}
