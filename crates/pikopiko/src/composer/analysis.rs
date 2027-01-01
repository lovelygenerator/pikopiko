//! 曲の解析：調（スケール）と和音の推定。
//!
//! どれも整数だけで計算するので、同じ曲なら機種によらず同じ結果になる。音の高さを持たない
//! 音色（[`SynthSpec::unpitched_tones`]。ノイズのみの音色やドラム）の音は、音源の説明を渡せば除く。
//!
//! ```
//! use pikopiko::composer::analysis::{self, Mode};
//!
//! let song = pikopiko::compile("A o4 l8 c d e f g a b > c4 < g4 c2").unwrap();
//! let key = analysis::song_key(&song, None).unwrap().key;
//! assert_eq!((key.tonic, key.mode), (0, Mode::Major));
//! assert_eq!(key.name(), "C major");
//!
//! let notes = analysis::notes(&song, None);
//! let c = analysis::chord_of(&[60, 64, 67]).unwrap();
//! assert_eq!(c.name(), "C");
//! # let _ = notes;
//! ```

use crate::compiler::song::{ChordKeys, EventKind, Song};
use crate::synth::SynthSpec;
use crate::Span;

/// 1 つの音（開始 tick から終了 tick の手前まで鳴る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct NoteSpan {
    pub track: u8,
    /// MIDI ノート番号。
    pub key: u8,
    pub start: u64,
    pub end: u64,
    /// 鳴らしたときの音色。
    pub tone: u8,
    /// この音を生んだソース位置。
    pub span: Span,
}

/// 曲のイベントを音にする（和音は 1 音ずつ）。鳴り終わらないまま曲が終わる音は曲の終わりで切る。
/// `spec` を渡すと、音の高さを持たない音色の音を除く。開始 tick、トラック、音の高さの順に並ぶ。
pub fn notes(song: &Song, spec: Option<&SynthSpec>) -> Vec<NoteSpan> {
    let mut out = Vec::new();
    for run in note_runs(song) {
        if spec.is_some_and(|s| s.is_unpitched(run.tone)) {
            continue;
        }
        for &key in run.keys.as_slice() {
            out.push(NoteSpan {
                track: run.track,
                key,
                start: run.start,
                end: run.end,
                tone: run.tone,
                span: run.span,
            });
        }
    }
    out.retain(|n| n.end > n.start);
    out.sort_by_key(|n| (n.start, n.track, n.key));
    out
}

/// 鳴らした 1 回の音（単音か和音。和音は構成音をまとめたまま）。[`note_runs`] が返す。
#[derive(Clone, Copy)]
pub(crate) struct NoteRun {
    pub(crate) track: u8,
    pub(crate) keys: ChordKeys,
    /// 鳴らし始めた tick。
    pub(crate) start: u64,
    /// 次の音・和音か音を離すイベントの tick（鳴り終わらないまま曲が終わる音は曲の終わり。始まりより
    /// 前にはしない）。長さが 0 の音もそのまま返すので、要らなければ使う側で除く。
    pub(crate) end: u64,
    /// 鳴らしたときの音量。
    pub(crate) vel: u8,
    /// 鳴らしたときの音色。
    pub(crate) tone: u8,
    /// この音を生んだソース位置。
    pub(crate) span: Span,
}

/// 曲のイベントを、トラックごとに「鳴らしてから離すまで」の音にする（調・和音の推定の [`notes`] と、
/// 盛り上がりの `energy::hits` が共有する）。どのトラックも鳴っている音は 1 つ（和音は 1 つにまとめる）で、
/// 次の音・和音か `NoteOff` で閉じる。返す順は閉じた順（同じ tick ならイベントの順）で、曲の終わりまで
/// 閉じなかった音はその後にトラックの順。音色はトラックごとに `Tone` のイベントを追う（始まりは曲の既定）。
pub(crate) fn note_runs(song: &Song) -> NoteRuns<'_> {
    NoteRuns {
        length_ticks: song.length_ticks,
        events: song.events.iter(),
        open: vec![None; 256],
        tone: vec![song.default_tone; 256],
        flushed: 0,
    }
}

/// [`note_runs`] の反復子。トラックの番号（`u8`）ごとに、鳴っている音と今の音色を持つ。
pub(crate) struct NoteRuns<'s> {
    length_ticks: u64,
    events: core::slice::Iter<'s, crate::compiler::song::Event>,
    /// トラックごとの鳴っている音（`end` はまだ決まっていない）。
    open: Vec<Option<NoteRun>>,
    tone: Vec<u8>,
    /// イベントを読み終えた後に、閉じなかった音を返し終えたトラックの数。
    flushed: usize,
}

impl Iterator for NoteRuns<'_> {
    type Item = NoteRun;

    fn next(&mut self) -> Option<NoteRun> {
        for e in self.events.by_ref() {
            let t = usize::from(e.track);
            let (keys, vel) = match e.kind {
                EventKind::NoteOn { key, vel } => (ChordKeys::new(&[key]), vel),
                EventKind::Chord { keys, vel, .. } => (Some(keys), vel),
                EventKind::NoteOff => (None, 0),
                EventKind::Tone(v) => {
                    self.tone[t] = v;
                    continue;
                }
                _ => continue,
            };
            let opened = keys.map(|keys| NoteRun {
                track: e.track,
                keys,
                start: e.tick,
                end: e.tick,
                vel,
                tone: self.tone[t],
                span: e.span,
            });
            if let Some(closed) = core::mem::replace(&mut self.open[t], opened) {
                return Some(NoteRun {
                    end: e.tick,
                    ..closed
                });
            }
        }
        while self.flushed < self.open.len() {
            let t = self.flushed;
            self.flushed += 1;
            if let Some(closed) = self.open[t].take() {
                let end = self.length_ticks.max(closed.start);
                return Some(NoteRun { end, ..closed });
            }
        }
        None
    }
}

/// 長調か短調か。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Mode {
    Major,
    Minor,
}

/// 調。`tonic` は主音の音名（0 = c、1 = c+、…、11 = b）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub tonic: u8,
    pub mode: Mode,
}

/// 長音階（主音からの半音数）。
const MAJOR_SCALE: [u8; 7] = [0, 2, 4, 5, 7, 9, 11];
/// 自然短音階。和声的短音階の導音（11）は [`Key::contains`] では扱わない（帯は自然短音階）。
const MINOR_SCALE: [u8; 7] = [0, 2, 3, 5, 7, 8, 10];

/// 長調の主音の書き方（調号の少ない方）。
const MAJOR_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
/// 短調の主音の書き方。
const MINOR_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B",
];

impl Key {
    /// 24 の調（C major, C minor, Db major, C# minor, …）。
    pub fn all() -> impl Iterator<Item = Key> {
        (0..12u8).flat_map(|t| {
            [Mode::Major, Mode::Minor]
                .into_iter()
                .map(move |mode| Key { tonic: t, mode })
        })
    }

    /// 英語の名前（`C major`、`F# minor`）。
    pub fn name(&self) -> String {
        match self.mode {
            Mode::Major => format!("{} major", MAJOR_NAMES[self.tonic as usize % 12]),
            Mode::Minor => format!("{} minor", MINOR_NAMES[self.tonic as usize % 12]),
        }
    }

    /// スケールの音名（0〜11、主音から順に 7 つ）。
    pub fn scale(&self) -> [u8; 7] {
        let s = match self.mode {
            Mode::Major => MAJOR_SCALE,
            Mode::Minor => MINOR_SCALE,
        };
        s.map(|i| (self.tonic + i) % 12)
    }

    /// 音名 `pc`（0〜11。MIDI ノート番号でもよい）がスケールの音か。
    pub fn contains(&self, pc: u8) -> bool {
        self.scale().contains(&(pc % 12))
    }

    /// 名前（`C major` など。大文字小文字と `#` / `b` の書き方は問わない）から調を作る。
    pub fn parse(s: &str) -> Option<Key> {
        let s = s.trim();
        let (root, mode) = s.split_once(char::is_whitespace)?;
        let mode = match mode.trim().to_ascii_lowercase().as_str() {
            "major" => Mode::Major,
            "minor" => Mode::Minor,
            _ => return None,
        };
        Some(Key {
            tonic: pitch_class(root)?,
            mode,
        })
    }
}

/// `C`・`C#`・`Db`・`c+` などの音名を 0〜11 にする。
fn pitch_class(s: &str) -> Option<u8> {
    let mut chars = s.chars();
    let base = match chars.next()?.to_ascii_lowercase() {
        'c' => 0i8,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let mut v = base;
    for c in chars {
        match c {
            '#' | '+' => v += 1,
            'b' | '-' => v -= 1,
            _ => return None,
        }
    }
    Some(v.rem_euclid(12) as u8)
}

/// 調の推定結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct KeyEstimate {
    pub key: Key,
    /// 音の分布と調の型の相関（千分率、-1000〜1000）。大きいほど確か。
    /// 700 を下回るときは、調がはっきりしない曲か、音が少ない。
    pub confidence: i32,
}

/// Krumhansl–Kessler の調の型（長調、×100）。
const MAJOR_PROFILE: [i64; 12] = [635, 223, 348, 233, 438, 409, 252, 519, 239, 366, 229, 288];
/// 同じく短調。
const MINOR_PROFILE: [i64; 12] = [633, 268, 352, 538, 260, 353, 254, 475, 398, 269, 334, 317];

/// 音名ごとの鳴っている長さ（tick）の合計。`range` を渡すと、その範囲（開始を含み終わりを含まない）
/// に重なる部分だけを数える。
pub fn pitch_histogram(notes: &[NoteSpan], range: Option<(u64, u64)>) -> [u64; 12] {
    let mut h = [0u64; 12];
    for n in notes {
        let (s, e) = match range {
            Some((a, b)) => (n.start.max(a), n.end.min(b)),
            None => (n.start, n.end),
        };
        if e > s {
            h[n.key as usize % 12] += e - s;
        }
    }
    h
}

/// 音名の分布から調を推定する（Krumhansl–Schmuckler の方法を整数で）。
/// 音がない、または全部の音名が同じ長さのときは `None`。同じ相関の調が並んだときは、
/// [`Key::all`] の順で先のもの（長調が先）。
pub fn estimate_key(hist: &[u64; 12]) -> Option<KeyEstimate> {
    // 大きな値は桁あふれしないよう比を保って縮める
    let max = *hist.iter().max()?;
    let div = if max > 1_000_000 {
        max / 1_000_000 + 1
    } else {
        1
    };
    let x: [i128; 12] = hist.map(|v| (v / div) as i128);
    let sx: i128 = x.iter().sum();
    let cx: [i128; 12] = x.map(|v| 12 * v - sx);
    let varx: i128 = cx.iter().map(|v| v * v).sum();
    if varx == 0 {
        return None;
    }
    let mut best: Option<KeyEstimate> = None;
    for key in Key::all() {
        let p = match key.mode {
            Mode::Major => &MAJOR_PROFILE,
            Mode::Minor => &MINOR_PROFILE,
        };
        let sp: i128 = p.iter().map(|&v| v as i128).sum();
        let cp: [i128; 12] = p.map(|v| 12 * v as i128 - sp);
        let varp: i128 = cp.iter().map(|v| v * v).sum();
        let cov: i128 = (0..12)
            .map(|i| cx[(i + key.tonic as usize) % 12] * cp[i])
            .sum();
        let denom = ((varx as u128) * (varp as u128)).isqrt() as i128;
        let confidence = (cov * 1000 / denom.max(1)) as i32;
        if best.is_none_or(|b| confidence > b.confidence) {
            best = Some(KeyEstimate { key, confidence });
        }
    }
    best
}

/// 曲全体の調を推定する。`spec` を渡すと、音の高さを持たない音色の音を除く。
pub fn song_key(song: &Song, spec: Option<&SynthSpec>) -> Option<KeyEstimate> {
    estimate_key(&pitch_histogram(&notes(song, spec), None))
}

/// 和音の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ChordQuality {
    /// 長三和音（`C`）。
    Major,
    /// 短三和音（`Cm`）。
    Minor,
    /// 減三和音（`Cdim`）。
    Diminished,
    /// 増三和音（`Caug`）。
    Augmented,
    /// 掛留四度（`Csus4`）。
    Sus4,
    /// 属七（`C7`）。
    Dominant7,
    /// 長七（`Cmaj7`）。
    Major7,
    /// 短七（`Cm7`）。
    Minor7,
    /// 半減七（`Cm7-5`）。
    HalfDiminished7,
    /// 根音と五度だけ（`C5`）。
    Power,
}

impl ChordQuality {
    /// 判定する順（同じ点数なら先のもの）。
    const ALL: [ChordQuality; 10] = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Dominant7,
        ChordQuality::Minor7,
        ChordQuality::Major7,
        ChordQuality::Power,
        ChordQuality::Sus4,
        ChordQuality::Diminished,
        ChordQuality::HalfDiminished7,
        ChordQuality::Augmented,
    ];

    /// 根音からの半音数。
    pub fn intervals(self) -> &'static [u8] {
        match self {
            ChordQuality::Major => &[0, 4, 7],
            ChordQuality::Minor => &[0, 3, 7],
            ChordQuality::Diminished => &[0, 3, 6],
            ChordQuality::Augmented => &[0, 4, 8],
            ChordQuality::Sus4 => &[0, 5, 7],
            ChordQuality::Dominant7 => &[0, 4, 7, 10],
            ChordQuality::Major7 => &[0, 4, 7, 11],
            ChordQuality::Minor7 => &[0, 3, 7, 10],
            ChordQuality::HalfDiminished7 => &[0, 3, 6, 10],
            ChordQuality::Power => &[0, 7],
        }
    }

    /// コードネームの根音の後ろに付ける文字。
    pub fn suffix(self) -> &'static str {
        match self {
            ChordQuality::Major => "",
            ChordQuality::Minor => "m",
            ChordQuality::Diminished => "dim",
            ChordQuality::Augmented => "aug",
            ChordQuality::Sus4 => "sus4",
            ChordQuality::Dominant7 => "7",
            ChordQuality::Major7 => "maj7",
            ChordQuality::Minor7 => "m7",
            ChordQuality::HalfDiminished7 => "m7-5",
            ChordQuality::Power => "5",
        }
    }
}

/// コードネームの根音の書き方。
const CHORD_ROOTS: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];

/// 推定した和音。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Chord {
    /// 根音の音名（0〜11）。
    pub root: u8,
    pub quality: ChordQuality,
    /// 最低音の音名（0〜11）。根音と違えば転回形（`C/E`）。
    pub bass: u8,
}

impl Chord {
    /// コードネーム（`C`、`Am`、`G7`、`C/E`）。
    pub fn name(&self) -> String {
        let mut s = format!(
            "{}{}",
            CHORD_ROOTS[self.root as usize % 12],
            self.quality.suffix()
        );
        if self.bass != self.root {
            s.push('/');
            s.push_str(CHORD_ROOTS[self.bass as usize % 12]);
        }
        s
    }
}

/// 同時に鳴っている音（MIDI ノート番号）から和音を推定する。音名が 2 つ未満、または
/// どの和音とも合わないときは `None`。足りない音は 1 つまで許す（`C` と `E` だけなら `C`）。
pub fn chord_of(keys: &[u8]) -> Option<Chord> {
    let bass = keys.iter().min()? % 12;
    let mut set = 0u16;
    for &k in keys {
        set |= 1 << (k % 12);
    }
    if set.count_ones() < 2 {
        return None;
    }
    // (点数, 根音が最低音か, 順番の逆) が最大のもの
    let mut best: Option<(i32, bool, i32, Chord)> = None;
    for (qi, &q) in ChordQuality::ALL.iter().enumerate() {
        for root in 0..12u8 {
            if set & (1 << root) == 0 {
                continue;
            }
            let mut tpl = 0u16;
            for &i in q.intervals() {
                tpl |= 1 << ((root + i) % 12);
            }
            let matched = (set & tpl).count_ones() as i32;
            let missing = (tpl & !set).count_ones() as i32;
            let extra = (set & !tpl).count_ones() as i32;
            if missing > 1 || matched < 2 {
                continue;
            }
            let score = matched * 3 - missing * 2 - extra * 2;
            if score <= 0 {
                continue;
            }
            let cand = (
                score,
                root == bass,
                -(qi as i32 * 12 + root as i32),
                Chord {
                    root,
                    quality: q,
                    bass,
                },
            );
            if best.is_none_or(|b| (cand.0, cand.1, cand.2) > (b.0, b.1, b.2)) {
                best = Some(cand);
            }
        }
    }
    best.map(|b| b.3)
}

/// `tick` で鳴っている音から和音を推定する（[`chord_of`]）。`audible` が偽のトラックは除く。
pub fn chord_at(notes: &[NoteSpan], tick: u64, audible: impl Fn(u8) -> bool) -> Option<Chord> {
    let keys: Vec<u8> = notes
        .iter()
        .filter(|n| n.start <= tick && tick < n.end && audible(n.track))
        .map(|n| n.key)
        .collect();
    chord_of(&keys)
}
