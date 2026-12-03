//! `Synth::param`：パラメータの今の値を読む。効果音の割り込みが、効果音の書き換える前の値に戻すのに使う。
#![cfg(feature = "sfx")]

use std::sync::Arc;

use pikopiko::synth::sfx::{id, SfxSynth, SFX};
use pikopiko::{SfxChannels, Synth};

const SR: u32 = 22_050;

#[test]
fn reads_what_was_written() {
    let mut synth = SfxSynth::new(SR, 2);
    let def = SFX.params[id::PAN].default;
    // 書いていなければ初めの値（パラメータの既定値）
    assert_eq!(synth.param(0, id::PAN as u8), Some(def));
    synth.set_param(0, id::PAN as u8, 16);
    assert_eq!(synth.param(0, id::PAN as u8), Some(16));
    // チャンネルごとの値
    assert_eq!(synth.param(1, id::PAN as u8), Some(def));
    // 範囲に丸めた値を返す
    synth.set_param(0, id::VOL as u8, 1000);
    assert_eq!(synth.param(0, id::VOL as u8), Some(SFX.params[id::VOL].max));
    // ない番号・ないチャンネル
    assert!(SFX.params.len() > id::COUNT);
    assert_eq!(synth.param(0, SFX.params.len() as u8), None);
    assert_eq!(synth.param(5, id::PAN as u8), None);
}

#[test]
fn param_written_only_by_the_sfx_goes_back_to_the_bgm_value() {
    // BGM は A を右（16）に振って鳴らし続ける。効果音は A を借りて左（0）に振る
    let (bgm, d) = pikopiko::synth::compile("#synth sfx\nA t120 %pan=16 l8 [c]16");
    assert!(d.is_empty(), "{d:?}");
    let mut p = pikopiko::synth::player(Arc::new(bgm.unwrap()), SR);
    let (sfx, d) = pikopiko::synth::compile("#synth sfx\nA t240 %pan=0 c16");
    assert!(d.is_empty(), "{d:?}");
    let id = p.register_sfx(&sfx.unwrap()).unwrap();
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let mut out = vec![[0.0f32; 2]; SR as usize * 2];
    for chunk in out.chunks_mut(300) {
        p.render(chunk);
    }
    assert!(!p.is_sfx_playing(id));
    // 返した後の A は、効果音の前と同じく右だけから鳴る（既定の中央に寄らない）
    let tail = &out[out.len() / 2..];
    assert!(tail.iter().any(|f| f[1] != 0.0));
    assert!(tail.iter().all(|f| f[0] == 0.0), "パンが元に戻っていない");
}
