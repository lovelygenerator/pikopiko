//! 内蔵音源 `basic` と、実機を模したチップの音源（AY / YM・`fm4`・`sn76489`・`2a03`・`dmg`・`scc`）の
//! 組み込みの音色集（[`ToneFile`]）。曲では `#include "@basic/lead"`・`#include "@ay/lead"` のように読む
//! （読むときの名前は音源の短い名前 [`crate::synth::SynthSpec::library_prefix`]：`sn76489` は `psg`、
//! `2a03` は `apu`、`dmg` は `gb`）。
//!
//! **何のためか**：チップチューンの音色は、波形（`@n`）に音量のエンベロープ（`@env`）と
//! ビブラート・アルペジオ・デチューンを組み合わせて作る。よく使う組み合わせを名前（`$名前`）で
//! 呼べるようにし、曲ごとに定義を書かなくて済むようにする。
//!
//! 約束：
//!
//! - ファイル名が音色の種類（測る種類 [`crate::report::tone::Category`] の名前）。旋律の種類
//!   （`lead`・`pluck`・`bell`・`bass`・`strings`・`brass`・`guitar`・`perc`・`fx`）とドラムを、出せる音の範囲で
//!   そろえる。どの音源もトラックごとに単音なので、和音で測る種類（`pad`・`chord`・`keys`）は持たない。まとめて読むだけの
//!   `drums`・`all` は種類を持たない。
//! - 決まったトラックでしか出ない音（ノイズはトラック D、`2a03` の三角波・`dmg` の波形メモリは
//!   トラック C）のファイルは、そのトラックを [`ToneFile::track`] に書く。試聴フレーズもそこで鳴らして
//!   測る。低い音の出ない音源（`sn76489` は o2a より下が出ない）のベースは、試聴フレーズを
//!   [`ToneFile::octave`] だけ上げて測る。
//! - ノイズの音色は、ノイズの種類と速さのパラメータ（音源全体の値）も決める。ドラムを切り替えたとき、
//!   前の音色のノイズが残らないようにするため。
//! - 音色（マクロ）は波形と `@env`・`@vib`・`@arp`・`@detune` を全部決める（使わないものは `off`）。
//!   音色を切り替えたとき、前の音色の効果が残らないようにするため。
//! - 音量（`v`）は書かない。これらの音源には `%gain` がなく、音量は曲の `v` で決める
//!   （`v15` でも `va` 向けの音量の目安に届かない種類がある）。測るときは音量と最大値以外の項目を見る。
//! - `@env` などの定義の名前は、それを使う音色の名前と同じにする（曲の定義の名前とぶつかりにくくする）。
//! - 音色の説明は `locales/synths-*.ftl` の `synth-<音源>-library-<名前>`。
//! - 中身は音の約束になる：変えるとその音色を使う曲の音が変わる。
// チップの音源をすべて機能で外したビルドでは、この部品を使う音源がない
#![cfg_attr(not(any_chip), allow(dead_code, unused_macros))]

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

/// 音色集のファイルの一覧を作る。`"bass" @ 'C'` は鳴らすトラック（[`ToneFile::track`]）、
/// `"bass" ^ 1` は試聴フレーズを上げるオクターブ（[`ToneFile::octave`]）。
macro_rules! tone_files {
    ($dir:literal: $($kind:literal $(@ $track:literal)? $(^ $octave:literal)?),* ; $($group:literal),*) => {
        &[
            $(file($kind, Some($kind), include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tones/", $dir, "/", $kind, ".mml")))
                $(.with_track($track))? $(.with_octave($octave))?,)*
            $(file($group, None, include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tones/", $dir, "/", $group, ".mml"))),)*
        ]
    };
}

/// `basic` の音色集のファイル（一覧に出す順）。
#[cfg(feature = "basic")]
pub const BASIC_FILES: &[ToneFile] = tone_files!("basic": "lead", "pluck", "bell", "bass", "strings", "brass", "guitar", "perc", "fx", "kick", "snare", "hat", "crash", "tom"; "drums", "all");

/// `buzzer` の音色集のファイル（一覧に出す順）。ブザーは音量が変わらず、ノイズも出せないので、
/// 持つのは単音の `lead`・`bass` と、音程の動きだけで作る `fx` だけ（打楽器や減衰する音は測る種類の
/// 目安に合わない）。
#[cfg(feature = "buzzer")]
pub const BUZZER_FILES: &[ToneFile] = tone_files!("buzzer": "lead", "bass", "fx"; "all");

/// AY-3-8912 の音色集のファイル（一覧に出す順）。YM2149 の曲でも `@ay/…` で読める（波形と
/// エンベロープの作りが同じなので、同じ音色がそのまま使える）。
#[cfg(feature = "ay")]
pub const AY_FILES: &[ToneFile] = tone_files!("ay": "lead", "pluck", "bell", "bass", "strings", "brass", "guitar", "perc", "fx", "kick", "snare", "hat", "crash", "tom"; "drums", "all");

/// `fm4` の音色集のファイル（一覧に出す順）。音色は `@fm` の定義と、それを呼ぶマクロ（`@vib`・`@arp`・
/// `@detune` も `off` にする。音程を動かす音色は `off` の代わりに同じ名前の定義）。単音の音源なので、
/// 和音で測る種類は持たない（エレクトリックピアノは `pluck`、オルガンは `lead`）。ノイズがないので、
/// ハイハットとシンバルは帰還 7 と高い倍率の金属的な雑音で作る。内蔵の音色 `@1`〜`@7` は同じ名前の音色と同じ値。
#[cfg(feature = "fm4")]
pub const FM4_FILES: &[ToneFile] = tone_files!("fm4": "lead", "pluck", "bell", "bass", "brass", "strings", "guitar", "perc", "fx", "kick", "snare", "hat", "crash", "tom"; "drums", "all");

/// `sn76489` の音色集のファイル（一覧に出す順。読むときは `@psg/…`）。旋律とタムはトラック A〜C の矩形波、
/// ほかのドラムはトラック D のノイズ（音の高さは効かず、ノイズの種類と速さで分ける）。o2a より低い音が
/// 出ないので、ベース・音程のある打楽器・タムは 1 オクターブ上げて測る（o3 前後で使う）。
#[cfg(feature = "sn76489")]
pub const SN76489_FILES: &[ToneFile] = tone_files!("psg": "lead", "pluck", "bell", "bass" ^ 1, "strings", "brass", "guitar", "perc" ^ 1, "fx", "kick" @ 'D', "snare" @ 'D', "hat" @ 'D', "crash" @ 'D', "tom" ^ 1; "drums", "all");

/// `2a03` の音色集のファイル（一覧に出す順。読むときは `@apu/…`）。旋律はトラック A・B のパルス、
/// ベース・キック・タムはトラック C の三角波（音量は鳴るか止まるかだけなので、長さで形を作る）、
/// スネア・ハイハット・クラッシュはトラック D のノイズ。
#[cfg(feature = "apu2a03")]
pub const APU2A03_FILES: &[ToneFile] = tone_files!("apu": "lead", "pluck", "bell", "bass" @ 'C', "strings", "brass", "guitar", "perc", "fx", "kick" @ 'C', "snare" @ 'D', "hat" @ 'D', "crash" @ 'D', "tom" @ 'C'; "drums", "all");

/// `dmg` の音色集のファイル（一覧に出す順。読むときは `@gb/…`）。旋律とキックはトラック A・B の
/// パルス、ベースとタムはトラック C の波形メモリ（音量は 4 段）、スネア・ハイハット・クラッシュは
/// トラック D のノイズ。
#[cfg(feature = "dmg")]
pub const DMG_FILES: &[ToneFile] = tone_files!("gb": "lead", "pluck", "bell", "bass" @ 'C', "strings", "brass", "guitar", "perc", "fx", "kick", "snare" @ 'D', "hat" @ 'D', "crash" @ 'D', "tom" @ 'C'; "drums", "all");

/// `scc` の音色集のファイル（一覧に出す順）。5 つのトラックとも波形メモリで、内蔵の波形（`@0`〜`@7`）を
/// 使い分ける。ノイズがないので、ドラムは波形の高さを落とすキックとタムだけ。ストリングスとブラスも持つ。
#[cfg(feature = "scc")]
pub const SCC_FILES: &[ToneFile] = tone_files!("scc": "lead", "pluck", "bell", "bass", "strings", "brass", "guitar", "perc", "fx", "kick", "tom"; "drums", "all");

/// `pcm` の音色集のファイル（一覧に出す順）。音色は組み込みのドラムキットの録音を選んで鳴らし方
/// （`%oneshot`・`%interp`・`%release`）と `@env`・`@vib`・`@arp`・`@detune` を決める。録音は音色集のファイルが
/// `#sample` で読む（読み込まれる側に書けるのは組み込みの録音だけ）。スロットはキットの順（kick 0・snare 1・
/// hat 2・open_hat 3・clap 4・tom 5・crash 6・rim 7）で、どのファイルでも同じスロットに同じ録音を置くので、
/// いくつ読んでもぶつからない。曲の本文の `#sample` が同じスロットにあれば、そちらを使う（自分の録音に
/// 差し替えられる）。元の高さは o1 a（33）で、ドラムの試聴フレーズの高さで録音どおりに鳴る。録音は 8 つ
/// だけなので、旋律の種類は持たない。
#[cfg(feature = "pcm")]
pub const PCM_FILES: &[ToneFile] =
    tone_files!("pcm": "kick", "snare", "hat", "crash", "tom", "perc"; "drums", "all");
