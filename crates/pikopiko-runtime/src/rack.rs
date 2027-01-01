//! 音源の束 [`Rack`]：1 曲で使う複数の音源（最大 [`MAX_SYNTHS`] 個）を、1 つの [`Synth`] として扱う。
//!
//! 何のためにあるか：FM 音源と PSG、チップの音源とシンセの音源のように、別々の音源を 1 曲の中で組み合わせて
//! 鳴らすため。シーケンサー（[`crate::binary::Sequencer`]）・効果音の割り込み（[`crate::interrupt`]）・PC の
//! 再生役は、音源が 1 つだと思ったまま `Rack` を渡せばよい。`Rack` がトラックの番号を「何番目の音源の何番の
//! チャンネルか」に直して振り分ける。
//!
//! なぜこの形か：
//! - **トラックごとの対応表**で振り分ける（範囲ではなく）。曲の中では音源をトラック名の範囲（`A-F` など）で
//!   選ぶが、層・バス・出口のような隠れたトラックは曲のトラックの後ろに足されるため、1 つの音源のチャンネルが
//!   曲のトラックの番号で連続しない。対応表なら、どの並びでも同じ規則（音源ごとに、属するトラックの順に
//!   チャンネル 0 から振る。[`Rack::route`]）で表せる。
//! - **遅れをそろえる**：音源によっては、音を作ってから出すまでに遅れがある（先読みのリミッターなど。
//!   [`Synth::latency_frames`]）。遅れの違う音源をそのまま足すと、同じ時刻に鳴らした音がずれる。`Rack` は遅れの
//!   最大を自分の遅れとして返し、遅れの小さい音源の出力を差の分だけ遅らせる。遅らせるための場所は使う側が
//!   [`Rack::set_delay_buffer`] で渡す（ここではメモリを確保しないため。遅れのないマイコンの音源だけなら要らない）。
//! - 音源の持ち方は型引数 `T`（`&mut dyn Synth` でも `Box<dyn Synth>` でもよい。[`DerefMut`] で音源に届く
//!   もの）、遅らせる場所は `B`（`&mut [[f32; 2]]` でも `Vec<[f32; 2]>` でもよい）にした。マイコンでは借りた
//!   ものを、PC では持ち物を入れられる。
//!
//! 守っている約束：
//! - [`Synth`] のメソッドはメモリを確保しない（作るときの [`Rack::push`]・[`Rack::route`] も確保しない）。
//! - 音源が 1 つで遅れの調整がないとき、出す音はその音源の音とサンプル単位で同じ。
//! - 対応表にないトラックへの操作は何もしない（読む口は `None` か既定値）。
//!
//! 限り（今の段階）：
//! - トラックごとに分けた音（[`Synth::next_tracks`]）は、全部の音源が対応していて、遅らせる音源がないとき
//!   だけ返す。そうでなければ `false` を返し、使う側は混ぜた音（[`Synth::next`]）を使う。
//! - 曲の出口（[`Synth::route_out`]・[`Synth::outs`]）とショットの入力（[`Synth::mix_input`]・
//!   [`Synth::shot_duck`]）は、先頭の音源（番号 0）だけに渡す。
//! - 全体の仕上げ（リミッターなど）は音源ごとに掛かり、足した後には掛けない。
//! - マスク（`audible`・効果音のマスク）は 32 ビットなので、33 本目以降のトラックはマスクで選べない
//!   （ほかの音源と同じ限り）。

use core::ops::DerefMut;

use crate::Synth;

/// 1 つの束に入れられる音源の数。
///
/// 実機の音源の組み合わせ（FM と PSG、PSG と波形メモリなど）は多くても 3 台で、シンセの音源などの 1 枠を
/// 足して 4。固定長の配列で持ち、確保しないため上限を決めてある。
pub const MAX_SYNTHS: usize = 4;

/// 対応表に入れられるトラックの数（曲のトラックと隠れたトラックの合計）。
pub const MAX_TRACKS: usize = 64;

/// 束に音源・トラックを足せなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RackError {
    /// 音源が [`MAX_SYNTHS`] 個を超える。
    TooManySynths,
    /// トラックが [`MAX_TRACKS`] 本を超える。
    TooManyTracks,
    /// 音源の番号が、足した音源の数以上。
    NoSuchSynth(u8),
    /// その音源のチャンネル（[`Synth::channels`]）を使い切った。
    NoFreeChannel(u8),
}

impl crate::text::Localized for RackError {
    fn text_key(&self) -> &'static str {
        match self {
            RackError::TooManySynths => "err-rack-too-many-synths",
            RackError::TooManyTracks => "err-rack-too-many-tracks",
            RackError::NoSuchSynth(_) => "err-rack-no-such-synth",
            RackError::NoFreeChannel(_) => "err-rack-no-free-channel",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::Int;
        match *self {
            RackError::TooManySynths => f("max", Int(MAX_SYNTHS as i64)),
            RackError::TooManyTracks => f("max", Int(MAX_TRACKS as i64)),
            RackError::NoSuchSynth(n) | RackError::NoFreeChannel(n) => f("synth", Int(n as i64)),
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text::table::CATALOGS
    }
}

impl core::fmt::Display for RackError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl core::error::Error for RackError {}

/// どの音源にも属さないトラックの行き先の音源の番号（[`Rack::skip`]）。
pub const NO_SYNTH: u8 = u8::MAX;

/// トラック 1 本の行き先：何番目の音源の、何番のチャンネルか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Route {
    /// 音源の番号（[`Rack::push`] で足した順、0 から）。
    pub synth: u8,
    /// その音源の中のチャンネルの番号。
    pub channel: u8,
}

/// 出力を決まったフレーム数だけ遅らせるリングバッファ。場所は使う側が渡す。
struct Delay<B> {
    buf: B,
    pos: usize,
}

impl<B: AsMut<[[f32; 2]]>> Delay<B> {
    /// `x` を書いて、`frames` フレーム前に書いた値を返す。`frames` は場所の長さ − 1 までに切り詰める
    /// （場所が足りなければ、その分だけ遅れが足りなくなる）。場所が空なら遅らせない。
    fn process(&mut self, x: [f32; 2], frames: usize) -> [f32; 2] {
        let buf = self.buf.as_mut();
        let len = buf.len();
        if len == 0 || frames == 0 {
            return x;
        }
        let d = frames.min(len - 1);
        buf[self.pos] = x;
        let out = buf[(self.pos + len - d) % len];
        self.pos = (self.pos + 1) % len;
        out
    }

    fn clear(&mut self) {
        self.buf.as_mut().fill([0.0; 2]);
        self.pos = 0;
    }
}

/// Bundles up to four synths into one [`Synth`], with a per-track mapping and latency alignment.
///
/// 複数の音源を 1 つの [`Synth`] として扱う束。モジュールの説明（[`crate::rack`]）を参照。
///
/// 作り方：[`Rack::new`] → [`Rack::push`] で音源を足す → [`Rack::route`] でトラックを曲の順に 1 本ずつ
/// 割り当てる → 遅れの違う音源があれば [`Rack::delay_needed`] の長さ以上の場所を [`Rack::set_delay_buffer`]
/// で渡す。
pub struct Rack<T, B = &'static mut [[f32; 2]]> {
    synths: [Option<T>; MAX_SYNTHS],
    delays: [Option<Delay<B>>; MAX_SYNTHS],
    /// 足した音源の数。
    count: usize,
    /// トラック → 行き先。`tracks` 本だけ使う。
    routes: [Route; MAX_TRACKS],
    tracks: usize,
    /// 音源ごとに、割り当てたチャンネルの数（次に割り当てる番号）。
    used: [u8; MAX_SYNTHS],
    /// トラックごとに分けた音を受ける作業場所（音源の中のチャンネルの順）。
    scratch: [[f32; 2]; MAX_TRACKS],
}

impl<T, B> Default for Rack<T, B>
where
    T: DerefMut,
    T::Target: Synth,
    B: AsMut<[[f32; 2]]>,
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T, B> Rack<T, B>
where
    T: DerefMut,
    T::Target: Synth,
    B: AsMut<[[f32; 2]]>,
{
    /// 空の束。
    pub fn new() -> Self {
        Self {
            synths: [None, None, None, None],
            delays: [None, None, None, None],
            count: 0,
            routes: [Route::default(); MAX_TRACKS],
            tracks: 0,
            used: [0; MAX_SYNTHS],
            scratch: [[0.0; 2]; MAX_TRACKS],
        }
    }

    /// 音源を足し、その番号を返す（0 から足した順）。
    pub fn push(&mut self, synth: T) -> Result<u8, RackError> {
        if self.count >= MAX_SYNTHS {
            return Err(RackError::TooManySynths);
        }
        self.synths[self.count] = Some(synth);
        self.count += 1;
        Ok((self.count - 1) as u8)
    }

    /// 次のトラック（曲のトラックの順に、0 から 1 本ずつ）を音源 `synth` に割り当て、そのトラックの番号を
    /// 返す。チャンネルは、その音源に割り当てた順に 0 から振る。
    pub fn route(&mut self, synth: u8) -> Result<usize, RackError> {
        let i = synth as usize;
        let Some(s) = self.synths.get(i).and_then(Option::as_ref) else {
            return Err(RackError::NoSuchSynth(synth));
        };
        if self.tracks >= MAX_TRACKS {
            return Err(RackError::TooManyTracks);
        }
        let ch = self.used[i];
        if usize::from(ch) >= s.channels() {
            return Err(RackError::NoFreeChannel(synth));
        }
        self.routes[self.tracks] = Route { synth, channel: ch };
        self.used[i] = ch + 1;
        self.tracks += 1;
        Ok(self.tracks - 1)
    }

    /// 次のトラックを、どの音源にも割り当てずに飛ばし、そのトラックの番号を返す（曲で音源の範囲の外にある、
    /// 何も書いていないトラック）。そのトラックへの操作は何もしない。
    pub fn skip(&mut self) -> Result<usize, RackError> {
        if self.tracks >= MAX_TRACKS {
            return Err(RackError::TooManyTracks);
        }
        self.routes[self.tracks] = Route {
            synth: NO_SYNTH,
            channel: 0,
        };
        self.tracks += 1;
        Ok(self.tracks - 1)
    }

    /// 音源 `synth` の出力を遅らせる場所を渡す。長さは [`Rack::delay_needed`] + 1 フレーム以上にする
    /// （短ければ、その分だけ遅れが足りない）。遅らせる必要のない音源には渡さなくてよい。
    pub fn set_delay_buffer(&mut self, synth: u8, buf: B) {
        if let Some(slot) = self.delays.get_mut(synth as usize) {
            let mut d = Delay { buf, pos: 0 };
            d.clear();
            *slot = Some(d);
        }
    }

    /// 音源 `synth` の出力を、今の設定で何フレーム遅らせるか（遅れの最大 − その音源の遅れ）。
    /// 遅れはリミッターの入り切り（[`Synth::set_master_limiter`]）で変わるので、設定の後に問い合わせる。
    pub fn delay_needed(&self, synth: u8) -> usize {
        let own = self
            .synths
            .get(synth as usize)
            .and_then(Option::as_ref)
            .map_or(0, |s| s.latency_frames());
        (self.max_latency() - own) as usize
    }

    /// 遅れの最大（[`Synth::latency_frames`] の中身。`Send` でない型でも使えるよう、ここに置く）。
    fn max_latency(&self) -> u32 {
        self.synths
            .iter()
            .flatten()
            .map(|s| s.latency_frames())
            .max()
            .unwrap_or(0)
    }

    /// 足した音源の数。
    pub fn synth_count(&self) -> usize {
        self.count
    }

    /// 番号 `synth` の音源（曲を始める前の準備などに使う）。
    pub fn synth_mut(&mut self, synth: u8) -> Option<&mut T::Target> {
        self.synths
            .get_mut(synth as usize)
            .and_then(Option::as_mut)
            .map(|s| &mut **s)
    }

    /// トラック `track` の行き先。対応表になければ `None`。
    pub fn route_of(&self, track: usize) -> Option<Route> {
        (track < self.tracks).then(|| self.routes[track])
    }

    /// トラック `ch` の行き先の音源と、その中のチャンネル。
    fn target(&mut self, ch: usize) -> Option<(&mut T::Target, usize)> {
        let r = self.route_of(ch)?;
        let s = self.synths.get_mut(r.synth as usize)?.as_mut()?;
        Some((&mut **s, usize::from(r.channel)))
    }

    fn target_ref(&self, ch: usize) -> Option<(&T::Target, usize)> {
        let r = self.route_of(ch)?;
        let s = self.synths.get(r.synth as usize)?.as_ref()?;
        Some((&**s, usize::from(r.channel)))
    }

    /// トラックのマスク（ビット = トラック）を、音源 `synth` のチャンネルのマスクに直す。
    fn sub_mask(&self, synth: u8, mask: u32) -> u32 {
        let mut out = 0;
        for (t, r) in self.routes[..self.tracks].iter().enumerate().take(32) {
            if r.synth == synth && mask & (1 << t) != 0 && r.channel < 32 {
                out |= 1 << r.channel;
            }
        }
        out
    }

    /// 音源 `synth` のチャンネル `channel` のトラックの番号。
    fn track_of(&self, synth: u8, channel: usize) -> Option<usize> {
        self.routes[..self.tracks]
            .iter()
            .position(|r| r.synth == synth && usize::from(r.channel) == channel)
    }

    /// 音源ごとに `f` を呼ぶ。
    fn each(&mut self, mut f: impl FnMut(&mut T::Target)) {
        for s in self.synths.iter_mut().flatten() {
            f(&mut **s);
        }
    }

    /// どれかの音源を遅らせる必要があるか。
    fn any_delay(&self) -> bool {
        (0..self.count as u8).any(|i| self.delay_needed(i) > 0)
    }
}

impl<T, B> Synth for Rack<T, B>
where
    T: DerefMut + Send,
    T::Target: Synth,
    B: AsMut<[[f32; 2]]> + Send,
{
    fn channels(&self) -> usize {
        self.tracks
    }

    fn reset(&mut self) {
        self.each(|s| s.reset());
        for d in self.delays.iter_mut().flatten() {
            d.clear();
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        if let Some((s, c)) = self.target(ch) {
            s.set_tone(c, tone);
        }
    }

    /// どの音源が使う音色かが分からないので、全部の音源に知らせる（準備は確保してよい口なので、
    /// 使わない音源が作っても音は変わらない）。
    fn prepare_tone(&mut self, tone: u8) {
        self.each(|s| s.prepare_tone(tone));
    }

    fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        if let Some((s, c)) = self.target(ch) {
            s.prepare_param(c, param, value);
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if let Some((s, c)) = self.target(ch) {
            s.set_wave(c, wave);
        }
    }

    fn set_patch(&mut self, ch: usize, patch: &[u8]) {
        if let Some((s, c)) = self.target(ch) {
            s.set_patch(c, patch);
        }
    }

    fn wave_partner(&self, ch: usize) -> Option<usize> {
        let r = self.route_of(ch)?;
        let (s, c) = self.target_ref(ch)?;
        let p = s.wave_partner(c)?;
        self.track_of(r.synth, p)
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        if let Some((s, c)) = self.target(ch) {
            s.set_param(c, param, value);
        }
    }

    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        if let Some((s, c)) = self.target(ch) {
            s.set_param_hi(c, param, value);
        }
    }

    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        let (s, c) = self.target_ref(ch)?;
        s.param_hi(c, param)
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        if let Some((s, c)) = self.target(ch) {
            s.note_on(c, key, vel);
        }
    }

    fn note_off(&mut self, ch: usize) {
        if let Some((s, c)) = self.target(ch) {
            s.note_off(c);
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some((s, c)) = self.target(ch) {
            s.set_volume(c, vel);
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        if let Some((s, c)) = self.target(ch) {
            s.set_pitch(c, cents_q8);
        }
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let latency = self.latency_frames();
        let mut out = [0.0f32; 2];
        for i in 0..self.count {
            let mask = self.sub_mask(i as u8, audible);
            let Some(s) = self.synths[i].as_mut() else {
                continue;
            };
            let own = s.latency_frames();
            let mut x = s.next(mask);
            if let Some(d) = self.delays[i].as_mut() {
                x = d.process(x, (latency - own) as usize);
            }
            out[0] += x[0];
            out[1] += x[1];
        }
        out
    }

    fn next_tracks(&mut self, audible: u32, out: &mut [[f32; 2]]) -> bool {
        if self.count == 0 || self.any_delay() {
            return false;
        }
        // どの音源にも属さないトラックは無音
        for o in out.iter_mut().take(self.tracks) {
            *o = [0.0; 2];
        }
        // 先に全部が対応するかを確かめる手段がないので、対応しない音源が出たら残りは next で進めて false を返す
        // （1 フレームを 2 度進めないよう、どの音源もちょうど 1 回だけ進める）。
        let mut all = true;
        for i in 0..self.count {
            let mask = self.sub_mask(i as u8, audible);
            let Some(s) = self.synths[i].as_mut() else {
                continue;
            };
            let n = s.channels().min(MAX_TRACKS);
            if all {
                let scratch = &mut self.scratch[..n];
                scratch.fill([0.0; 2]);
                if s.next_tracks(mask, scratch) {
                    for (t, r) in self.routes[..self.tracks].iter().enumerate() {
                        if usize::from(r.synth) == i && usize::from(r.channel) < n {
                            if let Some(o) = out.get_mut(t) {
                                *o = self.scratch[usize::from(r.channel)];
                            }
                        }
                    }
                    continue;
                }
                all = false;
            }
            let _ = s.next(mask);
        }
        all
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        self.each(|s| s.set_tempo(bpm_milli));
    }

    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        if let Some((s, c)) = self.target(ch) {
            s.chord_on(c, keys, vel, legato);
        }
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        let (s, c) = self.target_ref(ch)?;
        s.param(c, param)
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        self.target_ref(ch).is_some_and(|(s, c)| s.is_unpitched(c))
    }

    fn key_range(&self, ch: usize) -> (u8, u8) {
        self.target_ref(ch)
            .map_or((0, 127), |(s, c)| s.key_range(c))
    }

    /// 遅らせた分も余韻に含める（遅らせた音源の音は、その分だけ後まで出る）。
    fn tail_frames(&self) -> u32 {
        let latency = self.latency_frames();
        self.synths
            .iter()
            .flatten()
            .map(|s| s.tail_frames() + (latency - s.latency_frames()))
            .max()
            .unwrap_or(0)
    }

    fn latency_frames(&self) -> u32 {
        self.max_latency()
    }

    fn set_master_limiter(&mut self, on: bool) {
        self.each(|s| s.set_master_limiter(on));
    }

    fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        match self.route_of(track) {
            Some(r) if r.synth == 0 => self.synths[0]
                .as_mut()
                .is_some_and(|s| s.route_out(usize::from(r.channel), slot)),
            _ => false,
        }
    }

    fn outs(&self) -> &[[f32; 2]] {
        self.synths[0].as_ref().map_or(&[], |s| s.outs())
    }

    fn set_sfx_mask(&mut self, mask: u32) {
        for i in 0..self.count {
            let m = self.sub_mask(i as u8, mask);
            if let Some(s) = self.synths[i].as_mut() {
                s.set_sfx_mask(m);
            }
        }
    }

    fn shot_duck(&mut self) {
        if let Some(s) = self.synths[0].as_mut() {
            s.shot_duck();
        }
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        self.synths[0].as_mut().is_some_and(|s| s.mix_input(frame))
    }
}
