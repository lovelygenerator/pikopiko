//! 内蔵音源 `basic` と AY / YM の組み込みの音色集（[`ToneFile`]）。曲では
//! `#include "@basic/lead"`・`#include "@ay/lead"` のように読む。
//!
//! **何のためか**：チップチューンの音色は、波形（`@n`）に音量のエンベロープ（`@env`）と
//! ビブラート・アルペジオ・デチューンを組み合わせて作る。よく使う組み合わせを名前（`$名前`）で
//! 呼べるようにし、曲ごとに定義を書かなくて済むようにする。
//!
//! 約束：
//!
//! - ファイル名が音色の種類（測る種類 [`crate::report::tone::Category`] の名前）。どちらの音源も
//!   単音なので、和音で測る種類（`pad`・`chord`・`keys`）は持たない。まとめて読むだけの
//!   `drums`・`all` は種類を持たない。
//! - 音色（マクロ）は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決める（使わないものは `off`）。
//!   音色を切り替えたとき、前の音色の効果が残らないようにするため。
//! - 音量（`v`）は書かない。この 2 つの音源には `%gain` がなく、音量は曲の `v` で決める
//!   （`v15` でも `va` 向けの音量の目安に届かない種類がある）。測るときは音量と最大値以外の項目を見る。
//! - `@env` などの定義の名前は、それを使う音色の名前と同じにする（曲の定義の名前とぶつかりにくくする）。
//! - 音色の説明は `locales/synths-*.ftl` の `synth-<音源>-library-<名前>`。
//! - 中身は音の約束になる：変えるとその音色を使う曲の音が変わる。

use super::ToneFile;

const fn file(name: &'static str, kind: Option<&'static str>, text: &'static str) -> ToneFile {
    ToneFile { name, kind, text }
}

macro_rules! tone_files {
    ($dir:literal: $($kind:literal),* ; $($group:literal),*) => {
        &[
            $(file($kind, Some($kind), include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tones/", $dir, "/", $kind, ".mml"))),)*
            $(file($group, None, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tones/", $dir, "/", $group, ".mml"))),)*
        ]
    };
}

/// `basic` の音色集のファイル（一覧に出す順）。
pub const BASIC_FILES: &[ToneFile] = tone_files!("basic": "lead", "pluck", "bell", "bass", "kick", "snare", "hat", "crash", "tom"; "drums", "all");

/// `buzzer` の音色集のファイル（一覧に出す順）。ブザーは音量が変わらず、ノイズも出せないので、
/// 持つのは単音の `lead`・`bass` だけ（打楽器や減衰する音は測る種類の目安に合わない）。
pub const BUZZER_FILES: &[ToneFile] = tone_files!("buzzer": "lead", "bass"; "all");

/// AY-3-8912 の音色集のファイル（一覧に出す順）。YM2149 の曲でも `@ay/…` で読める（波形と
/// エンベロープの作りが同じなので、同じ音色がそのまま使える）。
pub const AY_FILES: &[ToneFile] = tone_files!("ay": "lead", "pluck", "bell", "bass", "kick", "snare", "hat", "crash", "tom"; "drums", "all");

/// `fm4` の音色集のファイル（一覧に出す順）。音色は `@fm` の定義と、それを呼ぶマクロ（`@vib`・`@arp`・
/// `@detune` も `off` にする）。単音の音源なので、和音で測る種類は持たない（エレクトリックピアノは
/// `pluck`、オルガンは `lead`）。内蔵の音色 `@1`〜`@7` は同じ名前の音色と同じ値。
#[cfg(feature = "fm4")]
pub const FM4_FILES: &[ToneFile] = tone_files!("fm4": "lead", "pluck", "bell", "bass", "brass", "strings", "kick", "snare", "tom"; "drums", "all");
