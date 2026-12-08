//! 拍・小節・セクションの位置と、その切り替わりの印。
//!
//! なぜ必要か：足音を拍に合わせる、小節の頭で大きく動く、マーカー（`@mark`）で区切られた
//! セクションごとに動きや色を変える、といった「曲の進み方」に合わせた表現は、波形の分析（[`Analyzer`](crate::Analyzer)）
//! からは取れない。再生役が知っている再生位置（tick）と拍子から、描く側がそのまま使える値にする。
//!
//! 入力は再生位置（tick）・1 拍の tick 数・1 小節の拍の数・マーカーの位置だけで、本体のミキサーを使わない
//! アプリも自分で渡せる（`mixer` 機能は [`crate::mixer::beat_clock`]・[`crate::mixer::feed_beats`] で本体の曲と
//! ミキサーから作る）。時間は呼び出し側が渡す（内部で時計を読まない）。
//!
//! **位置の細かさ**：ミキサーの再生位置は描画ブロック（数ミリ秒〜数十ミリ秒）ごとに進む。画面のフレームより
//! 粗いことがあるので、位相（[`BeatPosition::beat_phase`]）は階段状に進みうる。滑らかさが要るときは、描く側で
//! 拍の頭の印（[`BeatFrame::beat_flash`]）の減衰など、時間で進む値を使う。

/// 拍子とマーカーから、再生位置（tick）を拍・小節・セクションに直すための表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatClock {
    beat_ticks: u64,
    beats_per_bar: u32,
    /// 昇順のマーカーの位置（tick）。
    markers: Vec<u64>,
}

/// ある再生位置の、拍・小節・セクションでの位置。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct BeatPosition {
    /// 小節の番号（0 始まり）。
    pub bar: u32,
    /// 小節の中の拍の番号（0 始まり）。
    pub beat: u32,
    /// 拍の中の位置（0 以上 1 未満）。
    pub beat_phase: f32,
    /// 小節の中の位置（0 以上 1 未満）。
    pub bar_phase: f32,
    /// いまのセクション（通り過ぎたマーカーのうち最後のものの番号。最初のマーカーより前は `None`）。
    /// 番号は `markers` を昇順にした並びの添字。
    pub section: Option<usize>,
}

crate::with_setters!(impl BeatPosition {
    with_bar => bar: u32,
    with_beat => beat: u32,
    with_beat_phase => beat_phase: f32,
    with_bar_phase => bar_phase: f32,
    with_section => section: Option<usize>,
});

impl BeatClock {
    /// `beat_ticks`：1 拍の tick 数（0 は 1 として扱う）。`beats_per_bar`：1 小節の拍の数（0 は 1）。
    /// `markers`：マーカーの位置（tick。順不同でよい。同じ位置は 1 つにまとめる）。
    pub fn new(
        beat_ticks: u64,
        beats_per_bar: u32,
        markers: impl IntoIterator<Item = u64>,
    ) -> Self {
        let mut markers: Vec<u64> = markers.into_iter().collect();
        markers.sort_unstable();
        markers.dedup();
        BeatClock {
            beat_ticks: beat_ticks.max(1),
            beats_per_bar: beats_per_bar.max(1),
            markers,
        }
    }

    /// 1 拍の tick 数。
    pub fn beat_ticks(&self) -> u64 {
        self.beat_ticks
    }

    /// 1 小節の拍の数。
    pub fn beats_per_bar(&self) -> u32 {
        self.beats_per_bar
    }

    /// セクション（マーカー）の数。
    pub fn sections(&self) -> usize {
        self.markers.len()
    }

    /// 再生位置 `tick` の拍・小節・セクションでの位置。
    pub fn at(&self, tick: u64) -> BeatPosition {
        let total_beat = tick / self.beat_ticks;
        let bpb = self.beats_per_bar as u64;
        let beat = (total_beat % bpb) as u32;
        let beat_phase = (tick % self.beat_ticks) as f32 / self.beat_ticks as f32;
        BeatPosition {
            bar: u32::try_from(total_beat / bpb).unwrap_or(u32::MAX),
            beat,
            beat_phase,
            bar_phase: (beat as f32 + beat_phase) / self.beats_per_bar as f32,
            section: self.markers.partition_point(|&m| m <= tick).checked_sub(1),
        }
    }

    /// 次のセクション（マーカー）の頭までの tick 数（`tick` がちょうどマーカーの位置なら、その次まで）。
    /// 次がなければ `None`。ドロップなど、区切りの直前の演出を仕込むための先読み用。
    pub fn ticks_to_next_section(&self, tick: u64) -> Option<u64> {
        let i = self.markers.partition_point(|&m| m <= tick);
        self.markers.get(i).map(|&m| m - tick)
    }

    /// 通し番号の拍（曲の頭から数えた拍の番号）。
    fn total_beat(&self, tick: u64) -> u64 {
        tick / self.beat_ticks
    }
}

/// 拍の頭の印が消える速さ（秒）。
const BEAT_FLASH_SECS: f32 = 0.18;
/// 小節の頭の印が消える速さ（秒）。
const BAR_FLASH_SECS: f32 = 0.35;

/// [`BeatTracker::update`] の結果。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct BeatFrame {
    /// いまの位置。
    pub position: BeatPosition,
    /// 前の呼び出しから、拍の頭を通ったか（弾や光を 1 回だけ出す合図）。何拍もまとめて進んだときも 1 回。
    pub beat_started: bool,
    /// 前の呼び出しから、小節の頭を通ったか。
    pub bar_started: bool,
    /// 前の呼び出しから、セクションが変わったか（最初の呼び出しでは false）。
    pub section_changed: bool,
    /// 前の呼び出しより位置が戻ったか（ループ・マーカーへの移動・巻き戻し）。このときは頭の印は出さない。
    pub jumped: bool,
    /// 拍の頭で 1 になり、消えていく印（0〜1）。
    pub beat_flash: f32,
    /// 小節の頭で 1 になり、消えていく印（0〜1）。
    pub bar_flash: f32,
}

crate::with_setters!(impl BeatFrame {
    with_position => position: BeatPosition,
    with_beat_started => beat_started: bool,
    with_bar_started => bar_started: bool,
    with_section_changed => section_changed: bool,
    with_jumped => jumped: bool,
    with_beat_flash => beat_flash: f32,
    with_bar_flash => bar_flash: f32,
});

/// 再生位置を順に受け取り、拍・小節・セクションの切り替わりの印を作る。
#[derive(Debug, Clone)]
pub struct BeatTracker {
    clock: BeatClock,
    last_tick: Option<u64>,
    beat_flash: f32,
    bar_flash: f32,
}

impl BeatTracker {
    /// `clock` で位置を読む追跡を作る。
    pub fn new(clock: BeatClock) -> Self {
        BeatTracker {
            clock,
            last_tick: None,
            beat_flash: 0.0,
            bar_flash: 0.0,
        }
    }

    /// 位置の表。
    pub fn clock(&self) -> &BeatClock {
        &self.clock
    }

    /// 曲を変えたとき・最初から数え直すときに、表を差し替えて状態を戻す。
    pub fn set_clock(&mut self, clock: BeatClock) {
        *self = BeatTracker::new(clock);
    }

    /// 状態を戻す（表はそのまま）。次の呼び出しは「最初の呼び出し」として扱う。
    pub fn reset(&mut self) {
        self.last_tick = None;
        self.beat_flash = 0.0;
        self.bar_flash = 0.0;
    }

    /// いまの再生位置 `tick`（最新の位置）で進める。`dt` は前の呼び出しからの秒数。0 以下・非有限なら
    /// 印は減衰させず、位置と切り替わりだけを調べる。
    ///
    /// 最初の呼び出しでは、拍・小節・セクションの切り替わりの印は出さない（途中から見始めても光らない）。
    pub fn update(&mut self, tick: u64, dt: f32) -> BeatFrame {
        let position = self.clock.at(tick);
        if dt.is_finite() && dt > 0.0 {
            self.beat_flash *= (-dt / BEAT_FLASH_SECS).exp();
            self.bar_flash *= (-dt / BAR_FLASH_SECS).exp();
            if self.beat_flash < 0.002 {
                self.beat_flash = 0.0;
            }
            if self.bar_flash < 0.002 {
                self.bar_flash = 0.0;
            }
        }
        let mut frame = BeatFrame {
            position,
            ..BeatFrame::default()
        };
        if let Some(last) = self.last_tick {
            if tick < last {
                frame.jumped = true;
            } else {
                let (a, b) = (self.clock.total_beat(last), self.clock.total_beat(tick));
                if b != a {
                    frame.beat_started = true;
                    self.beat_flash = 1.0;
                    let bpb = self.clock.beats_per_bar as u64;
                    if b / bpb != a / bpb {
                        frame.bar_started = true;
                        self.bar_flash = 1.0;
                    }
                }
            }
            frame.section_changed = self.clock.at(last).section != position.section;
        }
        self.last_tick = Some(tick);
        frame.beat_flash = self.beat_flash;
        frame.bar_flash = self.bar_flash;
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 1 拍 100 tick・4 拍子・マーカーは 800（2 小節目の頭）と 1200
    fn clock() -> BeatClock {
        BeatClock::new(100, 4, [1200, 800])
    }

    #[test]
    fn position_splits_ticks_into_bar_beat_and_phase() {
        let c = clock();
        let p = c.at(0);
        assert_eq!((p.bar, p.beat), (0, 0));
        assert_eq!((p.beat_phase, p.bar_phase), (0.0, 0.0));
        assert_eq!(p.section, None, "最初のマーカーより前");
        let p = c.at(650);
        assert_eq!((p.bar, p.beat), (1, 2));
        assert!((p.beat_phase - 0.5).abs() < 1e-6);
        assert!((p.bar_phase - (2.5 / 4.0)).abs() < 1e-6);
        assert_eq!(c.at(799).section, None);
        assert_eq!(c.at(800).section, Some(0), "マーカーの位置ちょうどで入る");
        assert_eq!(c.at(1199).section, Some(0));
        assert_eq!(c.at(5000).section, Some(1));
        assert_eq!(c.sections(), 2, "順不同の入力は昇順にそろう");
    }

    #[test]
    fn degenerate_inputs_do_not_panic() {
        let c = BeatClock::new(0, 0, [5, 5]);
        assert_eq!((c.beat_ticks(), c.beats_per_bar(), c.sections()), (1, 1, 1));
        let p = c.at(u64::MAX);
        assert_eq!(p.bar, u32::MAX, "桁あふれは上限で止める");
        assert!(p.beat_phase.is_finite() && p.bar_phase.is_finite());
    }

    #[test]
    fn the_distance_to_the_next_section_counts_down() {
        let c = BeatClock::new(100, 4, [400, 800]);
        assert_eq!(c.ticks_to_next_section(0), Some(400));
        assert_eq!(c.ticks_to_next_section(390), Some(10));
        assert_eq!(
            c.ticks_to_next_section(400),
            Some(400),
            "マーカーの上なら次まで"
        );
        assert_eq!(c.ticks_to_next_section(800), None, "最後のマーカーの後");
        assert_eq!(BeatClock::new(100, 4, []).ticks_to_next_section(5), None);
    }

    #[test]
    fn tracker_marks_beats_bars_and_sections_once() {
        let mut t = BeatTracker::new(clock());
        let f = t.update(10, 0.016);
        assert!(!f.beat_started && !f.bar_started, "最初は光らない");
        let f = t.update(110, 0.016);
        assert!(f.beat_started && !f.bar_started);
        assert_eq!(f.beat_flash, 1.0);
        let f = t.update(120, 0.016);
        assert!(!f.beat_started, "同じ拍の中では出さない");
        assert!(f.beat_flash < 1.0 && f.beat_flash > 0.5);
        // 同じ小節の中で拍だけ進む（1 → 3 拍目）
        let f = t.update(390, 0.016);
        assert!(f.beat_started && !f.bar_started);
        // 2 小節目の頭を跨ぐ
        let f = t.update(410, 0.016);
        assert!(f.beat_started && f.bar_started);
        assert_eq!(f.bar_flash, 1.0);
        assert!(!f.section_changed, "最初のマーカー（800）はまだ");
        // 3 小節目の頭の前後でマーカー（800）を通る
        let f = t.update(810, 0.016);
        assert!(f.beat_started && f.bar_started);
        assert!(f.section_changed);
        assert_eq!(f.position.section, Some(0));
        // 何拍もまとめて進んでも、頭の印は 1 回
        let f = t.update(1500, 0.016);
        assert!(f.beat_started);
        assert!(f.section_changed, "マーカー 2 つ目を通った");
    }

    #[test]
    fn going_backwards_is_a_jump_without_a_flash() {
        let mut t = BeatTracker::new(clock());
        t.update(900, 0.016);
        let f = t.update(50, 0.016);
        assert!(f.jumped);
        assert!(!f.beat_started && !f.bar_started);
        assert!(f.section_changed, "セクションの外へ戻った");
        // 戻った先から先へ進めば、また拍を数える
        let f = t.update(150, 0.016);
        assert!(!f.jumped && f.beat_started);
    }

    #[test]
    fn flashes_decay_to_zero_and_bad_dt_keeps_them() {
        let mut t = BeatTracker::new(clock());
        t.update(0, 0.016);
        t.update(100, 0.016);
        let f = t.update(100, f32::NAN);
        assert_eq!(f.beat_flash, 1.0, "dt が不正なら減衰しない");
        let mut last = f;
        for _ in 0..200 {
            last = t.update(100, 0.016);
        }
        assert_eq!(last.beat_flash, 0.0);
        assert_eq!(last.bar_flash, 0.0);
    }

    #[test]
    fn reset_and_set_clock_restart_without_a_flash() {
        let mut t = BeatTracker::new(clock());
        t.update(0, 0.016);
        t.update(150, 0.016);
        t.reset();
        let f = t.update(250, 0.016);
        assert!(!f.beat_started && f.beat_flash == 0.0);
        t.set_clock(BeatClock::new(50, 3, []));
        let f = t.update(10, 0.016);
        assert!(!f.beat_started);
        assert_eq!(f.position.section, None);
    }
}
