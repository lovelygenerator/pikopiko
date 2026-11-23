//! `PikoSound::process` とハンドルの操作がメモリ確保をしないことを確かめる。
#![cfg(feature = "kira")]
#![allow(unsafe_code)] // テスト用アロケータのためだけに使う

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use kira::info::MockInfoBuilder;
use kira::sound::SoundData;
use kira::{Decibels, Frame, Panning, Tween};
use pikopiko::player::kira::PikoSoundData;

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

#[test]
fn process_does_not_allocate() {
    let song = Arc::new(
        pikopiko::compile(
            "@env p = 15 12 * 9 10 / 6 3\nA t160 @env p l16 [cdefgab>c<]4 * c&e4 r8\nB @3 o2 l8 [c g]8\nC @4 l32 [c r]16",
        )
        .unwrap(),
    );
    let (mut sound, mut h) = PikoSoundData::new(song).looping(true).into_sound().unwrap();
    let info = MockInfoBuilder::new().build();
    let mut buf = vec![Frame::ZERO; 256];
    COUNT.with(|c| c.set(0));
    WATCH.with(|w| w.set(true));
    for i in 0..1500 {
        sound.process(&mut buf, 1.0 / 44_100.0, &info);
        match i {
            100 => h.pause(Tween::default()),
            200 => h.resume(Tween::default()),
            300 => h.set_volume(Decibels(-6.0), Tween::default()),
            400 => h.set_panning(Panning(-0.5), Tween::default()),
            500 => {
                let _ = h.seek(960);
            }
            600 => {
                let _ = h.set_tempo_scale(1.5);
                let _ = h.set_mute(1, true);
                let _ = h.set_solo(Some(0));
            }
            700 => {
                let _ = h.set_range(480, Some(4000));
            }
            // 出力の EQ の差し替え（係数はこちらで計算済み）
            800 => {
                let eq = pikopiko::runtime::output::EqSettings::new(
                    pikopiko::runtime::output::profile::FAMICOM,
                    h.sample_rate(),
                )
                .unwrap();
                assert!(h.set_output_eq(eq));
            }
            900 => assert!(
                h.set_output_eq(pikopiko::runtime::output::EqSettings::flat(h.sample_rate()))
            ),
            _ => {}
        }
        let _ = (h.position(), h.state(), h.loops_done());
    }
    WATCH.with(|w| w.set(false));
    let n = COUNT.with(|c| c.get());
    assert_eq!(n, 0, "process の中で {n} 回メモリ確保した");
}
