//! ランタイムの `Sequencer` の再生の操作（一時停止・テンポ倍率・シーク・マーカーへの移動・通知）が、
//! `Player` と同じ音と同じ通知になることを確かめる。

use std::sync::Arc;

use pikopiko::export::binary::encode;
use pikopiko::synth::{self, create_builtin};
use pikopiko::{compile, Command, JumpAt, Notice, NoticeMask, Player, SfxChannels};
use pikopiko_runtime::binary::Sequencer;
use pikopiko_runtime::interrupt::Interrupt;
use pikopiko_runtime::notice::SeqNotice;

const SR: u32 = 22_050;

/// マーカー・拍子・エンベロープ・ビブラート・ループ点を使う曲。
const SONG: &str = "#synth ay
#meter 3/4
@env p = 15 13 11 9 7 / 5 3 1
@vib w = 6 40 30
A t132 @env p l8 @mark intro c e g >c< g e @mark verse * @vib w d f a >d< a f @mark chorus [e g b >e<]2 c4. r8
B o3 l4 @1 c g e @2 %noise=5 d a f c2.
C @1 v10 o6 l16 [c r e r]6 t150 [g r b r]6";

fn song() -> pikopiko::Song {
    compile(SONG).unwrap()
}

/// 同じ操作を `Player` と `Sequencer` に行う。
enum Op {
    Render(usize),
    TempoScale(f32),
    Pause(bool),
    Seek(u64),
    Jump(u8, JumpAt),
    Looping(bool),
}

/// (`Player` の音, `Sequencer` の音, `Player` の通知, `Sequencer` の通知)。
type Ran = (Vec<[f32; 2]>, Vec<[f32; 2]>, Vec<Notice>, Vec<SeqNotice>);

fn run(ops: &[Op]) -> Ran {
    let song = song();
    let bytes = encode(&song).unwrap();
    let mut p = Player::new(Arc::new(song.clone()), SR);
    p.handle(Command::SetNotify(NoticeMask::ALL));
    let mut seq = Sequencer::<3>::new(&bytes, SR).unwrap();
    seq.set_notify(NoticeMask::ALL);
    let mut synth = create_builtin(song.primary_synth(), SR, song.tracks.len());
    let (mut a, mut b) = (Vec::new(), Vec::new());
    let (mut na, mut nb) = (Vec::new(), Vec::new());
    for op in ops {
        match *op {
            Op::Render(n) => {
                // 通知はためておける数に限りがあるので、小分けにして読む
                let mut x = vec![[0.0f32; 2]; n];
                for c in x.chunks_mut(300) {
                    p.render(c);
                    na.extend(std::iter::from_fn(|| p.poll_notice()));
                }
                let mut y = vec![[0.0f32; 2]; n];
                for c in y.chunks_mut(257) {
                    seq.render(synth.as_mut(), c);
                    nb.extend(std::iter::from_fn(|| seq.poll_notice()));
                }
                a.extend(x);
                b.extend(y);
            }
            Op::TempoScale(s) => {
                p.handle(Command::SetTempoScale(s));
                seq.set_tempo_scale((s * 1000.0).round() as u32);
            }
            Op::Pause(on) => {
                p.handle(if on { Command::Pause } else { Command::Play });
                seq.set_paused(on);
            }
            Op::Seek(t) => {
                p.handle(Command::Seek(t));
                seq.seek(t);
            }
            Op::Jump(m, at) => {
                p.handle(Command::JumpToMarker { marker: m, at });
                assert!(seq.jump_to_marker(m, at));
            }
            Op::Looping(on) => {
                p.handle(Command::SetLooping(on));
                seq.set_looping(on);
            }
        }
    }
    (a, b, na, nb)
}

fn same_notice(a: &Notice, b: &SeqNotice) -> bool {
    match (*a, *b) {
        (Notice::Marker { index: x }, SeqNotice::Marker { index: y }) => x == y,
        (Notice::Bar(x), SeqNotice::Bar(y)) => x == y,
        (Notice::Beat { bar, beat }, SeqNotice::Beat { bar: b2, beat: t2 }) => {
            bar == b2 && beat == t2
        }
        (Notice::Looped(x), SeqNotice::Looped(y)) => x == y,
        (Notice::Jumped { marker: x }, SeqNotice::Jumped { marker: y }) => x == y,
        (Notice::Finished, SeqNotice::Finished) => true,
        _ => false,
    }
}

fn assert_same(ops: &[Op]) -> Vec<SeqNotice> {
    let (a, b, na, nb) = run(ops);
    assert_eq!(a.len(), b.len());
    assert!(a.iter().any(|f| f[0] != 0.0), "音が出ていない");
    if let Some(i) = (0..a.len()).find(|&i| a[i] != b[i]) {
        panic!("{i} フレーム目で食い違う: {:?} / {:?}", a[i], b[i]);
    }
    assert_eq!(na.len(), nb.len(), "通知の数が違う\n{na:?}\n{nb:?}");
    for (x, y) in na.iter().zip(&nb) {
        assert!(same_notice(x, y), "通知が違う\n{na:?}\n{nb:?}");
    }
    nb
}

#[test]
fn markers_and_meter_are_in_the_binary() {
    let song = song();
    let bytes = encode(&song).unwrap();
    let seq = Sequencer::<3>::new(&bytes, SR).unwrap();
    let h = seq.header();
    assert_eq!(h.version, 1);
    assert_eq!(h.markers, 3);
    assert_eq!(h.meter, (3, 4));
    for (i, m) in song.markers.iter().enumerate() {
        assert_eq!(seq.marker_tick(i as u8), Some(m.tick));
    }
    assert_eq!(seq.marker_tick(3), None);
}

#[test]
fn plays_and_notifies_like_the_player() {
    let n = assert_same(&[Op::Render(SR as usize * 9)]);
    assert!(n.contains(&SeqNotice::Marker { index: 2 }));
    assert!(n.contains(&SeqNotice::Beat { bar: 1, beat: 2 }));
    assert_eq!(n.last(), Some(&SeqNotice::Finished));
}

#[test]
fn loops_like_the_player() {
    let n = assert_same(&[Op::Looping(true), Op::Render(SR as usize * 12)]);
    assert!(n.contains(&SeqNotice::Looped(1)));
}

#[test]
fn tempo_scale() {
    assert_same(&[
        Op::Render(5000),
        Op::TempoScale(1.5),
        Op::Render(SR as usize * 2),
        Op::TempoScale(0.37),
        Op::Render(SR as usize * 2),
    ]);
}

#[test]
fn pause_and_resume() {
    let (a, _, _, _) = run(&[Op::Render(3000), Op::Pause(true), Op::Render(2000)]);
    assert!(a[3000..].iter().all(|f| *f == [0.0, 0.0]));
    assert_same(&[
        Op::Render(3000),
        Op::Pause(true),
        Op::Render(2000),
        Op::Pause(false),
        Op::Render(SR as usize * 2),
    ]);
}

#[test]
fn seek_forward_and_back() {
    let q = pikopiko::PPQ as u64;
    assert_same(&[
        Op::Render(4000),
        Op::Seek(q * 7 + q / 3),
        Op::Render(SR as usize),
        Op::Seek(q),
        Op::Render(SR as usize),
        Op::Seek(0),
        Op::Render(SR as usize * 2),
    ]);
}

#[test]
fn seek_after_the_end_plays_again() {
    let q = pikopiko::PPQ as u64;
    // `Player` は終わった後の移動で一時停止になるので再生を指示する。`Sequencer` はそのまま鳴る
    assert_same(&[
        Op::Render(SR as usize * 9),
        Op::Seek(q * 2),
        Op::Pause(false),
        Op::Render(SR as usize),
    ]);
}

#[test]
fn jumps() {
    for at in [JumpAt::Now, JumpAt::Beat, JumpAt::Bar] {
        let n = assert_same(&[
            Op::Looping(true),
            Op::Render(7000),
            Op::Jump(2, at),
            Op::Render(SR as usize * 3),
            Op::Jump(0, at),
            Op::Render(SR as usize * 2),
        ]);
        assert!(n.contains(&SeqNotice::Jumped { marker: 2 }), "{at:?}");
    }
    // 曲の終わりで（ループの代わりに）移る
    let n = assert_same(&[
        Op::Looping(true),
        Op::Render(1000),
        Op::Jump(1, JumpAt::End),
        Op::Render(SR as usize * 10),
    ]);
    assert!(n.contains(&SeqNotice::Jumped { marker: 1 }), "{n:?}");
}

#[test]
fn bad_marker_is_refused() {
    let bytes = encode(&song()).unwrap();
    let mut seq = Sequencer::<3>::new(&bytes, SR).unwrap();
    assert!(!seq.jump_to_marker(3, JumpAt::Now));
}

#[test]
fn songs_without_markers_keep_the_same_bytes() {
    // マーカーも拍子もない曲は、表を書かない（形式も変えない）
    let bytes = encode(&compile("A t140 l8 o4 cdefgab>c").unwrap()).unwrap();
    assert_eq!(bytes[0] >> 4, 1);
    assert_eq!(bytes[0] & 4, 0);
    // 4/4 を明示しただけなら書かない
    let a = encode(&compile("#meter 4/4\nA c d e f").unwrap()).unwrap();
    let b = encode(&compile("A c d e f").unwrap()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn old_versions_with_marker_flag_are_rejected() {
    let mut bytes = encode(&compile("A c d e f").unwrap()).unwrap();
    bytes[0] |= 4;
    assert!(Sequencer::<1>::new(&bytes, SR).is_err());
}

/// 効果音を鳴らしたまま BGM がループで戻っても、効果音は止まらない（`Player` と同じ）。
#[test]
fn runtime_interrupt_keeps_sfx_across_a_bgm_loop() {
    let bgm_src = "#synth ay\nA t200 l8 c e g >c<\nB o3 l2 c g\nC o5 l8 r1";
    let fx_src = "#synth ay\nA t120 @1 o6 l8 c d e f g a b >c<";
    let bgm = compile(bgm_src).unwrap();
    let fx = compile(fx_src).unwrap();
    let frames = SR as usize * 2;

    let mut p = Player::new(Arc::new(bgm.clone()), SR);
    p.handle(Command::SetLooping(true));
    let id = p.register_sfx(&fx).unwrap();
    let mut want = vec![[0.0f32; 2]; 1000];
    p.render(&mut want);
    p.play_sfx(id, SfxChannels::AUTO, 0, false).unwrap();
    let mut rest = vec![[0.0f32; 2]; frames];
    for c in rest.chunks_mut(300) {
        p.render(c);
    }
    want.extend(rest);

    let bgm_bin = encode(&bgm).unwrap();
    let fx_bin = encode(&fx).unwrap();
    let mut synth = create_builtin(bgm.primary_synth(), SR, 3);
    let mut seq = Sequencer::<3>::new(&bgm_bin, SR).unwrap();
    seq.set_looping(true);
    let mut fx_seq = Sequencer::<1>::new(&fx_bin, SR).unwrap();
    let mut ints = Interrupt::<3, 8>::new();
    let ay = synth::find(synth::BUILTIN, "ay").unwrap();
    for (i, prm) in ay.params.iter().enumerate() {
        ints.set_param_info(i as u8, prm.default, prm.scope == synth::Scope::Synth);
    }
    ints.set_default_tone(bgm.default_tone);
    let mut got = vec![[0.0f32; 2]; 1000];
    ints.render(synth.as_mut(), &mut seq, &mut [&mut fx_seq], &mut got);
    ints.start(synth.as_mut(), 0, 1, SfxChannels::AUTO, 0, fx.default_tone)
        .unwrap();
    let mut rest = vec![[0.0f32; 2]; frames];
    for c in rest.chunks_mut(256) {
        ints.render(synth.as_mut(), &mut seq, &mut [&mut fx_seq], c);
    }
    got.extend(rest);
    assert!(seq.loops_done() >= 1);
    let first = got.iter().zip(&want).position(|(a, b)| a != b);
    assert_eq!(first, None, "ずれ始め");
}
