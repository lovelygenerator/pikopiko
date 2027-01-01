//! `#synth voice` で鳴らすとき、`Player::render()`（`VoiceSynth::next()` を含む）がメモリ確保をしないことを確かめる。
//! 確保を数えるグローバルアロケータ（音源共通の部品 `pikopiko_runtime::kit::testing`）で検出する。
#![cfg(feature = "voice")]

use std::sync::Arc;

use pikopiko_runtime::kit::testing::{allocations, Counting};

#[global_allocator]
static A: Counting = Counting;

#[test]
fn singing_renders_without_allocating() {
    // 組み込みの声の切り替え・声の値の途中の変更（`oq`・`high` も）・歌詞（濁音・拗音・ん・っ も）・
    // つないだ音・休符・音量
    let src = "#synth voice\n\
         A t140 @1 o4 l8 [c d e & f e d c r]4 %oq=70 %vib=60 %high=80 [c e g]4 @2 [g e c]4\n\
         B @0 o3 v10 l4 [c g e c]4 %tract=110 %smooth=100 [c d]4\n\
         #lyrics A かえるの うた らー がっこう きゃんぱす しんぶん じゃっじ あっ\n\
         #lyrics B ka e ru no u ta ga zubotto nn'";
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.iter().all(|d| !d.is_error()), "{diags:?}");
    let mut p = pikopiko::synth::player(Arc::new(song.unwrap()), 48_000);
    let mut buf = vec![[0.0f32; 2]; 256];
    let n = allocations(|| {
        for _ in 0..2000 {
            p.render(&mut buf);
        }
    });
    assert_eq!(n, 0, "render() の中で {n} 回確保した");
}
