//! 書き出した音のハッシュ。音が変わっていないことを見張るテストと道具が共有する。
//!
//! 何のためにあるか：音源の音が変わっていないことを、書き出したサンプルのビット列の 1 つの値で見張るため。
//! 使うのは、チップの音源のテスト（`fm4.rs`・`pcm.rs`・`dmg.rs`・`apu2a03.rs`・`scc.rs`・`sn76489.rs`）、
//! `va` の決定性のテスト（`va/determinism.rs`）、`sfx-hd` の決定性のテスト
//! （`integration/sfx_hd_determinism.rs`）、整理の前後を比べる道具（`examples/sound_hash.rs`）。
//! どれも別の実行ファイルなので、`#[path]` でこのファイルを読み込む（同じ式を写さない）。
//!
//! 約束：式（FNV-1a、64 ビット、サンプルは `f32` のビット列のリトルエンディアン）を変えると、
//! テストに書いた期待値と前に保存した道具の出力がすべて変わる。変えない。

// 読み込む実行ファイルによっては片方しか使わない
#![allow(dead_code)]

/// 書き出した音（左右のサンプル）のビット列を FNV-1a（64 ビット）でまとめる。
pub fn hash(pcm: &[[f32; 2]]) -> u64 {
    hash_bytes(pcm.iter().flatten().flat_map(|s| s.to_bits().to_le_bytes()))
}

/// バイト列を FNV-1a（64 ビット）でまとめる（音の代わりに、生成したパラメータの文などを見張るとき）。
pub fn hash_bytes(bytes: impl IntoIterator<Item = u8>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}
