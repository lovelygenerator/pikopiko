//! `sfx-hd` とトラックのミキサー（`crate::mixer`）のつなぎ。
//!
//! 何のためにあるか：`sfx-hd` の歪み（`drive`）・音量（`vol`）・パン（`pan`）・リバーブ（`rev`・`rev_size`）は、音源によらない
//! トラックのミキサーがかける（`tdrive`・`fader`・`pan`・`rev`・`rev_size`）。ここは、
//!
//! - `sfx-hd` のパラメータの一覧（番号は変えない）の後ろに足す、ミキサーのパラメータの表（[`MIX`]）
//! - パッチ（[`HdParams`]）の 5 つの値を、ミキサーの値の並びへ写す口（[`apply_patch`]）
//! - `sfx-hd` での音源全体の値の既定（[`synth_defaults`]。`master` を 200 にして今までの大きさを保つ）
//!
//! を持つ。音源（`adapter`）と合成エンジンの口（`render`）が同じものを使うので、どちらで鳴らしても同じ音になる。

use crate::mixer::attach;
use crate::mixer::param::{self, Info, ID_SPACE};
use crate::synth::sfx_hd::params::{master, HdParams};

/// `sfx-hd` の一覧に同じ名前があるミキサーのパラメータ（`sfx-hd` の名前のほうがミキサーへ書く）。
const SHARED: [&str; 3] = ["pan", "rev", "rev_size"];

/// 足すミキサーのパラメータの数。
pub(crate) const MIX_COUNT: usize = attach::extra_count(&SHARED);

/// `sfx-hd` の一覧の後ろに足すミキサーのパラメータ（`sfx-hd` の番号 `COUNT + k` が `MIX[k]`）。
pub(crate) const MIX: [Info; MIX_COUNT] = attach::extras(&SHARED);

/// `sfx-hd` のリバーブへの送りの倍率（[`crate::mixer::TrackMixer::with_rev_gain`]）。トラックのミキサーに
/// 移す前の `sfx-hd` のリバーブ（入力 × 0.25 の櫛形フィルター 4 本の和）は、共有のリバーブより戻りが大きい。
/// 効果音の種類ごとの 10 個のプリセットで、`rev`・`rev_size` を 3 通りに変えて残響だけのエネルギーを比べ、
/// その比（3.6〜7.2 倍）の幾何平均に合わせた。高い音ほど共有のリバーブで減るので、種類によって前より少し大きい・小さいがある。
pub(crate) const REV_GAIN: f32 = 5.45;

/// ミキサーの音源全体の値の既定（`master` は × 1.0。[`attach::synth_defaults`]）。
pub(crate) fn synth_defaults() -> [u32; ID_SPACE] {
    attach::synth_defaults()
}

/// パッチの 5 つの値（`drive`・`vol`・`pan`・`rev`・`rev_size`）を、ミキサーの値の並びへ写す。
/// `drive` → `tdrive`、`vol` → `fader`（[`fader_for`] で歪みの戻しの分を足す）。`rev_size` は音源全体の値。
pub(crate) fn apply_patch(p: &HdParams, track: &mut [u32; ID_SPACE], synth: &mut [u32; ID_SPACE]) {
    for i in [
        master::DRIVE,
        master::VOL,
        master::PAN,
        master::REV,
        master::REV_SIZE,
    ] {
        apply_one(i, p, track, synth);
    }
}

/// `vol` と `drive` から決める `fader`。ミキサーの歪み（`tdrive`）は、歪ませた量に応じて 1 / (1 + 量 / 60) に
/// 音量を戻す。移す前の `sfx-hd` の歪みは戻さずに最大値をそろえる式（tanh(x·k) / tanh(k)）で、歪ませるほど
/// 大きく聞こえたので、その戻しの分を `fader` に掛けて大きさを保つ（`fader` の上限 200 で止める）。
pub(crate) fn fader_for(vol: u32, drive: u32) -> u32 {
    ((vol * (60 + drive) + 30) / 60).min(200)
}

/// `sfx-hd` の番号 `i`（5 つのどれか）の値をミキサーへ写す。ほかの番号なら何もせず `false`。
pub(crate) fn apply_one(
    i: usize,
    p: &HdParams,
    track: &mut [u32; ID_SPACE],
    synth: &mut [u32; ID_SPACE],
) -> bool {
    let value = p.get(i) as u32;
    match i {
        master::DRIVE | master::VOL => {
            let drive = p.get(master::DRIVE) as u32;
            track[param::TDRIVE as usize] = drive;
            track[param::FADER as usize] = fader_for(p.get(master::VOL) as u32, drive);
        }
        master::PAN => track[param::PAN as usize] = value,
        master::REV => track[param::REV as usize] = value,
        master::REV_SIZE => synth[param::REV_SIZE as usize] = value,
        _ => return false,
    }
    true
}
