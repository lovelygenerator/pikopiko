//! 表示を音に合わせるための遅れ。
//!
//! なぜ必要か：ミキサーの波形・ピーク・発音の状態は「機器へ渡した」時点の値で、スピーカーから実際に
//! 音が出るのはデバイスの遅れ（バッファの大きさなど。`MixerHandle::output_latency_secs`）だけ後になる。
//! そのまま描くと、映像が耳より先に出る。分析の結果（[`FrameSnapshot`]・[`TrackView`](crate::TrackView) の列・
//! [`BeatFrame`](crate::BeatFrame) など）を [`Delay`] に入れ、遅れの秒数だけ前のものを取り出して描くと合う。
//!
//! 時間は呼び出し側が渡す（内部で時計を読まない）。値は複製して持つので、重い値は描く側で必要な項目だけに
//! してから入れる。

use std::collections::VecDeque;

use crate::{Frame, BANDS, PITCH_CLASSES};

/// 遅れの上限（秒）。これより長い指定は収める（履歴が増え続けないように）。
pub const MAX_DELAY_SECS: f32 = 1.0;

/// 値を遅れさせて返す履歴。`push` で新しい値を足し、`get` で `delay` 秒前の値を読む。
#[derive(Debug, Clone)]
pub struct Delay<T> {
    delay: f32,
    /// 経過時間の合計（秒）。
    now: f64,
    /// 古い順の（入れた時刻, 値）。
    items: VecDeque<(f64, T)>,
}

impl<T> Delay<T> {
    /// `delay` 秒遅らせる履歴を作る（負・非有限は 0、[`MAX_DELAY_SECS`] を超える分は収める）。
    pub fn new(delay: f32) -> Self {
        Delay {
            delay: clamp_delay(delay),
            now: 0.0,
            items: VecDeque::new(),
        }
    }

    /// 遅れの秒数。
    pub fn delay(&self) -> f32 {
        self.delay
    }

    /// 遅れの秒数を変える（出力デバイスの遅れが分かったとき・変わったとき）。
    pub fn set_delay(&mut self, delay: f32) {
        self.delay = clamp_delay(delay);
    }

    /// 時間を `dt` 秒進めて、その時刻の値 `value` を足す。`dt` が 0 以下・非有限なら時間は進めない
    /// （値は足す）。
    pub fn push(&mut self, dt: f32, value: T) {
        if dt.is_finite() && dt > 0.0 {
            self.now += dt as f64;
        }
        self.items.push_back((self.now, value));
        // 取り出す時刻（いまの遅れより前）に届いたものより古い履歴は、1 つ残して捨てる
        let due = self.now - self.delay as f64;
        while self.items.len() >= 2 && self.items[1].0 <= due {
            self.items.pop_front();
        }
    }

    /// `delay` 秒前の値。まだその時間が経っていない（履歴が足りない）間は `None`。
    pub fn get(&self) -> Option<&T> {
        let due = self.now - self.delay as f64;
        self.items
            .iter()
            .rev()
            .find(|(t, _)| *t <= due)
            .map(|(_, v)| v)
    }

    /// 履歴を空にする（曲を変えたときなど）。
    pub fn clear(&mut self) {
        self.items.clear();
        self.now = 0.0;
    }
}

fn clamp_delay(d: f32) -> f32 {
    if d.is_finite() {
        d.clamp(0.0, MAX_DELAY_SECS)
    } else {
        0.0
    }
}

/// [`Frame`] の複製（借用ではなく持つ形）。[`Delay`] に入れて遅らせるときに使う。
#[derive(Debug, Clone, PartialEq, Default)]
#[non_exhaustive]
pub struct FrameSnapshot {
    /// [`Frame::bars`] と同じ。
    pub bars: Vec<f32>,
    /// [`Frame::peaks`] と同じ。
    pub peaks: Vec<f32>,
    /// [`Frame::pulse`] と同じ。
    pub pulse: f32,
    /// [`Frame::bands`] と同じ。
    pub bands: [f32; BANDS],
    /// [`Frame::hits`] と同じ。
    pub hits: [f32; BANDS],
    /// [`Frame::onsets`] と同じ。遅らせても、取り出されるまで 1 回だけ立つ（遅れた先で 1 回ずつ読む）。
    pub onsets: [bool; BANDS],
    /// [`Frame::centroid`] と同じ。
    pub centroid: f32,
    /// [`Frame::flux`] と同じ。
    pub flux: f32,
    /// [`Frame::chroma`] と同じ。
    pub chroma: [f32; PITCH_CLASSES],
}

crate::with_setters!(impl FrameSnapshot {
    with_bars => bars: Vec<f32>,
    with_peaks => peaks: Vec<f32>,
    with_pulse => pulse: f32,
    with_bands => bands: [f32; BANDS],
    with_hits => hits: [f32; BANDS],
    with_onsets => onsets: [bool; BANDS],
    with_centroid => centroid: f32,
    with_flux => flux: f32,
    with_chroma => chroma: [f32; PITCH_CLASSES],
});

impl Frame<'_> {
    /// 値を複製して持つ形にする（遅らせて使うとき）。
    pub fn to_snapshot(&self) -> FrameSnapshot {
        FrameSnapshot {
            bars: self.bars.to_vec(),
            peaks: self.peaks.to_vec(),
            pulse: self.pulse,
            bands: self.bands,
            hits: self.hits,
            onsets: self.onsets,
            centroid: self.centroid,
            flux: self.flux,
            chroma: self.chroma,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_appears_after_the_delay_and_not_before() {
        let mut d = Delay::new(0.1);
        d.push(0.0, 1);
        assert_eq!(d.get(), None, "まだ遅れの分が経っていない");
        d.push(0.05, 2);
        assert_eq!(d.get(), None);
        d.push(0.05, 3);
        assert_eq!(d.get(), Some(&1), "0.1 秒前の値");
        d.push(0.05, 4);
        assert_eq!(d.get(), Some(&2));
        d.push(0.05, 5);
        assert_eq!(d.get(), Some(&3));
    }

    #[test]
    fn zero_delay_returns_the_latest() {
        let mut d = Delay::new(0.0);
        d.push(0.016, "a");
        assert_eq!(d.get(), Some(&"a"));
        d.push(0.016, "b");
        assert_eq!(d.get(), Some(&"b"));
    }

    #[test]
    fn history_stays_bounded() {
        let mut d = Delay::new(0.1);
        for i in 0..10_000 {
            d.push(0.016, i);
        }
        assert!(d.items.len() < 16, "{}", d.items.len());
        assert!(d.get().is_some());
    }

    #[test]
    fn delay_is_clamped_and_can_change() {
        assert_eq!(Delay::<u8>::new(-1.0).delay(), 0.0);
        assert_eq!(Delay::<u8>::new(f32::NAN).delay(), 0.0);
        assert_eq!(Delay::<u8>::new(60.0).delay(), MAX_DELAY_SECS);
        let mut d = Delay::new(0.5);
        for i in 0..40 {
            d.push(0.016, i);
        }
        d.set_delay(0.0);
        assert_eq!(d.get(), Some(&39), "遅れを 0 にすればすぐ最新");
    }

    #[test]
    fn bad_dt_does_not_move_time_and_clear_restarts() {
        let mut d = Delay::new(0.05);
        d.push(f32::NAN, 1);
        d.push(-1.0, 2);
        assert_eq!(d.get(), None);
        d.push(0.1, 3);
        assert_eq!(d.get(), Some(&2), "時間が進んでいなかった 2 つのうち後ろ");
        d.clear();
        assert_eq!(d.get(), None);
    }

    #[test]
    fn frame_snapshot_copies_every_field() {
        use crate::{Analyzer, Config, FFT_SIZE};
        let mut a = Analyzer::new(48_000, Config::default());
        a.update(&vec![0.5f32; FFT_SIZE], 1.0 / 60.0);
        let f = a.frame();
        let s = f.to_snapshot();
        assert_eq!(s.bars, f.bars);
        assert_eq!(s.peaks, f.peaks);
        assert_eq!(
            (s.pulse, s.bands, s.hits, s.onsets),
            (f.pulse, f.bands, f.hits, f.onsets)
        );
    }
}
