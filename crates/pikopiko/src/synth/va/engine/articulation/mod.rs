//! 奏法の口：弓・金管のような「音色を作り直さずに足せる演奏の仕方」を、音の流れの決まった場所
//! （フック）だけに差し込む。
//!
//! 何のためにあるか：弓のノイズ・圧の揺らぎ、金管のブラッシー・フォール・ミュートなどは、単音の流れ
//! （`voice_raw`）とポリフォニックの流れ（`poly_raw`）のあちこちに `if` で書かれていて、奏法を 1 つ足すと
//! 両方の流れの何か所も直す必要があった。奏法は [`Articulation`] を実装し、`articulations!` の一覧に
//! 1 行足す。流れの側は一覧から作った関数（`art_*`）を決まった場所で呼ぶだけにする。
//!
//! 差し込める場所（フック）と、流れの中の位置：
//! 1. [`Articulation::pre_mods`]：変調（LFO など）を求めた後、音を作る前（トラックで 1 回）。
//! 2. [`Articulation::release`]：音程の倍率を決めるとき（音ごと）。離した後の音程と音量の倍率を返す。
//! 3. [`Articulation::add`]：源と層を足した後（音ごと）。源に足す音（ノイズなど）を返す。
//! 4. [`Articulation::pre_filter`]：フィルターの直前（音ごと）。波形を変え、フィルターの変調を足せる。
//! 5. [`Articulation::post_shape`]：共有の音作り（`shape`）の後（トラックで 1 回）。
//!
//! なぜこの形か：
//! - 状態の置き場所が流れで違う（単音はトラック、ポリフォニックは音ごと）ので、奏法は音ごとの状態の型
//!   （`Voice`）と、1 つの音の部品（`VoiceParts`）からの取り出し方（`of_voice`）を持つ。
//! - 1 サンプルに 1 回読む値（`Frame`）はフックの前にまとめて読む。音を作る途中で `Channel` 全体を借りずに済む。
//! - 既定のフックは何もしない（値を変えない）。使っていない奏法は、印（`Channel::extras`）が立たず計算を飛ばす。
//! - 振り分けは一覧から作る関数で静的に呼ぶ（`dyn` を使わない。確保しない・決定的）。
//!
//! 守っている約束：フックの位置と計算の順は整理の前と同じ（`tests/va/determinism.rs` と、音色集・`@0`〜`@19`・
//! デモ曲を書き出したハッシュで確かめた）。音を変える足し算は、奏法が使われているときだけ行う
//! （`-0.0 + 0.0` のように、足すだけで値が変わることがあるため）。

use super::*;

pub(super) mod brass;
pub(super) mod violin;

pub(super) use brass::*;
pub(super) use violin::*;

/// 奏法。フックは全部、既定では何もしない。
pub(super) trait Articulation {
    /// `Channel::extras` の印（奏法ごとに別のビット）。
    const BIT: u8;
    /// 使っているかを決めるパラメータ。
    type Use: PartParams;
    /// 使っているか（印を立てるか）。パラメータを書くたびに `Channel::refresh_extras` が呼ぶ。
    fn in_use(u: &Self::Use) -> bool;

    /// 音ごとの状態。
    type Voice;
    /// 1 つの音の部品（`pipeline.rs` の `VoiceParts`）から、この奏法の状態を取り出す。単音では
    /// トラックに 1 つ、ポリフォニックでは音ごとの状態を指す。
    fn of_voice<'v>(v: &'v mut VoiceParts<'_>) -> &'v mut Self::Voice;

    /// 1 サンプルに 1 回、トラックで読む値。
    type Frame: Copy;
    /// `on` は印が立っているか。
    fn frame(c: &Channel, on: bool) -> Self::Frame;

    /// フック 1：変調を求めた後（トラックで 1 回）。
    fn pre_mods(_c: &mut Channel, _f: &Self::Frame, _md: &mut Mods, _sr: f32) {}

    /// フック 2：離した後の（音程の倍率、音量の倍率）。`released` は余韻に入っているか。
    fn release(_v: &mut Self::Voice, _f: &Self::Frame, _released: bool, _sr: f32) -> (f32, f32) {
        (1.0, 1.0)
    }

    /// フック 3：源に足す音（左右に同じ値）。足さないなら `None`。`t` は鳴らしてからの秒数。
    fn add(_v: &mut Self::Voice, _f: &Self::Frame, _t: f32, _sr: f32) -> Option<f32> {
        None
    }

    /// フック 4：フィルターの直前の加工。`target` は吹く強さなど（音量のエンベロープ × 強さ × 表情、0〜1）。
    fn pre_filter(
        _v: &mut Self::Voice,
        _f: &Self::Frame,
        _target: f32,
        x: (f32, f32),
        _md: &mut Mods,
        _sr: f32,
    ) -> (f32, f32) {
        x
    }

    /// フック 4 を使うか（フィルターの変調 `Mods` を足すか）。使わないなら、流れは吹く強さを求めず・
    /// フック 4 を呼ばず、ポリフォニックでは変調の写しを作らずトラックの変調をそのままフィルターに渡す。
    /// フック 4 を上書きする奏法は、これも上書きする。
    fn touches_mods(_f: &Self::Frame) -> bool {
        false
    }

    /// フック 5：共有の音作りの後（トラックで 1 回）。
    fn post_shape(_c: &mut Channel, _f: &Self::Frame, x: (f32, f32), _sr: f32) -> (f32, f32) {
        x
    }
}

/// 奏法の一覧から、1 サンプルぶんの値の組（`ArtFrames`）と、流れが呼ぶ関数（`art_*`）を作る。
///
/// なぜマクロか：奏法ごとに同じ形の呼び出しを、5 つのフックに並べることになる。一覧を 1 か所にし、奏法を 1 つ足せば全部の場所で呼ばれるようにする。
/// 呼ぶ順は一覧の順（同じフックを 2 つの奏法が使うときは、一覧の順に掛かる）。
///
/// 書き方：`名前: 型,`（名前は `ArtFrames` の項目名）。
macro_rules! articulations {
    ($($name:ident : $ty:ty),+ $(,)?) => {
        /// 奏法ごとの、1 サンプルに 1 回読む値。
        #[derive(Clone, Copy)]
        pub(super) struct ArtFrames {
            $(pub(super) $name: <$ty as Articulation>::Frame,)+
        }

        /// 使っている奏法の印（`Channel::extras`）を、パラメータから決める。
        pub(super) fn art_extras(params: &[u32; param::COUNT]) -> u8 {
            let mut e = 0;
            $(
                if <$ty>::in_use(&read_part::<<$ty as Articulation>::Use>(params)) {
                    e |= <$ty>::BIT;
                }
            )+
            e
        }

        /// 1 サンプルぶんの値を読む。
        #[inline(always)]
        pub(super) fn art_frames(c: &Channel) -> ArtFrames {
            ArtFrames {
                $($name: <$ty>::frame(c, c.extras & <$ty>::BIT != 0),)+
            }
        }

        /// フック 1（トラックで 1 回。単音・ポリフォニックの両方の流れの前）。
        #[inline(always)]
        pub(super) fn art_pre_mods(c: &mut Channel, f: &ArtFrames, md: &mut Mods, sr: f32) {
            $(<$ty>::pre_mods(c, &f.$name, md, sr);)+
        }

        /// フック 2（1 つの音）。
        #[inline(always)]
        pub(super) fn art_release(v: &mut VoiceParts<'_>, f: &ArtFrames, released: bool, sr: f32) -> (f32, f32) {
            let (mut k, mut g) = (1.0f32, 1.0f32);
            $(
                let (a, b) = <$ty>::release(<$ty>::of_voice(v), &f.$name, released, sr);
                k *= a;
                g *= b;
            )+
            (k, g)
        }

        /// フック 3（1 つの音）。足す音があれば左右に足す。
        #[inline(always)]
        pub(super) fn art_add(v: &mut VoiceParts<'_>, f: &ArtFrames, t: f32, sr: f32, l: &mut f32, r: &mut f32) {
            $(
                if let Some(n) = <$ty>::add(<$ty>::of_voice(v), &f.$name, t, sr) {
                    *l += n;
                    *r += n;
                }
            )+
        }

        /// フック 4（1 つの音）。
        #[inline(always)]
        pub(super) fn art_pre_filter(
            v: &mut VoiceParts<'_>,
            f: &ArtFrames,
            target: f32,
            x: (f32, f32),
            md: &mut Mods,
            sr: f32,
        ) -> (f32, f32) {
            let mut x = x;
            $(x = <$ty>::pre_filter(<$ty>::of_voice(v), &f.$name, target, x, md, sr);)+
            x
        }

        /// フック 4 がフィルターの変調を足す奏法があるか。
        #[inline(always)]
        pub(super) fn art_touches_mods(f: &ArtFrames) -> bool {
            false $(|| <$ty>::touches_mods(&f.$name))+
        }

        /// フック 5（トラックで 1 回）。
        #[inline(always)]
        pub(super) fn art_post_shape(c: &mut Channel, f: &ArtFrames, x: (f32, f32), sr: f32) -> (f32, f32) {
            let mut x = x;
            $(x = <$ty>::post_shape(c, &f.$name, x, sr);)+
            x
        }

        #[cfg(test)]
        /// 奏法ごとの（名前、印）。印が重ならないことのテストに使う。
        pub(super) const ART_BITS: &[(&str, u8)] = &[$((stringify!($name), <$ty>::BIT),)+];
    };
}

// 奏法の一覧。新しい奏法は、`Articulation` を実装して（状態は `Voice` に）、ここに 1 行足す。
articulations! {
    bow: Bow,
    brass: Brass,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_distinct() {
        for (i, (a, x)) in ART_BITS.iter().enumerate() {
            assert!(x.count_ones() == 1, "{a} の印は 1 ビット");
            for (b, y) in &ART_BITS[..i] {
                assert!(x & y == 0, "{a} と {b} の印が重なる");
            }
        }
    }
}
