//! kira 機能：kira のサウンドとしての動きを確かめる。
#![cfg(feature = "kira")]

use std::sync::Arc;
use std::time::Duration;

use kira::backend::mock::{MockBackend, MockBackendSettings};
use kira::info::MockInfoBuilder;
use kira::sound::{PlaybackState, Sound, SoundData};
use kira::{AudioManager, AudioManagerSettings, Decibels, Frame, Panning, Tween};
use pikopiko::player::kira::{static_sound_data, PikoSoundData, PikoSoundHandle};
use pikopiko::{compile, Command, Player};

const SR: u32 = 22_050;
const SONG: &str =
    "@env p = 15 12 * 9 10 / 6 3\nA t200 @env p l8 o5 c e g >c< r4 d f\nB @3 o3 l4 c g %pan=4 e g";

fn start(data: PikoSoundData) -> (Box<dyn Sound>, PikoSoundHandle) {
    data.into_sound().unwrap()
}

/// `rate` の出力で、`chunk` フレームずつ `frames` フレーム作る。
fn run(sound: &mut dyn Sound, rate: u32, frames: usize, chunk: usize) -> Vec<Frame> {
    let info = MockInfoBuilder::new().build();
    let mut out = vec![Frame::ZERO; frames];
    for c in out.chunks_mut(chunk) {
        sound.process(c, 1.0 / rate as f64, &info);
    }
    out
}

fn tick_secs(n: usize, rate: u32) -> usize {
    n * rate as usize
}

#[test]
fn same_rate_is_sample_exact_with_player() {
    let song = Arc::new(compile(SONG).unwrap());
    let mut p = Player::new(song.clone(), SR);
    let mut expect = vec![[0.0f32; 2]; tick_secs(3, SR)];
    p.render(&mut expect);
    let (mut sound, _) = start(PikoSoundData::with_sample_rate(song, SR));
    let got = run(sound.as_mut(), SR, expect.len(), 333);
    for (i, (e, g)) in expect.iter().zip(&got).enumerate() {
        assert_eq!([g.left, g.right], *e, "{i} フレーム目");
    }
}

#[test]
fn different_rate_is_resampled_and_keeps_length() {
    let src = "A t240 l8 c d e f";
    let song = Arc::new(compile(src).unwrap());
    let expect_secs = pikopiko::describe(&song).duration_secs;
    // Player は 48000、出力は 22050
    let (mut sound, h) = start(PikoSoundData::new(song));
    let info = MockInfoBuilder::new().build();
    let mut out = [Frame::ZERO; 64];
    let mut produced = 0usize;
    let mut loud = false;
    while !sound.finished() {
        sound.process(&mut out, 1.0 / SR as f64, &info);
        produced += out.len();
        loud |= out.iter().any(|f| f.left.abs() > 0.05);
        assert!(produced < SR as usize * 10, "終わらない");
    }
    let secs = produced as f64 / SR as f64;
    assert!(
        (secs - expect_secs).abs() < 0.01,
        "{secs} 秒 / {expect_secs} 秒"
    );
    assert!(loud);
    assert_eq!(h.state(), PlaybackState::Stopped);
}

#[test]
fn ends_after_the_last_frame() {
    let song = Arc::new(compile("A t240 l16 c").unwrap());
    let total = pikopiko::render_to_vec(&song, SR).len();
    let (mut sound, h) = start(PikoSoundData::with_sample_rate(song, SR));
    let info = MockInfoBuilder::new().build();
    let mut one = [Frame::ZERO; 1];
    let mut n = 0;
    while !sound.finished() {
        sound.process(&mut one, 1.0 / SR as f64, &info);
        n += 1;
    }
    // 最後の無音の1フレームを出したところで終わる
    assert_eq!(n, total + 1);
    assert_eq!(h.state(), PlaybackState::Stopped);
}

#[test]
fn pause_resume_and_stop_fade() {
    let song = Arc::new(compile("A t120 c1 c1 c1 c1").unwrap());
    let (mut sound, mut h) = start(PikoSoundData::with_sample_rate(song, SR));
    run(sound.as_mut(), SR, 2205, 441);
    let tween = Tween {
        duration: Duration::from_millis(50),
        ..Tween::default()
    };
    h.pause(tween);
    let fading = run(sound.as_mut(), SR, 2205, 441); // 0.1 秒
    assert_eq!(h.state(), PlaybackState::Paused);
    assert!(fading[..441].iter().any(|f| f.left != 0.0));
    let pos = h.position();
    let quiet = run(sound.as_mut(), SR, 4410, 441);
    assert!(quiet.iter().all(|f| *f == Frame::ZERO));
    assert_eq!(h.position(), pos, "一時停止中は進まない");
    h.resume(tween);
    run(sound.as_mut(), SR, 2205, 441);
    assert_eq!(h.state(), PlaybackState::Playing);
    assert!(h.position() > pos);
    h.stop(Tween::default());
    run(sound.as_mut(), SR, 882, 441);
    assert!(sound.finished());
    // 止めた後は再開できない
    h.resume(Tween::default());
    run(sound.as_mut(), SR, 441, 441);
    assert_eq!(h.state(), PlaybackState::Stopped);
}

#[test]
fn fade_in_starts_silent() {
    let song = Arc::new(compile("A t120 @3 c1").unwrap());
    let tween = Tween {
        duration: Duration::from_millis(500),
        ..Tween::default()
    };
    let (mut sound, h) = start(PikoSoundData::with_sample_rate(song, SR).fade_in_tween(tween));
    assert_eq!(h.state(), PlaybackState::Resuming);
    let out = run(sound.as_mut(), SR, SR as usize, 512);
    let peak = |s: &[Frame]| s.iter().fold(0.0f32, |m, f| m.max(f.left.abs()));
    assert!(peak(&out[..512]) < peak(&out[SR as usize - 2048..]) * 0.5);
    assert_eq!(h.state(), PlaybackState::Playing);
}

#[test]
fn volume_and_panning() {
    let song = Arc::new(compile("A t120 c1").unwrap());
    let base = run(
        start(PikoSoundData::with_sample_rate(song.clone(), SR))
            .0
            .as_mut(),
        SR,
        1000,
        500,
    );
    let quiet = run(
        start(PikoSoundData::with_sample_rate(song.clone(), SR).volume(Decibels(-6.0)))
            .0
            .as_mut(),
        SR,
        1000,
        500,
    );
    let ratio = quiet[100].left / base[100].left;
    assert!((ratio - 0.501).abs() < 0.01, "{ratio}");
    let right = run(
        start(PikoSoundData::with_sample_rate(song, SR).panning(Panning::RIGHT))
            .0
            .as_mut(),
        SR,
        1000,
        500,
    );
    assert!(right.iter().all(|f| f.left == 0.0));
    assert!(right.iter().any(|f| f.right != 0.0));
}

#[test]
fn handle_commands_reach_the_player() {
    let song = Arc::new(compile("A t120 c1 * d1 e1").unwrap());
    let (mut sound, mut h) = start(PikoSoundData::with_sample_rate(song, SR).looping(true));
    let whole = pikopiko::WHOLE_TICKS as u64;
    h.seek(whole * 2).unwrap();
    run(sound.as_mut(), SR, 100, 100);
    assert!(h.position() >= whole * 2);
    // ループで戻る
    run(sound.as_mut(), SR, SR as usize * 3, 1024);
    assert!(h.loops_done() >= 1);
    assert_eq!(h.state(), PlaybackState::Playing);
    h.set_mute(0, true).unwrap();
    let muted = run(sound.as_mut(), SR, 1000, 500);
    assert!(muted.iter().all(|f| *f == Frame::ZERO));
    h.send(Command::SetMute {
        track: 0,
        muted: false,
    })
    .unwrap();
    h.set_tempo_scale(2.0).unwrap();
    let before = h.position();
    run(sound.as_mut(), SR, SR as usize / 2, 1024);
    // 0.5 秒で t120 × 2 なら 960 tick 前後
    let moved = h.position().wrapping_sub(before) % (1920 * 2);
    assert!((900..=1020).contains(&moved), "{moved}");
}

#[test]
fn command_queue_reports_full() {
    let song = Arc::new(compile("A c").unwrap());
    let (_sound, mut h) = start(PikoSoundData::new(song));
    let mut full = false;
    for i in 0..1000u64 {
        if let Err(c) = h.seek(i) {
            assert_eq!(c, Command::Seek(i));
            full = true;
            break;
        }
    }
    assert!(full);
}

#[test]
fn plays_through_the_audio_manager() {
    let mut manager = AudioManager::<MockBackend>::new(AudioManagerSettings {
        backend_settings: MockBackendSettings { sample_rate: SR },
        ..AudioManagerSettings::default()
    })
    .unwrap();
    let song = Arc::new(compile("A t240 l8 c d e f").unwrap());
    let h = manager
        .play(PikoSoundData::with_sample_rate(song, SR))
        .unwrap();
    // 1 回の process で内部バッファ分（既定 128 フレーム）進む
    for _ in 0..50 {
        manager.backend_mut().on_start_processing();
        manager.backend_mut().process();
    }
    assert!(h.position() > 0);
}

#[test]
fn static_sound_for_effects() {
    let se = compile("A t240 @0 o6 l32 c e g >c").unwrap();
    let data = static_sound_data(&se, SR);
    let expect = pikopiko::render_to_vec(&se, SR);
    assert_eq!(data.sample_rate, SR);
    assert_eq!(data.num_frames(), expect.len());
    assert_eq!(data.frames[100], Frame::new(expect[100][0], expect[100][1]));
    let looped = pikopiko::player::kira::static_sound_data_looped(&se, SR, 2);
    assert_eq!(looped.num_frames(), expect.len() * 3);
}

/// 取扱説明書 docs/guide/03-playback.md の「kira で鳴らす」の例（バックエンドだけ模擬に替えたもの）。
#[test]
fn user_guide_section_7_5() {
    let mut manager = AudioManager::<MockBackend>::new(AudioManagerSettings {
        backend_settings: MockBackendSettings {
            sample_rate: 48_000,
        },
        ..AudioManagerSettings::default()
    })
    .unwrap();
    let bgm = Arc::new(compile("A t140 l8 o5 c e g >c< * d f a >d<").unwrap());
    let mut handle = manager.play(PikoSoundData::new(bgm).looping(true)).unwrap();
    let jump = static_sound_data(&compile("A t240 @1 o5 l32 c e g >c").unwrap(), 48_000);
    manager.play(jump.clone()).unwrap();
    manager.play(jump.reverse(true)).unwrap();
    handle.set_tempo_scale(1.2).unwrap();
    handle.set_mute(0, true).unwrap();
    handle.set_volume(Decibels(-6.0), Tween::default());
    handle.stop(Tween {
        duration: Duration::from_secs(2),
        ..Tween::default()
    });
    for _ in 0..10 {
        manager.backend_mut().on_start_processing();
        manager.backend_mut().process();
    }
    assert_eq!(handle.state(), PlaybackState::Stopping);
}

#[test]
fn sfx_and_notices() {
    use pikopiko::{Notice, SfxChannels};
    let bgm = Arc::new(compile("#synth ay\nA t120 l4 c @mark two d\nB r2\nC r2").unwrap());
    let mut data = PikoSoundData::with_sample_rate(bgm, 8_000);
    let coin = data
        .register_sfx(&compile("#synth ay\nA t240 @0 o6 c16").unwrap())
        .unwrap();
    let (mut sound, mut handle) = start(data);
    handle.play_sfx(coin, SfxChannels::AUTO, 0).unwrap();
    run(sound.as_mut(), 8_000, 8_000 * 2, 256);
    let got: Vec<_> = std::iter::from_fn(|| handle.poll_notice()).collect();
    assert_eq!(
        got,
        [
            Notice::SfxFinished(coin),
            Notice::Marker { index: 0 },
            Notice::Finished
        ]
    );
}

#[test]
fn output_eq_is_applied_to_the_player_output() {
    use pikopiko::runtime::output::{profile, Band, EqSettings, OutputEq};
    let song = Arc::new(compile(SONG).unwrap());
    let eq = EqSettings::new(profile::FAMICOM, SR).unwrap();
    // 同じレートなら、Player の出力に OutputEq をかけた列とサンプル単位で同じ
    let mut p = Player::new(song.clone(), SR);
    let mut expect = vec![[0.0f32; 2]; tick_secs(1, SR)];
    p.render(&mut expect);
    let mut direct = OutputEq::new(eq);
    direct.process_block(&mut expect);
    let mut data = PikoSoundData::with_sample_rate(song.clone(), SR);
    assert_eq!(data.sample_rate(), SR);
    assert!(data.set_output_eq(eq));
    let (mut sound, mut h) = start(data);
    let got = run(sound.as_mut(), SR, expect.len(), 256);
    for (i, (e, g)) in expect.iter().zip(&got).enumerate() {
        assert_eq!([g.left, g.right], *e, "{i} フレーム目");
    }
    // ハンドルから外すと、それからは補正なし。補間のために 2 フレーム先読みしているので、
    // 先読み済みの 2 フレームだけは前の設定のまま

    assert!(h.set_output_eq(EqSettings::flat(SR)));
    let mut rest = vec![[0.0f32; 2]; 512];
    p.render(&mut rest);
    let got = run(sound.as_mut(), SR, rest.len(), 512);
    for (i, (e, g)) in rest.iter().zip(&got).enumerate().skip(2) {
        assert_eq!([g.left, g.right], *e, "外した後の {i} フレーム目");
    }
    // サンプルレートの違う設定は受け付けない
    let other = EqSettings::new(&[Band::LowCut1 { hz: 100.0 }], 48_000).unwrap();
    assert!(!h.set_output_eq(other));
    let mut data = PikoSoundData::with_sample_rate(song, SR);
    assert!(!data.set_output_eq(other));
}
