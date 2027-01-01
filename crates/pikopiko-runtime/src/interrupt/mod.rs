//! 効果音の割り込み。BGM のチャンネルを効果音に貸し、終わったら BGM の状態に戻して返す。
//!
//! 効果音は BGM と同じ音源の、指定したチャンネルを借りて鳴らす。借りている間も BGM は
//! 進み続け、そのチャンネルへの書き込み（音色・パラメータ・音を鳴らす・止める・音量・音の高さ）は
//! **影の状態**にだけ記録する。効果音が終わったら、影の状態を音源に書き戻して返す
//! （鳴っていた音は、その場で鳴らし直す）。
//!
//! - BGM は [`Interrupt::bgm`] が返す音源（[`BgmSynth`]）に向けて鳴らす。
//! - 効果音は [`Interrupt::sfx`] が返す音源（[`SfxSynth`]）に向けて鳴らす。効果音のトラック番号を
//!   借りたチャンネルの番号に読み替える。
//! - [`Interrupt::render`] は、BGM と効果音の [`Sequencer`] を 1 つの音源で鳴らす。
//!
//! ヒープは使わない。チャンネル数の上限 `CH`（32 まで）と、チャンネルごとに覚えるパラメータの数
//! `K` は const generics で決める。
//!
//! ```
//! use pikopiko_runtime::interrupt::{Interrupt, SfxChannels};
//! # use pikopiko_runtime::Synth;
//! # struct Quiet;
//! # impl Synth for Quiet {
//! #     fn channels(&self) -> usize { 3 }
//! #     fn reset(&mut self) {}
//! #     fn set_tone(&mut self, _: usize, _: u8) {}
//! #     fn set_param(&mut self, _: usize, _: u8, _: u32) {}
//! #     fn note_on(&mut self, _: usize, _: u8, _: u8) {}
//! #     fn note_off(&mut self, _: usize) {}
//! #     fn set_volume(&mut self, _: usize, _: u8) {}
//! #     fn set_pitch(&mut self, _: usize, _: i32) {}
//! #     fn next(&mut self, _: u32) -> [f32; 2] { [0.0; 2] }
//! # }
//! let mut synth = Quiet;
//! let mut ints = Interrupt::<3, 8>::new();
//! // 効果音の枠 0 を、後ろのチャンネル（C）を借りて、優先度 10 で鳴らし始める
//! ints.start(&mut synth, 0, 1, SfxChannels::AUTO, 10, 0).unwrap();
//! assert_eq!(ints.borrowed(), 0b100);
//! // 効果音が終わったら返す（BGM の状態に戻る）
//! ints.stop(&mut synth, 0);
//! assert_eq!(ints.borrowed(), 0);
//! ```
//!
//! [`Sequencer`]: crate::binary::Sequencer

use crate::binary::Sequencer;
use crate::Synth;

/// 同時に鳴らせる効果音の数（割り込みの枠の数）。
pub const MAX_SFX: usize = 4;
/// 1 つの効果音のトラック数の上限。
pub const MAX_SFX_TRACKS: usize = 4;
/// パラメータの番号の数（`u8`）。
const PARAM_IDS: usize = 256;
/// 和音の音の数の上限（`Synth::chord_on`）。
const CHORD_MAX: usize = 8;

mod bgm;
mod channels;
mod sfx;
mod shadow;

pub use bgm::BgmSynth;
pub use channels::{SfxChannels, SfxError};
pub use sfx::SfxSynth;
use shadow::{Bits, ParamTable, Shadow, Slot};

/// Plays sound effects over the background music on a microcontroller: borrows channels for the effect and restores the music's state afterwards.
///
/// 効果音の割り込みの状態（BGM の影の状態と、割り込みの枠）。
///
/// `CH` はチャンネル数の上限（32 まで）、`K` はチャンネルごと・音源全体で覚えるパラメータの数。
#[derive(Debug, Clone)]
pub struct Interrupt<const CH: usize, const K: usize> {
    shadow: [Shadow<K>; CH],
    /// チャンネルの持ち主（0 = BGM、i + 1 = 枠 i）。
    owner: [u8; CH],
    /// 音源全体のパラメータの番号。
    synth_wide: Bits,
    /// 音源全体のパラメータの、BGM の値。
    global: ParamTable<K>,
    /// 音源全体のパラメータの、BGM が初めて書く前の音源の値。
    global_initial: ParamTable<K>,
    /// パラメータの既定値（トラック単位と音源全体の両方）。
    defaults: ParamTable<K>,
    /// BGM の既定の音色（BGM が音色を書いていないチャンネルに返すときに使う）。
    default_tone: Option<u8>,
    /// 鳴っている効果音が書いた、音源全体のパラメータ（BGM の書き込みを止める）。
    held: Bits,
    slots: [Slot<K>; MAX_SFX],
    /// BGM が音色・波形メモリを書いた通し番号（[`Shadow::wave_seq`] に記録する）。
    wave_seq: u32,
    /// 効果音に貸すチャンネルのビットマスク（[`Interrupt::set_scope`]）。既定は全部。
    scope: u32,
    /// 音源全体のパラメータを書き戻すときに使うチャンネル（[`Interrupt::set_scope`]）。既定は 0。
    global_channel: u8,
}

impl<const CH: usize, const K: usize> Default for Interrupt<CH, K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CH: usize, const K: usize> Interrupt<CH, K> {
    /// 何も借りていない状態。
    pub const fn new() -> Self {
        Interrupt {
            shadow: [Shadow::EMPTY; CH],
            owner: [0; CH],
            synth_wide: Bits::EMPTY,
            global: ParamTable::EMPTY,
            global_initial: ParamTable::EMPTY,
            defaults: ParamTable::EMPTY,
            default_tone: None,
            held: Bits::EMPTY,
            slots: [Slot::EMPTY; MAX_SFX],
            wave_seq: 0,
            scope: u32::MAX,
            global_channel: 0,
        }
    }

    /// パラメータ `id` の既定値を知らせる。`synth_wide` なら音源全体のパラメータ
    /// （1 チャンネルに書くと音源全体に効く。AY の `%env_shape` など）。
    /// 効果音を鳴らし始めるときと返すときに、既定値に戻すのに使う（BGM か効果音が書いたものだけ。
    /// 書いていないパラメータは音源の初めの値のまま触らない）。
    pub fn set_param_info(&mut self, id: u8, default: u32, synth_wide: bool) {
        self.defaults.put(id, default);
        if synth_wide {
            self.synth_wide.set(id);
        } else {
            self.synth_wide.clear(id);
        }
    }

    /// 効果音に貸すチャンネルを、ビットマスク `channels` に絞る（既定は全部）。`global_channel` は、
    /// 音源全体のパラメータを書き戻すときに使うチャンネル（既定は 0）。
    ///
    /// 何のためにあるか：複数の音源を束ねた BGM（[`crate::rack::Rack`]）で、効果音を 1 つの音源のチャンネルだけで
    /// 鳴らすため。束ではパラメータの番号が音源ごとに違うので、
    /// - 効果音のトラックは範囲の中のチャンネルだけに割り当てる（[`SfxChannels::AUTO`] は範囲の中の後ろから。
    ///   範囲の外を指す割り当ては [`SfxError::BadChannels`]）。
    /// - 音源全体のパラメータ（[`Interrupt::set_param_info`] の `synth_wide`）として扱うのは、範囲の中のチャンネルへの
    ///   書き込みだけ。範囲の外のチャンネル（ほかの音源）への書き込みは、番号が重なってもトラック単位として影の状態に入れる
    ///   （効果音が同じ番号を書いても止めない）。
    /// - 音源全体のパラメータは `global_channel`（効果音の音源のチャンネル）へ書き戻す。束はチャンネルで音源を選ぶので、
    ///   0 では別の音源に届きうる。
    ///
    /// 範囲の外のチャンネルの影の状態（BGM のシークで戻すため）は、今までどおり持つ。
    pub fn set_scope(&mut self, channels: u32, global_channel: u8) {
        self.scope = channels;
        self.global_channel = global_channel;
    }

    /// チャンネル `ch` が範囲（[`Interrupt::set_scope`]）の中か。
    fn in_scope(&self, ch: usize) -> bool {
        ch >= 32 || self.scope & (1 << ch) != 0
    }

    /// BGM の既定の音色を知らせる（BGM が音色を書いていないチャンネルに返すときに使う）。
    pub fn set_default_tone(&mut self, tone: u8) {
        self.default_tone = Some(tone);
    }

    /// 借りているチャンネルのビットマスク。
    pub fn borrowed(&self) -> u32 {
        let mut m = 0u32;
        for (i, o) in self.owner.iter().enumerate().take(32) {
            if *o != 0 {
                m |= 1 << i;
            }
        }
        m
    }

    /// 枠 `slot` の効果音が鳴っているか。
    pub fn is_active(&self, slot: usize) -> bool {
        self.slots.get(slot).is_some_and(|s| s.active)
    }

    /// 鳴っている効果音があるか。
    pub fn any_active(&self) -> bool {
        self.slots.iter().any(|s| s.active)
    }

    /// 鳴らすチャンネルのマスク。BGM のミュート・ソロ（`bgm_audible`）は借りていないチャンネルに
    /// だけ効き、借りているチャンネル（効果音）はいつも鳴らす。
    pub fn audible(&self, bgm_audible: u32) -> u32 {
        let b = self.borrowed();
        (bgm_audible & !b) | b
    }

    /// BGM を鳴らすための音源。借りているチャンネルへの書き込みは影の状態にだけ入る。
    pub fn bgm<'c, C: Synth + ?Sized>(&'c mut self, synth: &'c mut C) -> BgmSynth<'c, C, CH, K> {
        BgmSynth { synth, ints: self }
    }

    /// 枠 `slot` の効果音を鳴らすための音源。トラック番号を借りたチャンネルに読み替える。
    pub fn sfx<'c, C: Synth + ?Sized>(
        &'c mut self,
        synth: &'c mut C,
        slot: usize,
    ) -> SfxSynth<'c, C, CH, K> {
        SfxSynth {
            synth,
            ints: self,
            slot: slot.min(MAX_SFX - 1),
        }
    }

    /// 影の状態と割り当てを捨てる（音源をリセットした後に呼ぶ）。設定（既定値、音源全体の
    /// パラメータの番号、既定の音色）は残す。
    pub fn clear(&mut self) {
        self.shadow = [Shadow::EMPTY; CH];
        self.owner = [0; CH];
        self.global = ParamTable::EMPTY;
        self.global_initial = ParamTable::EMPTY;
        self.held = Bits::EMPTY;
        self.slots = [Slot::EMPTY; MAX_SFX];
        self.wave_seq = 0;
    }

    /// パラメータ `id` を BGM が書く前の値（読めた初めの値、なければ既定値）。
    fn initial_of(&self, c: usize, id: u8) -> Option<u32> {
        if self.synth_wide.has(id) {
            self.global_initial.get(id)
        } else {
            self.shadow[c].initial.get(id)
        }
        .or_else(|| self.defaults.get(id))
    }

    /// 効果音を鳴らしたまま、BGM の状態だけを初めに戻す（BGM のシーク・ループで戻るときに、
    /// 音源全体をリセットする代わりに使う）。BGM のチャンネルは音を止め、音の高さのずれを 0 に、
    /// 音色とトラック単位のパラメータを既定値にする。効果音が書いていない音源全体のパラメータも
    /// 既定値にする。影の状態は空にする（この後 BGM が移動先までの状態を書き直す）。
    pub fn reset_bgm<C: Synth + ?Sized>(&mut self, synth: &mut C) {
        let n = synth.channels().min(CH);
        for c in 0..n {
            let sh = self.shadow[c];
            self.shadow[c] = Shadow::EMPTY;
            if self.owner[c] != 0 {
                continue;
            }
            synth.note_off(c);
            synth.set_pitch(c, 0);
            if let Some(t) = self.default_tone {
                synth.set_tone(c, t);
            }
            // BGM が書いたものだけを初めの値に戻す（書いていないものは音源の初めの値のまま）
            for (id, _) in sh.params.iter() {
                if let Some(v) = sh.initial.get(id).or_else(|| self.defaults.get(id)) {
                    synth.set_param(c, id, v);
                }
            }
            // 初めの値は残す（この後 BGM が書き直すときに読み直すと、書き戻した値と同じになる）
            self.shadow[c].initial = sh.initial;
        }
        let global = self.global;
        self.global = ParamTable::EMPTY;
        for (id, _) in global.iter() {
            if self.held.has(id) {
                continue;
            }
            if let Some(v) = self
                .global_initial
                .get(id)
                .or_else(|| self.defaults.get(id))
            {
                synth.set_param(usize::from(self.global_channel), id, v);
            }
        }
    }

    /// 枠 `slot` の効果音（トラック `tracks` 本）を、`channels` を借りて鳴らし始める。
    /// 借りたチャンネルの音を止め、音の高さのずれを 0 に、音色を `tone` に、BGM が書いたトラック単位の
    /// パラメータを既定値にする（BGM の音色やパラメータを効果音に引き継がない）。
    ///
    /// 借りたいチャンネルを別の効果音が使っていれば、`priority` が同じか高いときだけその効果音を
    /// 止めて取り替える（低ければ [`SfxError::Busy`]）。同じ枠が鳴っていれば頭から鳴らし直す扱い。
    /// 止めた効果音の枠の番号は、戻り値のビットで返す（呼ぶ側はその効果音のシーケンサーを止める）。
    /// 最後に、借りているチャンネルのマスクを [`Synth::set_sfx_mask`] で音源に知らせる。
    pub fn start<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        slot: usize,
        tracks: usize,
        channels: SfxChannels,
        priority: u8,
        tone: u8,
    ) -> Result<u8, SfxError> {
        if slot >= MAX_SFX {
            return Err(SfxError::BadSlot);
        }
        let n = synth.channels().min(CH).min(32);
        let map = channels
            .resolve_in(tracks, n, self.scope)
            .ok_or(SfxError::BadChannels)?;
        // 取り替える効果音を調べる
        let mut replace = 0u8;
        for &ch in &map[..tracks] {
            let o = self.owner[ch as usize];
            if o != 0 && o as usize - 1 != slot {
                let other = &self.slots[o as usize - 1];
                if other.priority > priority {
                    return Err(SfxError::Busy);
                }
                replace |= 1 << (o - 1);
            }
        }
        let mut new_mask = 0u32;
        for &ch in &map[..tracks] {
            new_mask |= 1 << ch;
        }
        // 取り替える効果音と、鳴らし直す同じ枠の、新しく借りないチャンネルを返す
        for i in 0..MAX_SFX {
            if replace & (1 << i) != 0 || (i == slot && self.slots[i].active) {
                self.release_slot(synth, i, new_mask);
            }
        }
        let s = &mut self.slots[slot];
        *s = Slot {
            active: true,
            priority,
            map,
            tracks: tracks as u8,
            touched: Bits::EMPTY,
            touched_track: Bits::EMPTY,
            saved: [ParamTable::EMPTY; MAX_SFX_TRACKS],
            saved_global: ParamTable::EMPTY,
        };
        for &ch in &map[..tracks] {
            let c = ch as usize;
            self.owner[c] = slot as u8 + 1;
            synth.note_off(c);
            synth.set_pitch(c, 0);
            synth.set_tone(c, tone);
            // BGM が書いたトラック単位のパラメータだけを初めの値に戻す（書いていないものは音源の
            // 初めの値のまま。`#synth` のオプションで決まる初めの値（AY の `pan` など）も保つ）
            let sh = self.shadow[c];
            for (id, _) in sh.params.iter() {
                if let Some(v) = self.initial_of(c, id) {
                    synth.set_param(c, id, v);
                }
            }
        }
        synth.set_sfx_mask(self.borrowed());
        Ok(replace)
    }

    /// 枠 `slot` の効果音を止めて、借りていたチャンネルを BGM に返す。
    /// 借りているチャンネルのマスクを [`Synth::set_sfx_mask`] で音源に知らせる。
    pub fn stop<C: Synth + ?Sized>(&mut self, synth: &mut C, slot: usize) {
        if slot < MAX_SFX && self.slots[slot].active {
            self.release_slot(synth, slot, 0);
            synth.set_sfx_mask(self.borrowed());
        }
    }

    /// 鳴っている効果音をすべて止めて返す。
    pub fn stop_all<C: Synth + ?Sized>(&mut self, synth: &mut C) {
        for i in 0..MAX_SFX {
            self.stop(synth, i);
        }
    }

    /// 枠を空け、`keep` のビットのチャンネル以外を BGM に返す（`keep` のチャンネルは持ち主なしにして、
    /// 呼ぶ側がすぐ借り直す）。効果音が書いた音源全体のパラメータを、BGM の値に戻す。
    fn release_slot<C: Synth + ?Sized>(&mut self, synth: &mut C, slot: usize, keep: u32) {
        let s = self.slots[slot];
        self.slots[slot] = Slot::EMPTY;
        for (t, &ch) in s.map[..s.tracks as usize].iter().enumerate() {
            let c = ch as usize;
            if self.owner[c] != slot as u8 + 1 {
                continue;
            }
            self.owner[c] = 0;
            if keep & (1 << c) == 0 {
                self.restore_channel(synth, c, &s.touched_track, &s.saved[t]);
            } else {
                // すぐ借り直すチャンネルも、パラメータは効果音の前に戻しておく
                // （次の効果音が「書く前の値」として効果音の値を覚えないように）
                self.restore_params(synth, c, &s.touched_track, &s.saved[t]);
            }
        }
        // 効果音が書いた音源全体のパラメータを戻す（ほかの鳴っている効果音も書いていれば残す）
        for id in 0..=u8::MAX {
            if !s.touched.has(id) {
                continue;
            }
            if self.slots.iter().any(|o| o.active && o.touched.has(id)) {
                continue;
            }
            self.held.clear(id);
            // BGM の値、書いていなければ効果音が書く前の値、読めなければ既定値
            let v = self
                .global
                .get(id)
                .or_else(|| s.saved_global.get(id))
                .or_else(|| self.defaults.get(id));
            if let Some(v) = v {
                synth.set_param(usize::from(self.global_channel), id, v);
            }
        }
    }

    /// チャンネル `c` に BGM の状態を書き戻す。`touched` は効果音が書いたトラック単位のパラメータ、
    /// `saved` は効果音が書く前の音源の値。
    fn restore_channel<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        c: usize,
        touched: &Bits,
        saved: &ParamTable<K>,
    ) {
        let sh = self.shadow[c];
        synth.note_off(c);
        // 音色と波形メモリは、BGM が書いた順に戻す（どちらも波形メモリを書き換える音源がある）
        if sh.wave_before_tone {
            if let Some(w) = sh.wave {
                synth.set_wave(c, &w);
            }
        }
        // FM 音源の音色は、音色の番号より前に書いていれば先に戻し、番号で上書きされるようにする
        if !sh.patch_after_tone {
            if let Some(p) = sh.patch {
                synth.set_patch(c, &p);
            }
        }
        if let Some(t) = sh.tone.or(self.default_tone) {
            synth.set_tone(c, t);
        }
        if sh.patch_after_tone {
            if let Some(p) = sh.patch {
                synth.set_patch(c, &p);
            }
        }
        if !sh.wave_before_tone {
            if let Some(w) = sh.wave {
                synth.set_wave(c, &w);
            }
        }
        // 波形メモリを共有している相手に BGM が後から書いていれば、その波形・音色を戻す
        // （共有しているメモリは、最後に書いたものが残っているはずなので）
        if let Some(p) = synth.wave_partner(c) {
            if let Some(ps) = self.shadow.get(p).copied() {
                if ps.wave_seq > sh.wave_seq {
                    match (ps.wave, ps.tone) {
                        (Some(w), _) if !ps.wave_before_tone || ps.tone.is_none() => {
                            synth.set_wave(c, &w)
                        }
                        (_, Some(t)) => synth.set_tone(c, t),
                        _ => {}
                    }
                }
            }
        }
        self.restore_params(synth, c, touched, saved);
        synth.set_pitch(c, sh.pitch);
        if sh.on {
            if sh.nkeys > 1 {
                synth.chord_on(c, &sh.keys[..sh.nkeys as usize], sh.vel, false);
            } else {
                synth.note_on(c, sh.keys[0], sh.vel);
            }
        }
    }

    /// チャンネル `c` のトラック単位のパラメータを BGM の状態に戻す。
    fn restore_params<C: Synth + ?Sized>(
        &self,
        synth: &mut C,
        c: usize,
        touched: &Bits,
        saved: &ParamTable<K>,
    ) {
        let sh = &self.shadow[c];
        // トラック単位のパラメータ：BGM が書いたものは BGM の値、効果音だけが書いたものは
        // 効果音が書く前の値（読めなければ既定値）
        for (id, v) in sh.params.iter() {
            synth.set_param(c, id, v);
        }
        for (id, v) in saved.iter() {
            if touched.has(id) && sh.params.get(id).is_none() {
                synth.set_param(c, id, v);
            }
        }
        for (id, v) in self.defaults.iter() {
            if !self.synth_wide.has(id)
                && touched.has(id)
                && sh.params.get(id).is_none()
                && saved.get(id).is_none()
            {
                synth.set_param(c, id, v);
            }
        }
    }

    /// 1 サンプルずつ、BGM と効果音を同じ音源で鳴らす。
    ///
    /// `sfx[i]` は枠 `i` の効果音（鳴らしていない枠は進めない）。効果音が終わったら、その枠を止めて
    /// チャンネルを返す。BGM が終わっても、鳴っている効果音があれば鳴らし続ける。
    /// 音量とミュート・ソロは BGM の `Sequencer` の設定を使う（効果音のチャンネルはいつも鳴らす）。
    /// メモリ確保、ロック、I/O、パニックをしない。
    pub fn render<C: Synth + ?Sized, const N: usize>(
        &mut self,
        synth: &mut C,
        bgm: &mut Sequencer<'_, N>,
        sfx: &mut [&mut dyn SfxSource],
        out: &mut [[f32; 2]],
    ) {
        let volume = bgm.volume();
        for frame in out.iter_mut() {
            // BGM の一時停止の間は、効果音も進めない（`pikopiko::Player` と同じ）
            if bgm.is_paused() {
                *frame = [0.0, 0.0];
                continue;
            }
            let bgm_on = bgm.step(&mut self.bgm(synth));
            for (i, s) in sfx.iter_mut().enumerate().take(MAX_SFX) {
                if !self.slots[i].active {
                    continue;
                }
                let alive = s.step(&mut self.sfx(synth, i));
                if !alive {
                    self.stop(synth, i);
                }
            }
            if !bgm_on && !self.any_active() {
                *frame = [0.0, 0.0];
                continue;
            }
            let [l, r] = synth.next(self.audible(bgm.audible()));
            *frame = [(l * volume).clamp(-1.0, 1.0), (r * volume).clamp(-1.0, 1.0)];
        }
    }

    /// BGM がチャンネル `ch` に書けるか（借りられていないか）。
    fn owned_by_bgm(&self, ch: usize) -> bool {
        self.owner.get(ch).is_none_or(|o| *o == 0)
    }
}

/// [`Interrupt::render`] で鳴らす効果音。
pub trait SfxSource {
    /// 1 サンプル分だけ進める（[`Sequencer::step`]）。終わっていれば `false`。
    fn step(&mut self, synth: &mut dyn Synth) -> bool;
}

impl<const N: usize> SfxSource for Sequencer<'_, N> {
    /// 一時停止している効果音は、進めずに鳴っている扱いにする（枠を返さない）。
    fn step(&mut self, synth: &mut dyn Synth) -> bool {
        self.is_paused() || Sequencer::step(self, synth)
    }
}
