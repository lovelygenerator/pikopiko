//! 本体のミキサーの出力を読んで、[`Analyzer`]・[`Meter`] に渡す薄い口（`mixer` 機能）。
//!
//! ミキサーの `scope`（最新の波形）と `take_peak`（読むと戻るピーク）は、画面のスレッドから
//! ロックなしで読める。ここでは読み方（長さ・順序）を合わせるだけで、計算は [`Analyzer`]・[`Meter`] が行う。
//! 本体のミキサーを使わないアプリは、この口を使わず、波形とピークを自分で渡す。

use pikopiko::player::mixer::{MixerHandle, SoundId, MAX_TRACK_ACTIVITY, SCOPE_LEN};
use pikopiko::player::TrackActivity;
use pikopiko::{Song, PPQ};

use crate::{
    Analyzer, BeatClock, BeatFrame, BeatTracker, Delay, Loudness, Meter, Stereo, StereoSpectrum,
    TrackBoard, TrackSample, FFT_SIZE,
};

// 窓の長さは、ミキサーが残す波形の長さを超えない
const _: () = assert!(FFT_SIZE <= SCOPE_LEN);

/// 出力の最新の波形で `analyzer` を進める。`scratch` は読むための置き場（毎回確保しないよう、呼び出し側が持つ）。
///
/// 窓の長さ（[`Analyzer::window_len`]）が [`SCOPE_LEN`] 以下なら、波形をそのまま読む（`scratch` の長さは窓の長さ以上）。
/// それより長い窓（[`Config::fft_size`](crate::Config::fft_size) を大きくしたとき）は、ミキサーの音の流れ
/// （[`MixerHandle::read_since`]）から最新の分を左右で読んで平均する。左右の置き場が要るので、`scratch` の長さは
/// 窓の長さの 2 倍以上。まだ窓の長さだけ音が出ていない間は、足りない前の部分を 0 にする。
///
/// # Panics
///
/// `scratch` が上の長さに足りないとき。
pub fn feed_analyzer(analyzer: &mut Analyzer, mixer: &MixerHandle, scratch: &mut [f32], dt: f32) {
    let n = analyzer.window_len();
    if n <= SCOPE_LEN {
        let wave = &mut scratch[..n];
        mixer.scope(wave);
        analyzer.update(wave, dt);
        return;
    }
    let (left, right) = scratch[..2 * n].split_at_mut(n);
    let since = mixer.tap_cursor().saturating_sub(n as u64);
    let read = mixer.read_since(since, left, right);
    // 読めた分（古い順）の平均を、窓の末尾（新しい側）にそろえる。残りの前の部分は 0
    let frames = read.frames.min(n);
    let pad = n - frames;
    for i in (0..frames).rev() {
        left[pad + i] = (left[i] + right[i]) * 0.5;
    }
    left[..pad].fill(0.0);
    analyzer.update(left, dt);
}

/// 出力の最新の左右の波形で `spectrum`（左右別のスペクトラム）を進める。`left`・`right` は読むための置き場で、
/// 長さは窓の長さ（[`StereoSpectrum::window_len`]）以上。毎回確保しないよう、呼び出し側が持つ。
///
/// 窓が [`SCOPE_LEN`] 以下なら最新の波形を読み、それより長い窓は音の流れ（[`MixerHandle::read_since`]）から
/// 最新の分を読む。まだ窓の長さだけ音が出ていない間は、足りない前の部分を 0 にする（[`feed_analyzer`] と同じ）。
///
/// # Panics
///
/// `left`・`right` が窓の長さに足りないとき。
pub fn feed_stereo_spectrum(
    spectrum: &mut StereoSpectrum,
    mixer: &MixerHandle,
    left: &mut [f32],
    right: &mut [f32],
    dt: f32,
) {
    let n = spectrum.window_len();
    let (l, r) = (&mut left[..n], &mut right[..n]);
    if n <= SCOPE_LEN {
        mixer.scope_stereo(l, r);
    } else {
        let since = mixer.tap_cursor().saturating_sub(n as u64);
        let read = mixer.read_since(since, l, r);
        // 読めた分（古い順）を窓の末尾（新しい側）にそろえる。残りの前の部分は 0
        let frames = read.frames.min(n);
        let pad = n - frames;
        l.copy_within(..frames, pad);
        r.copy_within(..frames, pad);
        l[..pad].fill(0.0);
        r[..pad].fill(0.0);
    }
    spectrum.update(l, r, dt);
}

/// 前に呼んでから出たピークで `meter` を進める（ピークは読むと 0 に戻る）。
pub fn feed_meter(meter: &mut Meter, mixer: &MixerHandle, dt: f32) {
    meter.update(mixer.take_peak(), dt);
}

/// 出力の最新の左右の波形で `stereo` を進める。`left`・`right` は読むための置き場（長さは好きでよいが、
/// 読めるのは [`SCOPE_LEN`] まで。毎回確保しないよう、呼び出し側が持つ）。
pub fn feed_stereo(
    stereo: &mut Stereo,
    mixer: &MixerHandle,
    left: &mut [f32],
    right: &mut [f32],
    dt: f32,
) {
    mixer.scope_stereo(left, right);
    stereo.update(left, right, dt);
}

/// 出力の音の流れを、前に読んだ所から今までぜんぶ `loudness` に渡す。`cursor` は呼び出し側が持つ
/// 読み進めた位置（最初は [`MixerHandle::tap_cursor`] の値か 0）。`left`・`right` は読むための置き場
/// （長さは好きでよい。長いほど回数が減る）。
///
/// 画面の更新が遅れて、ミキサーの音の輪（[`STREAM_LEN`](pikopiko::player::mixer::STREAM_LEN)）から消えてしまった音は読めない。その数を
/// 返す（普通は 0。0 でないときの統合ラウドネスは、その分の時間が詰まった値になる）。
/// `loudness` のサンプルレートは、ミキサーの [`MixerHandle::sample_rate`] に合わせて作る。
pub fn feed_loudness(
    loudness: &mut Loudness,
    mixer: &MixerHandle,
    cursor: &mut u64,
    left: &mut [f32],
    right: &mut [f32],
) -> u64 {
    let mut missed = 0;
    loop {
        let rd = mixer.read_since(*cursor, left, right);
        missed += rd.missed;
        *cursor = rd.next;
        if rd.frames == 0 {
            return missed;
        }
        loudness.process(&left[..rd.frames], &right[..rd.frames]);
    }
}

/// 鳴らしている曲 `id` のトラックごとの発音の状態で `board` を進める。`scratch` は読むための置き場
/// （長さがトラックの数の上限になる。[`MAX_TRACK_ACTIVITY`] あれば全部読める）。
/// 取り除かれた曲では、トラックなしの状態になる。
pub fn feed_tracks(
    board: &mut TrackBoard,
    mixer: &MixerHandle,
    id: SoundId,
    scratch: &mut [TrackActivity],
    dt: f32,
) {
    let n = mixer.track_activity(id, scratch);
    // 上限は決まっている（MAX_TRACK_ACTIVITY）ので、確保せずに置き場を用意する
    let mut samples = [TrackSample::default(); MAX_TRACK_ACTIVITY];
    for (s, a) in samples.iter_mut().zip(&scratch[..n]) {
        *s = TrackSample {
            sounding: a.sounding,
            key: a.key,
            volume: a.volume,
            note_ons: a.note_ons,
            chord_len: a.chord_len,
            chord_pcs: a.chord_pcs,
            note_offs: a.note_offs,
        };
    }
    board.update(&samples[..n.min(MAX_TRACK_ACTIVITY)], dt);
}

/// 曲の拍子とマーカーから、再生位置を拍・小節・セクションに直す表を作る。
///
/// 1 拍の長さは曲の拍子（`#meter`、既定 4/4）から、セクションの区切りはマーカー（`@mark`）の位置から決まる。
/// テンポが途中で変わっても、位置は tick（音楽上の長さ）で数えるので影響しない。
pub fn beat_clock(song: &Song) -> BeatClock {
    BeatClock::new(
        song.meter.beat_ticks(PPQ),
        u32::from(song.meter.num),
        song.markers.iter().map(|m| m.tick),
    )
}

/// 鳴らしている曲 `id` の再生位置で `tracker` を進める。取り除かれた曲・まだオーディオスレッドに渡って
/// いない曲は `None`（`tracker` は変えない）。位置はミキサーが描画ブロックごとに公開する値なので、
/// 画面のフレームより粗いことがある（[`BeatTracker`] の説明を見る）。
pub fn feed_beats(
    tracker: &mut BeatTracker,
    mixer: &MixerHandle,
    id: SoundId,
    dt: f32,
) -> Option<BeatFrame> {
    let tick = mixer.position(id)?;
    Some(tracker.update(tick, dt))
}

/// 出力デバイスの遅れ（[`MixerHandle::output_latency_secs`]）を `delay` に反映する。表示を耳に合わせるため、
/// 画面のフレームごと（`push` の前）に呼ぶ。デバイスの遅れはバッファの設定で変わることがあるので、毎回読み直す。
pub fn sync_delay<T>(delay: &mut Delay<T>, mixer: &MixerHandle) {
    delay.set_delay(mixer.output_latency_secs());
}
