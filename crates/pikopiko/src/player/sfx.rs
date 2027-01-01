//! 効果音の割り込み：BGM と同じ音源のチャンネルを借りて効果音を鳴らし、終わったら BGM の状態を
//! 書き戻す（`Player::register_sfx`・`play_sfx`・`stop_sfx` など）。
//!
//! 効果音はバイナリにして `Sequencer` で鳴らし、BGM の音源の呼び出しは `Routed` を通して
//! ランタイムの `Interrupt` に任せる（マイコンのランタイムと同じ道を通り、同じ音になるように）。
//! 効果音を登録しない間は、この道を通らない。

use super::*;

/// 効果音の割り込みの状態（チャンネル 32 本、パラメータ 64 個まで覚える）。
pub(super) type Ints = Interrupt<32, 64>;

/// BGM を鳴らす音源。効果音を登録していれば、効果音に貸しているチャンネルへの BGM の書き込みを
/// 影の状態にだけ入れる（[`Interrupt::bgm`]）。登録していなければ、音源へそのまま渡す。
///
/// フレームを貯めておく役もする：再生役は、音源を呼ぶだけのフレームを [`Routed::hold`] で貯め、音源へのほかの
/// 呼び出し（イベント・エンベロープ・効果音など）の前か、ブロックの終わり（[`Routed::flush`]）に、貯めた分を
/// [`Synth::next_block`] でまとめて作る。どの呼び出しも先に貯めた分を作るので、音源が受け取る呼び出しの順番は
/// 1 フレームずつ作るときと同じになる（音もビット単位で同じ）。音源へ直接触るときも [`Routed::parts`] を通す。
pub(super) struct Routed {
    inner: Box<dyn Synth>,
    ints: Option<Box<Ints>>,
    /// 貯めているフレームの数（まだ音源で作っていない）。
    held: usize,
    /// 貯めている最初のフレームの置き場（`made` の添字）。
    held_at: usize,
    /// 貯めているフレームの、鳴らすチャンネルのマスク。
    held_audible: u32,
    /// 貯めているフレームに、外から足す音（ショット）があるか（あれば `inputs` に置く）。
    held_mixed: bool,
    /// 貯めたフレームに外から足す音（[`HOLD`] フレーム。作るときに確保する）。
    inputs: Box<[[f32; 2]]>,
    /// 貯めたフレームを作った置き場（[`HOLD`] フレーム。作るときに確保する）。
    made: Box<[[f32; 2]]>,
}

/// 1 回に貯めるフレームの数の上限（再生役は `render` をこの長さずつに分けて回す）。
pub(super) const HOLD: usize = 256;

impl Routed {
    pub(super) fn new(inner: Box<dyn Synth>) -> Self {
        Routed {
            inner,
            ints: None,
            held: 0,
            held_at: 0,
            held_audible: 0,
            held_mixed: false,
            inputs: vec![[0.0; 2]; HOLD].into_boxed_slice(),
            made: vec![[0.0; 2]; HOLD].into_boxed_slice(),
        }
    }

    /// 置き場 `at`（`HOLD` 未満）のフレームを、まだ作らずに貯める。`input` はそのフレームに外から足す音
    /// （ショット。[`Synth::mix_input`] で渡す音）。続きでない・マスクや足す音の有無が違うときは、先に貯めた分を作る。
    #[inline]
    pub(super) fn hold(&mut self, at: usize, audible: u32, input: Option<[f32; 2]>) {
        let mixed = input.is_some();
        if self.held > 0
            && (at != self.held_at + self.held
                || audible != self.held_audible
                || mixed != self.held_mixed)
        {
            self.flush();
        }
        if self.held == 0 {
            self.held_at = at;
            self.held_audible = audible;
            self.held_mixed = mixed;
        }
        if let Some(x) = input {
            self.inputs[at] = x;
        }
        self.held += 1;
    }

    /// 貯めたフレームを音源でまとめて作り、置き場に書く。
    #[inline]
    pub(super) fn flush(&mut self) {
        if self.held == 0 {
            return;
        }
        let range = self.held_at..self.held_at + self.held;
        let out = &mut self.made[range.clone()];
        let audible = self.held_audible;
        self.held = 0;
        let synth: &mut dyn Synth = &mut *self.inner;
        match (self.ints.as_deref_mut(), self.held_mixed) {
            (Some(i), true) => i
                .bgm(synth)
                .next_block_with(audible, &self.inputs[range], out),
            (Some(i), false) => i.bgm(synth).next_block(audible, out),
            (None, true) => synth.next_block_with(audible, &self.inputs[range], out),
            (None, false) => synth.next_block(audible, out),
        }
    }

    /// 置き場 `at` に作ったフレーム（[`Routed::flush`] の後に読む）。
    #[inline]
    pub(super) fn made(&self, at: usize) -> [f32; 2] {
        debug_assert_eq!(self.held, 0, "貯めた分を作る前に読んだ");
        self.made[at]
    }

    /// 貯めた分を作ってから、音源と効果音の割り込みを渡す（音源へ直接触るとき）。
    pub(super) fn parts(&mut self) -> (&mut dyn Synth, Option<&mut Ints>) {
        self.flush();
        (&mut *self.inner, self.ints.as_deref_mut())
    }

    /// 効果音の割り込みを持っているか。
    pub(super) fn has_ints(&self) -> bool {
        self.ints.is_some()
    }

    /// 効果音の割り込みを付ける。
    pub(super) fn set_ints(&mut self, ints: Box<Ints>) {
        self.flush();
        self.ints = Some(ints);
    }
}

/// BGM の音源の呼び出しを、効果音を登録していれば `Interrupt` 経由に、していなければ直接に回す。
/// 呼ぶ前に、貯めたフレームを作る（呼び出しの順番を 1 フレームずつのときと同じにする）。
macro_rules! route {
    ($self:ident, $name:ident ( $($arg:expr),* )) => {{
        $self.flush();
        match $self.ints.as_deref_mut() {
            Some(i) => i.bgm(&mut *$self.inner).$name($($arg),*),
            None => $self.inner.$name($($arg),*),
        }
    }};
}

/// 音源へそのまま渡す呼び出し（効果音の割り込みを通さない）。呼ぶ前に、貯めたフレームを作る。
macro_rules! direct {
    ($self:ident, $name:ident ( $($arg:expr),* )) => {{
        $self.flush();
        $self.inner.$name($($arg),*)
    }};
}

/// 音源の状態を読むだけの呼び出し。フレームを貯めている間には呼ばない（開発のビルドで確かめる）。
macro_rules! read {
    ($self:ident, $name:ident ( $($arg:expr),* )) => {{
        debug_assert_eq!($self.held, 0, "フレームを貯めている間に音源の状態を読んだ");
        $self.inner.$name($($arg),*)
    }};
}

impl Synth for Routed {
    fn channels(&self) -> usize {
        self.inner.channels()
    }
    fn reset(&mut self) {
        route!(self, reset())
    }
    fn set_tone(&mut self, ch: usize, tone: u8) {
        route!(self, set_tone(ch, tone))
    }
    fn prepare_tone(&mut self, tone: u8) {
        direct!(self, prepare_tone(tone))
    }
    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        direct!(self, prepare_param(ch, param, value))
    }
    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        route!(self, set_wave(ch, wave))
    }
    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        route!(self, set_patch(ch, patch))
    }
    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        route!(self, set_param(ch, param, value))
    }
    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        route!(self, set_param_hi(ch, param, value))
    }
    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        read!(self, param_hi(ch, param))
    }
    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        route!(self, note_on(ch, key, vel))
    }
    fn note_off(&mut self, ch: usize) {
        route!(self, note_off(ch))
    }
    fn set_volume(&mut self, ch: usize, vel: u8) {
        route!(self, set_volume(ch, vel))
    }
    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        route!(self, set_pitch(ch, cents_q8))
    }
    fn next(&mut self, audible: u32) -> [f32; 2] {
        route!(self, next(audible))
    }
    fn next_block(&mut self, audible: u32, out: &mut [[f32; 2]]) {
        route!(self, next_block(audible, out))
    }
    fn next_block_with(&mut self, audible: u32, input: &[[f32; 2]], out: &mut [[f32; 2]]) {
        route!(self, next_block_with(audible, input, out))
    }
    fn set_tempo(&mut self, bpm_milli: u32) {
        direct!(self, set_tempo(bpm_milli))
    }
    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        route!(self, chord_on(ch, keys, vel, legato))
    }
    fn tail_frames(&self) -> u32 {
        read!(self, tail_frames())
    }
    fn latency_frames(&self) -> u32 {
        read!(self, latency_frames())
    }
    fn set_master_limiter(&mut self, on: bool) {
        direct!(self, set_master_limiter(on))
    }
    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        direct!(self, route_out(track, slot))
    }
    fn outs(&self) -> &[[f32; 2]] {
        read!(self, outs())
    }
    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        read!(self, param(ch, param))
    }
    fn set_sfx_mask(&mut self, mask: u32) {
        direct!(self, set_sfx_mask(mask))
    }
    fn shot_duck(&mut self) {
        direct!(self, shot_duck())
    }
    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        route!(self, mix_input(frame))
    }
}

/// 登録した効果音。
pub(super) struct SfxEntry {
    /// イベント列バイナリ。
    pub(super) data: Box<[u8]>,
    pub(super) tracks: u8,
    pub(super) tone: u8,
}

/// 効果音のシーケンサー（曲データを外した状態で持ち、`render` の間だけ付ける）。
pub(super) type SfxSeq<'a> = Sequencer<'a, MAX_SFX_TRACKS>;

impl Player {
    /// 鳴っている効果音があるか。
    pub fn sfx_active(&self) -> bool {
        self.sfx_playing.iter().any(Option::is_some)
    }

    /// 効果音 `id` が鳴っているか。
    pub fn is_sfx_playing(&self, id: SfxId) -> bool {
        self.sfx_playing.contains(&Some(id.0))
    }

    /// Registers a sound effect that borrows the music's channels. Songs that combine synths borrow only the channels of the effect's synth.
    ///
    /// 効果音を登録する。効果音は 1 つの音源（範囲のない `#synth`）の曲で、トラックは 4 本まで。
    /// 音源は BGM と同じもの、BGM が音源を束ねた曲（範囲つきの `#synth`。[`Song::has_synth_ranges`]）なら
    /// その中のどれか 1 つ（同じ名前の音源が複数あれば先頭。選ぶときは [`Player::register_sfx_on`]）。
    /// 合わなければ [`SfxError::SynthMismatch`]。
    ///
    /// 束ねた BGM では、効果音はその音源のトラックだけを借りる（ファミコン・メガドライブのように「BGM の 1 チャンネルが
    /// 黙って効果音が鳴る」）。[`SfxChannels::AUTO`] はその音源の後ろのトラックから借り、番号で選ぶときは BGM の
    /// トラックの番号（0 = A）で、その音源のトラックだけを選べる（ほかは [`SfxError::BadChannels`]）。1 つの `Player` に
    /// 登録する効果音は、すべて同じ音源にする（違えば [`SfxError::SynthMismatch`]）。
    ///
    /// ここでイベント列バイナリにしてメモリを確保するので、オーディオスレッドでは呼ばない
    /// （鳴らす [`Command::PlaySfx`] は確保しない）。
    pub fn register_sfx(&mut self, sfx: &Song) -> Result<SfxId, SfxError> {
        if sfx.has_synth_ranges() {
            return Err(SfxError::SynthMismatch);
        }
        let name = &sfx.primary_synth().name;
        let synth = self
            .song
            .synths
            .iter()
            .position(|c| &c.name == name)
            .ok_or(SfxError::SynthMismatch)?;
        self.register_sfx_on(sfx, synth)
    }

    /// Registers a sound effect on the `synth`-th synth of a song that combines synths (see [`Player::register_sfx`]).
    ///
    /// 効果音を、BGM の `synth` 番目の音源（[`Song::synths`] の添字。`#synth` の行の順、0 から）のトラックを借りるものとして
    /// 登録する。同じ音源を 2 回束ねた BGM で、借りる側を選ぶための口。音源の名前が合わない・範囲の外・前に登録した効果音と
    /// 違う音源なら [`SfxError::SynthMismatch`]。ほかは [`Player::register_sfx`] と同じ。
    pub fn register_sfx_on(&mut self, sfx: &Song, synth: usize) -> Result<SfxId, SfxError> {
        let target = self.song.synths.get(synth).ok_or(SfxError::SynthMismatch)?;
        if sfx.has_synth_ranges() || sfx.primary_synth().name != target.name {
            return Err(SfxError::SynthMismatch);
        }
        if self.sfx_synth.is_some_and(|s| s != synth) {
            return Err(SfxError::SynthMismatch);
        }
        if sfx.tracks.is_empty() || sfx.tracks.len() > MAX_SFX_TRACKS {
            return Err(SfxError::BadTracks);
        }
        if self.sfx.len() >= MAX_REGISTERED_SFX {
            return Err(SfxError::Full);
        }
        // 効果音が使う音色も、鳴らす前に知らせる
        super::announce_tones(self.synth.parts().0, sfx);
        if self.song.has_synth_ranges() {
            // 束ねた BGM では、効果音の音源のトラックにだけ知らせる（ほかの音源ではパラメータの番号の意味が違う）
            for t in self.song.synth_tracks(synth) {
                super::announce_params_on(self.synth.parts().0, sfx, t);
            }
        } else {
            super::announce_params(self.synth.parts().0, sfx, true);
        }
        let data = crate::export::binary::encode(sfx)
            .map_err(|_| SfxError::Encode)?
            .into_boxed_slice();
        let seq = SfxSeq::new(&data, self.sample_rate)
            .map_err(|_| SfxError::Encode)?
            .unbind();
        if !self.synth.has_ints() {
            let mut ints = Box::new(Ints::new());
            if self.song.has_synth_ranges() {
                // 束ねた BGM：パラメータの既定値は効果音の音源のもの、貸すのはその音源のトラックだけ
                let info = crate::synth::find(crate::synth::all(), &target.name)
                    .map(spec_param_info)
                    .unwrap_or_default();
                for (id, default, wide) in info {
                    ints.set_param_info(id, default, wide);
                }
                let tracks = self.song.synth_tracks(synth);
                let mask = tracks
                    .iter()
                    .filter(|&&t| t < 32)
                    .fold(0u32, |m, &t| m | 1 << t);
                let first = tracks.first().copied().unwrap_or(0) as u8;
                ints.set_scope(mask, first);
            } else {
                for &(id, default, wide) in &self.param_info {
                    ints.set_param_info(id, default, wide);
                }
            }
            ints.set_default_tone(self.song.default_tone);
            self.synth.set_ints(ints);
        }
        self.sfx_synth = Some(synth);
        let id = SfxId(self.sfx.len() as u8);
        self.sfx.push(SfxEntry {
            data,
            tracks: sfx.tracks.len() as u8,
            tone: sfx.default_tone,
        });
        self.sfx_seqs.push(Some(seq));
        Ok(id)
    }

    /// 登録した効果音を、BGM のチャンネルを借りて頭から鳴らす。メモリ確保はしない。
    ///
    /// `channels` は効果音のトラックを置く BGM のチャンネル（[`SfxChannels::AUTO`] なら後ろから）。
    /// 借りたいチャンネルを別の効果音が使っていれば、`priority` が同じか高いときだけ取り替える。
    /// 同じ効果音が鳴っていれば頭から鳴らし直す。`looping` なら効果音の曲のループ点
    /// （なければ頭）へ戻って、止めるまで鳴らし続ける。
    /// 鳴らせなければ通知 [`Notice::SfxRejected`] も出す。
    pub fn play_sfx(
        &mut self,
        id: SfxId,
        channels: SfxChannels,
        priority: u8,
        looping: bool,
    ) -> Result<(), SfxError> {
        let r = self.try_play_sfx(id, channels, priority, looping);
        if r.is_err() {
            self.notices.push(Notice::SfxRejected(id));
        }
        r
    }

    pub(super) fn try_play_sfx(
        &mut self,
        id: SfxId,
        channels: SfxChannels,
        priority: u8,
        looping: bool,
    ) -> Result<(), SfxError> {
        let e = id.0 as usize;
        let entry = self.sfx.get(e).ok_or(SfxError::Unknown)?;
        let (tracks, tone) = (entry.tracks as usize, entry.tone);
        let (inner, ints) = self.synth.parts();
        let Some(ints) = ints else {
            return Err(SfxError::Unknown);
        };
        let slot = match self.sfx_playing.iter().position(|p| *p == Some(id.0)) {
            Some(s) => s,
            None => self
                .sfx_playing
                .iter()
                .position(Option::is_none)
                .ok_or(SfxError::Busy)?,
        };
        let replaced = ints
            .start(inner, slot, tracks, channels, priority, tone)
            .map_err(|err| match err {
                interrupt::SfxError::Busy => SfxError::Busy,
                _ => SfxError::BadChannels,
            })?;
        for i in 0..MAX_SFX {
            if replaced & (1 << i) != 0 {
                if let Some(old) = self.sfx_playing[i].take() {
                    self.notices.push(Notice::SfxFinished(SfxId(old)));
                }
            }
        }
        if let Some(seq) = self.sfx_seqs[e].as_mut() {
            seq.restart();
            seq.set_looping(looping);
        }
        self.sfx_playing[slot] = Some(id.0);
        Ok(())
    }

    /// 効果音を止めてチャンネルを BGM に返す。鳴っていなければ何もしない。
    pub fn stop_sfx(&mut self, id: SfxId) {
        if let Some(slot) = self.sfx_playing.iter().position(|p| *p == Some(id.0)) {
            if let (inner, Some(ints)) = self.synth.parts() {
                ints.stop(inner, slot);
            }
            self.sfx_playing[slot] = None;
            self.notices.push(Notice::SfxFinished(id));
        }
    }

    /// 鳴っている効果音をすべて止める。
    pub fn stop_all_sfx(&mut self) {
        for slot in 0..MAX_SFX {
            if let Some(id) = self.sfx_playing[slot] {
                self.stop_sfx(SfxId(id));
            }
        }
    }

    /// 鳴っている効果音を 1 サンプル進める。終わった効果音はチャンネルを BGM に返す。
    #[inline]
    pub(super) fn step_sfx(&mut self, sfx: &mut [Option<(usize, SfxSeq<'_>)>; MAX_SFX]) {
        // 効果音が鳴っていなければ何もしない（ほとんどの曲・ほとんどのサンプル。結果は同じ）
        if self.sfx_active() {
            self.step_playing_sfx(sfx);
        }
    }

    /// 鳴っている効果音を 1 サンプル進める（[`Player::step_sfx`] の本体）。
    fn step_playing_sfx(&mut self, sfx: &mut [Option<(usize, SfxSeq<'_>)>; MAX_SFX]) {
        let (inner, ints) = self.synth.parts();
        let Some(ints) = ints else {
            return;
        };
        for (slot, bound) in sfx.iter_mut().enumerate() {
            let Some(id) = self.sfx_playing[slot] else {
                continue;
            };
            let Some((e, seq)) = bound.as_mut() else {
                continue;
            };
            if *e != id as usize {
                continue;
            }
            if !seq.step(&mut ints.sfx(&mut *inner, slot)) {
                ints.stop(&mut *inner, slot);
                self.sfx_playing[slot] = None;
                self.notices.push(Notice::SfxFinished(SfxId(id)));
            }
        }
    }

    /// 鳴らすチャンネルのビットマスク。
    #[inline]
    pub(super) fn audible_mask(&self) -> u32 {
        self.audible
    }

    /// `muted`・`solo` を変えたあとに、鳴らすチャンネルのビットマスクを求め直す。
    pub(super) fn refresh_audible(&mut self) {
        let solo = self
            .solo
            .map(|t| self.solo_masks.get(usize::from(t)).copied().unwrap_or(0));
        self.audible = audible_of(&self.muted, solo);
    }
}

/// ミュート（`muted`）と、ソロのトラックで鳴らすチャンネル（`solo`。[`super::solo`]）から、鳴らすチャンネルの
/// ビットマスクを求める。
pub(super) fn audible_of(muted: &[bool], solo: Option<u32>) -> u32 {
    match solo {
        Some(mask) => mask,
        None => {
            let mut m = 0u32;
            for (i, muted) in muted.iter().enumerate().take(32) {
                if !muted {
                    m |= 1 << i;
                }
            }
            m
        }
    }
}
