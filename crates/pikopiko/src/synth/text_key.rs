//! 音源の説明のキー。説明の文は音源を定義するクレートの `locales/synths-<言語>.ftl` にあり、
//! ビルドのときに表（[`crate::synth::SynthSpec::texts`]）になる。[`crate::synth::SynthSpec::description`] などがこのキーで引く。

/// 音源の説明。
pub fn synth(synth: &str) -> String {
    format!("synth-{synth}")
}
/// 音色 `@id` の説明。
pub fn tone(synth: &str, id: u8) -> String {
    format!("synth-{synth}-tone-{id}")
}
/// パラメータ `%name` の説明。
pub fn param(synth: &str, name: &str) -> String {
    format!("synth-{synth}-param-{name}")
}
/// `#synth` のオプションの説明。
pub fn option(synth: &str, name: &str) -> String {
    format!("synth-{synth}-option-{name}")
}
/// プリセットの説明。
pub fn preset(synth: &str, name: &str) -> String {
    format!("synth-{synth}-preset-{name}")
}
/// 大まかなつまみ（[`crate::synth::Knob`]）の表示名。
pub fn knob(synth: &str, name: &str) -> String {
    format!("synth-{synth}-knob-{name}")
}
/// 大まかなつまみの説明（何を動かすか）。
pub fn knob_help(synth: &str, name: &str) -> String {
    format!("synth-{synth}-knob-{name}-help")
}
/// 音色集（[`crate::synth::ToneFile`]）の音色 `$name` の説明。音色 `@番号` の [`tone`] と
/// 区別するため `library` にしている。
pub fn library(synth: &str, name: &str) -> String {
    format!("synth-{synth}-library-{name}")
}
/// 音色集の楽器 `name`（[`crate::synth::ToneFile::instruments`]）の表示名（「ピアノ」など）。
pub fn instrument(synth: &str, name: &str) -> String {
    format!("synth-{synth}-instrument-{name}")
}
/// 音色集のファイル `file`（[`crate::synth::ToneFile::name`]）の `n` 番目（1 から）のコメントの行
/// （`;` で始まる行）。ファイルに書いたコメントは日本語なので、ほかの言語で本文を見せるとき
/// （MCP の `get_tones`）に差し替える文。音色の説明（[`library`]）と重ならないよう `tonefile` にしている。
pub fn tone_file_comment(synth: &str, file: &str, n: usize) -> String {
    format!("synth-{synth}-tonefile-{file}-{n}")
}
