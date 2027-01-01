//! 再生の操作：命令（`Command`）の受け付け（`Player::handle`）、一時停止、シーク、マーカーへの移動、
//! 通知（`Notice`）の溜め置きと取り出し（`Notices`・`poll_notice`）。
//!
//! 命令はオーディオスレッドの外から来るので、ここでは状態を書き換えるだけにし、実際の切り替えは
//! 次の `render` で行う（拍・小節の頭で切り替える移動のため）。

use super::*;

/// 通知を受け取るかを決めるビット。
pub(super) fn notice_mask(n: &Notice) -> NoticeMask {
    match n {
        Notice::Marker { .. } => NoticeMask::MARKER,
        Notice::Bar(_) => NoticeMask::BAR,
        Notice::Beat { .. } => NoticeMask::BEAT,
        Notice::Looped(_) => NoticeMask::LOOP,
        Notice::Jumped { .. } => NoticeMask::JUMP,
        Notice::Finished => NoticeMask::FINISHED,
        Notice::Transposed { .. } => NoticeMask::TRANSPOSE,
        Notice::SfxFinished(_) | Notice::SfxRejected(_) => NoticeMask::SFX,
    }
}

/// 固定長の通知のキュー（確保しない。あふれたら古いものから捨てる）。
pub(super) struct Notices {
    pub(super) buf: Vec<Notice>,
    pub(super) head: usize,
    pub(super) len: usize,
    pub(super) mask: NoticeMask,
}

impl Notices {
    pub(super) fn new() -> Self {
        Notices {
            buf: vec![Notice::Finished; NOTICE_CAPACITY],
            head: 0,
            len: 0,
            mask: NoticeMask::DEFAULT,
        }
    }

    pub(super) fn push(&mut self, n: Notice) {
        if !self.mask.contains(notice_mask(&n)) {
            return;
        }
        let cap = self.buf.len();
        let at = (self.head + self.len) % cap;
        self.buf[at] = n;
        if self.len < cap {
            self.len += 1;
        } else {
            self.head = (self.head + 1) % cap;
        }
    }

    pub(super) fn pop(&mut self) -> Option<Notice> {
        if self.len == 0 {
            return None;
        }
        let n = self.buf[self.head];
        self.head = (self.head + 1) % self.buf.len();
        self.len -= 1;
        Some(n)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    Playing,
    Paused,
    /// 曲は終わり、音源の余韻（`Synth::tail_frames`）だけを鳴らしている。
    Tail,
    Finished,
}

impl Player {
    /// 通知を 1 つ取り出す（古い順）。なければ `None`。メモリ確保はしない。
    pub fn poll_notice(&mut self) -> Option<Notice> {
        self.notices.pop()
    }

    pub fn is_paused(&self) -> bool {
        self.state == State::Paused
    }

    /// ループ再生で戻った回数。
    pub fn loops_done(&self) -> u32 {
        self.loops_done
    }

    /// 操作を反映する。メモリ確保はしない。
    pub fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Play => {
                if matches!(self.state, State::Finished | State::Tail) {
                    self.stop_shots();
                    self.seek(self.range_start);
                    self.loops_done = 0;
                }
                if self.song.length_ticks > 0 {
                    self.state = State::Playing;
                }
            }
            Command::Pause => {
                if self.state == State::Playing {
                    self.state = State::Paused;
                }
            }
            Command::Stop => {
                self.stop_all_sfx();
                self.stop_shots();
                self.seek(self.range_start);
                if !matches!(self.state, State::Finished | State::Tail) {
                    self.state = State::Paused;
                }
            }
            Command::SetVolume(v) => {
                self.volume = if v.is_finite() { v.max(0.0) } else { 0.0 };
            }
            Command::SetTempoScale(s) => {
                let s = if s.is_finite() {
                    s.clamp(0.01, 100.0)
                } else {
                    1.0
                };
                self.tempo_scale = (s as f64 * SCALE_ONE as f64).round() as u64;
                self.send_tempo();
            }
            Command::SetLooping(b) => self.looping = b,
            Command::SetLoopLimit(n) => self.loop_limit = n,
            Command::Seek(t) => {
                self.stop_shots();
                self.seek(t);
            }
            Command::SetMute { track, muted } => {
                if let Some(m) = self.muted.get_mut(track as usize) {
                    *m = muted;
                }
                self.refresh_audible();
            }
            Command::SetSolo(s) => {
                self.solo = s;
                self.refresh_audible();
            }
            Command::SetTranspose(s) => {
                self.transpose = s.clamp(-24, 24);
                self.fold_reported = false;
            }
            Command::SetRange { start, end } => {
                self.range_start = start;
                self.range_end = end.map(|e| e.max(start));
                self.stop_shots();
                self.seek(start);
            }
            Command::PlaySfx {
                sfx,
                channels,
                priority,
                looping,
            } => {
                let _ = self.play_sfx(sfx, channels, priority, looping);
            }
            Command::StopSfx(id) => self.stop_sfx(id),
            Command::StopAllSfx => self.stop_all_sfx(),
            Command::SetNotify(mask) => self.notices.mask = mask,
            Command::JumpToMarker { marker, at } => {
                if (marker as usize) < self.song.markers.len() {
                    match at {
                        JumpAt::Now => self.jump(marker),
                        _ => {
                            let due = self.boundary_after(self.tick, at);
                            self.pending_jump = Some((marker, at, due));
                        }
                    }
                }
            }
            Command::CancelJump => self.pending_jump = None,
        }
    }

    /// `tick` より後の、拍か小節の頭（`End` は曲の終わり）。
    pub(super) fn boundary_after(&self, tick: u64, at: JumpAt) -> u64 {
        let unit = match at {
            JumpAt::Beat => self.song.meter.beat_ticks(self.song.ppq),
            JumpAt::Bar => self.song.meter.bar_ticks(self.song.ppq),
            JumpAt::Now => return tick,
            JumpAt::End => return u64::MAX,
        };
        (tick / unit + 1) * unit
    }

    /// マーカーへ移動する（再生範囲の中に収める）。
    pub(super) fn jump(&mut self, marker: u8) {
        let Some(m) = self.song.markers.get(marker as usize) else {
            return;
        };
        let target = m.tick.clamp(self.range_start, self.end_tick());
        self.pending_jump = None;
        self.seek(target);
        self.notices.push(Notice::Jumped { marker });
    }

    /// 進んだ位置までのマーカー・拍・小節を知らせる。
    #[inline]
    pub(super) fn pass_points(&mut self) {
        // ほとんどのサンプルでは、次のマーカーも次の拍もまだ先。そのときは何もしない（結果は同じ）
        let marker_due = self
            .song
            .markers
            .get(self.next_marker)
            .is_some_and(|m| m.tick <= self.tick);
        if marker_due || self.next_beat <= self.tick {
            self.pass_due_points();
        }
    }

    /// 今の位置までに通ったマーカー・小節・拍を知らせる（[`Player::pass_points`] の本体）。
    fn pass_due_points(&mut self) {
        while let Some(m) = self.song.markers.get(self.next_marker) {
            if m.tick > self.tick {
                break;
            }
            self.notices.push(Notice::Marker {
                index: self.next_marker.min(u8::MAX as usize) as u8,
            });
            self.next_marker += 1;
        }
        let beat = self.song.meter.beat_ticks(self.song.ppq);
        let num = self.song.meter.num.max(1) as u64;
        while self.next_beat <= self.tick {
            let n = self.next_beat / beat;
            let bar = (n / num).min(u32::MAX as u64) as u32;
            let b = (n % num) as u8;
            if b == 0 {
                self.notices.push(Notice::Bar(bar));
            }
            self.notices.push(Notice::Beat { bar, beat: b });
            self.next_beat += beat;
        }
    }

    pub(super) fn end_tick(&self) -> u64 {
        match self.range_end {
            Some(e) => e.min(self.song.length_ticks),
            None => self.song.length_ticks,
        }
    }

    /// 指定tickへ移動する。音はいったん止め、音色とテンポはその位置の状態に戻す。
    pub(super) fn seek(&mut self, target: u64) {
        let target = target.min(self.song.length_ticks);
        // 効果音が鳴っていれば、音源全体はリセットせず BGM のチャンネルだけを初めに戻す
        let sfx_playing = self.sfx_playing.iter().any(Option::is_some);
        match self.synth.parts() {
            (inner, Some(ints)) if sfx_playing => ints.reset_bgm(inner),
            _ => self.synth.reset(),
        }
        self.tempo_sent = None;
        self.tail_left = 0;
        self.tempo = DEFAULT_TEMPO_MILLI;
        self.env.fill(EnvChannel::with_frame_hz(self.song.frame_hz));
        self.env_selected.fill(None);
        self.env_current.fill(None);
        self.duty
            .fill(DutyChannel::with_frame_hz(self.song.frame_hz));
        self.duty_selected.fill(None);
        self.duty_current.fill(None);
        self.pitch
            .fill(PitchChannel::with_frame_hz(self.song.frame_hz));
        self.vib_selected.fill(None);
        self.detune_selected.fill(None);
        self.arp_selected.fill(None);
        self.vib_current.fill(None);
        self.detune_current.fill(None);
        self.arp_current.fill(None);
        let events = &self.song.events;
        let idx = events.partition_point(|e| e.tick < target);
        for e in &events[..idx] {
            match e.kind {
                EventKind::Tempo(t) => self.tempo = t,
                EventKind::Tone(t) => {
                    self.synth.set_tone(e.track as usize, t);
                    if let Some(s) = self.tone_set.get_mut(e.track as usize) {
                        *s = t;
                    }
                }
                EventKind::Wave(i) => {
                    if let Some(w) = self.song.waves.get(i as usize) {
                        self.synth.set_wave(e.track as usize, w);
                    }
                }
                EventKind::FmPatch(i) => {
                    if let Some(p) = self.song.fm_patches.get(i as usize) {
                        self.synth.set_patch(e.track as usize, p);
                    }
                }
                EventKind::Param { id, value } => {
                    pikopiko_runtime::set_param_id(&mut self.synth, e.track as usize, id, value)
                }
                EventKind::Envelope(i) => {
                    if let Some(s) = self.env_selected.get_mut(e.track as usize) {
                        *s = Some(i);
                    }
                }
                EventKind::Vibrato(i) => {
                    if let Some(s) = self.vib_selected.get_mut(e.track as usize) {
                        *s = i;
                    }
                }
                EventKind::Detune(i) => {
                    if let Some(s) = self.detune_selected.get_mut(e.track as usize) {
                        *s = i;
                    }
                }
                EventKind::Arp(i) => {
                    if let Some(s) = self.arp_selected.get_mut(e.track as usize) {
                        *s = i;
                    }
                }
                EventKind::Duty(i) => {
                    if let Some(s) = self.duty_selected.get_mut(e.track as usize) {
                        *s = i;
                    }
                }
                _ => {}
            }
        }
        self.next_event = idx;
        self.tick = target;
        self.acc = 0;
        self.next_marker = self.song.markers.partition_point(|m| m.tick < target);
        let beat = self.song.meter.beat_ticks(self.song.ppq);
        self.next_beat = target.div_ceil(beat) * beat;
        // 拍・小節で待っている移動は、移った先の次の頭で
        if let Some((m, at @ (JumpAt::Beat | JumpAt::Bar), _)) = self.pending_jump {
            let unit = self.boundary_after(0, at);
            self.pending_jump = Some((m, at, target.div_ceil(unit) * unit));
        }
        self.sounding.fill(None);
        self.rebuild_sounding();
        self.send_tempo();
        if matches!(self.state, State::Finished | State::Tail) && target < self.end_tick() {
            self.state = State::Paused;
        }
    }

    pub(super) fn rebuild_sounding(&mut self) {
        self.sounding_list.clear();
        for s in self.sounding.iter().flatten() {
            if self.sounding_list.len() < self.sounding_list.capacity() {
                self.sounding_list.push(*s);
            }
        }
    }
}
