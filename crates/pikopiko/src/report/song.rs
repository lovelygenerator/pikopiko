//! 曲全体を区間ごとに測る：音量・帯域・広がりの数値と、区間どうしの音量差の注意。
//!
//! 1 つの音色を測る [`super::tone`] に対して、こちらは書き出した曲全体を区間（`@mark` の位置、
//! なければ 8 小節ごと）に分けて、区間ごとに [`super::tone::measure`] と同じ数値を出す。
//! 耳で確かめられない利用者（生成AI・スクリプト）が、「イントロとビートの入った後の音量差」や
//! 「低域の偏り」「割れそうな最大値」を、外の道具なしで見つけるためにある。
//!
//! 音量は [`super::tone::ToneMetrics::loud_db`]（400ms の窓の平均の力の最大。短期ラウドネスに近い
//! 値で、本当の LUFS ではない。区間どうしの比較が目的なので K 特性の重みは掛けない）。
//! 計算は書き出したサンプル列を読むだけで、音は変えない。
//!
//! 区間の境の時刻は、テンポの変化を考慮した tick → 秒（[`super::info::ticks_to_secs`]）から求める。

use super::info::ticks_to_secs;
use super::tone::{measure, ToneMetrics};
use crate::Song;

/// マーカーがないときの区間の長さ（小節）。
pub const DEFAULT_SECTION_BARS: u64 = 8;
/// 区間どうしの音量差がこの値（dB）以上なら注意に書く（暫定。ブレイクで大きく落とす曲もある）。
pub const LOUD_JUMP_DB: f32 = 6.0;
/// 最大値がこの値（dB）を超えたら注意に書く（割れの手前）。
pub const PEAK_LIMIT_DB: f32 = -0.3;
/// 低域（250Hz 未満）の力の割合がこの値を超えたら注意に書く。
pub const LOW_HEAVY: f32 = 0.85;
/// この長さ（秒）より短い区間は、窓が足りず音量が安定しないので比べない。
const MIN_SECTION_SECS: f64 = 0.5;

/// 1 つの区間の数値。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Section {
    /// 区間の名前（始まりの `@mark` の名前。なければ `bar N`）。
    pub name: String,
    /// 始まりの位置（tick）。
    pub start_tick: u64,
    /// 始まりの小節（1 から）。
    pub start_bar: u64,
    /// 始まりの時刻（秒）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2"))]
    pub start_secs: f64,
    /// 区間の長さ（秒）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2"))]
    pub secs: f64,
    /// 区間を測った数値（[`ToneMetrics`] のうち、曲に意味のあるもの）。
    pub metrics: SectionMetrics,
}

/// 区間の数値。[`ToneMetrics`] から、曲の区間に意味のあるものだけを取り出した。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct SectionMetrics {
    /// 音量（短期ラウドネスに近い値、dB）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round1"))]
    pub loud_db: f32,
    /// 最大値（dB）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round1"))]
    pub peak_db: f32,
    /// 250Hz 未満の力の割合（0〜1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2f"))]
    pub low: f32,
    /// 5kHz 超の力の割合（0〜1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2f"))]
    pub high: f32,
    /// 広がり（サイド ÷ ミッド。0 でモノラル）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2f"))]
    pub width: f32,
    /// モノラルにしたときの音量の減り（dB、0 以下）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round1"))]
    pub mono_loss_db: f32,
}

impl From<&ToneMetrics> for SectionMetrics {
    fn from(m: &ToneMetrics) -> Self {
        SectionMetrics {
            loud_db: m.loud_db,
            peak_db: m.peak_db,
            low: m.low,
            high: m.high,
            width: m.width,
            mono_loss_db: m.mono_loss_db,
        }
    }
}

/// 注意の種類（言語に依らないキー。表示の文は使う側が作る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum NoteKind {
    /// 隣り合う区間の音量差が [`LOUD_JUMP_DB`] 以上。
    LoudJump,
    /// 最大値が [`PEAK_LIMIT_DB`] を超えた。
    NearClipping,
    /// 低域の割合が [`LOW_HEAVY`] を超えた。
    LowHeavy,
}

/// 注意 1 つ。`section` は [`SongReport::sections`] の添字。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Note {
    pub kind: NoteKind,
    pub section: usize,
    /// 数値（`LoudJump` は前の区間との差 dB、`NearClipping` は最大値 dB、`LowHeavy` は割合）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round2f"))]
    pub value: f32,
}

/// 曲全体の報告。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct SongReport {
    /// 曲全体を測った数値。
    pub total: SectionMetrics,
    /// 区間ごとの数値（時刻順）。
    pub sections: Vec<Section>,
    /// 区間どうしの音量差の最大（dB。区間が 1 つなら 0）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round1"))]
    pub max_loud_jump_db: f32,
    /// 注意（目安を外れたところ）。なければ空。
    pub notes: Vec<Note>,
    /// トラックごとの数値（そのトラックだけを鳴らして測ったもの）。[`analyze`] は空で返す。
    /// 鳴らし直しが要るので、使う側（`render --report`）が [`track_level`] で作って入れる。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub tracks: Vec<TrackLevel>,
}

/// 1 つのトラックだけを鳴らして測った数値。トラックどうしの音量の釣り合いを 1 つの表で見るためにある
/// （`%gain` を直す手がかり。自動で書き換えはしない）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct TrackLevel {
    /// トラックの名前。
    pub name: String,
    /// 曲全体を通した実効値（RMS、dB。0 dB が振幅 1）。休みの区間も含めた平均なので、出番の少ない
    /// トラックは小さく出る。鳴っているときの大きさは `metrics.loud_db` を見る。
    #[cfg_attr(feature = "serde", serde(serialize_with = "round1"))]
    pub rms_db: f32,
    /// 音量・最大値・帯域・広がり（区間と同じ測り方）。
    pub metrics: SectionMetrics,
}

/// 1 つのトラックだけを鳴らしたサンプル列 `samples` を測る（`name` はトラックの名前）。
pub fn track_level(name: &str, samples: &[[f32; 2]], sample_rate: u32) -> TrackLevel {
    let power: f64 = samples
        .iter()
        .map(|f| (f64::from(f[0]).powi(2) + f64::from(f[1]).powi(2)) / 2.0)
        .sum::<f64>()
        / samples.len().max(1) as f64;
    let rms_db = if power > 0.0 {
        (10.0 * power.log10()) as f32
    } else {
        -120.0
    };
    TrackLevel {
        name: name.to_string(),
        rms_db: rms_db.max(-120.0),
        metrics: SectionMetrics::from(&measure(samples, sample_rate, samples.len(), None)),
    }
}

#[cfg(feature = "serde")]
fn round1<S: serde::Serializer>(x: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((f64::from(*x) * 10.0).round() / 10.0)
}
#[cfg(feature = "serde")]
fn round2f<S: serde::Serializer>(x: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((f64::from(*x) * 100.0).round() / 100.0)
}
#[cfg(feature = "serde")]
fn round2<S: serde::Serializer>(x: &f64, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((*x * 100.0).round() / 100.0)
}

/// 区間の始まり（tick と名前）を決める。`@mark` の位置（曲の頭から始まらなければ頭も足す）。
/// マーカーがなければ [`DEFAULT_SECTION_BARS`] 小節ごと。同じ位置のマーカーは最初の名前だけ。
pub fn section_starts(song: &Song) -> Vec<(u64, String)> {
    let mut starts: Vec<(u64, String)> = Vec::new();
    let mut marks: Vec<_> = song.markers.iter().collect();
    marks.sort_by_key(|m| m.tick);
    for m in marks {
        if m.tick < song.length_ticks && !starts.iter().any(|(t, _)| *t == m.tick) {
            starts.push((m.tick, m.name.clone()));
        }
    }
    if starts.is_empty() {
        let step = song.meter.bar_ticks(song.ppq) * DEFAULT_SECTION_BARS;
        let mut t = 0;
        while t < song.length_ticks.max(1) {
            starts.push((t, String::new()));
            t += step.max(1);
        }
    } else if starts[0].0 != 0 {
        starts.insert(0, (0, String::new()));
    }
    // 名前のない区間は「bar N」にする
    let bar = song.meter.bar_ticks(song.ppq).max(1);
    for (t, name) in &mut starts {
        if name.is_empty() {
            *name = format!("bar {}", *t / bar + 1);
        }
    }
    starts
}

/// 書き出した音で最大値が [`PEAK_LIMIT_DB`] を超える区間ごとに、音割れの警告（W0124）を作る。
///
/// 何のためにあるか：音割れは音の重なり方で決まるので、解析だけでは分からない。`pikopiko check --peak` と
/// MCP の `check_mml`（`peak`）が、書き出した音を [`analyze`] で区間に分けて測り、ほかの診断と同じ形で
/// 知らせる。位置は、その区間で最初に大きく鳴った所に近い音符（区間の中で、最大値に届いた時刻より前の
/// 最後の音符。なければ区間の最初の音符）で、曲の本文の位置だけを使う。
pub fn peak_warnings(
    song: &Song,
    samples: &[[f32; 2]],
    sample_rate: u32,
) -> Vec<crate::Diagnostic> {
    use crate::compiler::diagnostic::{codes, Diagnostic};
    use crate::compiler::song::EventKind;
    let report = analyze(song, samples, sample_rate);
    let sr = f64::from(sample_rate.max(1));
    let mut out = Vec::new();
    for note in report
        .notes
        .iter()
        .filter(|n| n.kind == NoteKind::NearClipping)
    {
        let s = &report.sections[note.section];
        let end_tick = report
            .sections
            .get(note.section + 1)
            .map_or(song.length_ticks, |n| n.start_tick);
        // 区間の中で最大値に届いた時刻
        let from = (s.start_secs * sr) as usize;
        let to = ((s.start_secs + s.secs) * sr) as usize;
        let slice = &samples[from.min(samples.len())..to.min(samples.len())];
        let peak_at = slice
            .iter()
            .position(|f| f[0].abs().max(f[1].abs()) >= 10f32.powf(PEAK_LIMIT_DB / 20.0))
            .unwrap_or(0);
        let secs = s.start_secs + peak_at as f64 / sr;
        let notes_in = song.events.iter().filter(|e| {
            matches!(e.kind, EventKind::NoteOn { .. } | EventKind::Chord { .. })
                && e.span.is_main()
                && e.tick >= s.start_tick
                && e.tick < end_tick
        });
        let span = notes_in
            .clone()
            .rfind(|e| super::info::ticks_to_secs(song, e.tick) <= secs)
            .or_else(|| notes_in.clone().next())
            .map_or_else(Default::default, |e| e.span);
        let peak = format!("{:.1}", s.metrics.peak_db);
        // `@mark` のない区間（`bar N`）は小節の番号だけで言う
        let message = if s.name.starts_with("bar ") {
            crate::msg!("W0124-peak-bar", bar = s.start_bar, peak = peak)
        } else {
            crate::msg!(
                "W0124-peak",
                section = s.name.clone(),
                bar = s.start_bar,
                peak = peak
            )
        };
        out.push(Diagnostic::warning(codes::PEAK_CLIPPING, span, message));
    }
    out
}

/// 書き出したサンプル列 `samples`（`song` を `sample_rate` で鳴らしたもの。余韻を含んでよい）を、
/// 区間ごとに測る。最後の区間は曲の終わりまで（余韻は全体の数値にだけ入る）。
pub fn analyze(song: &Song, samples: &[[f32; 2]], sample_rate: u32) -> SongReport {
    let sr = f64::from(sample_rate.max(1));
    let to_frame = |tick: u64| ((ticks_to_secs(song, tick) * sr) as usize).min(samples.len());
    let starts = section_starts(song);
    let song_end = to_frame(song.length_ticks).max(1).min(samples.len());
    let bar = song.meter.bar_ticks(song.ppq).max(1);
    let mut sections = Vec::new();
    for (i, (tick, name)) in starts.iter().enumerate() {
        let from = to_frame(*tick);
        let to = starts
            .get(i + 1)
            .map_or(song_end, |(next, _)| to_frame(*next))
            .max(from);
        let slice = &samples[from..to.min(samples.len())];
        let m = measure(slice, sample_rate, slice.len(), None);
        sections.push(Section {
            name: name.clone(),
            start_tick: *tick,
            start_bar: *tick / bar + 1,
            start_secs: from as f64 / sr,
            secs: slice.len() as f64 / sr,
            metrics: SectionMetrics::from(&m),
        });
    }
    let total = SectionMetrics::from(&measure(samples, sample_rate, samples.len(), None));

    let mut notes = Vec::new();
    let mut max_jump = 0f32;
    let mut prev: Option<&Section> = None;
    for (i, s) in sections.iter().enumerate() {
        if s.secs < MIN_SECTION_SECS {
            continue;
        }
        if let Some(p) = prev {
            let diff = s.metrics.loud_db - p.metrics.loud_db;
            max_jump = max_jump.max(diff.abs());
            if diff.abs() >= LOUD_JUMP_DB {
                notes.push(Note {
                    kind: NoteKind::LoudJump,
                    section: i,
                    value: diff,
                });
            }
        }
        if s.metrics.peak_db > PEAK_LIMIT_DB {
            notes.push(Note {
                kind: NoteKind::NearClipping,
                section: i,
                value: s.metrics.peak_db,
            });
        }
        if s.metrics.low > LOW_HEAVY {
            notes.push(Note {
                kind: NoteKind::LowHeavy,
                section: i,
                value: s.metrics.low,
            });
        }
        prev = Some(s);
    }
    SongReport {
        total,
        sections,
        max_loud_jump_db: max_jump,
        notes,
        tracks: Vec::new(),
    }
}
