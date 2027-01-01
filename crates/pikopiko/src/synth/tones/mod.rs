//! 音色集（音源の組み込みの音色の定義をまとめたファイル）に関わるものの置き場。
//!
//! 音色集は、音色の定義（マクロ `$名前 = @n %…`）を種類ごとに 1 つのファイルにまとめたもので、
//! 曲では `#include "@<音源>/<ファイル>"` で読む（音源の `SynthSpec::tone_files`）。
//! 音色集に関わる部品が `composer`・`synth`・`synth/va` に散らばっていたのを、ここに集めた。
//!
//! - [`ToneFile`]：音色集のファイル 1 つ（このファイル）。
//! - `chip`（非公開）：`basic` と AY / YM の音色集を埋め込む。
//! - `sfx`（`sfx` 機能）：`sfx` の音色集（ファイル名は効果音のカテゴリ）を埋め込む。プリセットもここから作る。
//! - `va`（`va` 機能）：`va` の音色集を埋め込む。プリセットもここから作る。
//! - [`catalog`]：音色集の音色の一覧と、名前での探し方（`find`・`tones`・`tones_in`・`includes_for` など）。
//! - [`measure`]：音色集の音色を試聴フレーズで鳴らして測る口と、似すぎの判定の比べる相手。
//! - [`user`]：利用者の音色集（フォルダーで配る自作の音色集。`#include "@名前/種類"` で読む）。
//!
//! 使う側は [`catalog`] と [`measure`] の項目を、このモジュールの直下から使える
//! （`pikopiko::synth::tones::find` のように）。
//! 新しい音源に音色集を足すときは、`tones/<音源>/` にファイルを置き、その音源の定義から
//! `tone_files` で渡す。

pub mod catalog;
pub(super) mod chip;
pub mod measure;
#[cfg(feature = "sfx")]
pub mod sfx;
#[cfg(feature = "sfx-hd")]
pub mod sfx_hd;
pub mod user;
#[cfg(feature = "va")]
pub mod va;

pub use catalog::{
    by_instrument, file_comments, file_text, find, includes_for, instruments, library_spec, tones,
    tones_in, LibraryTone,
};
pub use measure::{
    audition_mml, audition_mml_for, audition_mml_for_with, audition_options_for, compare,
    preset_category, references, report, reports,
};

/// 音源の組み込みの音色集のファイル 1 つ。曲では `#include "@<音源>/<name>"` で読む。
///
/// 音色集は、音色の定義（マクロ `$名前 = @n %…`）を種類ごとに 1 つのファイルにまとめたもの。
/// 音色を曲ごとに `%` の並びで書くと曲が長くなるので、よく使う音色を名前で呼べるようにする。
/// 中身は `#include` で読み込まれる側と同じ約束（定義・コメント・空行・入れ子の `#include` だけ）で、
/// 標準の方言で書く。
///
/// 種類はファイル名で表す（`bass` のファイルの音色はどれも `bass`）。いくつかのファイルを
/// まとめて読むだけのファイル（`all` など）は種類を持たない（`kind` が `None`）。
/// 音色の説明は [`crate::synth::SynthSpec::texts`] の表に [`crate::synth::text_key::library`] のキーで置く（多言語にするため）。
/// 音色の名前は、その音源の音色集全体で重ねない（まとめて読んでもぶつからないように）。
/// プリセット（[`crate::synth::SynthSpec::presets`]）を音色集から作る音源（`va`）では、プリセットと音色集の
/// 同じ名前は同じ音色で、説明も音色集のキーで引く（[`crate::synth::SynthSpec::preset_text_key`]）。プリセットを
/// 別に持つ音源では、音色集とプリセットで名前を重ねない。
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`ToneFile::new`] で作る
/// （種類は [`ToneFile::with_kind`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToneFile {
    /// ファイルの名前（`#include "@va/bass"` の `bass`）。英小文字・数字・`_`。
    pub name: &'static str,
    /// 中の音色の種類。まとめて読むだけのファイルは `None`。
    pub kind: Option<&'static str>,
    /// 本文（MML）。
    pub text: &'static str,
    /// 中の音色を鳴らすトラック（`'A'`〜。既定は `'A'`）。チップの音源のノイズのように、決まった
    /// トラックでしか出ない音のファイルで変える（`sn76489` のドラムは `'D'`）。試聴フレーズもこの
    /// トラックで鳴らす。
    pub track: char,
    /// 試聴フレーズの高さをずらすオクターブ（既定は 0）。低い音の出ない音源のベースで上げる
    /// （[`crate::report::tone::AuditionOptions::octave`]）。
    pub octave: i8,
    /// 中の音色の楽器（`(音色の名前, 楽器の名前)`。`("felt_piano", "piano")` など）。種類より細かい分け方で、
    /// 同じ楽器のバリエーションを探すのに使う（[`catalog::by_instrument`]）。楽器に分けていない音色集は空。
    pub instruments: &'static [(&'static str, &'static str)],
}

impl ToneFile {
    /// 名前と本文（MML）から作る。種類なし（まとめて読むだけのファイル）。
    pub const fn new(name: &'static str, text: &'static str) -> Self {
        Self {
            name,
            kind: None,
            text,
            track: 'A',
            octave: 0,
            instruments: &[],
        }
    }

    /// 中の音色の楽器（[`instruments`](Self::instruments)）。
    pub const fn with_instruments(
        mut self,
        instruments: &'static [(&'static str, &'static str)],
    ) -> Self {
        self.instruments = instruments;
        self
    }

    /// 音色 `tone` の楽器の名前（楽器に分けていなければ `None`）。
    pub fn instrument(&self, tone: &str) -> Option<&'static str> {
        self.instruments
            .iter()
            .find(|(t, _)| *t == tone)
            .map(|(_, i)| *i)
    }

    /// 中の音色を鳴らすトラック（[`track`](Self::track)）。
    pub const fn with_track(mut self, track: char) -> Self {
        self.track = track;
        self
    }

    /// 試聴フレーズの高さをずらすオクターブ（[`octave`](Self::octave)）。
    pub const fn with_octave(mut self, octave: i8) -> Self {
        self.octave = octave;
        self
    }

    /// 中の音色の種類（[`kind`](Self::kind)）。
    pub const fn with_kind(mut self, kind: &'static str) -> Self {
        self.kind = Some(kind);
        self
    }

    /// このファイルに定義した音色（行頭の `$名前 = 中身`）を書いた順に返す。
    /// まとめて読むだけのファイルは空。
    pub fn tones(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        let text: &'static str = if self.kind.is_some() { self.text } else { "" };
        text.lines().filter_map(|line| {
            let rest = line.trim_start().strip_prefix('$')?;
            let (name, body) = rest.split_once('=')?;
            let body = body.split(';').next().unwrap_or("").trim();
            Some((name.trim(), body))
        })
    }
}
