//! コマンドライン `pikopiko` と MCP サーバー `pikopiko-mcp` が同じに保つ引数の決まり：値の範囲と、
//! 試聴の設定の上書き。
//!
//! 何のためにあるか：同じ働きの引数（`render --fade` と `render_mml` の `fade` など）は、同じ値を受け付けて
//! 同じ結果にならなければならない。2 か所に別々に書くと範囲や順番がずれうるので、ここに 1 つだけ置く
//! （MCP の側の公開の名前 `pikopiko_cli::mcp::FADE_RANGE` などは、ここの値の出し直し）。
//! 誤りの文はそれぞれの実行ファイルの `.ftl` で作る（このモジュールは文を持たない）。`cli` か `mcp` の機能で入る。

use pikopiko::report::tone::AuditionOptions;

/// フェードアウトの長さ（秒）の範囲（`render --fade`・`render_mml` の `fade`）。
pub const FADE_RANGE: std::ops::RangeInclusive<f64> = 0.1..=60.0;

/// 目標の統合ラウドネス（LUFS）の範囲（`render --lufs`・`render_mml` の `lufs`）。
pub const LUFS_RANGE: std::ops::RangeInclusive<f64> = -40.0..=-5.0;

/// 移調する半音の数の範囲（`transpose --by`・`transpose_mml` の `semitones`）。
pub const TRANSPOSE_RANGE: std::ops::RangeInclusive<i32> = -48..=48;

/// 整形で折り返す幅（文字数）の上限（`fmt --width`・`format_mml` の `width`）。0 は折り返さない。
pub const MAX_WIDTH: u32 = 1000;

/// 試聴の設定の上書き（[`audition_options`]）の誤り。値は書いたままの文字。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuditionOptionError {
    /// トラックの名前が使えない（英字 1 文字でない）。
    Track(String),
    /// オクターブが数でないか、範囲（[`AuditionOptions::OCTAVES`]）の外。
    Octave(String),
}

impl AuditionOptionError {
    /// 文のキーの後ろの部分（`track`・`octave`）と、文に入れる値（`value`）。キーは呼ぶ側が実行ファイルごとの
    /// 前置き（`cli-err-tone-`・`mcp-tool-bad-`）を付ける。
    ///
    /// 種類ごとの文の決め方をここ（型を定めるクレート）に置くのは、種類を足したときにこの `match` が
    /// コンパイルで知らせるようにするため。全部の種類に文があることは `error_keys` のテストが見張る。
    pub fn parts(&self) -> (&'static str, Vec<(&'static str, String)>) {
        match self {
            AuditionOptionError::Track(v) => ("track", vec![("value", v.clone())]),
            AuditionOptionError::Octave(v) => ("octave", vec![("value", v.clone())]),
        }
    }
}

/// `tone`（コマンドライン）と `measure_tone`（MCP）の試聴の設定：鳴らすトラックと高さ・折り返し雑音。
///
/// 音色集の音色を名前だけで測るときは、その音色の値（`spec` と `timbre` から）を土台にし、`track`・`octave` を
/// 書けばそちらが上書きする。確かめる順はトラック → オクターブで、最初の誤りを返す。`octave` は書いたままの
/// 文字（MCP は数を文字にして渡す）で、誤りの値にもその文字を使う。
pub fn audition_options(
    spec: Option<&pikopiko::synth::SynthSpec>,
    timbre: &str,
    alias: bool,
    track: Option<&str>,
    octave: Option<&str>,
) -> Result<AuditionOptions, AuditionOptionError> {
    let mut options = spec
        .map_or_else(AuditionOptions::default, |spec| {
            pikopiko::synth::tones::audition_options_for(spec, timbre)
        })
        .with_alias(alias);
    if let Some(name) = track {
        let track = AuditionOptions::track_from_name(name)
            .ok_or_else(|| AuditionOptionError::Track(name.to_string()))?;
        options = options.with_track(track);
    }
    if let Some(v) = octave {
        let octave = v
            .parse::<i8>()
            .ok()
            .filter(|o| AuditionOptions::OCTAVES.contains(o))
            .ok_or_else(|| AuditionOptionError::Octave(v.to_string()))?;
        options = options.with_octave(octave);
    }
    Ok(options)
}
