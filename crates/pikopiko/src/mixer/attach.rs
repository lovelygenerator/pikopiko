//! 音源のパラメータの一覧の後ろに、トラックのミキサーのパラメータを並べるための部品。
//!
//! 何のためにあるか：効果音の音源（`sfx`・`sfx-hd`）は、自分のパラメータ（番号は変えない）の後ろに
//! ミキサーのパラメータ（[`INFO`]）を足して、`va` と同じ名前で `%trim`・`%fader`・`%comp` などを書けるようにする。
//! 音源の一覧にすでに同じ名前があるもの（`pan` など）は足さず、音源の名前のほうがミキサーへ書く。
//! 足す表を作る処理（`const` で作る）と、全体の大きさの既定はどの音源でも同じなのでここに置く。
//!
//! 全体の大きさ：ミキサーの全体の大きさは `master` / 100 × 0.5（`va` と同じ式）。ミキサーに載せる前の
//! 効果音の音源は × 0.5 をしていなかったので、`master` の既定を [`MASTER_UNITY`]（× 1.0）にして大きさを保つ。

use super::param::{self, defaults, Info, ID_SPACE, INFO};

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
