//! 曲の仕上がりを測る：平たい演奏・場面どうしの小さすぎる音量差・狭い広がり・上限を超える最大値・鳴り続ける細い音。
//!
//! ## 何のためにあるか
//!
//! 音符が正しくても「機械で並べた曲」に聞こえるのは、強弱が 1 種類しかない・どの場面も同じ
//! 音量で進む・左右が狭い、といった仕上げの差による。耳で確かめられない利用者（生成AI・スクリプト）が
//! それを見つけられるよう、`render --report` と MCP の `render_mml` が同じ数値と気づきを返す。
//!
//! 区間ごとの音量と帯域は `pikopiko::report::song` が測る。ここでは曲全体に 1 つの数値と、譜面（イベント）の
//! 数え上げを足す。ラウドネスの測定（`pikopiko-visualizer`）が要るので、本体ではなくこのクレートに置く。
//!
//! ## 守っている約束
//!
//! - 音は変えない。数値と気づきを返すだけで、直すかどうかは使う側が決める。
//! - 気づき（[`Hint`]）は「聴いて確かめる所」であって誤りではない。ゲームの環境音のように、わざと平らに作る曲もある。
//! - 気づきの文は持たない（種類・対象・数値だけ）。表示の文は使う側が言語に合わせて作る。

mod lingering;
mod playing;
mod true_peak;

pub use lingering::LingeringTone;
pub use playing::TrackPlaying;

use pikopiko::report::song::{Section, SongReport};
use pikopiko::Song;
use serde::Serialize;

/// 最大値（サンプルの間の山も含む）がこの値（dBTP）を超えたら知らせる。MP3・AAC などへ変換すると山が少し
/// 高くなるので、配信サービスが勧める余裕に合わせた。
pub const TRUE_PEAK_LIMIT_DB: f32 = -1.0;
/// 左右の差の成分（サイド）が、真ん中の成分（ミッド）よりこれだけ小さければ（dB）狭いと知らせる。
/// 市販のヒット曲の半分は -11〜-6dB。
pub const NARROW_SIDE_DB: f32 = -15.0;
/// いちばん大きい区間といちばん小さい区間の音量差がこれより小さければ（dB）、場面の差がないと知らせる。
pub const FLAT_SECTIONS_DB: f32 = 4.0;
/// 場面の差を見るのに要る区間の数（短い曲・ループ素材では見ない）。
const CONTRAST_MIN_SECTIONS: usize = 4;
/// 同じ高さの細い音が、曲のこの割合より長く途切れずに鳴っていたら知らせる。
pub const LINGERING_RATIO: f32 = 0.33;
/// 上の割合を超えていても、この長さ（秒）より短ければ知らせない（短い曲の持続音）。
pub const LINGERING_MIN_SECS: f32 = 10.0;
/// 音の数がこれ以上で強弱が 1 種類しかなければ知らせる。
pub const FLAT_VELOCITY_NOTES: usize = 32;
/// まったく同じ小節がこれ以上続いたら知らせる。
pub const REPEATED_BARS: usize = 16;

/// 気づきの種類（言語に依らないキー）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum HintKind {
    /// 最大値が [`TRUE_PEAK_LIMIT_DB`] を超えた（数値は dBTP）。
    TruePeakOver,
    /// 左右の広がりが [`NARROW_SIDE_DB`] より狭い（数値はサイド − ミッドの dB）。
    Narrow,
    /// 区間どうしの音量の差が [`FLAT_SECTIONS_DB`] より小さい（数値は dB）。
    FlatSections,
    /// 同じ高さの細い音が鳴り続けている（対象は高さ `1866Hz`、数値は秒）。
    LingeringTone,
    /// 強弱が 1 種類しかない（対象はトラックの名前、数値は音の数）。
    FlatVelocity,
    /// まったく同じ小節が続く（対象はトラックの名前、数値は小節の数）。
    RepeatedBars,
}

/// 気づき 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Hint {
    pub kind: HintKind,
    /// 対象（トラックの名前、音の高さ）。曲全体のことなら `None`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    #[serde(serialize_with = "round1")]
    pub value: f32,
}

/// 曲の仕上がりの数値。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct MixReport {
    /// 統合ラウドネス（LUFS）。測れない（無音・短すぎる）なら `None`。
    #[serde(serialize_with = "round1_opt")]
    pub lufs: Option<f32>,
    /// サンプルの間の山も含めた最大値（dBTP）。
    #[serde(serialize_with = "round1")]
    pub true_peak_db: f32,
    /// サイド（左右の差）とミッド（左右の和）の力の比（dB）。モノラルなら `None`。
    #[serde(serialize_with = "round1_opt")]
    pub side_db: Option<f32>,
    /// いちばん大きい区間といちばん小さい区間の音量差（dB）。区間が 1 つなら 0。
    #[serde(serialize_with = "round1")]
    pub contrast_db: f32,
    /// 途切れずに鳴り続けた細い音（長い順に最大 3 つ）。
    pub lingering: Vec<LingeringTone>,
    /// トラックごとの演奏の変化（音符のあるトラックだけ）。
    pub playing: Vec<TrackPlaying>,
    /// 気づき。なければ空。
    pub hints: Vec<Hint>,
}

/// 曲 `song` を `rate` で書き出した `samples` と、その区間の数値 `report` から、仕上がりを測る。
pub fn analyze(song: &Song, samples: &[[f32; 2]], rate: u32, report: &SongReport) -> MixReport {
    let lufs = crate::finish::integrated_loudness(samples, rate);
    let mut mix = MixReport {
        lufs,
        true_peak_db: true_peak::true_peak_db(samples),
        side_db: side_db(samples),
        contrast_db: contrast_db(&report.sections),
        lingering: lingering::find(samples, rate, lufs),
        playing: playing::analyze(song),
        hints: Vec::new(),
    };
    let secs = samples.len() as f32 / rate.max(1) as f32;
    mix.hints = hints(&mix, report.sections.len(), secs);
    mix
}

/// 区間ごとの数値 `report` の JSON に、仕上がりの数値 `mix` を足したもの。CLI の `render --report --json` と MCP の
/// `render_mml`（`render.sections`）が同じ形で返すための口。
pub fn report_json(report: &SongReport, mix: &MixReport) -> serde_json::Result<serde_json::Value> {
    let mut value = serde_json::to_value(report)?;
    value["mix"] = serde_json::to_value(mix)?;
    Ok(value)
}

/// 数値から気づきを作る。`sections` は区間の数、`secs` は曲の長さ。
fn hints(mix: &MixReport, sections: usize, secs: f32) -> Vec<Hint> {
    let mut out = Vec::new();
    let mut push = |kind, target, value| {
        out.push(Hint {
            kind,
            target,
            value,
        })
    };
    if mix.true_peak_db > TRUE_PEAK_LIMIT_DB {
        push(HintKind::TruePeakOver, None, mix.true_peak_db);
    }
    if let Some(db) = mix.side_db.filter(|&db| db < NARROW_SIDE_DB) {
        push(HintKind::Narrow, None, db);
    }
    if sections >= CONTRAST_MIN_SECTIONS && mix.contrast_db < FLAT_SECTIONS_DB {
        push(HintKind::FlatSections, None, mix.contrast_db);
    }
    for t in &mix.lingering {
        if t.secs >= LINGERING_MIN_SECS && t.secs >= secs * LINGERING_RATIO {
            push(
                HintKind::LingeringTone,
                Some(format!("{:.0}Hz", t.hz)),
                t.secs,
            );
        }
    }
    for t in &mix.playing {
        if t.notes >= FLAT_VELOCITY_NOTES && t.velocities == 1 && !t.humanized {
            push(HintKind::FlatVelocity, Some(t.name.clone()), t.notes as f32);
        }
        if t.repeated_bars >= REPEATED_BARS {
            push(
                HintKind::RepeatedBars,
                Some(t.name.clone()),
                t.repeated_bars as f32,
            );
        }
    }
    out
}

/// いちばん大きい区間といちばん小さい区間の音量の差（dB）。
fn contrast_db(sections: &[Section]) -> f32 {
    let loud = || sections.iter().map(|s| s.metrics.loud_db);
    let max = loud().fold(f32::MIN, f32::max);
    let min = loud().fold(f32::MAX, f32::min);
    (max - min).max(0.0)
}

/// サイドとミッドの力の比（dB）。左右がまったく同じ（モノラル）なら `None`。
fn side_db(samples: &[[f32; 2]]) -> Option<f32> {
    let (mut mid, mut side) = (0.0f64, 0.0f64);
    for &[l, r] in samples {
        mid += f64::from(l + r).powi(2);
        side += f64::from(l - r).powi(2);
    }
    (mid > 0.0 && side > 0.0).then(|| (10.0 * (side / mid).log10()) as f32)
}

/// 小数 1 桁に丸めて書く（報告の数値は聴いて分かる細かさでよい）。
fn round1<S: serde::Serializer>(x: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((f64::from(*x) * 10.0).round() / 10.0)
}

fn round1_opt<S: serde::Serializer>(x: &Option<f32>, s: S) -> Result<S::Ok, S::Error> {
    match x {
        Some(x) => round1(x, s),
        None => s.serialize_none(),
    }
}

#[cfg(test)]
mod tests;
