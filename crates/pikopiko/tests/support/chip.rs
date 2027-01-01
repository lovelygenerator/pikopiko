//! チップの音源のテスト（`apu2a03.rs`・`dmg.rs`・`fm4.rs`・`scc.rs`・`sn76489.rs`）が共有する補助：
//! 診断のコードだけを集める [`codes`]、曲にできたかを `Result` で返す [`compile`]、`Player` で書き出す [`render`]。
//!
//! 何のためにあるか：どのテストも同じ形の補助を写していたので、1 つにまとめた。テストは確保を数える
//! アロケータ（`#[global_allocator]`、実行ファイルに 1 つしか置けない）を使うので別の実行ファイルのままにし、
//! `#[path]` でこのファイルを読み込む。録音を長く鳴らす `pcm.rs` は書き出しの長さの上限が違うので、
//! 自分の補助を持つ。

// 読み込む実行ファイルによっては使わない補助がある
#![allow(dead_code)]

use std::sync::Arc;

use pikopiko::synth::{compile as compile_all, player};
use pikopiko::Song;

/// 全部の音源で翻訳したときの診断のコード（警告も含む）。
pub fn codes(src: &str) -> Vec<&'static str> {
    compile_all(src).1.iter().map(|d| d.code).collect()
}

/// 全部の音源で翻訳する。曲にできなければ診断のコードを返す。
pub fn compile(src: &str) -> Result<Song, Vec<&'static str>> {
    match compile_all(src) {
        (Some(song), _) => Ok(song),
        (None, d) => Err(d.iter().map(|d| d.code).collect()),
    }
}

/// `Player` で 512 フレームずつ、曲の終わりまで（長くても 20 秒）書き出す（左右のサンプル）。
/// バッファの大きさは、バイナリの `Sequencer` と比べるテストの前提（同じ区切りで鳴らす）。
pub fn render(song: &Arc<Song>, rate: u32) -> Vec<[f32; 2]> {
    let mut p = player(song.clone(), rate);
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 512];
    while !p.is_finished() && out.len() < rate as usize * 20 {
        p.render(&mut buf);
        out.extend_from_slice(&buf);
    }
    out
}
