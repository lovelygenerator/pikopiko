//! `sfx` で鳴らすとき、`Player::render()`（`SfxSynth::next()` を含む）がメモリ確保をしないことを確かめる。
//! 確保を数えるグローバルアロケータ（音源共通の部品 `pikopiko_runtime::kit::testing`）で検出する。
#![cfg(feature = "sfx")]

use std::sync::Arc;

use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn every_tone_renders_without_allocating() {
    let src = "@env e1 = 15 12 9 6\n\
         @vib v1 = 0 40 30\n\
         A t150 @0 o4 l8 [c e g >c<]8\n\
         B @1 %flange=30 %flange_sweep=80 l4 [c g]8\n\
         C @2 %lpf=80 %lpf_sweep=60 %lpf_res=80 o3 [c2]4\n\
         D @3 @vib v1 l8 [c d e f]8\n\
         E @4 %hpf=30 %hpf_sweep=140 l16 [c]32\n\
         F @5 @env e1 l4 [c]16\n\
         G @6 %wave=4 %repeat=5 l16 [c r]16\n\
         H @7 %wave=2 %arp=60 %arp_time=5 %vib_depth=10 %vib_speed=20 l8 [c]16";
    let src = format!("#synth sfx\n{src}");
    let (song, diags) = pikopiko::synth::compile(&src);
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

/// 合成エンジンだけで鳴らすときも確保しない（no_std・ヒープなしで使う形）。
#[test]
fn engine_renders_without_allocating() {
    let p = pikopiko::synth::sfx::generate(pikopiko::synth::sfx::Category::Explosion, 5);
    let mut buf = [0i16; 4096];
    let n = allocations(|| {
        for _ in 0..20 {
            pikopiko::synth::sfx::render_mono(&p, 48_000, &mut buf);
        }
    });
    assert_eq!(n, 0);
}
