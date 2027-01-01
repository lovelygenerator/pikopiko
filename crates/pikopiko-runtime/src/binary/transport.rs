//! 鳴らし直し・一時停止・テンポ倍率・シーク・マーカーへの移動・通知。
//!
//! 外から呼ぶ操作は、その場では予約だけして（`pending_seek`・`pending_jump`）、実際の移動は次の
//! `step` の初めに行う。音源を呼べるのは `step` の中だけにして、割り込みや別のスレッドから
//! 操作されても音源の状態が途中で変わらないようにするため。移動の仕方と通知の順は
//! `pikopiko::Player` と同じにしてある（サンプル単位で同じ音になることをテストが見張る）。

use super::*;

impl<'a, const TRACKS: usize> Sequencer<'a, TRACKS> {
    /// 頭から鳴らし直す（次の `render` で音源もリセットする）。待っている移動は取り消す。
    pub fn restart(&mut self) {
        for c in self.cursors.iter_mut().take(self.header.tracks as usize) {
            c.rewind();
        }
        self.tick = 0;
        self.acc = 0;
        self.tempo = TEMPO_MILLI;
        self.started = false;
        self.loops_done = 0;
        self.finished = self.length_ticks() == 0;
        self.x.pending_jump = None;
        self.x.pending_seek = None;
        self.x.tail_left = 0;
        self.reset_points(0);
        if self.x.range_start > 0 {
            // 再生範囲があれば、その頭から（`pikopiko::Player` の `Stop` と同じ）
            self.x.pending_seek = Some(self.x.range_start);
        }
    }

    /// 一時停止する（`true`）か、続きから鳴らす（`false`）。一時停止の間は時間を進めず、
    /// `render` は無音を書き、`step` は `false` を返す（音源は呼ばない）。
    pub fn set_paused(&mut self, paused: bool) {
        self.x.paused = paused;
    }

    /// 一時停止しているか（[`Sequencer::set_paused`]）。
    pub fn is_paused(&self) -> bool {
        self.x.paused
    }

    /// テンポ倍率（1/1000 単位。1000 が等倍、10〜100000 に丸める）。`pikopiko::Player` の
    /// `Command::SetTempoScale` と同じ（`Player` は倍率を 1/1000 に丸めて使う）。
    pub fn set_tempo_scale(&mut self, scale_milli: u32) {
        self.x.tempo_scale = scale_milli.clamp(TEMPO_SCALE_MIN, TEMPO_SCALE_MAX) as u64;
    }

    /// テンポ倍率（1/1000 単位、[`Sequencer::set_tempo_scale`]）。
    pub fn tempo_scale(&self) -> u32 {
        self.x.tempo_scale as u32
    }

    /// 指定 tick（[`Header::ppq`] の tick）へ移動する。曲の長さより後なら曲の終わりへ。
    /// 移動は次の `step`（`render`）の初めに行う：音源をリセットし、移動先より前の音色・
    /// パラメータ・テンポ・エンベロープ類の選択を順に送り直す（音は鳴らさない）。
    /// 終わった曲でも、移動先が曲の終わりより前なら、そこから鳴らす。
    /// 待っている拍・小節での移動は、移った先の次の頭で行う。
    pub fn seek(&mut self, tick: u64) {
        self.x.pending_seek = Some(tick);
        if tick < self.length_ticks() {
            self.finished = false;
        }
    }

    /// 再生中の移調（半音。−24〜24 に丸める。0 で元の高さ）。`pikopiko::Player` の
    /// `Command::SetTranspose` と同じ：送った後に始まる音から効き、鳴っている音はそのまま。
    /// 音の高さを持たないチャンネルには効かず、音源の範囲の外に出る音はオクターブ単位で内側へ
    /// 折り返す（[`crate::transposed_key`]）。整数の計算だけで、バイナリの形式は変わらない。
    pub fn set_transpose(&mut self, semitones: i8) {
        self.x.transpose = semitones.clamp(-24, 24);
        self.x.fold_reported = false;
    }

    /// 再生中の移調（[`Sequencer::set_transpose`]）。
    pub fn transpose(&self) -> i8 {
        self.x.transpose
    }

    /// 再生範囲を決めて、`start` へ移動する（[`Sequencer::seek`]）。`end` が `None` なら曲の終わりまで。
    /// `end` に着くと、曲の終わりと同じように止まる（`set_looping` ならループ点へ、なければ `start`
    /// へ戻る）。範囲の頭までの状態は `seek` と同じ方法で作る（頭から読み直し、音色・パラメータ・
    /// テンポ・エンベロープ類の選択だけを送る。音は鳴らさない）。位置の表は足さないので、形式は
    /// 変わらない。範囲より前から続く音（長いタイ）は、範囲の頭では鳴らさない。
    pub fn set_range(&mut self, start: u64, end: Option<u64>) {
        self.x.range_start = start;
        self.x.range_end = end.map(|e| e.max(start));
        self.seek(start);
    }

    /// 再生範囲（`start`, `end`）。範囲を決めていなければ（0, `None`）。
    pub fn range(&self) -> (u64, Option<u64>) {
        (self.x.range_start, self.x.range_end)
    }

    /// 終わりの tick（再生範囲の終わりと曲の終わりの小さいほう）。
    pub(super) fn end_tick(&self) -> u64 {
        match self.x.range_end {
            Some(e) => e.min(self.length_ticks()),
            None => self.length_ticks(),
        }
    }

    /// マーカー（書いた順の番号、[`Header::markers`] 個）へ移動する。`at` で移動する時を選ぶ
    /// （[`JumpAt::Now`] は次の `step` で）。待っている間にもう一度呼ぶと新しい方で置き換える。
    /// 番号がなければ何もせず `false`。移動したら通知 [`SeqNotice::Jumped`] を出す。
    /// 終わった曲では `at` によらず次の `step` で移り、そこから鳴らす。
    pub fn jump_to_marker(&mut self, marker: u8, at: JumpAt) -> bool {
        if marker >= self.header.markers {
            return false;
        }
        // 終わった曲（余韻を鳴らしている間も）では、すぐに移ってそこから鳴らす
        let at = if self.finished || self.x.tail_left > 0 {
            JumpAt::Now
        } else {
            at
        };
        self.finished = false;
        let due = self.boundary_after(self.tick, at);
        self.x.pending_jump = Some((marker, at, due));
        true
    }

    /// 待っているマーカーへの移動を取り消す。
    pub fn cancel_jump(&mut self) {
        self.x.pending_jump = None;
    }

    /// マーカー `index` の位置（tick）。
    pub fn marker_tick(&self, index: u8) -> Option<u64> {
        if index >= self.header.markers {
            return None;
        }
        let mut pos = self.tables.markers;
        let mut v = 0;
        for _ in 0..=index {
            v = read_varint(self.data, &mut pos)?;
        }
        Some(v as u64 * self.header.unit as u64)
    }

    /// 受け取る通知を選ぶ（既定は [`NoticeMask::DEFAULT`]：拍と小節以外）。
    pub fn set_notify(&mut self, mask: NoticeMask) {
        self.x.notices.mask = mask;
    }

    /// たまった通知を古い順に 1 つ取り出す（[`NOTICE_CAPACITY`] 個まで。あふれたら古いものから捨てる）。
    pub fn poll_notice(&mut self) -> Option<SeqNotice> {
        self.x.notices.pop()
    }

    /// `tick` より後の、拍か小節の頭（`End` は曲の終わり、`Now` は `tick`）。
    pub(super) fn boundary_after(&self, tick: u64, at: JumpAt) -> u64 {
        let unit = match at {
            JumpAt::Beat => self.header.beat_ticks(),
            JumpAt::Bar => self.header.bar_ticks(),
            JumpAt::Now => return tick,
            JumpAt::End => return u64::MAX,
        };
        (tick / unit + 1) * unit
    }

    /// `target` から通るマーカー・拍を数え直す。
    pub(super) fn reset_points(&mut self, target: u64) {
        let unit = self.header.unit as u64;
        let mut pos = self.tables.markers;
        self.x.next_marker = 0;
        self.x.next_marker_tick = u64::MAX;
        for i in 0..self.header.markers {
            let at = pos;
            let Some(v) = read_varint(self.data, &mut pos) else {
                break;
            };
            if v as u64 * unit >= target {
                self.x.next_marker = i;
                self.x.next_marker_tick = v as u64 * unit;
                self.x.next_marker_pos = at;
                break;
            }
        }
        let beat = self.header.beat_ticks();
        self.x.next_beat = target.div_ceil(beat) * beat;
    }

    /// 進んだ位置までのマーカー・拍・小節を知らせる（`pikopiko::Player` と同じ）。
    pub(super) fn pass_points(&mut self) {
        let unit = self.header.unit as u64;
        while self.x.next_marker_tick <= self.tick {
            self.x.notices.push(SeqNotice::Marker {
                index: self.x.next_marker,
            });
            let mut pos = self.x.next_marker_pos;
            // いまのマーカーを読み飛ばして次へ
            let _ = read_varint(self.data, &mut pos);
            self.x.next_marker = self.x.next_marker.saturating_add(1);
            self.x.next_marker_pos = pos;
            self.x.next_marker_tick = if self.x.next_marker < self.header.markers {
                read_varint(self.data, &mut pos).map_or(u64::MAX, |v| v as u64 * unit)
            } else {
                u64::MAX
            };
        }
        let beat = self.header.beat_ticks();
        let num = self.header.meter.0.max(1) as u64;
        while self.x.next_beat <= self.tick {
            let n = self.x.next_beat / beat;
            let bar = (n / num).min(u32::MAX as u64) as u32;
            let b = (n % num) as u8;
            if b == 0 {
                self.x.notices.push(SeqNotice::Bar(bar));
            }
            self.x.notices.push(SeqNotice::Beat { bar, beat: b });
            self.x.next_beat += beat;
        }
    }

    /// 指定 tick へ移る（[`Sequencer::seek`] の中身）。
    pub(super) fn do_seek<C: Synth + ?Sized>(&mut self, synth: &mut C, target: u64) {
        let target = target.min(self.length_ticks());
        synth.reset();
        self.started = true;
        self.tempo = TEMPO_MILLI;
        self.x.tempo_sent = None;
        self.x.tail_left = 0;
        for c in self.cursors.iter_mut().take(self.header.tracks as usize) {
            c.rewind();
        }
        self.tick = 0;
        // 移動先より前の命令を、音を鳴らさずに実行する
        self.process_inner(synth, Some(target));
        self.tick = target;
        self.acc = 0;
        self.reset_points(target);
        // 拍・小節で待っている移動は、移った先の次の頭で
        if let Some((m, at @ (JumpAt::Beat | JumpAt::Bar), _)) = self.x.pending_jump {
            let unit = self.boundary_after(0, at);
            self.x.pending_jump = Some((m, at, target.div_ceil(unit) * unit));
        }
        self.finished = self.tick >= self.length_ticks() && !self.looping;
    }

    /// マーカーへ移る。
    pub(super) fn do_jump<C: Synth + ?Sized>(&mut self, synth: &mut C, marker: u8) {
        let Some(t) = self.marker_tick(marker) else {
            self.x.pending_jump = None;
            return;
        };
        self.x.pending_jump = None;
        self.do_seek(synth, t);
        self.x.notices.push(SeqNotice::Jumped { marker });
    }

    /// 止める（以降は無音。音源の余韻も鳴らさない）。[`Sequencer::seek`] か [`Sequencer::restart`] で再び鳴らせる。
    pub fn stop(&mut self) {
        self.finished = true;
        self.x.tail_left = 0;
    }
}
