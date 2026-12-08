//! トラックごとの表示の計算：鳴っている音の大きさ・音を鳴らした瞬間の光・音の高さ。
//!
//! なぜ必要か：曲のどのパートが鳴っているかを見られると、打ち込みの確認（鳴らしたつもりの音が
//! 鳴っているか）や、ミュート・ソロの効きの確認がしやすい。
//!
//! **注意**：入力 [`TrackSample`] は、音を測った値ではなく、再生役が音源に渡した演奏の情報（鳴らした
//! 音・音量エンベロープ）から読んだもの。音源は全トラックを 1 つの音に混ぜて出すので、トラックごとの
//! 実際の音は取り出せない。エフェクトやフィルターで実際の音量が変わっても、ここには出ない。
//!
//! 時間は呼び出し側が渡す（内部で時計を読まない）。

/// [`TrackSample::volume`] の最大（4 ビット）。
pub const MAX_TRACK_VOLUME: u8 = 15;

/// 光が消える速さ（秒）。
const HIT_DECAY_SECS: f32 = 0.25;
/// 音が終わった印が消える速さ（秒）。
const RELEASE_DECAY_SECS: f32 = 0.2;
/// [`TrackView::rest_secs`] の上限（秒）。長く休んだ後も増え続けて桁が荒れないように。
const MAX_REST_SECS: f32 = 3600.0;
/// 大きさの針が落ちる速さ（秒）。上がるときは即座。
const LEVEL_FALL_SECS: f32 = 0.18;

/// 1 トラックのある瞬間の演奏の状態（描く側が本体から読んで渡す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TrackSample {
    /// 音が出ているか（ミュートされていない・鳴っている、または余韻の最中）。
    pub sounding: bool,
    /// 最後に鳴らした音の高さ（MIDI の番号）。
    pub key: u8,
    /// 音量（0〜[`MAX_TRACK_VOLUME`]）。
    pub volume: u8,
    /// 音を鳴らした回数の通し（増えたら新しい音。桁あふれで 0 に戻ってもよい）。
    pub note_ons: u32,
    /// 最後に鳴らした音・和音の音の数（単音は 1、まだなら 0）。
    pub chord_len: u8,
    /// 最後に鳴らした音・和音の構成音の音名の集合（ビット `n` = 音名 `n`、0 = C。0〜11）。
    pub chord_pcs: u16,
    /// 音を離した回数の通し（増えたら音が 1 つ終わった。桁あふれで 0 に戻ってもよい）。
    pub note_offs: u32,
}

crate::with_setters!(impl TrackSample {
    with_sounding => sounding: bool,
    with_key => key: u8,
    with_volume => volume: u8,
    with_note_ons => note_ons: u32,
    with_chord_len => chord_len: u8,
    with_chord_pcs => chord_pcs: u16,
    with_note_offs => note_offs: u32,
});

/// 1 トラックの表示用の値。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct TrackView {
    /// 大きさ（0〜1。上がるときは即座、落ちるときは滑らか）。
    pub level: f32,
    /// 音を鳴らした瞬間に 1 になり、消えていく光（0〜1）。
    pub hit: f32,
    /// 最後に鳴らした音の高さ（MIDI の番号）。
    pub key: u8,
    /// 音が出ているか。
    pub sounding: bool,
    /// 最後に鳴らした音が、その前の音から何半音動いたか（上がれば正、下がれば負。±127 で止める）。
    /// 最初の音と、見ていない間に何音も鳴ったときの途中の音は 0 や最後の 2 音の差になる。
    /// 「跳躍が大きいほど高く跳ぶ」ような動きに使う。
    pub jump: i8,
    /// 最後に鳴らした音・和音の音の数。
    pub chord_len: u8,
    /// 最後に鳴らした音・和音の構成音の音名の集合（ビット `n` = 音名 `n`、0 = C）。
    pub chord_pcs: u16,
    /// 音が終わった瞬間に 1 になり、消えていく印（0〜1）。音を離したことを見せる（短い音も拾う）。
    pub release: f32,
    /// 音が出なくなってからの経過（秒）。休符で立ち止まる動きに使う。音が出ている間は 0。
    pub rest_secs: f32,
}

crate::with_setters!(impl TrackView {
    with_level => level: f32,
    with_hit => hit: f32,
    with_key => key: u8,
    with_sounding => sounding: bool,
    with_jump => jump: i8,
    with_chord_len => chord_len: u8,
    with_chord_pcs => chord_pcs: u16,
    with_release => release: f32,
    with_rest_secs => rest_secs: f32,
});

/// 全トラックの表示の状態。
#[derive(Debug, Clone, Default)]
pub struct TrackBoard {
    views: Vec<TrackView>,
    last_ons: Vec<u32>,
    last_offs: Vec<u32>,
    last_keys: Vec<Option<u8>>,
    primed: bool,
}

impl TrackBoard {
    /// 空の状態。トラックの数は [`update`](TrackBoard::update) で渡した数に合わせて増減する。
    pub fn new() -> Self {
        Self::default()
    }

    /// いまの各トラックの状態で進める。`dt` は前の呼び出しからの秒数（0 以下・非有限なら何もしない）。
    ///
    /// 最初の呼び出しでは光らない（すでに溜まっている回数を「新しい音」と数えない）。トラックの数が
    /// 変わった（曲を変えた）ときも、そのトラックの光はなしで始める。
    pub fn update(&mut self, samples: &[TrackSample], dt: f32) {
        if !(dt.is_finite() && dt > 0.0) {
            return;
        }
        let changed_len = samples.len() != self.views.len();
        self.views.resize(samples.len(), TrackView::default());
        let first = !self.primed || changed_len;
        let fall = (-dt / LEVEL_FALL_SECS).exp();
        let decay = (-dt / HIT_DECAY_SECS).exp();
        let release_decay = (-dt / RELEASE_DECAY_SECS).exp();
        for (i, s) in samples.iter().enumerate() {
            let v = &mut self.views[i];
            let target = if s.sounding {
                s.volume.min(MAX_TRACK_VOLUME) as f32 / MAX_TRACK_VOLUME as f32
            } else {
                0.0
            };
            v.level = if target >= v.level {
                target
            } else {
                target + (v.level - target) * fall
            };
            if v.level < 0.002 {
                v.level = 0.0;
            }
            v.hit *= decay;
            if v.hit < 0.002 {
                v.hit = 0.0;
            }
            v.release *= release_decay;
            if v.release < 0.002 {
                v.release = 0.0;
            }
            let new_note = !first && self.last_ons.get(i).is_some_and(|&n| n != s.note_ons);
            if new_note {
                v.hit = 1.0;
                // 前の音からの動き（最初の音は動きなし）
                v.jump = match self.last_keys.get(i).copied().flatten() {
                    Some(prev) => (s.key as i16 - prev as i16).clamp(-127, 127) as i8,
                    None => 0,
                };
            }
            if !first && self.last_offs.get(i).is_some_and(|&n| n != s.note_offs) {
                v.release = 1.0;
            }
            v.rest_secs = if s.sounding {
                0.0
            } else {
                (v.rest_secs + dt).min(MAX_REST_SECS)
            };
            v.key = s.key;
            v.sounding = s.sounding;
            v.chord_len = s.chord_len;
            v.chord_pcs = s.chord_pcs;
        }
        self.last_ons.clear();
        self.last_ons.extend(samples.iter().map(|s| s.note_ons));
        self.last_offs.clear();
        self.last_offs.extend(samples.iter().map(|s| s.note_offs));
        // 次に動きを比べる高さ。まだ一度も鳴らしていないトラック（回数 0）は「前の音なし」
        self.last_keys.clear();
        self.last_keys
            .extend(samples.iter().map(|s| (s.note_ons != 0).then_some(s.key)));
        self.primed = true;
    }

    /// 各トラックの表示の値（トラックの順）。
    pub fn tracks(&self) -> &[TrackView] {
        &self.views
    }

    /// 空に戻す。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(sounding: bool, volume: u8, ons: u32) -> TrackSample {
        TrackSample {
            sounding,
            key: 60,
            volume,
            note_ons: ons,
            ..TrackSample::default()
        }
    }

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn first_update_does_not_flash_but_new_notes_do() {
        let mut b = TrackBoard::new();
        b.update(&[s(true, 15, 7)], DT);
        assert_eq!(b.tracks()[0].hit, 0.0, "溜まっていた回数では光らない");
        assert_eq!(b.tracks()[0].level, 1.0);
        b.update(&[s(true, 15, 8)], DT);
        assert_eq!(b.tracks()[0].hit, 1.0);
        b.update(&[s(true, 15, 8)], DT);
        let h = b.tracks()[0].hit;
        assert!(h < 1.0 && h > 0.5, "{h}");
        for _ in 0..120 {
            b.update(&[s(true, 15, 8)], DT);
        }
        assert_eq!(b.tracks()[0].hit, 0.0);
    }

    #[test]
    fn wraparound_counts_as_a_new_note() {
        let mut b = TrackBoard::new();
        b.update(&[s(true, 8, u32::MAX)], DT);
        b.update(&[s(true, 8, 0)], DT);
        assert_eq!(b.tracks()[0].hit, 1.0);
    }

    #[test]
    fn level_rises_instantly_and_falls_smoothly() {
        let mut b = TrackBoard::new();
        b.update(&[s(true, 15, 0)], DT);
        assert_eq!(b.tracks()[0].level, 1.0);
        b.update(&[s(false, 0, 0)], DT);
        let l = b.tracks()[0].level;
        assert!(l > 0.5 && l < 1.0, "{l}");
        for _ in 0..200 {
            b.update(&[s(false, 0, 0)], DT);
        }
        assert_eq!(b.tracks()[0].level, 0.0);
        assert!(!b.tracks()[0].sounding);
    }

    #[test]
    fn volume_is_clamped_and_track_count_follows_input() {
        let mut b = TrackBoard::new();
        b.update(&[s(true, 200, 0), s(true, 0, 0)], DT);
        assert_eq!(b.tracks().len(), 2);
        assert_eq!(b.tracks()[0].level, 1.0);
        assert_eq!(b.tracks()[1].level, 0.0);
        b.update(&[s(true, 5, 3)], DT);
        assert_eq!(b.tracks().len(), 1);
        assert_eq!(b.tracks()[0].hit, 0.0, "数が変わった直後は光らない");
        b.update(&[], DT);
        assert!(b.tracks().is_empty());
    }

    #[test]
    fn bad_dt_changes_nothing() {
        let mut b = TrackBoard::new();
        b.update(&[s(true, 15, 0)], 0.0);
        b.update(&[s(true, 15, 0)], f32::NAN);
        assert!(b.tracks().is_empty());
        b.update(&[s(true, 15, 0)], DT);
        b.reset();
        assert!(b.tracks().is_empty());
    }

    #[test]
    fn jump_is_the_key_change_from_the_previous_note() {
        let mut b = TrackBoard::new();
        let note = |key: u8, ons: u32| TrackSample {
            sounding: true,
            key,
            volume: 15,
            note_ons: ons,
            ..TrackSample::default()
        };
        b.update(&[note(60, 1)], DT);
        assert_eq!(b.tracks()[0].jump, 0, "最初の音は動きなし");
        b.update(&[note(67, 2)], DT);
        assert_eq!(b.tracks()[0].jump, 7);
        b.update(&[note(67, 2)], DT);
        assert_eq!(b.tracks()[0].jump, 7, "新しい音がなければそのまま");
        b.update(&[note(55, 3)], DT);
        assert_eq!(b.tracks()[0].jump, -12);
        b.update(&[note(255, 4)], DT);
        assert_eq!(b.tracks()[0].jump, 127, "大きすぎる動きは止める");
    }

    #[test]
    fn release_flashes_when_a_note_ends_even_if_short() {
        let mut b = TrackBoard::new();
        let mk = |sounding: bool, offs: u32| TrackSample {
            sounding,
            key: 60,
            volume: 8,
            note_ons: 1,
            note_offs: offs,
            ..TrackSample::default()
        };
        b.update(&[mk(true, 0)], DT);
        assert_eq!(b.tracks()[0].release, 0.0);
        // 読んでいない間に鳴って終わった（いまは鳴っていない）
        b.update(&[mk(false, 1)], DT);
        assert_eq!(b.tracks()[0].release, 1.0);
        for _ in 0..120 {
            b.update(&[mk(false, 1)], DT);
        }
        assert_eq!(b.tracks()[0].release, 0.0);
    }

    #[test]
    fn rest_secs_counts_silence_and_resets_on_sound() {
        let mut b = TrackBoard::new();
        let mk = |sounding: bool| TrackSample {
            sounding,
            volume: 8,
            ..TrackSample::default()
        };
        b.update(&[mk(true)], 0.5);
        assert_eq!(b.tracks()[0].rest_secs, 0.0);
        b.update(&[mk(false)], 0.5);
        b.update(&[mk(false)], 0.25);
        assert!((b.tracks()[0].rest_secs - 0.75).abs() < 1e-6);
        b.update(&[mk(true)], 0.5);
        assert_eq!(b.tracks()[0].rest_secs, 0.0);
    }

    #[test]
    fn chord_shape_is_passed_through() {
        let mut b = TrackBoard::new();
        b.update(
            &[TrackSample {
                sounding: true,
                volume: 15,
                chord_len: 3,
                chord_pcs: 1 | 1 << 4 | 1 << 7,
                ..TrackSample::default()
            }],
            DT,
        );
        let v = b.tracks()[0];
        assert_eq!(v.chord_len, 3);
        assert_eq!(v.chord_pcs, 0b1001_0001);
    }
}
