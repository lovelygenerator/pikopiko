//! `sfx-hd` で鳴らすとき、`Player::render()`（`SfxHdSynth::next()` を含む）がメモリ確保をしないことを確かめる。
//! 確保を数えるグローバルアロケータ（音源共通の部品 `pikopiko_runtime::kit::testing`）で検出する。
#![cfg(feature = "sfx-hd")]

use std::sync::Arc;

use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn every_tone_renders_without_allocating() {
    let src = "#synth sfx-hd\n\
         @env e1 = 15 12 9 6\n\
         @vib v1 = 0 40 30\n\
         A t150 @0 o4 l8 [c e g >c<]8\n\
         B @1 l4 [c g]8\n\
         C @2 o3 [c2]4\n\
         D @3 @vib v1 l8 [c d e f]8\n\
         E @4 l16 [c]32\n\
         F @5 @env e1 l4 [c]16\n\
         G @7 %l1_ftype=1 l16 [c r]16\n\
         H @9 %l4_src=6 %l4_ftype=2 %drive=90 %rev=90 l8 [c]16";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    let mut p = pikopiko::synth::player(Arc::new(song.unwrap()), 48_000);
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..2000 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0, "render() の中で {n} 回確保した");
}
