//! 音源のパラメータの一覧の後ろに、トラックのミキサーのパラメータを並べるための部品。
//!
//! 何のためにあるか：効果音の音源（`sfx`・`sfx-hd`）は、自分のパラメータ（番号は変えない）の後ろに
//! ミキサーのパラメータ（[`INFO`]）を足して、`va` と同じ名前で `%trim`・`%fader`・`%comp` などを書けるようにする。
//! 音源の一覧にすでに同じ名前があるもの（`pan` など）は足さず、音源の名前のほうがミキサーへ書く。
//! 足す表を作る処理（`const` で作る）と、全体の大きさの既定はどの音源でも同じなのでここに置く。
//! 2 つの音源がミキサーを持つ側の処理（ミキサーへ渡す・ショット・出口・バス・余韻の長さ）も同じなので、
//! [`Host`] にまとめる。
//!
//! 全体の大きさ：ミキサーの全体の大きさは `master` / 100 × 0.5（`va` と同じ式）。ミキサーに載せる前の
//! 効果音の音源は × 0.5 をしていなかったので、`master` の既定を [`MASTER_UNITY`]（× 1.0）にして大きさを保つ。

use super::param::{self, defaults, Info, ID_SPACE, INFO};
#[cfg(any(feature = "sfx", feature = "sfx-hd"))]
use super::{Strip, TrackMixer};
#[cfg(any(feature = "sfx", feature = "sfx-hd"))]
use std::{vec, vec::Vec};

/// 効果音の音源での `master` の既定（× 1.0。ミキサーに載せる前と同じ大きさ）。
pub(crate) const MASTER_UNITY: u32 = 200;

/// `a` と `b` が同じ文字列か（`const` で使う）。
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `name` が `shared`（音源の一覧にすでにある名前）に入っているか。
const fn contains(shared: &[&str], name: &str) -> bool {
    let mut i = 0;
    while i < shared.len() {
        if same(name, shared[i]) {
            return true;
        }
        i += 1;
    }
    false
}

/// 足すミキサーのパラメータの数（[`INFO`] から `shared` の名前を除いた数）。
pub(crate) const fn extra_count(shared: &[&str]) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < INFO.len() {
        if !contains(shared, INFO[i].name) {
            n += 1;
        }
        i += 1;
    }
    n
}

/// 音源の一覧の後ろに足すミキサーのパラメータ（音源の番号 `自分の数 + k` が戻り値の `[k]`）。`N` は
/// [`extra_count`]`(shared)` と同じにする（違えば `const` の評価で止まる）。`master` の既定は [`MASTER_UNITY`]。
pub(crate) const fn extras<const N: usize>(shared: &[&str]) -> [Info; N] {
    assert!(N == extra_count(shared), "数が extra_count と違う");
    let mut out = [INFO[0]; N];
    let (mut i, mut k) = (0, 0);
    while i < INFO.len() {
        if !contains(shared, INFO[i].name) {
            let mut p = INFO[i];
            if p.id == param::MASTER as usize {
                p.default = MASTER_UNITY;
            }
            out[k] = p;
            k += 1;
        }
        i += 1;
    }
    out
}

/// 効果音の音源での、ミキサーの音源全体の値の既定（`master` は [`MASTER_UNITY`]）。
pub(crate) fn synth_defaults() -> [u32; ID_SPACE] {
    let mut v = defaults(true);
    v[param::MASTER as usize] = MASTER_UNITY;
    v
}

/// 音源の番号 `i` が、足したミキサーのパラメータ（`base` 番から）なら、値 `value` を範囲に収めて
/// トラックの並び `track` か音源全体の並び `synth` に書く。足したものでなければ `false`。
pub(crate) fn set_extra(
    extras: &[Info],
    base: usize,
    i: usize,
    value: u32,
    track: &mut [u32; ID_SPACE],
    synth: &mut [u32; ID_SPACE],
) -> bool {
    let Some(m) = i.checked_sub(base).and_then(|k| extras.get(k)) else {
        return false;
    };
    let v = value.clamp(m.min, m.max);
    if m.synth {
        synth[m.id] = v;
    } else {
        track[m.id] = v;
    }
    true
}

/// [`set_extra`] の読み出し。足したものでなければ `None`。
pub(crate) fn get_extra(
    extras: &[Info],
    base: usize,
    i: usize,
    track: &[u32; ID_SPACE],
    synth: &[u32; ID_SPACE],
) -> Option<u32> {
    let m = i.checked_sub(base).and_then(|k| extras.get(k))?;
    Some(if m.synth { synth[m.id] } else { track[m.id] })
}

/// 音源の番号 `i` が足したミキサーのパラメータなら、そのミキサーの番号。
pub(crate) fn mixer_id(extras: &[Info], base: usize, i: usize) -> Option<usize> {
    i.checked_sub(base)
        .and_then(|k| extras.get(k))
        .map(|m| m.id)
}

/// 効果音の音源（`sfx`・`sfx-hd`）が曲の終わりの後に鳴らし続ける長さの上限（秒）。`sfx` はマイコンの音源
/// （`pikopiko_runtime::synth::sfx::MAX_TAIL_SECS`）と同じ値にする（`sfx-hd` だけのビルドではマイコンの音源を
/// 入れないので、値をここに持ち、`sfx` を入れたビルドで同じかを確かめる）。
#[cfg(any(feature = "sfx", feature = "sfx-hd"))]
pub(crate) const MAX_TAIL_SECS: u32 = 10;
#[cfg(feature = "sfx")]
const _: () = assert!(MAX_TAIL_SECS == pikopiko_runtime::synth::sfx::MAX_TAIL_SECS);

/// 効果音の音源（`sfx`・`sfx-hd`）の、トラックのミキサーを持つ側の半分：ミキサー・音源全体の値・作業用の
/// バッファ・テンポと、それを使う `Synth` の口（ショット・出口・バス・遅れ・余韻の長さなど）。
///
/// 何のためにあるか：2 つの音源は、トラックの音の作り方だけが違い、ミキサーへの渡し方は同じ。同じ処理を
/// ここ 1 か所に書き、音源はトラックの音とパラメータの読み書きだけを持つ。鳴らす間は確保しない
/// （バッファは作るときに確保する）。
#[cfg(any(feature = "sfx", feature = "sfx-hd"))]
pub(crate) struct Host {
    sample_rate: u32,
    /// 足したミキサーのパラメータの表と、その始まりの番号（音源自身のパラメータの数）。
    extras: &'static [Info],
    base: usize,
    pub(crate) mixer: TrackMixer,
    /// ミキサーの音源全体の値。
    pub(crate) synth_mix: [u32; ID_SPACE],
    /// トラックごとの音（`next` の中で使う。作るときに確保する）。
    buf: Vec<[f32; 2]>,
    /// 今のテンポ（BPM。ディレイの間隔）。
    bpm: f32,
}

#[cfg(any(feature = "sfx", feature = "sfx-hd"))]
impl Host {
    /// `tracks` トラック分のミキサー `mixer` を持つ。`extras` は音源の番号 `base` 番から足したミキサーの
    /// パラメータ。音源全体の値は [`synth_defaults`]。
    pub(crate) fn new(
        sample_rate: u32,
        tracks: usize,
        mixer: TrackMixer,
        extras: &'static [Info],
        base: usize,
    ) -> Self {
        Host {
            sample_rate,
            extras,
            base,
            mixer,
            synth_mix: synth_defaults(),
            buf: vec![[0.0; 2]; tracks],
            bpm: 120.0,
        }
    }

    /// 音源の番号 `i` が足したミキサーのパラメータなら書いて `true`（[`set_extra`]）。
    pub(crate) fn set_extra(&mut self, i: usize, value: u32, track: &mut [u32; ID_SPACE]) -> bool {
        set_extra(self.extras, self.base, i, value, track, &mut self.synth_mix)
    }

    /// [`Host::set_extra`] の読み出し（[`get_extra`]）。
    pub(crate) fn get_extra(&self, i: usize, track: &[u32; ID_SPACE]) -> Option<u32> {
        get_extra(self.extras, self.base, i, track, &self.synth_mix)
    }

    /// 作業用のバッファを借りる。トラックの音を書いてから [`Host::mix`] へ返す。
    pub(crate) fn take_buf(&mut self) -> Vec<[f32; 2]> {
        core::mem::take(&mut self.buf)
    }

    /// トラックの音 `buf`（[`Host::take_buf`] で借りたもの）を、トラック `i` のミキサーの値 `mix(i)` で
    /// 混ぜて 1 サンプルにし、バッファを返してもらう。
    pub(crate) fn mix<'a>(
        &mut self,
        buf: Vec<[f32; 2]>,
        audible: u32,
        mix: impl Fn(usize) -> &'a [u32; ID_SPACE],
    ) -> [f32; 2] {
        let out = self.mixer.process(
            |i| Some(Strip::plain(buf[i], mix(i))),
            &self.synth_mix,
            audible,
            self.bpm,
        );
        self.buf = buf;
        out
    }

    /// `Synth::prepare_param`：大きなバッファの要るミキサーのエフェクト（グラニュラー・スタッター・
    /// テープストップ）は、使うと知らされたトラックにだけ作る（`render()` では作らない）。
    pub(crate) fn prepare_param(&mut self, ch: usize, param: u16, value: u32) {
        if let Some(id) = mixer_id(self.extras, self.base, usize::from(param)) {
            self.mixer.prepare(ch, id, value);
        }
    }

    /// `Synth::shot_duck`：ショットを鳴らしたとき、`duck` を書いたトラックを沈める（トラックのミキサーの
    /// サイドチェイン）。
    pub(crate) fn shot_duck(&mut self) {
        self.mixer.trigger_duck();
    }

    /// `Synth::mix_input`：ショットは全体の音量（master）を通さず、マスターのチェーンの前に足す。
    pub(crate) fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        self.mixer.set_input(frame);
        true
    }

    /// `Synth::set_tempo`。
    pub(crate) fn set_tempo(&mut self, bpm_milli: u32) {
        self.bpm = bpm_milli as f32 / 1000.0;
    }

    /// `Synth::set_master_limiter`。
    pub(crate) fn set_master_limiter(&mut self, on: bool) {
        self.mixer.set_master_limiter(on);
    }

    /// `Synth::route_out`。
    pub(crate) fn route_out(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.mixer.route_out(track, slot)
    }

    /// `Synth::outs`。
    pub(crate) fn outs(&self) -> &[[f32; 2]] {
        self.mixer.outs()
    }

    /// `Synth::route_bus`。
    pub(crate) fn route_bus(&mut self, track: usize, slot: Option<u8>) -> bool {
        self.mixer.route_bus(track, slot)
    }

    /// `Synth::bus_sends`。
    pub(crate) fn bus_sends(&self) -> &[[f32; 2]] {
        self.mixer.bus_sends()
    }

    /// `Synth::latency_frames`。
    pub(crate) fn latency_frames(&self) -> u32 {
        self.mixer.latency_frames()
    }

    /// `Synth::tail_frames`：鳴っている効果音の一番長い残り `longest`（フレーム）に、トラック `mixes` の
    /// エフェクトの余韻と遅れを足す（[`MAX_TAIL_SECS`] 秒まで）。
    pub(crate) fn tail_frames<'a>(
        &self,
        longest: u32,
        mixes: impl Iterator<Item = &'a [u32]> + Clone,
    ) -> u32 {
        let fx = self.mixer.tail_secs(0.0, mixes, &self.synth_mix, self.bpm);
        let fx = (fx * self.sample_rate as f32) as u32 + self.latency_frames();
        (longest + fx).min(self.sample_rate * MAX_TAIL_SECS)
    }
}
