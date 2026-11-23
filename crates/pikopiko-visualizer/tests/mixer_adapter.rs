#![cfg(feature = "mixer")]
//! 本体のミキサーの出力を読む口（`pikopiko_visualizer::mixer`）が、出した音をバーとメーターに届けること。

use std::sync::Arc;

use pikopiko::compile;
use pikopiko::player::mixer::mixer;
use pikopiko_visualizer::mixer::{feed_analyzer, feed_meter};
use pikopiko_visualizer::{Analyzer, Config, Meter, FFT_SIZE};

const SR: u32 = 48_000;

#[test]
fn output_reaches_the_bars_and_the_meter() {
    let (mut handle, mut m) = mixer(SR);
    let song = Arc::new(compile("A t120 o2 l4 cccc").unwrap());
    handle.play_looped(song).unwrap();
    let mut out = vec![[0.0f32; 2]; 12_000];
    m.process_stereo(&mut out);

    let mut analyzer = Analyzer::new(SR, Config::default());
    let mut meter = Meter::default();
    let mut scratch = vec![0.0f32; FFT_SIZE];
    feed_analyzer(&mut analyzer, &handle, &mut scratch, 1.0 / 60.0);
    feed_meter(&mut meter, &handle, 1.0 / 60.0);
    assert!(analyzer.is_active(), "鳴らした音がバーに出る");
    assert!(meter.is_active(), "鳴らした音がメーターに出る");

    // ピークは読むと戻る：何も出さずに読み直すと、保持した値が落ちていくだけ
    let before = meter.held();
    feed_meter(&mut meter, &handle, 0.1);
    assert!(meter.held()[0] < before[0]);
}

#[test]
fn nothing_played_stays_silent() {
    let (handle, _m) = mixer(SR);
    let mut analyzer = Analyzer::new(SR, Config::default());
    let mut meter = Meter::default();
    let mut scratch = vec![0.0f32; FFT_SIZE];
    feed_analyzer(&mut analyzer, &handle, &mut scratch, 1.0 / 60.0);
    feed_meter(&mut meter, &handle, 1.0 / 60.0);
    assert!(!analyzer.is_active());
    assert!(!meter.is_active());
}

#[test]
fn beats_follow_the_song_position_and_markers() {
    use pikopiko_visualizer::mixer::{beat_clock, feed_beats};
    use pikopiko_visualizer::BeatTracker;

    let (mut handle, mut m) = mixer(SR);
    // 120 BPM の 3/4 拍子：1 拍 0.5 秒、1 小節 1.5 秒。2 小節目の頭にマーカー
    let song = Arc::new(compile("#meter 3/4\nA t120 o4 l4 ccc @mark b ccc ccc").unwrap());
    let clock = beat_clock(&song);
    assert_eq!(clock.beats_per_bar(), 3);
    assert_eq!(clock.sections(), 1);
    let id = handle.play(song).unwrap();
    let mut tracker = BeatTracker::new(clock);

    // 描画のブロックを進めるたびに読む（最初の読み取りでは光らない）
    let mut out = vec![[0.0f32; 2]; SR as usize / 10];
    m.process_stereo(&mut out);
    let f = feed_beats(&mut tracker, &handle, id, 0.1).unwrap();
    assert_eq!((f.position.bar, f.position.beat), (0, 0));
    assert_eq!(f.position.section, None);
    assert!(!f.beat_started);

    // 0.6 秒のところ（1 拍目を過ぎた）
    let mut out = vec![[0.0f32; 2]; SR as usize / 2];
    m.process_stereo(&mut out);
    let f = feed_beats(&mut tracker, &handle, id, 0.5).unwrap();
    assert_eq!(f.position.beat, 1);
    assert!(f.beat_started && !f.bar_started);

    // 1.6 秒のところ（2 小節目に入り、マーカーを通った）
    let mut out = vec![[0.0f32; 2]; SR as usize];
    m.process_stereo(&mut out);
    let f = feed_beats(&mut tracker, &handle, id, 1.0).unwrap();
    assert_eq!(f.position.bar, 1);
    assert!(f.bar_started && f.section_changed);
    assert_eq!(f.position.section, Some(0));

    // 取り除かれた曲は読めない
    handle.stop_all().unwrap();
    m.process_stereo(&mut out);
    assert!(feed_beats(&mut tracker, &handle, id, 0.1).is_none());
}

#[test]
fn latency_is_read_from_the_output_side_and_applied_to_a_delay() {
    use pikopiko_visualizer::mixer::sync_delay;
    use pikopiko_visualizer::Delay;
    use std::time::Duration;

    let (handle, m) = mixer(SR);
    let mut delay: Delay<u32> = Delay::new(0.0);
    sync_delay(&mut delay, &handle);
    assert_eq!(delay.delay(), 0.0, "知らされるまでは遅れなし");
    m.report_output_latency(Duration::from_millis(40));
    sync_delay(&mut delay, &handle);
    assert!((delay.delay() - 0.04).abs() < 1e-4);
}

#[test]
fn track_chords_and_note_ends_reach_the_board() {
    use pikopiko::player::TrackActivity;
    use pikopiko_visualizer::mixer::feed_tracks;
    use pikopiko_visualizer::TrackBoard;

    let (mut handle, mut m) = mixer(SR);
    let id = handle
        .play(Arc::new(compile("A t120 o4 l8 q4 cd").unwrap()))
        .unwrap();
    let mut board = TrackBoard::new();
    let mut scratch = [TrackActivity::default(); 8];
    let mut out = vec![[0.0f32; 2]; 400];
    m.process_stereo(&mut out);
    feed_tracks(&mut board, &handle, id, &mut scratch, 1.0 / 60.0);
    assert_eq!(board.tracks().len(), 1);
    assert_eq!(board.tracks()[0].chord_len, 1);
    // 2 つ目の音まで進めると、前の音からの動きと、1 つ目の音の終わりが出る
    let mut out = vec![[0.0f32; 2]; SR as usize / 4];
    m.process_stereo(&mut out);
    feed_tracks(&mut board, &handle, id, &mut scratch, 1.0 / 60.0);
    let v = board.tracks()[0];
    assert_eq!(v.jump, 2, "c → d");
    assert_eq!(v.release, 1.0);
}

#[test]
fn a_long_window_reads_the_stream_and_pads_the_start() {
    let (mut handle, mut m) = mixer(SR);
    let song = Arc::new(compile("A t120 o3 l4 cccc").unwrap());
    handle.play_looped(song).unwrap();

    let cfg = Config {
        fft_size: 8192,
        ..Config::default()
    };
    let mut analyzer = Analyzer::new(SR, cfg);
    assert_eq!(analyzer.window_len(), 8192);
    let mut scratch = vec![0.0f32; 2 * analyzer.window_len()];

    // まだ窓の長さに届かない音（0.1 秒）でも、前を 0 にして読める
    let mut out = vec![[0.0f32; 2]; 4_800];
    m.process_stereo(&mut out);
    feed_analyzer(&mut analyzer, &handle, &mut scratch, 1.0 / 60.0);
    assert!(analyzer.is_active(), "短い間でも鳴った音が出る");

    // 十分に鳴らしたら、短い窓と同じ曲の低音が見える
    for _ in 0..12 {
        let mut out = vec![[0.0f32; 2]; 4_800];
        m.process_stereo(&mut out);
        feed_analyzer(&mut analyzer, &handle, &mut scratch, 1.0 / 60.0);
    }
    assert!(analyzer.bands()[0] > 0.1, "{:?}", analyzer.bands());

    // 置き場が足りなければ落ちる（窓の 2 倍が要る）
    let mut small = vec![0.0f32; analyzer.window_len()];
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (h, _m) = mixer(SR);
        let mut a = Analyzer::new(SR, cfg);
        feed_analyzer(&mut a, &h, &mut small, 1.0 / 60.0);
    }));
    assert!(r.is_err());
}

#[test]
fn a_stereo_spectrum_reads_both_sides_and_pads_a_long_window() {
    use pikopiko_visualizer::mixer::feed_stereo_spectrum;
    use pikopiko_visualizer::StereoSpectrum;

    let (mut handle, mut m) = mixer(SR);
    let song = Arc::new(compile("A t120 o3 l4 cccc").unwrap());
    handle.play_looped(song).unwrap();
    let mut out = vec![[0.0f32; 2]; 12_000];
    m.process_stereo(&mut out);

    // 既定の窓（波形をそのまま読む）
    let mut spec = StereoSpectrum::new(SR, Config::default());
    let mut l = vec![0.0f32; spec.window_len()];
    let mut r = vec![0.0f32; spec.window_len()];
    feed_stereo_spectrum(&mut spec, &handle, &mut l, &mut r, 1.0 / 60.0);
    assert!(spec.is_active(), "鳴らした音が左右のバーに出る");
    // パン中央の音は、左右が同じ強さ
    assert!(spec.balance().iter().all(|b| b.abs() < 0.05));

    // SCOPE_LEN を超える窓（音の流れから読む）。まだ足りない前の部分は 0 で、止まらない
    let config = Config {
        fft_size: 8192,
        ..Config::default()
    };
    let mut spec = StereoSpectrum::new(SR, config);
    let mut l = vec![0.0f32; 8192];
    let mut r = vec![0.0f32; 8192];
    feed_stereo_spectrum(&mut spec, &handle, &mut l, &mut r, 1.0 / 60.0);
    assert!(spec.is_active());
}
