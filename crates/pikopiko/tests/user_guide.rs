//! 取扱説明書（docs/guide/）のコード例が実際に動くことを確かめる（cpal の例を除く）。

use std::sync::Arc;

use pikopiko::{Command, Player};

#[test]
fn section3_first_sound() {
    let mml = "
A t150 @1 o5 l8 e e r e r c e r g4 r4 < g4
B @3 o3 l8 d d r d r d d r g4 r4 < g4
";
    let song = pikopiko::compile(mml).expect("MMLに誤りがある");
    let mut player = Player::new(Arc::new(song), 48_000);
    let mut buf = vec![[0.0f32; 2]; 512];
    player.render(&mut buf);
    assert!(buf.iter().any(|f| f[0] != 0.0));
}

#[test]
fn section4_errors() {
    let diags = pikopiko::compile("A c# v99\ncdef").unwrap_err();
    assert_eq!(
        diags[0].to_string(),
        "error[E0104] 1:4: Write sharps with `+` (`#` is not allowed) (suggestion: +)"
    );
    assert_eq!(diags.len(), 3);
}

#[test]
fn section5_tick_example() {
    assert_eq!(pikopiko::PPQ * 4 * 2, 80640);
    assert_eq!(pikopiko::NOTATION_SCALE, 21);
    let mut p = Player::new(Arc::new(pikopiko::compile("A c1 c1 c1").unwrap()), 48_000);
    p.handle(Command::Seek(80640));
    assert_eq!(p.position(), 80640);
}

#[test]
fn section6_prerender() {
    let se = pikopiko::compile("A t240 @0 o6 l32 c e g >c").unwrap();
    let samples = pikopiko::render_to_vec(&se, 48_000);
    assert_eq!(samples.len(), 6000);
}

#[test]
fn section9_custom_voice() {
    struct Sine {
        phase: f32,
        step: f32,
        amp: f32,
        sr: f32,
    }
    impl pikopiko::Voice for Sine {
        fn set_tone(&mut self, _tone: u8) {}
        fn note_on(&mut self, key: u8, vel: u8) {
            self.step = pikopiko::player::voice::key_to_hz(key) as f32 / self.sr;
            self.amp = vel as f32 / 15.0 * 0.25;
        }
        fn note_off(&mut self) {
            self.amp = 0.0;
        }
        fn set_volume(&mut self, vel: u8) {
            self.amp = vel as f32 / 15.0 * 0.25;
        }
        fn next(&mut self) -> f32 {
            self.phase = (self.phase + self.step).fract();
            (self.phase * std::f32::consts::TAU).sin() * self.amp
        }
    }
    let song = Arc::new(pikopiko::compile("A c\nB e").unwrap());
    let sr = 48_000;
    let (mut player, warnings) = Player::with_voices(song, sr, |track| {
        if track == 0 {
            Box::new(Sine {
                phase: 0.0,
                step: 0.0,
                amp: 0.0,
                sr: sr as f32,
            })
        } else {
            Box::new(pikopiko::SynthVoice::new(sr))
        }
    });
    assert!(warnings.is_empty());
    let mut buf = [[0.0f32; 2]; 256];
    player.render(&mut buf);
    assert!(buf.iter().any(|f| f[0] != 0.0));
}

#[test]
fn section14_dialects() {
    use pikopiko::{compile_with, CompileOptions, Dialect};
    let src =
        "#dialect classic\n#TITLE ほかのツールの曲\n#PROGRAMER 名前\nA T150 O4 L8 C# D E [F G]";
    let (song, d) = pikopiko::compile_with_diagnostics(src);
    assert!(song.is_some());
    assert_eq!(d.iter().map(|d| d.code).collect::<Vec<_>>(), ["W0102"]);

    let opts = CompileOptions {
        dialect: Dialect::CLASSIC,
        ..CompileOptions::default()
    };
    let (song, _) = compile_with("A C D", &opts);
    assert!(song.is_some());

    let mine = Dialect {
        name: "mine",
        hash_sharp: true,
        ..Dialect::PIKOPIKO
    };
    let opts = CompileOptions {
        dialect: mine,
        ..CompileOptions::default()
    };
    assert!(compile_with("A c#", &opts).0.is_some());
}

#[test]
fn section15_ay() {
    let src = "#synth ay-3-8912 clock=1773400 pan=abc
A t150 @0 v13 o5 l8 [c e g >c<]2
B %env=1 %env_shape=10 %env_period=600 o3 c1
C @1 %noise=4 v10 l16 [c r r c]4";
    let (song, d) = pikopiko::compile_with_diagnostics(src);
    assert!(d.is_empty(), "{d:?}");
    assert!(!pikopiko::render_to_vec(&song.unwrap(), 8000).is_empty());

    let song = pikopiko::compile("#synth ay\nA t150 o5 l8 cdefgab>c").unwrap();
    assert_eq!(song.synth.name, "ay-3-8912");
    assert_eq!(song.synth.get("clock"), Some("1773400"));
    let _player = Player::new(Arc::new(song), 48_000);
}

#[test]
fn section15_5_registers() {
    use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
    use pikopiko_runtime::Synth;
    let mut ay = AySynth::new(AyConfig::ay(), 44_100, 3);
    ay.write_register(0, 252);
    ay.write_register(1, 0);
    ay.write_register(8, 15);
    let mut peak = 0.0f32;
    for _ in 0..4410 {
        peak = peak.max(ay.next(0b111)[0].abs());
    }
    assert!(peak > 0.1);
    assert_eq!(pikopiko_runtime::synth::ay::DEFAULT_CLOCK_HZ, 1_773_400);
}

#[test]
fn section16_runtime() {
    use pikopiko_runtime::binary::Sequencer;
    use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
    let song = pikopiko::compile("#synth ay\nA t140 l8 o4 [cegc >c<gec]2 [fafc >c<afa]2").unwrap();
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    assert_eq!(bytes.len(), 40);
    let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
    let mut seq: Sequencer<'_, 3> = Sequencer::new(&bytes, 22_050).unwrap();
    seq.set_looping(true);
    let mut buf = [[0.0f32; 2]; 64];
    seq.render(&mut ay, &mut buf);
    assert!(!seq.is_finished());
    assert_eq!(seq.header().tracks, 1);
}

#[test]
fn section16_runtime_markers() {
    use pikopiko_runtime::binary::Sequencer;
    use pikopiko_runtime::notice::{JumpAt, NoticeMask, SeqNotice};
    use pikopiko_runtime::synth::ay::{AyConfig, AySynth};
    let song = pikopiko::compile(
        "#synth ay\nA t140 l8 o4 @mark field [cegc >c<gec]2 @mark boss [fafc >c<afa]2",
    )
    .unwrap();
    assert_eq!(song.marker_index("boss"), Some(1));
    let bytes = pikopiko::export::binary::encode(&song).unwrap();
    let mut ay = AySynth::new(AyConfig::ay(), 22_050, 3);
    let mut seq: Sequencer<'_, 3> = Sequencer::new(&bytes, 22_050).unwrap();
    seq.set_notify(NoticeMask::DEFAULT | NoticeMask::BAR);
    assert!(seq.jump_to_marker(1, JumpAt::Bar));
    let mut buf = [[0.0f32; 2]; 256];
    let mut seen = Vec::new();
    for _ in 0..200 {
        seq.render(&mut ay, &mut buf);
        while let Some(n) = seq.poll_notice() {
            seen.push(n);
        }
    }
    assert!(seen.contains(&SeqNotice::Jumped { marker: 1 }));
    assert!(seen.contains(&SeqNotice::Bar(0)));
}

#[test]
fn section17_envelopes() {
    let src = "@env pluck = 15 12 9 6 3 0
@env pad   = 4 8 12 15 * 13 14
@env soft  = 8 15 * 12 / 9:3 6:3 3:3
A t140 @env pluck v12 o5 l8 c d e f g4 r4
B @env soft o3 q6 l2 c e
C @env pad c";
    let (song, d) = pikopiko::compile_with_diagnostics(src);
    assert!(d.is_empty(), "{d:?}");
    assert_eq!(song.unwrap().envelopes.len(), 3);
    // 17.2 の表の形
    for def in [
        "@env pluck = 15 13 11 9 8 7 6 5 4 3 2 1 0",
        "@env hat = 15 8 4 2 0",
        "@env pad = 2 4 6 8 10 12 14 15",
        "@env trem = 15:3 * 9:3 15:3",
        "@env lead = 15 14 * 13 / 9:4 5:4 2:4",
    ] {
        let name = def.split_whitespace().nth(1).unwrap();
        let (song, d) = pikopiko::compile_with_diagnostics(&format!("{def}\nA @env {name} c"));
        assert!(song.is_some() && d.is_empty(), "{def}: {d:?}");
    }
}

#[test]
fn section20_composition_assist() {
    use pikopiko::composer::presets::{self, PresetKind};
    use pikopiko::{composer::edit, CompileOptions, Dialect};

    let src = "A o4 l8 c d e f g a b";
    let all = 0..src.chars().count();
    let t = edit::transpose(src, all, 2, &CompileOptions::default()).unwrap();
    assert_eq!(t.text, "A o4 l8 d e f+ g a b >c+<");

    assert_eq!(
        edit::note_text(72, Some(8), 4, &Dialect::PIKOPIKO),
        Some((">c8".to_string(), 5))
    );

    let p = presets::find(PresetKind::Env, "pluck").unwrap();
    assert_eq!(p.definition(), "@env pluck = 15 13 11 9 7 5 4 3 2 1 0");
    assert_eq!(p.select(), "@env pluck");
    let names: Vec<&str> = presets::of_kind(PresetKind::Env).map(|p| p.name).collect();
    assert_eq!(
        names,
        ["pluck", "piano", "organ", "pad", "bell", "swell", "echo"]
    );
}

#[test]
fn section20_4_analysis() {
    use pikopiko::composer::analysis::{self, Mode};

    let song = pikopiko::compile("A o4 l8 a b > c d e f g+ a4 e4 c4 < a2").unwrap();
    let est = analysis::song_key(&song, None).unwrap();
    assert_eq!(est.key.name(), "A minor");
    assert_eq!(est.key.mode, Mode::Minor);
    assert_eq!(est.key.scale(), [9, 11, 0, 2, 4, 5, 7]);

    let notes = analysis::notes(&song, None);
    assert_eq!(analysis::chord_of(&[52, 55, 60]).unwrap().name(), "C/E");
    let _ = analysis::chord_at(&notes, 0, |_track| true);
    assert_eq!(analysis::Key::parse("F# minor").unwrap().name(), "F# minor");
}

#[test]
fn section26_buzzer_on_a_microcontroller() {
    use pikopiko::synth::{buzzer_config, BuzzerSynth};
    use pikopiko_runtime::binary::Sequencer;

    let src = "#synth buzzer slot=20\nA t150 o5 l8 c e g >c< b g e d\nB @1 o3 l4 c g a f";
    let song = pikopiko::compile(src).unwrap();
    let bin = pikopiko::export::binary::encode(&song).unwrap();
    assert_eq!(buzzer_config(&song.synth).slot_ms, 20);

    const RATE: u32 = 1_000;
    let mut synth = BuzzerSynth::new(buzzer_config(&song.synth), RATE, 2);
    let mut seq: Sequencer<'_, 2> = Sequencer::new(&bin, RATE).unwrap();
    let mut pwm: Vec<Option<(u32, u16)>> = Vec::new();
    for _ in 0..2000 {
        if seq.step(&mut synth) {
            synth.tick(u32::MAX);
        }
        if synth.take_changed() {
            pwm.push(synth.output().map(|t| (t.freq_hz(), t.duty.permille())));
        }
    }
    // 最初は A の c（523Hz、50%）、20 ミリ秒後に B の c（131Hz、25%）
    assert_eq!(pwm[0], Some((523, 500)));
    assert_eq!(pwm[1], Some((131, 250)));
    assert!(pwm.len() > 50);
}
