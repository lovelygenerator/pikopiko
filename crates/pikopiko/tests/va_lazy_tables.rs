//! ウェーブテーブルの表は、使う曲だけが作る。表はプロセスで共有するので、このファイルのテストは
//! 1 つだけにして（テストのバイナリは別のプロセスになる）、順番に確かめる。
#![cfg(feature = "va")]

use pikopiko::synth::va::wavetables_built;
use std::sync::Arc;

fn render(src: &str) -> Vec<[f32; 2]> {
    let (song, diags) = pikopiko::synth::compile(src);
    assert!(diags.is_empty(), "{diags:?}");
    pikopiko::synth::render(&song.unwrap(), 48_000, 0)
}

#[test]
fn tables_are_built_only_by_songs_that_use_them() {
    assert!(!wavetables_built());
    // 使わない曲：作らない
    let plain = render("#synth va\nA t140 @1 o4 c4 d4\nB @3 o3 l8 c g\n");
    assert!(plain.iter().any(|f| f[0] != 0.0));
    assert!(!wavetables_built(), "使わない曲が表を作った");

    // 使う曲：再生の前（`Player` を作るとき）に作る
    let (song, diags) = pikopiko::synth::compile("#synth va\nA t140 @13 %wt=2 o4 c4 e4\n");
    assert!(diags.is_empty(), "{diags:?}");
    let song = Arc::new(song.unwrap());
    let player = pikopiko::synth::player(song, 48_000);
    assert!(wavetables_built(), "使う曲の表が再生の前に作られていない");
    drop(player);
}
