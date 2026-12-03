//! `sfx` とトラックのミキサー（`crate::mixer`）のつなぎ。
//!
//! 何のためにあるか：`sfx` のパン（`pan`）は、音源によらないトラックのミキサーがかける。ここは、
//!
//! - 合成エンジンのパラメータの一覧（番号は変えない）の後ろに足す、ミキサーのパラメータの表（[`MIX`]）
//! - パラメータ（[`SfxParams`]）のパンを、ミキサーの値の並びへ写す口（[`apply_patch`]）
//!
//! を持つ。音源（`adapter`）と PC 用の書き出し（`render`）が同じものを使うので、どちらで鳴らしても同じ音になる。
//! 音量（`vol`）はマイコンでも効くよう合成エンジンに残し、ミキサーへは写さない（ミキサーの `fader` は別に使える）。

use crate::mixer::attach;
use crate::mixer::param::{self, Info, ID_SPACE};
use crate::synth::sfx::{id, SfxParams};

/// `sfx` の一覧に同じ名前があるミキサーのパラメータ（`sfx` の名前のほうがミキサーへ書く）。
const SHARED: [&str; 1] = ["pan"];

/// 足すミキサーのパラメータの数。
pub(crate) const MIX_COUNT: usize = attach::extra_count(&SHARED);

/// `sfx` の一覧の後ろに足すミキサーのパラメータ（`sfx` の番号 `id::COUNT + k` が `MIX[k]`）。
pub(crate) const MIX: [Info; MIX_COUNT] = attach::extras(&SHARED);

/// パラメータのパンを、トラックのミキサーの値の並びへ写す（範囲はどちらも 0〜16 で同じ）。
pub(crate) fn apply_patch(p: &SfxParams, track: &mut [u32; ID_SPACE]) {
    track[param::PAN as usize] = p.get(id::PAN) as u32;
}
