//! `Player::render()` と `Player::handle()` がメモリ確保をしないことを確かめる。
//! 外部クレートを使わず、確保を数えるグローバルアロケータで検出する。

#![allow(unsafe_code)] // テスト用アロケータのためだけに使う

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use pikopiko::{compile, Command, Player};

struct Counting;

thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

fn note() {
    let _ = WATCH.try_with(|w| {
        if w.get() {
            let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        note();
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note();
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static A: Counting = Counting;

fn allocations(f: impl FnOnce()) -> usize {
    COUNT.with(|c| c.set(0));
    WATCH.with(|w| w.set(true));
    f();
    WATCH.with(|w| w.set(false));
    COUNT.with(|c| c.get())
}

#[test]
fn render_and_handle_do_not_allocate() {
    exercise("A t140 @1 l16 [cdefgab>c<]4 c&e4 r8\nB @3 o2 l8 [c g]8\nC @4 l32 [c r]16\nD @0 c1^1");
}

#[test]
fn ay_render_does_not_allocate() {
    exercise(
        "#synth ay pan=abc\nA t140 %env=1 %env_shape=10 %env_period=300 l16 [cdefgab>c<]4\nB @2 %noise=5 o2 l8 [c g]8\nC @1 l32 [c r]16",
    );
}

#[test]
fn envelope_render_does_not_allocate() {
    exercise("@env p = 15 12 * 9 10 / 6 3 0\n@env q = 15:30 2\nA t160 @env p l16 [cdefgab>c<]4 c&e4 r8\nB @env q @3 o2 l8 [c g]8\nC @env p @4 l32 [c r]16");
}

#[test]
fn pitch_effects_render_does_not_allocate() {
    exercise("@vib v = 3 50 80\n@detune d = 0 -20:2 * 20 / -50:3\nA t160 @vib v @detune d l16 [cdefgab>c<]4 c&e4 r8\nB @vib v @3 o2 l8 [c g]8");
    exercise(
        "#synth ay\n@vib v = 0 60 100\nA @vib v t140 l16 [cdefgab>c<]4\nB @vib v @2 o2 l8 [c g]8",
    );
    // アルペジオ
    exercise("@arp m = * 0:2 4:2 7:2 / -12:3\n@detune d = 0 -20\nA t160 @arp m @detune d l16 [cdefgab>c<]4 c&e4 r8\nB en m @3 o2 l8 [c g]8 enof c");
}

#[test]
fn portamento_render_does_not_allocate() {
    exercise("@vib v = 3 50 80\nA t160 @vib v l16 {c >c}4 {g e}4 [cdefgab>c<]2\nB @3 o2 l8 {c g}2 {g c}2");
    exercise("#synth ay\nA t140 l16 {c >c}2 {g c}4 {a e}4^4\nB @2 o2 l8 {c g}2");
}

/// 和音（`chord_on`）の道も確保しない。内蔵音源は単音なので、同時発音数だけ変えた `basic` で鳴らす。
#[test]
fn chord_render_does_not_allocate() {
    const POLY: pikopiko::SynthSpec = pikopiko::synth::BASIC
        .with_texts(&[])
        .with_name("poly")
        .with_polyphony(8);
    let synths = [&POLY];
    let opts = pikopiko::CompileOptions::default().with_synths(&synths);
    let src = "#synth poly\n@env p = 15 12 * 10 / 6 3\nA t150 @env p l8 [c 'c e g' 'd f a > c'4 r 'e g b > d f'^8]4\nB o3 'c g'2 'f > c'2\nC o5 c d e f";
    let song = Arc::new(pikopiko::compile_with(src, &opts).0.unwrap());
    exercise_song(Player::with_spec(song, 44_100, &POLY));
}

fn exercise(src: &str) {
    let song = Arc::new(compile(src).unwrap());
    exercise_song(Player::new(song, 44_100));
}

fn exercise_song(mut p: Player) {
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for i in 0..2000 {
            p.render(&mut buf);
            match i {
                100 => p.handle(Command::SetMute {
                    track: 1,
                    muted: true,
                }),
                200 => p.handle(Command::SetSolo(Some(2))),
                300 => p.handle(Command::SetSolo(None)),
                400 => p.handle(Command::Seek(1000)),
                500 => p.handle(Command::SetTempoScale(1.5)),
                600 => p.handle(Command::SetLooping(true)),
                700 => p.handle(Command::Pause),
                800 => p.handle(Command::Play),
                900 => p.handle(Command::SetRange {
                    start: 480,
                    end: Some(4000),
                }),
                1000 => p.handle(Command::SetVolume(0.5)),
                1500 => p.handle(Command::Stop),
                1600 => p.handle(Command::Play),
                _ => {}
            }
            let _ = p.sounding_spans();
        }
    });
    assert_eq!(n, 0, "render/handle の中で {n} 回メモリ確保した");
}

/// 効果音の割り込み（鳴らす・取り替える・止める・BGM のループ中）も確保しない。
#[test]
fn sfx_interrupt_does_not_allocate() {
    use pikopiko::{SfxChannels, SfxId};
    let bgm = Arc::new(
        compile("#synth ay\n@env p = 15 12 9\nA t150 @env p l8 * [c e g >c<]4\nB o3 l2 [c g]4\nC %env=1 %env_shape=10 l4 [e g]8").unwrap(),
    );
    let mut p = Player::new(bgm, 44_100);
    let coin = p
        .register_sfx(&compile("#synth ay\nA t240 @0 o6 l16 b >e2").unwrap())
        .unwrap();
    let boom = p
        .register_sfx(&compile("#synth ay\nA t200 @1 %noise=20 o3 l8 c c c\nB o2 c4").unwrap())
        .unwrap();
    p.handle(Command::SetLooping(true));
    let mut buf = vec![[0.0f32; 2]; 256];
    let play = |id: SfxId, priority: u8| Command::PlaySfx {
        sfx: id,
        channels: SfxChannels::AUTO,
        priority,
        looping: false,
    };
    let n = allocations(|| {
        for i in 0..1500 {
            p.render(&mut buf);
            match i {
                10 => p.handle(play(coin, 1)),
                50 => p.handle(play(boom, 5)),
                60 => p.handle(play(coin, 1)), // 低い優先度は鳴らせない
                300 => p.handle(play(coin, 9)),
                400 => p.handle(Command::Seek(5000)),
                500 => p.handle(Command::StopSfx(coin)),
                600 => p.handle(play(boom, 0)),
                700 => p.handle(Command::StopAllSfx),
                800 => p.handle(play(coin, 0)),
                900 => p.handle(Command::Stop),
                _ => {}
            }
            while p.poll_notice().is_some() {}
        }
    });
    assert_eq!(n, 0, "効果音の割り込みの中で {n} 回メモリ確保した");
}

/// イベント列バイナリの `Sequencer` も、`render()` の中でメモリ確保しない（音程エフェクトを含む）。
#[test]
fn sequencer_render_does_not_allocate() {
    use pikopiko::export::binary::encode;
    use pikopiko::synth::create_builtin;
    use pikopiko_runtime::binary::Sequencer;
    for src in [
        "@env p = 15 12 * 9 / 6 3\nA t160 @env p l16 [cdefgab>c<]4 * c&e4 r8\nB @env p @3 o2 l8 [c g]8",
        "@env p = 15 12 * 9 / 6 3\n@vib v = 3 50 80\n@detune d = 0 -20:2 * 20 / -50:3\nA t160 @env p @vib v @detune d l16 [cdefgab>c<]4 c&e4 r8\nB @vib v @3 o2 l8 [c g]8",
        "@vib v = 3 50 80\nA t160 @vib v l16 {c >c}4 * {g e}4 [cdefgab>c<]2\nB @3 o2 l8 {c g}2 {g c}2",
        "@arp m = * 0:2 4:2 7:2 / -12:3\nA t160 @arp m l16 [cdefgab>c<]4 * c&e4 r8\nB en m @3 o2 l8 [c g]8",
    ] {
        let song = compile(src).unwrap();
        let bytes = encode(&song).unwrap();
        let mut seq = Sequencer::<8>::new(&bytes, 44_100).unwrap();
        seq.set_looping(true);
        let mut synth = create_builtin(song.primary_synth(), 44_100, song.tracks.len());
        let mut buf = vec![[0.0f32; 2]; 256];
        let n = allocations(|| {
            for _ in 0..2000 {
                seq.render(synth.as_mut(), &mut buf);
            }
        });
        assert_eq!(n, 0, "Sequencer::render の中で {n} 回メモリ確保した");
    }
}

#[test]
fn shot_render_does_not_allocate() {
    exercise("@shot h = basic @1 o4 c8\n@shot z = basic @0 o6 l64 c<c<c\nA t140 l8 [c !h e !z g !h,5]16\nB @3 o2 l8 [c !h]16\nC r1");
}

/// チップの音源をトラックのミキサーに通す曲（バス・送り・ミキサーのパン）も、鳴らす間は確保しない。
#[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
#[test]
fn chip_through_the_mixer_does_not_allocate() {
    let src = "#synth ay\n#bus glue %comp=60\nA t140 %bus=glue l16 [cdefgab>c<]4\nB %mix.pan=4 %rev=30 o2 l8 [c g]8\nC @1 %dly=20 l32 [c r]16";
    let song = Arc::new(pikopiko::synth::compile(src).0.unwrap());
    exercise_song(pikopiko::synth::player(song, 44_100));
}

/// 音源の束 `Rack` も、`Sequencer` で鳴らす `render()` の中でメモリ確保しない（2 つの音源にトラックを
/// 振り分け、片方を遅らせる場所を渡した場合も含む）。
#[test]
fn rack_render_does_not_allocate() {
    use pikopiko::export::binary::encode;
    use pikopiko::synth::create_builtin;
    use pikopiko_runtime::binary::Sequencer;
    use pikopiko_runtime::rack::Rack;
    let song =
        compile("#synth ay\nA t160 l16 [cdefgab>c<]4\nB o2 l8 [c g]8\nC l32 [c r]16").unwrap();
    let bytes = encode(&song).unwrap();
    let mut seq = Sequencer::<8>::new(&bytes, 44_100).unwrap();
    seq.set_looping(true);
    let mut rack: Rack<Box<dyn pikopiko_runtime::Synth>, Vec<[f32; 2]>> = Rack::new();
    rack.push(create_builtin(song.primary_synth(), 44_100, 2))
        .unwrap();
    rack.push(create_builtin(song.primary_synth(), 44_100, 1))
        .unwrap();
    for s in [0, 1, 0] {
        rack.route(s).unwrap();
    }
    rack.set_delay_buffer(1, vec![[0.0; 2]; 64]);
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..2000 {
            seq.render(&mut rack, &mut buf);
        }
    });
    assert_eq!(
        n, 0,
        "Rack を Sequencer で鳴らす render の中で {n} 回メモリ確保した"
    );
}

/// 音源を組み合わせた曲（範囲つきの `#synth`）も、`Player` の `render()` の中でメモリ確保しない。
#[test]
fn combined_synths_render_does_not_allocate() {
    exercise("#synth ay A-C\n#synth basic D-E\nA t140 l16 [cdefgab>c<]4\nB @1 o4 l8 [c g]8\nD o3 l8 [c g]8\nE @3 l32 [c r]16");
}
