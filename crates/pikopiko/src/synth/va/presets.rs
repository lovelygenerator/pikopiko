//! `va` の音色のプリセット。
//!
//! 独自の記法は足さず、本体のマクロ（`$名前 = ...`）で使う。プリセットの中身は
//! 音色 `@n` と `%` パラメータの並びで、曲の先頭にマクロとして書き、トラックで `$名前` と呼ぶ。
//! 呼んだ後に `%` を書けば、プリセットの値を上書きできる。
//!
//! プリセットは組み込みの音色集（`#include "@va/…"`、[`crate::synth::tones::va`]）の音色と同じもので、
//! 中身の正本は音色集のファイル（`tones/va/*.mml`）。音色集を `#include` で読めば中身を書き写さずに
//! 使え、プリセットの一覧（[`PRESETS`]）は中身をマクロの行として貼りたいとき（`list_synths` の
//! `macro` など）に使う。音量は種類ごとの試聴フレーズで測った目安にそろえてある。
//!
//! ```
//! use pikopiko::synth::va::presets;
//! let lead = presets::find("trance_lead").unwrap();
//! let src = format!("#synth va\n{}\nA t138 $trance_lead %rev=40 o5 l8 c e g >c<", lead.macro_line());
//! let (song, diags) = pikopiko::synth::compile(&src);
//! assert!(diags.is_empty(), "{diags:?}");
//! ```

/// 1 つのプリセット（本体の [`crate::synth::SynthPreset`]。[`crate::synth::va::VA`] の `presets` にも入る）。
pub use crate::synth::SynthPreset as Preset;

/// プリセットの種類（[`Preset::kind`] の値）。
pub mod kind {
    pub const LEAD: &str = "lead";
    /// ギター（歪ませた音とアンプのキャビネットの EQ）。
    pub const GUITAR: &str = "guitar";
    pub const PLUCK: &str = "pluck";
    pub const PAD: &str = "pad";
    pub const BASS: &str = "bass";
    pub const DRUM: &str = "drum";
    /// 和音で鳴らす音（future bass のワブルの和音など）。
    pub const CHORD: &str = "chord";
    /// ベル・オルゴール・マレット（FM）。
    pub const BELL: &str = "bell";
    /// 鍵盤（エレピなど）。
    pub const KEYS: &str = "keys";
    /// 声のような音（フォルマント）。
    pub const VOCAL: &str = "vocal";
    /// 展開の効果音（ライザーなど）。
    pub const FX: &str = "fx";
    /// 弦楽器（ヴァイオリン・チェロ・合奏・ピチカート。胴の共鳴と弓のノイズ）。
    pub const STRINGS: &str = "strings";
    /// 音程のある打楽器（ティンパニ）。ドラムキットとは別。
    pub const PERC: &str = "perc";
    /// 金管（ブラッシー・フォール・ミュートを使ったトランペット・ホルン・トロンボーン・セクション）。
    pub const BRASS: &str = "brass";
    /// 笛・リード（ティンホイッスル・パイプ・アコーディオン。アイリッシュ・ケルトの旋律と伴奏）。
    pub const WIND: &str = "wind";
    /// すべての種類（一覧の並べ方の順）。
    pub const ALL: &[&str] = &[
        LEAD, GUITAR, PLUCK, PAD, CHORD, BELL, KEYS, VOCAL, STRINGS, BRASS, WIND, BASS, DRUM, PERC,
        FX,
    ];
}

const fn preset(
    name: &'static str,
    kind: &'static str,
    body: &'static str,
    defs: &'static [&'static str],
) -> Preset {
    Preset {
        name,
        kind,
        body,
        defs,
    }
}

/// すべてのプリセット。組み込みの音色集（`tones/va/*.mml`、[`crate::synth::tones::va::FILES`]）の音色を
/// ファイルの順・書いた順に並べたもので、ビルドのとき `build.rs` が作る。種類はファイルの種類
/// （ドラムのファイルは `drum`）。音色を直すときは音色集のファイルを直す（ここには中身を書かない）。
pub const PRESETS: &[Preset] = include!(concat!(env!("OUT_DIR"), "/va-presets.rs"));

/// 名前でプリセットを探す。
pub fn find(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.name == name)
}

/// すべてのプリセットのマクロの定義を、1 行ずつ並べた文字列（曲の先頭にそのまま貼れる）。
/// プリセットが使う定義の行（[`Preset::defs`]）を先に、重ねずに並べる。
pub fn all_macro_lines() -> String {
    let mut lines: Vec<String> = Vec::new();
    for p in PRESETS {
        for d in p.defs {
            if !lines.iter().any(|l| l == d) {
                lines.push(d.to_string());
            }
        }
    }
    lines.extend(PRESETS.iter().map(|p| p.macro_line()));
    lines.join("\n")
}
