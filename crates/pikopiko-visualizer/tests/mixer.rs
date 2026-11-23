#![cfg(feature = "mixer")]
//! 本体のミキサーを実際に鳴らして、アダプタが読める形で値を渡すことを確かめる。

use std::sync::Arc;

use pikopiko::player::mixer::{mixer, MAX_TRACK_ACTIVITY};
use pikopiko::player::TrackActivity;
use pikopiko::{compile, Song};
use pikopiko_visualizer::mixer::{feed_loudness, feed_stereo, feed_tracks};
use pikopiko_visualizer::{Loudness, Stereo, TrackBoard};

const SR: u32 = 48_000;

fn song(src: &str) -> Arc<Song> {
    Arc::new(compile(src).unwrap())
}

#[test]
fn stereo_loudness_and_tracks_follow_playback() {
    let (mut h, mut m) = mixer(SR);
    let id = h.play(song("A o4 l4 cdef\nB o3 l4 gggg")).unwrap();

    let mut loud = Loudness::new(h.sample_rate());
    let mut cursor = h.tap_cursor();
    let mut stereo = Stereo::new();
    let mut board = TrackBoard::new();
    let (mut l, mut r) = (vec![0.0f32; 1024], vec![0.0f32; 1024]);
    let mut acts = [TrackActivity::default(); MAX_TRACK_ACTIVITY];

    // 画面のフレーム（60fps）ごとに音を出して読む。3 秒分
    let mut block = vec![[0.0f32; 2]; (SR / 60) as usize];
    let mut missed = 0;
    let (mut tracks_mid, mut corr_mid) = (0, 0.0);
    for frame in 0..180 {
        m.process_stereo(&mut block);
        feed_stereo(&mut stereo, &h, &mut l, &mut r, 1.0 / 60.0);
        missed += feed_loudness(&mut loud, &h, &mut cursor, &mut l, &mut r);
        feed_tracks(&mut board, &h, id, &mut acts, 1.0 / 60.0);
        if frame == 30 {
            (tracks_mid, corr_mid) = (board.tracks().len(), stereo.frame().correlation);
        }
    }
    assert_eq!(missed, 0, "毎フレーム読めば取りこぼさない");
    assert_eq!(cursor, h.tap_cursor(), "追いついている");
    assert!(loud.levels().momentary.is_finite(), "音が出ている");
    assert!(corr_mid != 0.0, "鳴っている間は相関が出る");
    assert_eq!(tracks_mid, 2, "鳴っている間は 2 トラック");
    assert!(
        board.tracks().is_empty(),
        "曲が終わって取り除かれたあとはトラックなし"
    );
}

#[test]
fn loudness_reads_the_same_samples_as_the_output() {
    // 出した音を直接 Loudness に渡した結果と、アダプタ経由の結果が一致する
    let (mut h, mut m) = mixer(SR);
    h.play(song("A o4 l4 cdefgabc")).unwrap();
    let mut direct = Loudness::new(SR);
    let mut via = Loudness::new(SR);
    let mut cursor = 0;
    let (mut l, mut r) = (vec![0.0f32; 700], vec![0.0f32; 700]);
    let mut block = vec![[0.0f32; 2]; 1000];
    for _ in 0..60 {
        m.process_stereo(&mut block);
        let (a, b): (Vec<f32>, Vec<f32>) = block.iter().map(|f| (f[0], f[1])).unzip();
        direct.process(&a, &b);
        feed_loudness(&mut via, &h, &mut cursor, &mut l, &mut r);
    }
    assert_eq!(direct.levels(), via.levels());
}
