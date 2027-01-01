//! トラックごとの読み位置と状態（`Cursor`）と、曲データを借りない進み具合（`Extra`）。
//!
//! どちらも `Copy` で、ヒープを使わない。`Cursor` は後方参照のスタック・直前の音程と長さ・
//! ループ点で戻す値・エンベロープと音程エフェクトの選択を持つ。`Extra` は一時停止・テンポ倍率・
//! マーカーと拍・待っている移動・通知のように、曲データの位置を指さない状態で、
//! [`Sequencer::unbind`] でそのまま持ち越す。

use super::*;

#[derive(Debug, Clone, Copy)]
pub(super) struct Cursor {
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) stack: [(usize, usize); MAX_REF_DEPTH + 1],
    pub(super) sp: usize,
    /// 次の命令を実行する tick。
    pub(super) next_tick: u64,
    pub(super) done: bool,
    pub(super) last_key: u8,
    pub(super) last_wait: u32,
    pub(super) vel: u8,
    /// ループ点の直後の位置と、通ったときの状態。
    pub(super) loop_pos: Option<usize>,
    pub(super) loop_block: (usize, usize),
    pub(super) snap_key: u8,
    pub(super) snap_wait: u32,
    pub(super) snap_vel: u8,
    /// 選んでいるエンベロープ（次の音から使う）と、鳴っている音のエンベロープ。
    pub(super) env_selected: Option<u8>,
    pub(super) env_current: Option<u8>,
    pub(super) env: EnvChannel,
    /// 音色エンベロープ（`@duty`）の選択（`None` は解除）と進み具合。`env` と同じ使い方。
    pub(super) duty_selected: Option<u8>,
    pub(super) duty_current: Option<u8>,
    pub(super) duty: DutyChannel,
    /// ビブラート・デチューン・アルペジオも同じ（`None` は解除）。
    pub(super) vib_selected: Option<u8>,
    pub(super) vib_current: Option<u8>,
    pub(super) detune_selected: Option<u8>,
    pub(super) detune_current: Option<u8>,
    pub(super) arp_selected: Option<u8>,
    pub(super) arp_current: Option<u8>,
    pub(super) pitch: PitchChannel,
}

impl Cursor {
    pub(super) const EMPTY: Cursor = Cursor {
        start: 0,
        end: 0,
        stack: [(0, 0); MAX_REF_DEPTH + 1],
        sp: 0,
        next_tick: 0,
        done: true,
        last_key: INITIAL_KEY,
        last_wait: 0,
        vel: VOLUME,
        loop_pos: None,
        loop_block: (0, 0),
        snap_key: INITIAL_KEY,
        snap_wait: 0,
        snap_vel: VOLUME,
        env_selected: None,
        env_current: None,
        env: EnvChannel::NEW,
        duty_selected: None,
        duty_current: None,
        duty: DutyChannel::with_frame_hz(crate::envelope::FRAME_HZ as u8),
        vib_selected: None,
        vib_current: None,
        detune_selected: None,
        detune_current: None,
        arp_selected: None,
        arp_current: None,
        pitch: PitchChannel::NEW,
    };

    pub(super) fn rewind(&mut self) {
        self.stack[0] = (self.start, self.end);
        self.sp = 0;
        self.next_tick = 0;
        self.done = self.start == self.end;
        self.last_key = INITIAL_KEY;
        self.last_wait = 0;
        self.vel = VOLUME;
        self.reset_effects();
    }

    /// 音量エンベロープと音程エフェクトの選択と進み具合を初期状態に戻す。
    pub(super) fn reset_effects(&mut self) {
        self.env_selected = None;
        self.env_current = None;
        self.env.reset();
        self.duty_selected = None;
        self.duty_current = None;
        self.duty.reset();
        self.vib_selected = None;
        self.vib_current = None;
        self.detune_selected = None;
        self.detune_current = None;
        self.arp_selected = None;
        self.arp_current = None;
        self.pitch.reset();
    }
}

/// 再生の進み具合のうち、曲データを借りないもの（[`Sequencer::unbind`] で持ち越す）。
#[derive(Clone, Copy)]
pub(super) struct Extra {
    pub(super) paused: bool,
    /// テンポ倍率（1/1000 単位）。
    pub(super) tempo_scale: u64,
    /// 最後に音源へ知らせたテンポ（`Synth::set_tempo`、1/1000 BPM）。
    pub(super) tempo_sent: Option<u32>,
    /// 次に通るマーカーの番号・位置（tick、なければ `u64::MAX`）・表の中のバイト位置。
    pub(super) next_marker: u8,
    pub(super) next_marker_tick: u64,
    pub(super) next_marker_pos: usize,
    /// 次に通る拍の頭（tick）。
    pub(super) next_beat: u64,
    /// 待っているマーカーへの移動：(マーカー, いつ, 移る tick)。
    pub(super) pending_jump: Option<(u8, JumpAt, u64)>,
    /// 次の `step` で移る位置（tick）。
    pub(super) pending_seek: Option<u64>,
    /// 再生中の移調（半音、`Sequencer::set_transpose`）。
    pub(super) transpose: i8,
    /// 今の移調で、折り返しをもう通知したか。
    pub(super) fold_reported: bool,
    /// 再生範囲（tick。`Sequencer::set_range`）。終わりは `None` なら曲の終わり。
    pub(super) range_start: u64,
    pub(super) range_end: Option<u64>,
    /// 曲の終わりの後に、音源の余韻（`Synth::tail_frames`）として鳴らす残りのフレーム数。0 なら余韻を鳴らしていない。
    pub(super) tail_left: u32,
    pub(super) notices: NoticeQueue<NOTICE_CAPACITY>,
}

impl Extra {
    pub(super) const NEW: Extra = Extra {
        paused: false,
        tempo_scale: SCALE_ONE,
        tempo_sent: None,
        next_marker: 0,
        next_marker_tick: u64::MAX,
        next_marker_pos: 0,
        next_beat: 0,
        pending_jump: None,
        pending_seek: None,
        transpose: 0,
        fold_reported: false,
        range_start: 0,
        range_end: None,
        tail_left: 0,
        notices: NoticeQueue::NEW,
    };
}
