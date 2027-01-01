//! `va` の組み込みの音色集（[`crate::synth::ToneFile`]）。曲では `#include "@va/<名前>"` で読む。
//!
//! 音色を曲ごとに `%` の並びで書くと曲が長くなる（`va` の曲では本文の半分近くが音色の定義に
//! なる）ので、よく使う音色を種類ごとのファイルにまとめ、名前（`$名前`）で呼べるようにする。
//! ファイルはクレートの `tones/va/` にあり、ここで埋め込む（crates.io のパッケージにも入る）。
//!
//! 約束：
//!
//! - ファイル名が音色の種類（測る種類 [`crate::report::tone::Category`] の名前）。まとめて読むだけの
//!   `drums`・`all` は種類を持たない。
//! - 音色の名前は音色集全体で重ねない（`@va/all` で全部読めるように）。
//! - プリセット（[`crate::synth::va::presets::PRESETS`]）は音色集の音色をそのまま並べたもの（ビルドのとき作る）。
//!   音色の正本はこのファイルだけで、プリセットと音色集で同じ名前の中身が違うことはない。
//! - 音色の説明は `locales/synths-va-*.ftl` の `synth-va-library-<名前>`。
//! - どの音色も、ちょうど 1 つの楽器に入る（`tones/va/instruments.txt`。`build.rs` が確かめる）。どの楽器にも
//!   2 つ以上の音色を置き、楽器の名前で選び比べられるようにする（`pikopiko::synth::tones::by_instrument`）。
//!   楽器の表示名は `synth-va-instrument-<楽器>`。
//! - 中身は音の約束になる：変えるとその音色を使う曲の音が変わる。
//! - 似た音色が共有する値は、土台（`tones/va/base/*.mml` の `$base_名前`）に書き、音色は
//!   `$名前 = $base_土台 違う値…` と差分だけを書ける。土台はビルドのときに `build.rs` が差し込み、ここに
//!   埋め込むファイルは平らな `%名前=値` の並びになる（土台の名前は曲のマクロにも音色の一覧にも出ない）。
//!
//! ```
//! let src = "#synth va\n#include \"@va/bass\"\nA $pluck_bass o2 l8 c c >c< c";
//! let (song, diags) = pikopiko::synth::compile(src);
//! assert!(song.is_some() && diags.is_empty(), "{diags:?}");
//! ```

use super::ToneFile;

const fn file(name: &'static str, kind: Option<&'static str>, text: &'static str) -> ToneFile {
    ToneFile {
        name,
        kind,
        text,
        track: 'A',
        octave: 0,
        instruments: &[],
    }
}

/// `va` の音色集のファイル（一覧に出す順）。一覧はビルドのとき `build.rs` が `tones/va/` から作る
/// （プリセットの一覧 [`crate::synth::va::presets::PRESETS`] と同じ並びから作り、2 つがずれないようにする）。
pub const FILES: &[ToneFile] = include!(concat!(env!("OUT_DIR"), "/va-tone-files.rs"));
