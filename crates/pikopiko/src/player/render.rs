//! 音を作る処理：`Player::render`（オーディオスレッドから呼ぶ入口）、イベントを時刻どおりに音源へ送る
//! `process_events`、フレームごとの音量エンベロープと音程エフェクトの更新、効果音とショットの混ぜ合わせ。
//!
//! ここはメモリの確保・ロック・入出力・パニックをしない（`tests/realtime.rs` が見張る）。曲全体を
//! まとめて書き出す `render_to_vec` などは `mod.rs` にあり、内側で `render_inner` を使う。

use super::*;

pub(super) fn vibrato_of(song: &Song, idx: Option<u8>) -> Option<pikopiko_runtime::pitch::Vibrato> {
    idx.and_then(|i| song.vibratos.get(i as usize))
        .map(|v| v.view())
}

pub(super) fn detune_of(
    song: &Song,
    idx: Option<u8>,
) -> Option<pikopiko_runtime::pitch::Detune<'_>> {
    idx.and_then(|i| song.detunes.get(i as usize))
        .map(|d| d.view())
}

pub(super) fn envelope_of(
    song: &Song,
    idx: Option<u8>,
) -> Option<pikopiko_runtime::envelope::Envelope<'_>> {
    idx.and_then(|i| song.envelopes.get(i as usize))
        .map(|e| e.view())
}

/// 音色のエンベロープ（`@duty`）。形は音量エンベロープと同じで、値は音色の番号。
pub(super) fn duty_of(
    song: &Song,
    idx: Option<u8>,
) -> Option<pikopiko_runtime::envelope::Envelope<'_>> {
    idx.and_then(|i| song.duties.get(i as usize))
        .map(|e| e.view())
}

/// アルペジオ（段はセント = 半音 × 100 で、デチューンと同じ形）。
pub(super) fn arp_of(song: &Song, idx: Option<u8>) -> Option<pikopiko_runtime::pitch::Detune<'_>> {
    idx.and_then(|i| song.arps.get(i as usize))
        .map(|d| d.view())
}

/// 選んでいる表の番号（ビブラート, デチューン, アルペジオ）から、音程エフェクトの組を引く。
pub(super) fn pitch_fx_of(
    song: &Song,
    vib: Option<u8>,
    detune: Option<u8>,
    arp: Option<u8>,
) -> pikopiko_runtime::pitch::PitchFx<'_> {
    pikopiko_runtime::pitch::PitchFx {
        vib: vibrato_of(song, vib),
        detune: detune_of(song, detune),
        arp: arp_of(song, arp),
    }
}

pub(super) fn render_inner(
    song: &Song,
    sample_rate: u32,
    synth: Box<dyn Synth>,
    loops: u32,
) -> Vec<[f32; 2]> {
    let mut p = Player::with_synth(Arc::new(song.clone()), sample_rate, synth);
    if loops > 0 {
        p.handle(Command::SetLooping(true));
        p.handle(Command::SetLoopLimit(Some(loops)));
    }
    let mut out = Vec::new();
    let mut buf = [[0.0f32; 2]; 1024];
    while !p.is_finished() {
        let n = p.render_counted(&mut buf);
        out.extend_from_slice(&buf[..n]);
    }
    out
}

impl Player {
    /// Fills `out` with stereo frames (-1.0 to 1.0). Real-time safe: no allocation, locking or I/O.
    ///
    /// `out` を埋める。リアルタイム安全（メモリ確保、ロック、I/O、パニックをしない）。
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        self.render_counted(out);
    }

    /// `out` を埋め、曲（と余韻・効果音）が終わる前に書いたフレーム数を返す。残りは無音で埋まる。
    /// 事前レンダリングで、曲の終わりのちょうどの長さを知りたいときに使う。リアルタイム安全。
    pub fn render_counted(&mut self, out: &mut [[f32; 2]]) -> usize {
        self.render_split(out, &mut [], 0)
    }

    /// `main` に曲の全体の音を、`outs` に曲の出口（[`Song::outs`]）の音を書く。リアルタイム安全。
    ///
    /// `outs` はフレームごとに出口の数ずつ並べる（`outs[フレーム × 出口の数 + 出口の番号]`、長さは
    /// `main.len() × song().outs.len()`。短ければ入る分だけ書く）。出口の音は、[`Player::route_out`] でつないだ
    /// 出口だけが入り（つないでいない出口は 0 で、その音は `main` に混ざったまま）、`main` と同じく全体の音量
    /// （[`Command::SetVolume`]）を掛ける。`main` と違い ±1 には収めない（混ぜた後で収めるため）。
    ///
    /// 何のためにあるか：ゲーム全体のミキサーが、曲の一部を別のバスへ出すため。出口を持たない曲・出口に
    /// つないでいない曲では [`Player::render`] と同じ音になる。
    pub fn render_outs(&mut self, main: &mut [[f32; 2]], outs: &mut [[f32; 2]]) -> usize {
        let stride = self.song.outs.len().min(MAX_OUTS);
        self.render_split(main, outs, stride)
    }

    fn render_split(
        &mut self,
        out: &mut [[f32; 2]],
        outs: &mut [[f32; 2]],
        stride: usize,
    ) -> usize {
        if self.sfx.is_empty() {
            let mut none: [Option<(usize, SfxSeq<'_>)>; MAX_SFX] = [None, None, None, None];
            return self.render_frames(out, outs, stride, &mut none);
        }
        // 効果音のシーケンサーに、このブロックの間だけ曲データを付ける（確保しない）
        let sfx = std::mem::take(&mut self.sfx);
        let mut seqs = std::mem::take(&mut self.sfx_seqs);
        let mut bound: [Option<(usize, SfxSeq<'_>)>; MAX_SFX] = [None, None, None, None];
        for (slot, playing) in self.sfx_playing.iter().enumerate() {
            if let Some(e) = *playing {
                let e = e as usize;
                bound[slot] = seqs[e]
                    .take()
                    .and_then(|s| s.bind(&sfx[e].data))
                    .map(|s| (e, s));
            }
        }
        let produced = self.render_frames(out, outs, stride, &mut bound);
        for (e, seq) in bound.into_iter().flatten() {
            seqs[e] = Some(seq.unbind());
        }
        self.sfx = sfx;
        self.sfx_seqs = seqs;
        produced
    }

    /// `out` を埋める。最初の描画の前に、音源の遅れ（`Synth::latency_frames`）の分だけ先に進めて
    /// 出力を捨てる。音源が作った音は遅れて出てくるので、その分を捨てると、音は曲の時刻どおりに
    /// 聞こえる（遅れた分は曲の終わりの余韻に回る）。先に進めるのは曲を始めたときの 1 回だけで、
    /// 途中の巻き戻し・移動のあとには、音源をリセットした分の短い無音が残る（捨てる音がないため）。
    pub(super) fn render_frames(
        &mut self,
        out: &mut [[f32; 2]],
        outs: &mut [[f32; 2]],
        stride: usize,
        sfx: &mut [Option<(usize, SfxSeq<'_>)>; MAX_SFX],
    ) -> usize {
        if self.preroll > 0 && matches!(self.state, State::Playing) {
            let mut scratch = [[0.0f32; 2]; 256];
            while self.preroll > 0 {
                let n = (self.preroll as usize).min(scratch.len());
                self.render_frames_inner(&mut scratch[..n], &mut [], 0, sfx);
                self.preroll -= n as u32;
            }
        }
        self.render_frames_inner(out, outs, stride, sfx)
    }

    /// `out` を埋める。`outs` は曲の出口（[`Song::outs`]）の音を書く所で、フレームごとに出口の数（`stride`）ずつ
    /// 並べる（`outs[フレーム × stride + 出口]`）。`stride` が 0 なら出口の音は書かない（つないだ出口の音は捨てる）。
    fn render_frames_inner(
        &mut self,
        out: &mut [[f32; 2]],
        outs: &mut [[f32; 2]],
        stride: usize,
        sfx: &mut [Option<(usize, SfxSeq<'_>)>; MAX_SFX],
    ) -> usize {
        let mut produced = 0;
        // テンポは 1/1000 BPM なので、分母も 1000 倍する（整数の比のまま、誤差なし）
        let denom = 60 * self.sample_rate as u64 * SCALE_ONE * 1000;
        // 音源を呼ぶだけのフレームは貯めて、まとめて作る（`Routed::hold`）。`HOLD` フレームずつ回す
        for (c, chunk) in out.chunks_mut(HOLD).enumerate() {
            let mut held = [false; HOLD];
            self.holding = true;
            for (j, frame) in chunk.iter_mut().enumerate() {
                let i = c * HOLD + j;
                self.last_outs = [[0.0; 2]; MAX_OUTS];
                self.hold_at = j;
                self.held_now = false;
                if self.render_frame(frame, sfx, denom) {
                    produced += 1;
                }
                held[j] = self.held_now;
                if let Some(dst) = outs.get_mut(i * stride..(i + 1) * stride) {
                    dst.copy_from_slice(&self.last_outs[..stride]);
                }
            }
            self.holding = false;
            self.synth.flush();
            for (j, frame) in chunk.iter_mut().enumerate() {
                if held[j] {
                    *frame = self.finish(self.synth.made(j), None);
                }
            }
        }
        produced
    }

    /// 1 フレームを作る。曲（と余韻・効果音）が鳴っている間のフレームなら `true`。
    fn render_frame(
        &mut self,
        frame: &mut [f32; 2],
        sfx: &mut [Option<(usize, SfxSeq<'_>)>; MAX_SFX],
        denom: u64,
    ) -> bool {
        let mut produced = false;
        match self.state {
            State::Paused => {
                *frame = [0.0, 0.0];
                return produced;
            }
            State::Finished => {
                // BGM は終わっても、効果音とショットは鳴らす
                if self.sfx_active() || self.shots_active() {
                    self.step_sfx(sfx);
                    *frame = self.mix();
                    produced = true;
                } else {
                    *frame = [0.0, 0.0];
                }
                return produced;
            }
            State::Tail => {
                self.step_sfx(sfx);
                *frame = self.mix();
                produced = true;
                self.tail_left = self.tail_left.saturating_sub(1);
                if self.tail_left == 0 {
                    self.state = State::Finished;
                }
                return produced;
            }
            State::Playing => {}
        }
        if let Some((m, JumpAt::Beat | JumpAt::Bar, due)) = self.pending_jump {
            if self.tick >= due {
                self.jump(m);
            }
        }
        self.process_events();
        self.pass_points();
        if self.tick >= self.end_tick() {
            let may_loop = self.looping && self.loop_limit.is_none_or(|n| self.loops_done < n);
            if let Some((m, _, _)) = self.pending_jump {
                // 待っている移動は、曲の終わりで（ループや終わりの代わりに）
                self.jump(m);
                self.state = State::Playing;
                self.process_events();
                self.pass_points();
            } else if may_loop {
                self.loops_done = self.loops_done.saturating_add(1);
                let to = self.song.loop_tick.unwrap_or(self.range_start);
                self.seek(to);
                self.state = State::Playing;
                self.notices.push(Notice::Looped(self.loops_done));
                self.process_events();
                self.pass_points();
            } else {
                for ch in 0..self.synth.channels() {
                    self.synth.note_off(ch);
                }
                self.env.fill(EnvChannel::with_frame_hz(self.song.frame_hz));
                self.duty
                    .fill(DutyChannel::with_frame_hz(self.song.frame_hz));
                self.pitch
                    .fill(PitchChannel::with_frame_hz(self.song.frame_hz));
                self.sounding.fill(None);
                self.rebuild_sounding();
                self.notices.push(Notice::Finished);
                self.tail_left = self.synth.tail_frames();
                if self.tail_left == 0 {
                    self.state = State::Finished;
                    if self.sfx_active() || self.shots_active() {
                        self.step_sfx(sfx);
                        *frame = self.mix();
                        produced = true;
                    } else {
                        *frame = [0.0, 0.0];
                    }
                    return produced;
                }
                // 余韻を鳴らす（このフレームから）
                self.state = State::Tail;
                self.step_sfx(sfx);
                *frame = self.mix();
                produced = true;
                self.tail_left -= 1;
                if self.tail_left == 0 {
                    self.state = State::Finished;
                }
                return produced;
            }
        }
        self.tick_envelopes();
        self.tick_duty();
        self.tick_pitch();
        self.step_sfx(sfx);
        *frame = self.mix();
        produced = true;

        self.acc += self.tempo as u64 * self.song.ppq as u64 * self.tempo_scale;
        if self.acc >= denom {
            self.tick += self.acc / denom;
            self.acc %= denom;
        }
        produced
    }

    /// 音源から 1 サンプルを作る（BGM のミュート・ソロと全体の音量を効かせる）。
    pub(super) fn mix(&mut self) -> [f32; 2] {
        let audible = self.audible_mask();
        if self.holding && self.outs_routed == 0 {
            // 音源を呼ぶだけのフレーム：貯めておき、ブロックの終わりにまとめて作る（`render_frames_inner`）。
            // ショットの音は今のフレームの分を作って一緒に貯める（音源が受け取らなければ、作るときに足す）
            let input = (!self.shot_pcm.is_empty()).then(|| self.mix_shots(audible));
            self.synth.hold(self.hold_at, audible, input);
            self.held_now = true;
            return [0.0, 0.0];
        }
        // ショットは音源の仕上げ（リミッターなど）の前に入れてもらう。音源が受け取らなければ後で足す
        let mut shots = None;
        if !self.shot_pcm.is_empty() {
            let frame = self.mix_shots(audible);
            if !self.synth.mix_input(frame) {
                shots = Some(frame);
            }
        }
        let frame = self.synth.next(audible);
        if self.outs_routed != 0 {
            // 出口へ分けた音（つないだ出口だけ。全体の音量は掛け、±1 には収めない）
            let v = self.volume;
            for (dst, src) in self.last_outs.iter_mut().zip(self.synth.outs()) {
                *dst = [src[0] * v, src[1] * v];
            }
        }
        self.finish(frame, shots)
    }

    /// 音源の作ったフレームに、音源が受け取らなかったショットを足し、全体の音量を掛けて ±1 に収める。
    #[inline]
    fn finish(&self, [mut l, mut r]: [f32; 2], shots: Option<[f32; 2]>) -> [f32; 2] {
        if let Some([sl, sr]) = shots {
            l += sl;
            r += sr;
        }
        [
            (l * self.volume).clamp(-1.0, 1.0),
            (r * self.volume).clamp(-1.0, 1.0),
        ]
    }

    /// 音量エンベロープを1サンプル進める。
    pub(super) fn tick_envelopes(&mut self) {
        let sr = self.sample_rate;
        let song = &self.song;
        let synth = &mut self.synth;
        for (ti, ec) in self.env.iter_mut().enumerate() {
            if ec.is_running() {
                let env = envelope_of(song, self.env_current[ti]);
                ec.tick(synth, ti, env, sr);
            }
        }
    }

    /// 音色エンベロープを1サンプル進める。
    pub(super) fn tick_duty(&mut self) {
        let sr = self.sample_rate;
        let song = &self.song;
        let synth = &mut self.synth;
        for (ti, dc) in self.duty.iter_mut().enumerate() {
            if dc.is_running() {
                dc.tick(synth, ti, duty_of(song, self.duty_current[ti]), sr);
            }
        }
    }

    /// 音程エフェクトを1サンプル進める。
    pub(super) fn tick_pitch(&mut self) {
        let sr = self.sample_rate;
        let song = &self.song;
        let synth = &mut self.synth;
        for (ti, pc) in self.pitch.iter_mut().enumerate() {
            // ビブラートの表を選んでいなければ `fx.vib` は常に `None`（`vibrato_of`）。
            // 何も動いていないチャンネルは、毎サンプル `fx` を組み立てずにここで飛ばす
            if self.vib_current[ti].is_none() && !pc.is_running() {
                continue;
            }
            let sounding = self.env[ti].is_held() || self.env[ti].is_releasing();
            let fx = pitch_fx_of(
                song,
                self.vib_current[ti],
                self.detune_current[ti],
                self.arp_current[ti],
            );
            // ビブラートがなく、デチューン・アルペジオも止まっているチャンネルは何もしない
            if fx.vib.is_some() || pc.is_running() {
                pc.tick(synth, ti, sounding, fx, sr);
            }
        }
    }

    /// 再生中の移調をかけた音の高さ。音域の外へ折り返したら（移調ごとに 1 回）通知する。
    fn shift_key(&mut self, ti: usize, key: u8) -> u8 {
        let (k, wrapped) = pikopiko_runtime::transpose_key(&self.synth, ti, key, self.transpose);
        if wrapped && !self.fold_reported {
            self.fold_reported = true;
            self.notices.push(Notice::Transposed { track: ti as u8 });
        }
        k
    }

    /// 今の位置までに届いたイベントを処理する。
    #[inline]
    pub(super) fn process_events(&mut self) {
        // ほとんどのサンプルには届いたイベントがない。そのときは呼び出しごと飛ばす（結果は同じ）
        if self
            .song
            .events
            .get(self.next_event)
            .is_some_and(|e| e.tick <= self.tick)
        {
            self.process_due_events();
        }
    }

    /// 今の位置までに届いたイベントを全部処理する（[`Player::process_events`] の本体）。
    fn process_due_events(&mut self) {
        let mut changed = false;
        while let Some(e) = self.song.events.get(self.next_event) {
            if e.tick > self.tick {
                break;
            }
            let e = *e;
            self.next_event += 1;
            let ti = e.track as usize;
            match e.kind {
                EventKind::NoteOn { key, vel } => {
                    let key = self.shift_key(ti, key);
                    if let Some(ec) = self.env.get_mut(ti) {
                        // 音を離していれば新しい音なので、選んでいるエンベロープに切り替える
                        let retrigger = !ec.is_held();
                        if retrigger {
                            self.env_current[ti] = self.env_selected[ti];
                            self.vib_current[ti] = self.vib_selected[ti];
                            self.detune_current[ti] = self.detune_selected[ti];
                            self.arp_current[ti] = self.arp_selected[ti];
                            self.duty_current[ti] = self.duty_selected[ti];
                        }
                        if retrigger {
                            // 音色のエンベロープも、音源の note_on より前に最初の段の音色にする
                            let d = duty_of(&self.song, self.duty_current[ti]);
                            self.duty[ti].note_on(&mut self.synth, ti, d);
                        }
                        // 音程のずれは、音源の note_on より前に渡す
                        self.pitch[ti].note_on(
                            &mut self.synth,
                            ti,
                            retrigger,
                            pitch_fx_of(
                                &self.song,
                                self.vib_current[ti],
                                self.detune_current[ti],
                                self.arp_current[ti],
                            ),
                        );
                        let env = envelope_of(&self.song, self.env_current[ti]);
                        ec.note_on(&mut self.synth, ti, key, vel, env);
                    }
                    self.record_note_on(ti, &[key]);
                    if let Some(s) = self.sounding.get_mut(ti) {
                        *s = Some(e.span);
                        changed = true;
                    }
                }
                EventKind::Chord { keys, vel, legato } => {
                    let mut shifted = [0u8; crate::compiler::song::MAX_CHORD_NOTES];
                    let src = keys.as_slice();
                    let count = src.len();
                    for (d, &k) in shifted.iter_mut().zip(src) {
                        *d = self.shift_key(ti, k);
                    }
                    if let Some(ec) = self.env.get_mut(ti) {
                        // 和音はいつも新しい音として、選んでいるエンベロープと音程エフェクトで始める
                        self.env_current[ti] = self.env_selected[ti];
                        self.vib_current[ti] = self.vib_selected[ti];
                        self.detune_current[ti] = self.detune_selected[ti];
                        self.arp_current[ti] = self.arp_selected[ti];
                        self.duty_current[ti] = self.duty_selected[ti];
                        let d = duty_of(&self.song, self.duty_current[ti]);
                        self.duty[ti].note_on(&mut self.synth, ti, d);
                        self.pitch[ti].note_on(
                            &mut self.synth,
                            ti,
                            true,
                            pitch_fx_of(
                                &self.song,
                                self.vib_current[ti],
                                self.detune_current[ti],
                                self.arp_current[ti],
                            ),
                        );
                        let env = envelope_of(&self.song, self.env_current[ti]);
                        ec.chord_on(&mut self.synth, ti, &shifted[..count], vel, legato, env);
                    }
                    self.record_note_on(ti, &shifted[..count]);
                    if let Some(s) = self.sounding.get_mut(ti) {
                        *s = Some(e.span);
                        changed = true;
                    }
                }
                EventKind::NoteOff => {
                    self.record_note_off(ti);
                    if let Some(ec) = self.env.get_mut(ti) {
                        self.pitch[ti].note_off(pitch_fx_of(
                            &self.song,
                            self.vib_current[ti],
                            self.detune_current[ti],
                            self.arp_current[ti],
                        ));
                        let env = envelope_of(&self.song, self.env_current[ti]);
                        ec.note_off(&mut self.synth, ti, env);
                        let d = duty_of(&self.song, self.duty_current[ti]);
                        self.duty[ti].note_off(&mut self.synth, ti, d);
                    }
                    if let Some(s) = self.sounding.get_mut(ti) {
                        *s = None;
                        changed = true;
                    }
                }
                EventKind::Tempo(t) => {
                    self.tempo = t;
                    self.send_tempo();
                }
                EventKind::Tone(t) => {
                    self.synth.set_tone(ti, t);
                    if let Some(s) = self.tone_set.get_mut(ti) {
                        *s = t;
                    }
                }
                EventKind::Wave(i) => {
                    if let Some(w) = self.song.waves.get(i as usize) {
                        self.synth.set_wave(ti, w);
                    }
                }
                EventKind::FmPatch(i) => {
                    if let Some(p) = self.song.fm_patches.get(i as usize) {
                        self.synth.set_patch(ti, p);
                    }
                }
                EventKind::Param { id, value } => {
                    pikopiko_runtime::set_param_id(&mut self.synth, ti, id, value)
                }
                EventKind::Envelope(i) => {
                    if let Some(s) = self.env_selected.get_mut(ti) {
                        *s = Some(i);
                    }
                }
                EventKind::Vibrato(i) => {
                    if let Some(s) = self.vib_selected.get_mut(ti) {
                        *s = i;
                    }
                }
                EventKind::Detune(i) => {
                    if let Some(s) = self.detune_selected.get_mut(ti) {
                        *s = i;
                    }
                }
                EventKind::Arp(i) => {
                    if let Some(s) = self.arp_selected.get_mut(ti) {
                        *s = i;
                    }
                }
                EventKind::Duty(i) => {
                    if let Some(s) = self.duty_selected.get_mut(ti) {
                        *s = i;
                    }
                    if i.is_none() {
                        // 解除：動かしていた音色を止め、最後に書いた音色へ戻す
                        self.duty_current[ti] = None;
                        self.duty[ti].reset();
                        let t = self.tone_set[ti];
                        self.synth.set_tone(ti, t);
                    }
                }
                EventKind::Portamento { cents, frames } => {
                    if let Some(pc) = self.pitch.get_mut(ti) {
                        let vib = vibrato_of(&self.song, self.vib_current[ti]);
                        pc.glide(&mut self.synth, ti, cents, frames, vib);
                    }
                }
                EventKind::Shot { id, vel } => self.start_shot(id, vel, e.track),
            }
        }
        if changed {
            self.rebuild_sounding();
        }
    }
}
