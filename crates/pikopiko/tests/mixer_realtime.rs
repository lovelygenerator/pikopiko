//! ミキサーのオーディオスレッド側が、メモリの確保も解放もしないことを確かめる。
#![cfg(feature = "mixer")]
#![allow(unsafe_code)] // テスト用アロケータのためだけに使う

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use pikopiko::mixer::mixer;
use pikopiko::{compile, Command};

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
        note();
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        note();
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static A: Counting = Counting;

fn watched(f: impl FnOnce()) -> usize {
    COUNT.with(|c| c.set(0));
    WATCH.with(|w| w.set(true));
    f();
    WATCH.with(|w| w.set(false));
    COUNT.with(|c| c.get())
}

#[test]
fn clips_buses_switching_and_lookahead_neither_allocate_nor_free() {
    use pikopiko::mixer::{
        BusId, Clip, ClipOptions, PlayOptions, SwitchAt, SwitchOptions, MAX_CLIPS,
    };
    use std::time::Duration;
    let (mut h, mut m) = mixer(8_000);
    let bgm = Arc::new(compile("#synth ay\nA t240 l8 * [cdefgab>c<]4\nB @1 l16 [c r]8").unwrap());
    let clip = Clip::new(vec![[0.01f32, -0.01]; 300], 8_000);
    let mut out = vec![0.0f32; 512 * 2];
    let mut total = 0;
    let mut music = None;
    let mut la = None;
    for i in 0..240 {
        // 呼び出し側の操作（ここでは確保してよい）
        match i {
            0 => {
                let mut p = pikopiko::synth::player(bgm.clone(), 8_000);
                p.handle(Command::SetLooping(true));
                music = Some(
                    h.play_with(p, PlayOptions::default().with_bus(BusId(1)))
                        .unwrap(),
                );
            }
            5 => {
                // クリップを満杯以上に鳴らす（入れ替えと短いフェード）
                for k in 0..MAX_CLIPS + 8 {
                    h.play_clip(
                        &clip,
                        ClipOptions::default()
                            .with_bus(BusId(2))
                            .with_rate(0.5 + k as f32 * 0.03)
                            .with_pan(-0.5)
                            .with_looping(k % 2 == 0),
                    )
                    .unwrap();
                }
            }
            20 => h
                .set_bus_volume(BusId(1), 0.3, Duration::from_millis(100))
                .unwrap(),
            30 => h.pause_bus(BusId(1), Duration::from_millis(20)).unwrap(),
            40 => h.resume_bus(BusId(1), Duration::from_millis(20)).unwrap(),
            50 => {
                let mut p = pikopiko::synth::player(bgm.clone(), 8_000);
                p.handle(Command::SetLooping(true));
                music = Some(
                    h.switch(
                        music.unwrap(),
                        p,
                        SwitchOptions::default()
                            .with_at(SwitchAt::NextBar)
                            .with_fade(Duration::from_millis(50)),
                    )
                    .unwrap(),
                );
            }
            80 => {
                let mut p = pikopiko::synth::player(bgm.clone(), 8_000);
                p.handle(Command::SetLooping(true));
                la = Some(
                    h.play_with(
                        p,
                        PlayOptions::default()
                            .with_bus(BusId(3))
                            .with_lookahead(Duration::from_millis(100)),
                    )
                    .unwrap(),
                );
            }
            120 => h.send(la.unwrap(), Command::SetTempoScale(1.5)).unwrap(),
            150 => h.stop_bus(BusId(2), Duration::from_millis(10)).unwrap(),
            200 => h.stop_bus(BusId(3), Duration::ZERO).unwrap(),
            220 => h.stop_all().unwrap(),
            _ => {}
        }
        if la.is_some() && i < 200 {
            // 先読みのスレッドが溜めるのを少し待つ（この待ちはオーディオスレッドの外）
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        total += watched(|| m.process_interleaved(&mut out, 2));
        h.collect_garbage();
    }
    assert_eq!(total, 0, "process の中で {total} 回メモリを確保・解放した");
}

#[test]
fn process_neither_allocates_nor_frees() {
    let (mut h, mut m) = mixer(8_000);
    let short = Arc::new(compile("A c16").unwrap());
    let bgm = Arc::new(compile("#synth ay\nA l8 * [cdefgab>c<]4\nB @1 l16 [c r]8").unwrap());
    let mut out = vec![0.0f32; 512 * 2];
    let mut scope = vec![0.0f32; 256];
    let mut scope2 = vec![0.0f32; 256];
    let mut acts = [pikopiko::player::TrackActivity::default(); 8];
    let mut cursor = 0u64;
    let mut bgm_id = None;
    let mut total = 0;
    for i in 0..200 {
        // 呼び出し側の操作（ここでは確保してよい）
        match i {
            0 => {
                bgm_id = Some(h.play_looped(bgm.clone()).unwrap());
            }
            1 | 50 | 120 => {
                h.play(short.clone()).unwrap();
            }
            10 => {
                // 出力の EQ の差し替え（係数はこちらで計算済み）
                let eq = pikopiko::runtime::output::EqSettings::new(
                    pikopiko::runtime::output::profile::FAMICOM,
                    h.sample_rate(),
                )
                .unwrap();
                h.set_output_eq(eq).unwrap();
            }
            60 => h.stop_all().unwrap(),
            130 => h
                .set_output_eq(pikopiko::runtime::output::EqSettings::flat(h.sample_rate()))
                .unwrap(),
            70 => {
                let id = h.play_looped(bgm.clone()).unwrap();
                h.send(id, Command::SetTempoScale(1.5)).unwrap();
                h.fade_to(id, 0.3, std::time::Duration::from_millis(200))
                    .unwrap();
            }
            90 => {
                let id = h
                    .play_looped_with_fade_in(bgm.clone(), std::time::Duration::from_millis(300))
                    .unwrap();
                // フェードアウトして取り除かれる（戻しも含めて確保・解放なし）
                h.fade_out_and_stop(id, std::time::Duration::from_millis(100))
                    .unwrap();
            }
            _ => {}
        }
        // オーディオスレッド側：終わった曲の取り除きも含めて確保も解放もしない
        total += watched(|| m.process_interleaved(&mut out, 2));
        // 見張り口（メーターと波形）の読み出しもこちら側
        let _ = h.take_peak();
        h.scope(&mut scope);
        h.scope_stereo(&mut scope, &mut scope2);
        let rd = h.read_since(cursor, &mut scope, &mut scope2);
        cursor = rd.next;
        let _ = h.track_activity(bgm_id.unwrap(), &mut acts);
        h.collect_garbage();
    }
    assert_eq!(total, 0, "process の中で {total} 回メモリを確保・解放した");
}

/// 曲の出口（`#out`）をバスへつなぐ・戻す・先読みする曲の出口も、混ぜる処理で確保も解放もしない。
#[cfg(feature = "va")]
#[test]
fn song_outs_neither_allocate_nor_free() {
    use pikopiko::mixer::{BusId, PlayOptions};
    use std::time::Duration;
    let (mut h, mut m) = mixer(8_000);
    let src = "#synth va\n#out drums %comp=60\n#out lead\nA t120 @5 %bus=drums o2 l8 * [c c c c]8\nB t120 @3 %bus=lead o4 l2 [e g]4";
    let song = Arc::new(pikopiko::synth::compile(src).0.unwrap());
    let mut out = vec![0.0f32; 512 * 2];
    let mut total = 0;
    let mut a = None;
    let mut b = None;
    for i in 0..120 {
        match i {
            0 => {
                let id = h.play_looped(song.clone()).unwrap();
                h.route_out(id, "drums", Some(BusId(1))).unwrap();
                a = Some(id);
            }
            10 => {
                let mut p = pikopiko::synth::player(song.clone(), 8_000);
                p.handle(Command::SetLooping(true));
                let id = h
                    .play_with(
                        p,
                        PlayOptions::default().with_lookahead(Duration::from_millis(100)),
                    )
                    .unwrap();
                h.route_out(id, "lead", Some(BusId(2))).unwrap();
                b = Some(id);
            }
            30 => h.route_out(a.unwrap(), "lead", Some(BusId(2))).unwrap(),
            40 => h.pause_bus(BusId(1), Duration::from_millis(10)).unwrap(),
            60 => h.route_out(a.unwrap(), "drums", None).unwrap(),
            80 => h.route_out(b.unwrap(), "lead", None).unwrap(),
            100 => h.stop_all().unwrap(),
            _ => {}
        }
        if b.is_some() && i < 100 {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        total += watched(|| m.process_interleaved(&mut out, 2));
        h.collect_garbage();
    }
    assert_eq!(total, 0, "process の中で {total} 回メモリを確保・解放した");
}

/// 1 スレッドの Web 向けの待ち行列（`FrameRing`）は、作る・溜める・取り出すときに確保も解放もしない。
#[test]
fn frame_ring_neither_allocates_nor_frees() {
    use pikopiko::mixer::FrameRing;
    let (mut h, mut m) = mixer(8_000);
    let bgm = Arc::new(compile("#synth ay\nA l8 * [cdefgab>c<]4").unwrap());
    h.play_looped(bgm).unwrap();
    let mut ring = FrameRing::new(1_000);
    let (mut l, mut r) = (vec![0.0f32; 128], vec![0.0f32; 128]);
    let mut inter = vec![0.0f32; 256];
    let made = [[0.1f32, -0.1]; 64];
    let mut total = 0;
    for i in 0..300 {
        total += watched(|| {
            ring.top_up(&mut m, 700);
            ring.pop_planar(&mut l, &mut r);
            if i % 3 == 0 {
                ring.pop_interleaved(&mut inter);
                ring.push(&made);
            }
        });
        h.collect_garbage();
    }
    assert_eq!(
        total, 0,
        "FrameRing の中で {total} 回メモリを確保・解放した"
    );
}
