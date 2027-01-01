//! 物理モデルの音色（弦 `@17`・管 `@18`・リード `@26`）の状態をまとめて持つ口（[`Physical`]）。
//!
//! 何のためにあるか：物理モデルの音色は、遅延線や共振器という大きな状態を音ごと（枠ごと）に持ち、
//! 単音・パラフォニックの和音・ポリフォニックのどの道でも「鳴らし始める（励振）」「1 サンプル進める」を
//! 呼ぶ。これを音色ごとに各道へ書くと、新しい物理モデルを足すたびに 10 か所ほどを同じように直すことに
//! なる。ここでは、
//!
//! - 中身の部品（`waveguide.rs` の [`StringBank`]・`tube.rs` の [`TubeBank`]・`reed.rs` の [`ReedBank`]）に共通のトレイト
//!   [`Resonator`] を実装し、
//! - トラック（`Channel`）は [`Physical`] を 1 つだけ持ち、確保・止める・励振・1 サンプルをその口から呼ぶ。
//!
//! 振り分けは音色の分類（[`ToneClass`]）で行い、`dyn` は使わない（1 サンプルごとに呼ぶので、静的に
//! 呼び分けて最適化を効かせる）。物理モデルの音色を足すときは、部品に [`Resonator`] を実装し、
//! [`Physical`] に項目を 1 つと、分類の枝を足す。
//!
//! 約束：
//! - 確保は音源を作るとき（`VaSynth::with_config` の曲の音色の知らせ）か、知らせがないときの
//!   `prepare_tone` だけで行い、`render()` の中では確保しない（`tests/realtime.rs`）。確保していない
//!   トラックで物理モデルの音色を選ぶと無音。
//! - 枠の割り当て（[`MONO_SLOT`]・[`chord_slot`]・[`poly_slot`]）はどの部品も同じ。
//! - ここは呼び分けるだけで計算はしない（音は部品の計算だけで決まり、`tests/va/determinism.rs` の
//!   ハッシュが見張る）。

use super::*;

/// 1 トラックの物理モデルの枠の数：単音 1・和音の 2 音目から先（[`POLYPHONY`] - 1）・ポリフォニック
/// （[`POLY_VOICES`]）。
pub(in crate::synth::va::engine) const PHYS_SLOTS: usize = POLYPHONY + POLY_VOICES;

/// 単音（と和音の 1 音目）の枠。
pub(in crate::synth::va::engine) const MONO_SLOT: usize = 0;

/// 和音の `i` 番目の重ねる音（`Channel::chord[i]`）の枠。
pub(in crate::synth::va::engine) const fn chord_slot(i: usize) -> usize {
    1 + i
}

/// ポリフォニックの `i` 番目の音（`PolyState::voices[i]`）の枠。
pub(in crate::synth::va::engine) const fn poly_slot(i: usize) -> usize {
    POLYPHONY + i
}

/// 鳴らし始めるときの値（励振の瞬間だけ読む）。
pub(in crate::synth::va::engine) struct Excite {
    /// 音の高さ（Hz、音程のずれを含む）。
    pub(in crate::synth::va::engine) freq: f32,
    /// 強さ（`v`、0〜15）。
    pub(in crate::synth::va::engine) vel: u8,
    /// 鳴っていない枠から鳴らす（遅延線とフィルターを空にする）。偽なら今の振動に重ねる。
    pub(in crate::synth::va::engine) fresh: bool,
    /// ノイズの種（トラックごと）。
    pub(in crate::synth::va::engine) seed: u32,
}

/// 物理モデルの部品が持つ口。部品は枠（[`PHYS_SLOTS`] 個）ごとに状態を持つ。
pub(in crate::synth::va::engine) trait Resonator: ReadsParams {
    /// サンプルレート `sr` で全部の枠を確保する（音源を作るときだけ呼ぶ）。
    fn new(sr: f32) -> Self
    where
        Self: Sized;
    /// 全部の枠を止める（確保し直さない。`Synth::reset` で持ち越すため）。
    fn reset(&mut self);
    /// 枠 `slot` を鳴らし始める（弦なら弾く、管なら吹き始める）。
    fn excite(&mut self, slot: usize, e: &Excite, pv: ParamView<'_>, sr: f32);
    /// 枠 `slot` の 1 サンプル。`freq` は今の高さ（ビブラート・ベンドを含む）、`gate` は鍵を押しているか
    /// （離せば弦はダンパーで止め、管は息を止める）。
    fn sample(&mut self, slot: usize, freq: f32, gate: bool, pv: ParamView<'_>, sr: f32) -> f32;
}

impl Resonator for StringBank {
    fn new(sr: f32) -> Self {
        StringBank::new(sr)
    }
    fn reset(&mut self) {
        StringBank::reset(self);
    }
    fn excite(&mut self, slot: usize, e: &Excite, pv: ParamView<'_>, sr: f32) {
        self.pluck(slot, e, pv, sr);
    }
    #[inline(always)]
    fn sample(&mut self, slot: usize, freq: f32, gate: bool, pv: ParamView<'_>, sr: f32) -> f32 {
        StringBank::sample(self, slot, freq, gate, pv, sr)
    }
}

impl Resonator for ReedBank {
    fn new(sr: f32) -> Self {
        ReedBank::new(sr)
    }
    fn reset(&mut self) {
        ReedBank::reset(self);
    }
    fn excite(&mut self, slot: usize, e: &Excite, pv: ParamView<'_>, _sr: f32) {
        self.start(slot, e, pv);
    }
    #[inline(always)]
    fn sample(&mut self, slot: usize, freq: f32, gate: bool, pv: ParamView<'_>, sr: f32) -> f32 {
        ReedBank::sample(self, slot, freq, gate, pv, sr)
    }
}

impl Resonator for TubeBank {
    fn new(sr: f32) -> Self {
        TubeBank::new(sr)
    }
    fn reset(&mut self) {
        TubeBank::reset(self);
    }
    fn excite(&mut self, slot: usize, e: &Excite, _pv: ParamView<'_>, _sr: f32) {
        self.start(slot, e.fresh, e.seed);
    }
    #[inline(always)]
    fn sample(&mut self, slot: usize, freq: f32, gate: bool, pv: ParamView<'_>, sr: f32) -> f32 {
        TubeBank::sample(self, slot, freq, gate, pv, sr)
    }
}

/// 1 トラックの物理モデルの状態。部品ごとに、その音色を選ぶトラックにだけ確保する（中身はヒープ）。
#[derive(Clone, Default)]
pub(in crate::synth::va::engine) struct Physical {
    /// 物理モデルの弦（`@17`）。
    strings: Option<Box<StringBank>>,
    /// ノイズで鳴らす管（`@18`）。
    tubes: Option<Box<TubeBank>>,
    /// リードで鳴らす管と自由リード（`@26`）。
    reeds: Option<Box<ReedBank>>,
}

/// まだなければ部品を確保する。
fn ensure<R: Resonator>(bank: &mut Option<Box<R>>, sr: f32) {
    if bank.is_none() {
        *bank = Some(Box::new(R::new(sr)));
    }
}

/// 確保していれば止める。
fn reset_in<R: Resonator>(bank: &mut Option<Box<R>>) {
    if let Some(b) = bank {
        b.reset();
    }
}

/// 確保していれば枠 `slot` を鳴らし始める。
fn excite_in<R: Resonator>(
    bank: &mut Option<Box<R>>,
    slot: usize,
    e: &Excite,
    params: &[u32; param::COUNT],
    sr: f32,
) {
    if let Some(b) = bank {
        b.excite(slot, e, ParamView::of::<R>(params), sr);
    }
}

/// 確保していれば枠 `slot` の 1 サンプル（なければ 0）。
#[inline(always)]
fn sample_in<R: Resonator>(
    bank: &mut Option<Box<R>>,
    slot: usize,
    freq: f32,
    gate: bool,
    params: &[u32; param::COUNT],
    sr: f32,
) -> f32 {
    bank.as_mut().map_or(0.0, |b| {
        b.sample(slot, freq, gate, ParamView::of::<R>(params), sr)
    })
}

impl Physical {
    /// 音色 `class` の部品がまだなければ確保する（物理モデル以外の分類では何もしない）。
    /// 音源を作るとき・`prepare_tone` だけで呼ぶ。
    pub(in crate::synth::va::engine) fn prepare(&mut self, class: ToneClass, sr: f32) {
        match class {
            ToneClass::String => ensure(&mut self.strings, sr),
            ToneClass::Tube => ensure(&mut self.tubes, sr),
            ToneClass::Reed => ensure(&mut self.reeds, sr),
            _ => {}
        }
    }

    /// 確保した部品を全部止める（作り直さない）。
    pub(in crate::synth::va::engine) fn reset(&mut self) {
        reset_in(&mut self.strings);
        reset_in(&mut self.tubes);
        reset_in(&mut self.reeds);
    }

    /// 音色 `class` の枠 `slot` を鳴らし始める（確保していない・物理モデルでなければ何もしない）。
    pub(in crate::synth::va::engine) fn excite(
        &mut self,
        class: ToneClass,
        slot: usize,
        e: &Excite,
        params: &[u32; param::COUNT],
        sr: f32,
    ) {
        match class {
            ToneClass::String => excite_in(&mut self.strings, slot, e, params, sr),
            ToneClass::Tube => excite_in(&mut self.tubes, slot, e, params, sr),
            ToneClass::Reed => excite_in(&mut self.reeds, slot, e, params, sr),
            _ => {}
        }
    }

    /// 音色 `class` の枠 `slot` の 1 サンプル（確保していない・物理モデルでなければ 0）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn sample(
        &mut self,
        class: ToneClass,
        slot: usize,
        freq: f32,
        gate: bool,
        params: &[u32; param::COUNT],
        sr: f32,
    ) -> f32 {
        match class {
            ToneClass::String => sample_in(&mut self.strings, slot, freq, gate, params, sr),
            ToneClass::Tube => sample_in(&mut self.tubes, slot, freq, gate, params, sr),
            ToneClass::Reed => sample_in(&mut self.reeds, slot, freq, gate, params, sr),
            _ => 0.0,
        }
    }
}
