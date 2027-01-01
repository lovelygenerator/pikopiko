//! `va` の音をまとめて作る道（`Synth::next_block`・`next_block_with`）が、1 フレームずつ作るときと
//! ビット単位で同じ音を出すこと。
//!
//! 再生役は、渡されたバッファの中でイベントが来ないフレームを貯めてまとめて作るので、バッファの大きさで
//! 音が変わらないことを確かめる。大きさ 1 のバッファでは貯めるフレームが 1 つになり、まとめる道を通らない
//! （1 フレームずつ作る道）。ショット・層・和音の音ごとの粒（まとめずに 1 フレームずつ作る曲）も試す。

use std::sync::Arc;

use pikopiko::synth;

/// `src` を `frames` フレーム、大きさ `chunk` のバッファで鳴らす（ビット単位で比べるため u32 にする）。
fn render(src: &str, frames: usize, chunk: usize) -> Vec<[u32; 2]> {
    let (song, diags) = synth::compile(src);
    assert!(!diags.iter().any(|d| d.is_error()), "{diags:?}");
    let mut player = synth::player(Arc::new(song.unwrap()), 48_000);
    let mut out = Vec::with_capacity(frames);
    let mut buf = vec![[0.0f32; 2]; chunk];
    while out.len() < frames {
        let n = chunk.min(frames - out.len());
        player.render(&mut buf[..n]);
        out.extend(buf[..n].iter().map(|f| [f[0].to_bits(), f[1].to_bits()]));
    }
    out
}

/// 大きさの違うバッファで鳴らした音が、1 フレームずつ鳴らした音とビット単位で同じか。
fn assert_same_for_any_chunk(src: &str, frames: usize) {
    let one = render(src, frames, 1);
    assert!(one.iter().any(|f| f[0] != 0), "音が出ていない");
    for chunk in [97, 128, 333, 512, 4096] {
        let got = render(src, frames, chunk);
        let at = one.iter().zip(&got).position(|(a, b)| a != b);
        assert_eq!(
            at, None,
            "バッファの大きさ {chunk} で、フレーム {at:?} から音が違う"
        );
    }
}

#[test]
fn tracks_with_effects_and_modulation_sound_the_same() {
    assert_same_for_any_chunk(
        "#synth va\n\
         A t150 @1 %voices=7 %detune=40 %width=90 %lfo_dest=2 %lfo_depth=50 %lfo_sync=2 %rev=40 %cho=30 %pan=5 o4 'c e g'2 'd f a'2\n\
         B @0 %osc2=1 %osc2_fine=58 %cutoff=60 %fenv=30 %drive=25 %dly=30 o2 c8 c8 r8 c8 e8 g8 r4\n\
         C @3 %hpf=60 %decay=12 %sustain=0 %eq_freq=60 %eq_gain=36 o5 [cdeg]4",
        48_000,
    );
}

#[test]
fn shots_sound_the_same() {
    assert_same_for_any_chunk(
        "#synth va\n@shot k duck = va @3 o2 c16\n\
         A t140 @1 %duck=80 %release=20 o4 'c e g'1\n\
         B r8 !k r4 !k r4 !k r8",
        48_000,
    );
}

#[test]
fn layers_and_grain_voices_sound_the_same() {
    // どちらもまとめずに 1 フレームずつ作る曲（大きさで音が変わらないことだけを見る）
    assert_same_for_any_chunk(
        "#synth va\n@layer body = @13 %wt=2 %cutoff=70\nA t120 @1 @layer2 body o4 'c e g'2 'd f a'2",
        24_000,
    );
    assert_same_for_any_chunk(
        "#synth va\nA t120 @1 %grain=60 %gr_voices=1 %gr_track=1 o4 'c e g'2 'd f a'2",
        24_000,
    );
}

#[test]
fn demo_song_with_shots_sounds_the_same() {
    let src = include_str!("../../songs/va/demo_future_bass_structured.mml");
    assert_same_for_any_chunk(src, 48_000 * 3);
}

/// 休んでいるトラックは、まとめる道では途中の計算を省く（`engine/block.rs`）。休みの間も時間で進むもの（LFO・
/// エフェクトの位相・余韻・バスの受け手・サイドチェイン）が、休み明けに 1 フレームずつ作るときと同じになるか。
#[test]
fn resting_tracks_wake_up_the_same() {
    // LFO の波形ごと（矩形と乱数は前の値から続く）。拍に合わせる・1 回だけ・深さ 0 から使い始める
    for wave in 0..5 {
        assert_same_for_any_chunk(
            &format!(
                "#synth va\n\
                 A t170 @1 %lfo_wave={wave} %lfo_rate=37 %lfo_dest=2 %lfo_depth=60 %lfo2_wave={wave} %lfo2_sync=3 %lfo2_dest=1 %lfo2_depth=20 o4 c16 r4. c16 r2 %lfo_depth=0 c16 r4 %lfo_depth=80 c8 r4 c8\n\
                 B @3 %lfo_wave={wave} %lfo_once=1 %lfo_dest=11 %lfo_depth=70 r2 o3 c16 r2 c16 r2 c8"
            ),
            60_000,
        );
    }
    // 休みに入る前後で、余韻や位相の残るエフェクト・送りが動いているトラック
    for fx in [
        "%crush_rate=6",
        "%phaser=60",
        "%flanger=60 %fl_fb=80",
        "%comp=60",
        "%eq_freq=60 %eq_gain=36",
        "%tdrive=40 %tdrive_type=2",
        "%tape=50",
        "%reso=80",
        "%dly=60 %rev=50 %cho=50",
        "%duck=80",
        "%fader=60 %trim=140 %pan=2",
        "%glide=80 %expr=60",
        "%symp=60 %bow_drift=50",
        "%mod1_src=9 %mod1_dst=1 %mod1_amt=180 %step_n=4 %stp1=100",
        "%poly=1 %release=30",
    ] {
        assert_same_for_any_chunk(
            &format!(
                "#synth va\nA t170 @1 %release=5 {fx} o4 c16 r2 e16&g16 r2 c8 r4 {{c>c}}8 r4 c8\nB @5 r4 o2 c8 r2 c8 r2 c8"
            ),
            60_000,
        );
    }
}

/// 休んでいるトラックへバスで音が届くとき、飛ばさずに通すか。
#[test]
fn resting_bus_receivers_still_pass_sound() {
    assert_same_for_any_chunk(
        "#synth va\n#bus sub %fader=70\nA t170 @1 %release=5 %bus=2 o4 c16 r4 c16 r2 c8\nB @1 r1 r1 r1\nC @3 %bus=sub o5 c16 r4 c16 r4 c8",
        60_000,
    );
}
