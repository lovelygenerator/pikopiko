//! 効果音の割り込み：BGM のチャンネルを借りて鳴らし、終わったら BGM に戻す。

use std::sync::{Arc, Mutex};

use pikopiko::export::binary::encode;
use pikopiko::synth::{self, create_builtin};
use pikopiko::{compile, Command, Notice, NoticeMask, Player, SfxChannels, SfxError, SfxId, Synth};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::Interrupt;

const SR: u32 = 22_050;

fn render(p: &mut Player, frames: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0f32; 2]; frames];
    for chunk in out.chunks_mut(300) {
        p.render(chunk);
    }
    out
}

fn notices(p: &mut Player) -> Vec<Notice> {
    std::iter::from_fn(|| p.poll_notice()).collect()
}

fn play(p: &mut Player, id: SfxId, priority: u8) -> Result<(), SfxError> {
    p.play_sfx(id, SfxChannels::AUTO, priority, false)
}

#[test]
fn sfx_on_a_resting_channel_sounds_like_the_same_track_in_the_song() {
    let bgm = "#synth ay\nA t120 o4 l4 c d e f\nB t120 o3 l2 c g\nC t120 r1";
    let fx = "t120 @0 o5 l8 c e g >c";
    let mut p = Player::new(Arc::new(compile(bgm).unwrap()), SR);
    let id = p
        .register_sfx(&compile(&format!("#synth ay\nA {fx}")).unwrap())
        .unwrap();
    play(&mut p, id, 0).unwrap();
    let got = render(&mut p, SR as usize * 2 + 500);
    let together = format!("#synth ay\nA t120 o4 l4 c d e f\nB t120 o3 l2 c g\nC {fx}");
    let mut q = Player::new(Arc::new(compile(&together).unwrap()), SR);
    let want = render(&mut q, SR as usize * 2 + 500);
    assert!(
        got == want,
        "効果音を割り込ませた音が、同じトラックを曲に書いたときと違う"
    );
    assert!(!p.is_sfx_playing(id));
    assert_eq!(notices(&mut p), [Notice::SfxFinished(id), Notice::Finished]);
}

#[test]
fn runtime_interrupt_matches_player() {
    let bgm_src = "#synth ay\n@env p = 15 13 11 9 7\nA t140 @env p l8 c e g >c< d f a b\nB o3 l4 c g c g\nC @2 %noise=8 l8 c4 e g c2";
    let fx_src = "#synth ay\nA t180 @1 %noise=3 %env=1 %env_shape=9 %env_period=400 o5 l16 c c r c";
    let bgm = compile(bgm_src).unwrap();
    let fx = compile(fx_src).unwrap();
    let frames = SR as usize * 2;

    let mut p = Player::new(Arc::new(bgm.clone()), SR);
    let id = p.register_sfx(&fx).unwrap();
    let mut want = render(&mut p, 2000);
    play(&mut p, id, 0).unwrap();
    want.extend(render(&mut p, 2000 + frames));

    // 同じことをランタイム層だけで
    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut synth = create_builtin(bgm.primary_synth(), SR, 3);
    let mut seq = Sequencer::<3>::new(&bgm_bin, SR).unwrap();
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<3, 8>::new();
    let ay = synth::find(synth::BUILTIN, "ay").unwrap();
    for (i, prm) in ay.params.iter().enumerate() {
        ints.set_param_info(i as u8, prm.default, prm.scope == synth::Scope::Synth);
    }
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 2000];
    ints.render(synth.as_mut(), &mut seq, &mut [&mut fx_seq], &mut got);
    ints.start(synth.as_mut(), 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    let mut rest = vec![[0.0f32; 2]; 2000 + frames];
    for chunk in rest.chunks_mut(256) {
        ints.render(synth.as_mut(), &mut seq, &mut [&mut fx_seq], chunk);
    }
    got.extend(rest);
    assert_eq!(got.len(), want.len());
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");
}

/// 呼ばれた順に記録する音源（3 チャンネル）。
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
    fn push(&self, s: String) {
        self.0.lock().unwrap().push(s);
    }
}

impl Synth for Log {
    fn channels(&self) -> usize {
        3
    }
    fn reset(&mut self) {
        self.push("reset".into());
    }
    fn set_tone(&mut self, ch: usize, tone: u8) {
        self.push(format!("tone {ch} {tone}"));
    }
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        self.push(format!("param {ch} {param} {value}"));
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        self.push(format!("on {ch} {key} {vel}"));
    }
    fn note_off(&mut self, ch: usize) {
        self.push(format!("off {ch}"));
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        self.push(format!("vol {ch} {vel}"));
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        self.push(format!("pitch {ch} {cents_q8}"));
    }
    fn next(&mut self, _audible: u32) -> [f32; 2] {
        [0.0; 2]
    }
}

#[test]
fn bgm_note_comes_back_after_the_sfx() {
    // C は 2 小節のばす音。効果音は 16 分音符 1 つ
    let bgm = compile("A t120 r1\nB r1\nC @3 v11 o4 g1^1").unwrap();
    let log = Log::default();
    let mut p = Player::with_synth(Arc::new(bgm), SR, Box::new(log.clone()));
    let id = p
        .register_sfx(&compile("A t120 @4 v15 o6 c16").unwrap())
        .unwrap();
    render(&mut p, 1000);
    log.take();
    play(&mut p, id, 0).unwrap();
    // 鳴らし始め：C の音を止め、ずれを 0 に、効果音の既定の音色に
    assert_eq!(log.take(), ["off 2", "pitch 2 0", "tone 2 2"]);
    render(&mut p, SR as usize);
    let calls = log.take();
    // 効果音が鳴り、終わったら BGM の音色に戻して、のばしていた音をその場で鳴らし直す
    assert!(calls.contains(&"on 2 84 15".to_string()), "{calls:?}");
    let back = calls
        .iter()
        .position(|c| c == "tone 2 3")
        .expect("音色が戻らない");
    assert_eq!(
        &calls[back..back + 3],
        ["tone 2 3", "pitch 2 0", "on 2 67 11"]
    );
    assert!(!calls.iter().any(|c| c == "reset"));
}

#[test]
fn bgm_writes_while_borrowed_do_not_reach_the_synth() {
    let bgm = compile("A t120 r1\nB r1\nC l8 c d e f g a b >c").unwrap();
    let log = Log::default();
    let mut p = Player::with_synth(Arc::new(bgm), SR, Box::new(log.clone()));
    let id = p.register_sfx(&compile("A t60 r1").unwrap()).unwrap();
    play(&mut p, id, 0).unwrap();
    log.take();
    render(&mut p, SR as usize);
    // 効果音（休符だけ）の間、C には BGM の音が届かない
    assert!(log.take().iter().all(|c| !c.starts_with("on 2")));
}

#[test]
fn priority_replacing_and_notices() {
    let bgm = compile("#synth ay\nA t120 c1\nB c1\nC c1").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    p.handle(Command::SetNotify(NoticeMask::SFX));
    let a = p
        .register_sfx(&compile("#synth ay\nA t120 c1").unwrap())
        .unwrap();
    let b = p
        .register_sfx(&compile("#synth ay\nA t120 d1").unwrap())
        .unwrap();
    play(&mut p, a, 5).unwrap();
    assert_eq!(play(&mut p, b, 4), Err(SfxError::Busy));
    assert_eq!(notices(&mut p), [Notice::SfxRejected(b)]);
    play(&mut p, b, 5).unwrap();
    assert!(p.is_sfx_playing(b) && !p.is_sfx_playing(a));
    assert_eq!(notices(&mut p), [Notice::SfxFinished(a)]);
    // 別のチャンネルなら並んで鳴る
    p.play_sfx(a, SfxChannels::new(&[0]), 0, false).unwrap();
    assert!(p.is_sfx_playing(a) && p.is_sfx_playing(b));
    p.handle(Command::StopSfx(b));
    assert_eq!(notices(&mut p), [Notice::SfxFinished(b)]);
    p.handle(Command::StopAllSfx);
    assert!(!p.sfx_active());
    // 登録していない番号、チャンネルの誤り
    assert_eq!(play(&mut p, SfxId(9), 0), Err(SfxError::Unknown));
    assert_eq!(
        p.play_sfx(a, SfxChannels::new(&[3]), 0, false),
        Err(SfxError::BadChannels)
    );
}

#[test]
fn register_errors() {
    let mut p = Player::new(Arc::new(compile("#synth ay\nA c").unwrap()), SR);
    assert_eq!(
        p.register_sfx(&compile("A c").unwrap()),
        Err(SfxError::SynthMismatch)
    );
    assert_eq!(
        p.register_sfx(&compile("#synth ay\nA c\nB c\nC c").unwrap())
            .map(|_| ()),
        Ok(())
    );
    let mut q = Player::new(Arc::new(compile("A c").unwrap()), SR);
    assert_eq!(
        q.register_sfx(&compile("A c\nB c\nC c\nD c\nE c").unwrap()),
        Err(SfxError::BadTracks)
    );
}

#[test]
fn sfx_keeps_playing_after_the_bgm_ends_and_through_loops() {
    let bgm = compile("#synth ay\nA t240 c16").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    let id = p
        .register_sfx(&compile("#synth ay\nA t120 @0 o5 c2").unwrap())
        .unwrap();
    play(&mut p, id, 0).unwrap();
    let out = render(&mut p, SR as usize / 2);
    // BGM（1 チャンネル。効果音は同じ A を借りる）は 1/16 秒で終わるが、効果音は鳴り続ける
    assert!(!p.is_finished());
    let tail = &out[out.len() - 200..];
    assert!(tail.iter().any(|f| f[0] != 0.0));
    render(&mut p, SR as usize);
    assert!(p.is_finished());

    // ループしている BGM で戻っても、効果音は途切れない
    let bgm = compile("#synth ay\nA t240 c16 d16\nB r8").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    p.handle(Command::SetLooping(true));
    let id = p
        .register_sfx(&compile("#synth ay\nA t120 @0 o5 c2").unwrap())
        .unwrap();
    play(&mut p, id, 0).unwrap();
    render(&mut p, SR as usize / 4);
    assert!(p.loops_done() > 0);
    assert!(p.is_sfx_playing(id));
    let out = render(&mut p, SR as usize / 8);
    assert!(out.iter().any(|f| f[1] != 0.0));
}

#[test]
fn looping_sfx_plays_until_stopped() {
    let bgm = compile("#synth ay\nA t120 r1\nB r1\nC r1").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    p.handle(Command::SetLooping(true));
    let id = p
        .register_sfx(&compile("#synth ay\nA t240 @0 o5 c16 e16").unwrap())
        .unwrap();
    p.play_sfx(id, SfxChannels::AUTO, 0, true).unwrap();
    render(&mut p, SR as usize);
    assert!(p.is_sfx_playing(id));
    p.stop_sfx(id);
    assert!(!p.is_sfx_playing(id));
}

#[test]
fn paused_bgm_pauses_sfx() {
    let bgm = compile("#synth ay\nA t120 c1").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    let id = p
        .register_sfx(&compile("#synth ay\nA t120 @0 c4").unwrap())
        .unwrap();
    play(&mut p, id, 0).unwrap();
    p.handle(Command::Pause);
    let out = render(&mut p, SR as usize);
    assert!(out.iter().all(|f| *f == [0.0, 0.0]));
    assert!(p.is_sfx_playing(id));
}

#[test]
fn pan_written_only_by_the_sfx_goes_back_to_the_synth_option() {
    // pan=abc で C は右（16）。効果音は C を借りて左（0）に振る
    let bgm = compile("#synth ay pan=abc\nA t120 r1\nB r1\nC v12 o4 c1^1").unwrap();
    let mut p = Player::new(Arc::new(bgm), SR);
    let id = p
        .register_sfx(&compile("#synth ay\nA t240 %pan=0 @0 o6 c16").unwrap())
        .unwrap();
    play(&mut p, id, 0).unwrap();
    let during = render(&mut p, 500);
    assert!(during.iter().any(|f| f[0] != 0.0) && during.iter().all(|f| f[1] == 0.0));
    let after = render(&mut p, SR as usize / 2);
    assert!(!p.is_sfx_playing(id));
    // 返した後の C は、効果音の前と同じく右だけから鳴る（中央に寄らない）
    let tail = &after[after.len() / 2..];
    assert!(tail.iter().any(|f| f[1] != 0.0));
    assert!(tail.iter().all(|f| f[0] == 0.0), "パンが元に戻っていない");
}
