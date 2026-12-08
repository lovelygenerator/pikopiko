//! `buzzer` 音源：1 音だけのブザーで、トラックを速いアルペジオで混ぜ、効果音を優先する。

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::{buzzer_config, BuzzerSynth, Duty, Tone};
use pikopiko::{compile, compile_with_diagnostics, Player, SfxChannels, Synth};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::Interrupt;
use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

/// マイコンと同じ 1kHz（1 フレーム = 1 ミリ秒）。
const RATE: u32 = 1_000;

fn codes(src: &str) -> Vec<&'static str> {
    compile_with_diagnostics(src)
        .1
        .iter()
        .map(|d| d.code)
        .collect()
}

#[test]
fn synth_directive_options_and_limits() {
    let s = compile("#synth buzzer\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "buzzer");
    assert_eq!(s.primary_synth().get_u32("slot"), Some(16));
    assert_eq!(s.default_tone, 0);
    let s = compile("#synth beep slot=40\nA c").unwrap();
    assert_eq!(s.primary_synth().name, "buzzer");
    assert_eq!(buzzer_config(s.primary_synth()).slot_ms, 40);
    assert_eq!(codes("#synth buzzer slot=0\nA c"), ["E0502"]);
    assert_eq!(codes("#synth buzzer slot=101\nA c"), ["E0502"]);
    assert!(codes("#synth buzzer\nA c\nB c\nC c\nD c\nE c").contains(&"E0503"));
    assert_eq!(codes("#synth buzzer\nA @3 c"), ["E0505"]);
    assert!(codes("#synth buzzer\nA 'c e g'4").contains(&"E0506"));
}

/// 1kHz でシーケンサーを進め、毎フレームの出力を記録する（マイコンと同じ進め方）。
fn device_trace(src: &str) -> Vec<Option<Tone>> {
    let song = compile(src).unwrap();
    let bin = encode(&song).unwrap();
    let mut synth = BuzzerSynth::new(buzzer_config(song.primary_synth()), RATE, song.tracks.len());
    let mut seq = Sequencer::<4>::new(&bin, RATE).unwrap();
    let mut out = Vec::new();
    while seq.step(&mut synth) {
        synth.tick(u32::MAX);
        out.push(synth.output());
    }
    out
}

#[test]
fn one_track_plays_its_notes_in_order() {
    // t120 の 8 分音符 = 250 ミリ秒
    let trace = device_trace("#synth buzzer\nA t120 o4 l8 a >a< @2 e r");
    assert_eq!(trace.len(), 1000);
    let at = |ms: usize| trace[ms].map(|t| (t.freq_hz(), t.duty));
    assert_eq!(at(0), Some((440, Duty::Half)));
    assert_eq!(at(249), Some((440, Duty::Half)));
    assert_eq!(at(250), Some((880, Duty::Half)));
    assert_eq!(at(500), Some((330, Duty::Eighth)));
    assert_eq!(at(750), None);
}

#[test]
fn tracks_are_mixed_by_arpeggio() {
    let trace =
        device_trace("#synth buzzer slot=10\nA t120 o4 l2 c\nB t120 o4 l2 e\nC t120 o4 l2 g");
    let chans: Vec<u8> = trace[..60].iter().map(|t| t.unwrap().channel).collect();
    for (i, c) in chans.iter().enumerate() {
        assert_eq!(*c as usize, (i / 10) % 3, "{i} ミリ秒");
    }
    // どのトラックも同じだけ鳴る
    let mut n = [0; 3];
    for t in trace.iter().flatten() {
        n[t.channel as usize] += 1;
    }
    assert_eq!(n, [340, 330, 330], "10 ミリ秒ずつ 1000 ミリ秒");
}

#[test]
fn sound_effect_takes_priority_then_returns_to_bgm() {
    let bgm_src = "#synth buzzer slot=8\nA t120 o4 l1 c c\nB t120 o3 l1 g g\nC t120 r1 r1";
    let fx_src = "#synth buzzer\nA t120 @2 o6 l8 c d";
    let bgm = compile(bgm_src).unwrap();
    let fx = compile(fx_src).unwrap();
    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();

    let mut synth = BuzzerSynth::new(buzzer_config(bgm.primary_synth()), RATE, 3);
    let mut seq = Sequencer::<3>::new(&bgm_bin, RATE).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, RATE).unwrap();
    let mut ints = Interrupt::<3, 8>::new();
    ints.set_default_tone(bgm.default_tone);
    let mut trace = Vec::new();
    let mut frame = [[0.0f32; 2]; 1];
    for ms in 0..1500 {
        if ms == 400 {
            ints.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
                .unwrap();
            assert_eq!(synth.sfx_mask(), 0b100);
        }
        ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut frame);
        trace.push(synth.output());
    }
    let ch = |r: std::ops::Range<usize>| -> Vec<u8> {
        let mut v: Vec<u8> = trace[r].iter().map(|t| t.unwrap().channel).collect();
        v.sort();
        v.dedup();
        v
    };
    // 効果音の前は A と B を交互に、効果音の間（500 ミリ秒）は C だけ、終わったら A と B に戻る
    assert_eq!(ch(0..400), [0, 1]);
    assert_eq!(ch(400..900), [2]);
    assert_eq!(trace[400].unwrap().freq_hz(), 1047);
    assert_eq!(trace[400].unwrap().duty, Duty::Eighth);
    assert_eq!(trace[650].unwrap().freq_hz(), 1175);
    assert_eq!(ch(900..1500), [0, 1]);
    assert_eq!(synth.sfx_mask(), 0, "終わったら返す");
}

#[test]
fn player_reproduces_the_device_with_sound_effects() {
    let bgm = Arc::new(
        compile("#synth buzzer\nA t140 o5 l8 [c e g e]4\nB t140 @1 o3 l4 [c g]4").unwrap(),
    );
    let fx = compile("#synth buzzer\nA t200 @2 o6 l16 c e g >c").unwrap();
    let sr = 22_050;
    let mut p = Player::new(bgm.clone(), sr);
    let id = p.register_sfx(&fx).unwrap();
    let mut want = vec![[0.0f32; 2]; 3000];
    p.render(&mut want);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let mut rest = vec![[0.0f32; 2]; sr as usize];
    for c in rest.chunks_mut(256) {
        p.render(c);
    }
    want.extend(rest);

    // 同じことをランタイム層だけで（マイコンと同じ部品）
    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut synth = BuzzerSynth::new(buzzer_config(bgm.primary_synth()), sr, 2);
    let mut seq = Sequencer::<2>::new(&bgm_bin, sr).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, sr).unwrap();
    let mut ints = Interrupt::<2, 8>::new();
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 3000];
    ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], &mut got);
    ints.start(&mut synth, 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    let mut rest = vec![[0.0f32; 2]; sr as usize];
    for c in rest.chunks_mut(256) {
        ints.render(&mut synth, &mut seq, &mut [&mut fx_seq], c);
    }
    got.extend(rest);
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");
    assert!(want.iter().any(|f| f[0].abs() > 0.1));
}

#[test]
fn render_does_not_allocate() {
    let src = "#synth buzzer\n@env s = 15 15 0\n@vib v = 0 30 6\nA t150 @env s o5 l8 [c e g >c<]8\nB @1 @vib v o3 l4 [c g]8\nC @2 o4 l16 [c r e r]8";
    let bgm = Arc::new(compile(src).unwrap());
    let fx = compile("#synth buzzer\nA @2 o6 l16 c e g").unwrap();
    let mut p = Player::new(bgm, 48_000);
    let id = p.register_sfx(&fx).unwrap();
    let mut buf = vec![[0.0f32; 2]; 256];
    p.render(&mut buf);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let n = allocations(|| {
        for _ in 0..400 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0);
    // 音源の切り替えだけを進める道も確保しない
    let mut synth = BuzzerSynth::new(Default::default(), RATE, 3);
    synth.note_on(0, 60, 15);
    synth.note_on(1, 64, 15);
    let n = allocations(|| {
        for _ in 0..1000 {
            synth.tick(u32::MAX);
            let _ = synth.take_changed();
        }
    });
    assert_eq!(n, 0);
}
