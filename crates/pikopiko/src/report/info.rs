//! 曲の概要。耳で確かめられない利用者（生成AIなど）が数値で曲を確認するためのもの。

use crate::compiler::song::{EventKind, Song, DEFAULT_TEMPO_MILLI};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct TrackInfo {
    pub name: String,
    /// 鳴らす音の数（タイでつないだ音は1つと数える）。
    pub note_count: usize,
    /// 最も低い音と高い音（MIDIノート番号）。音がなければ `None`。
    pub lowest_key: Option<u8>,
    pub highest_key: Option<u8>,
    /// `o4c` 形式の音名。
    pub lowest_note: Option<String>,
    pub highest_note: Option<String>,
    /// 使った音色（昇順）。
    pub tones: Vec<u8>,
    /// 音に使った音量エンベロープの名前（使った順）。
    pub envelopes: Vec<String>,
    /// 最後の音が終わるtick。
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SongInfo {
    /// 使う音源の名前。
    pub synth: String,
    pub ppq: u32,
    pub length_ticks: u64,
    /// 演奏時間（秒、テンポ倍率 1.0）。
    pub duration_secs: f64,
    /// ループ点（`*`）の位置。tick と秒。
    pub loop_tick: Option<u64>,
    pub loop_secs: Option<f64>,
    /// 使ったテンポ（BPM、現れた順、重複なし）。小数のテンポ（`t128.5`）もある。
    /// JSON では、整数のテンポは整数（`120`）、小数のテンポは小数（`128.5`）で書く。
    #[cfg_attr(feature = "serde", serde(serialize_with = "ser_tempos"))]
    pub tempos: Vec<f64>,
    pub tracks: Vec<TrackInfo>,
    /// 推定した調。音の高さを持つ音がない曲では `None`。
    pub key: Option<KeyInfo>,
    /// 曲の情報（`#title` など）。JSON では、1 つも書いていなければキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(
            default,
            skip_serializing_if = "crate::compiler::song::SongMeta::is_empty"
        )
    )]
    pub meta: crate::compiler::song::SongMeta,
    /// マーカー（`@mark`）。JSON では、なければキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub markers: Vec<MarkerInfo>,
    /// 拍子（`#meter`）。JSON では、4/4（既定）ならキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "is_common_time")
    )]
    pub meter: crate::compiler::song::Meter,
    /// 曲で使うショット（`@shot`）。JSON では、なければキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub shots: Vec<ShotInfo>,
    /// 拍ごとに推定した和音（[`crate::composer::analysis::chord_at`]。拍の頭で鳴っている音から。同じ和音が続く拍は
    /// 1 つにまとめ、和音にならない拍は区切りになる）。音の高さを持たない音色の音は除く。JSON では、なければキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub chords: Vec<ChordInfo>,
    /// 盛り上がりの曲線（[`crate::composer::energy::energy_curve`]、1 小節ごと、0〜100）。曲の長さが 0 なら `None`。
    /// JSON では、`None` ならキーを出さない。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub energy: Option<EnergyInfo>,
}

/// 推定した和音の区間。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ChordInfo {
    /// 始まりの tick（拍の頭）。
    pub tick: u64,
    /// 曲の頭からの秒数（テンポの変化を含む）。
    pub secs: f64,
    /// 続く拍の数。
    pub beats: u32,
    /// コードネーム（`C`、`Am`、`G7`、`C/E`）。
    pub name: String,
}

/// 盛り上がりの曲線。`values[i]` は `[i * step_ticks, (i + 1) * step_ticks)` の区間（1 小節）の値。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct EnergyInfo {
    /// 1 区間の長さ（tick。曲の拍子の 1 小節）。
    pub step_ticks: u64,
    /// 区間ごとの値（0〜100。音の密度・鳴っているトラックの数・音量・音域から）。
    pub values: Vec<u8>,
}

/// ショットの情報。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct ShotInfo {
    pub name: String,
    /// 中身を鳴らす音源の名前。
    pub synth: String,
    /// 中身の長さ（秒。音源の余韻は含まない）。
    pub secs: f64,
    /// 鳴らすたびに音源を沈める（`duck`）。
    pub duck: bool,
    /// 鳴らす回数（ループ・マクロで繰り返す分も数える）。
    pub count: usize,
}

#[cfg(feature = "serde")]
fn is_common_time(m: &crate::compiler::song::Meter) -> bool {
    *m == crate::compiler::song::Meter::default()
}

/// マーカーの位置。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct MarkerInfo {
    pub name: String,
    pub tick: u64,
    /// 曲の頭からの秒数（テンポの変化を含む）。
    pub secs: f64,
}

/// 推定した調（[`crate::composer::analysis::song_key`]）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct KeyInfo {
    /// `C major`、`F# minor` など。
    pub name: String,
    /// 主音（`o4c` 形式ではなく音名だけ。`c`、`f+` など、MML の書き方）。
    pub tonic: String,
    pub mode: crate::composer::analysis::Mode,
    /// 確からしさ（音の分布と調の型の相関、-1〜1。0.7 を下回るときは調がはっきりしない）。
    pub confidence: f64,
}

/// オクターブの中の半音の位置（0〜11）の音名。`+` を使う MML の書き方（`c+`。`d-` とは書かない）。
/// 音名の表示（[`key_name`]・調の主音）と、移調で音符を書き直す作曲支援（`composer::edit`）が共有する。
pub(crate) const PC_NAMES: [&str; 12] = [
    "c", "c+", "d", "d+", "e", "f", "f+", "g", "g+", "a", "a+", "b",
];

/// MIDIノート番号を `o4c+` 形式の音名にする。
pub fn key_name(key: u8) -> String {
    let oct = key as i32 / 12 - 1;
    format!("o{}{}", oct, PC_NAMES[key as usize % 12])
}

/// tick を秒に直す（テンポ変化を考慮）。
pub fn ticks_to_secs(song: &Song, tick: u64) -> f64 {
    let mut secs = 0.0;
    let mut last = 0u64;
    let mut tempo = DEFAULT_TEMPO_MILLI;
    for e in &song.events {
        if e.tick >= tick {
            break;
        }
        if let EventKind::Tempo(t) = e.kind {
            secs += (e.tick - last) as f64 * 60_000.0 / (tempo as f64 * song.ppq as f64);
            last = e.tick;
            tempo = t;
        }
    }
    secs + (tick - last.min(tick)) as f64 * 60_000.0 / (tempo as f64 * song.ppq as f64)
}

/// 秒を tick に直す（テンポ変化を考慮、切り捨て）。曲の長さを超えたら曲の長さを返す。
pub fn secs_to_ticks(song: &Song, secs: f64) -> u64 {
    if !secs.is_finite() || secs <= 0.0 {
        return 0;
    }
    let mut elapsed = 0.0;
    let mut last = 0u64;
    let mut tempo = DEFAULT_TEMPO_MILLI;
    let per_tick = |t: u32| 60_000.0 / (t as f64 * song.ppq as f64);
    for e in &song.events {
        if let EventKind::Tempo(t) = e.kind {
            let seg = (e.tick - last) as f64 * per_tick(tempo);
            if elapsed + seg > secs {
                break;
            }
            elapsed += seg;
            last = e.tick;
            tempo = t;
        }
    }
    let t = last + ((secs - elapsed) / per_tick(tempo)).floor() as u64;
    t.min(song.length_ticks)
}

/// 曲の概要。音源の説明は内蔵の音源（[`crate::synth::BUILTIN`]）から探す。
/// 拡張音源の曲は [`describe_with`] で音源の一覧を渡すと、調の推定でドラムなどの音を除ける。
pub fn describe(song: &Song) -> SongInfo {
    describe_with(song, crate::synth::BUILTIN)
}

/// 曲の概要。`synths` から曲の音源の説明を探し、音の高さを持たない音色の音を調の推定から除く。
///
/// 音源を組み合わせた曲では、音源の名前を `+` でつなぎ（`fm4+sn76489`）、調の推定には最初の音源の説明を使う。
pub fn describe_with(song: &Song, synths: &[&crate::SynthSpec]) -> SongInfo {
    let spec = crate::synth::find(synths, &song.primary_synth().name);
    let mut tracks: Vec<TrackInfo> = song.tracks.iter().map(|n| TrackInfo::empty(n)).collect();
    let n = tracks.len();
    let mut sounding = vec![false; n];
    let mut tone = vec![song.default_tone; n];
    let mut env: Vec<Option<u8>> = vec![None; n];
    let mut last_key = vec![0u8; n];
    let env_name = |env: Option<u8>| {
        env.and_then(|i| song.envelopes.get(i as usize))
            .map(|e| e.name.as_str())
    };
    for e in &song.events {
        let ti = e.track as usize;
        let Some(t) = tracks.get_mut(ti) else {
            continue;
        };
        match e.kind {
            EventKind::NoteOn { key, .. } => {
                if !sounding[ti] {
                    t.note_count += 1;
                }
                sounding[ti] = true;
                last_key[ti] = key;
                t.extend_range(key);
                t.record_timbre(tone[ti], env_name(env[ti]));
            }
            EventKind::Chord { keys, .. } => {
                // 和音は 1 つの音として数え、音域には全部の音を入れる
                t.note_count += 1;
                sounding[ti] = true;
                last_key[ti] = keys.as_slice()[0];
                for &key in keys.as_slice() {
                    t.extend_range(key);
                }
                t.record_timbre(tone[ti], env_name(env[ti]));
            }
            EventKind::NoteOff => {
                sounding[ti] = false;
                t.end_tick = t.end_tick.max(e.tick);
            }
            EventKind::Tone(v) => tone[ti] = v,
            EventKind::Param { .. }
            | EventKind::Vibrato(_)
            | EventKind::Detune(_)
            | EventKind::Arp(_)
            | EventKind::Duty(_)
            | EventKind::Wave(_)
            | EventKind::FmPatch(_) => {}
            EventKind::Portamento { cents, .. } => {
                // 着く先の音も音域に入れる
                let key = (last_key[ti] as i32 + cents as i32 / 100).clamp(0, 127) as u8;
                t.extend_range(key);
            }
            EventKind::Envelope(i) => env[ti] = Some(i),
            EventKind::Tempo(_) | EventKind::Shot { .. } => {}
        }
    }
    let tempos = used_tempos(song);
    for t in &mut tracks {
        t.tones.sort_unstable();
        t.lowest_note = t.lowest_key.map(key_name);
        t.highest_note = t.highest_key.map(key_name);
    }
    SongInfo {
        synth: song
            .synths
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join("+"),
        ppq: song.ppq,
        length_ticks: song.length_ticks,
        duration_secs: ticks_to_secs(song, song.length_ticks),
        loop_tick: song.loop_tick,
        loop_secs: song.loop_tick.map(|t| ticks_to_secs(song, t)),
        tempos: tempos.iter().map(|&m| m as f64 / 1000.0).collect(),
        tracks,
        key: crate::composer::analysis::song_key(song, spec).map(|k| KeyInfo {
            name: k.key.name(),
            tonic: PC_NAMES[k.key.tonic as usize % 12].to_string(),
            mode: k.key.mode,
            confidence: k.confidence as f64 / 1000.0,
        }),
        meta: song.meta.clone(),
        markers: song
            .markers
            .iter()
            .map(|m| MarkerInfo {
                name: m.name.clone(),
                tick: m.tick,
                secs: ticks_to_secs(song, m.tick),
            })
            .collect(),
        meter: song.meter,
        shots: song
            .shots
            .iter()
            .enumerate()
            .map(|(i, s)| ShotInfo {
                name: s.name.clone(),
                synth: s.song.primary_synth().name.clone(),
                secs: ticks_to_secs(&s.song, s.song.length_ticks),
                duck: s.duck,
                count: song
                    .events
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::Shot { id, .. } if id as usize == i))
                    .count(),
            })
            .collect(),
        chords: chords(song, spec),
        energy: (song.length_ticks > 0).then(|| {
            let curve = crate::composer::energy::energy_curve(song, spec, song.meter.num.into());
            EnergyInfo {
                step_ticks: curve.step_ticks(),
                values: curve.values().to_vec(),
            }
        }),
    }
}

impl TrackInfo {
    /// 音をまだ数えていないトラック `name` の概要。
    fn empty(name: &str) -> Self {
        TrackInfo {
            name: name.to_string(),
            note_count: 0,
            lowest_key: None,
            highest_key: None,
            lowest_note: None,
            highest_note: None,
            tones: Vec::new(),
            envelopes: Vec::new(),
            end_tick: 0,
        }
    }

    /// 音域（`lowest_key`・`highest_key`）を `key` まで広げる。
    fn extend_range(&mut self, key: u8) {
        self.lowest_key = Some(self.lowest_key.map_or(key, |k| k.min(key)));
        self.highest_key = Some(self.highest_key.map_or(key, |k| k.max(key)));
    }

    /// 鳴らした音の音色と音量エンベロープ（名前。なければ `None`）を、初めてなら使った順に記録する。
    fn record_timbre(&mut self, tone: u8, envelope: Option<&str>) {
        if !self.tones.contains(&tone) {
            self.tones.push(tone);
        }
        if let Some(name) = envelope {
            if !self.envelopes.iter().any(|e| e == name) {
                self.envelopes.push(name.to_string());
            }
        }
    }
}

/// 曲で使ったテンポ（1/1000 BPM、初めて使った順）。曲の頭（tick 0）でテンポを指定していなければ既定の
/// テンポから始める。加速・減速（`t140,2`）の段は同じ位置（span）から続けて作られるので、続いた段は
/// まとめて最後の段（着いた先か、打ち切られたところ）だけを入れる。
fn used_tempos(song: &Song) -> Vec<u32> {
    let mut tempos = Vec::new();
    if !song
        .events
        .iter()
        .any(|e| e.tick == 0 && matches!(e.kind, EventKind::Tempo(_)))
    {
        tempos.push(DEFAULT_TEMPO_MILLI);
    }
    let mut run: Option<(crate::Span, u32)> = None;
    for e in &song.events {
        let EventKind::Tempo(v) = e.kind else {
            continue;
        };
        match run {
            Some((sp, _)) if sp == e.span => run = Some((sp, v)),
            _ => {
                if let Some((_, last)) = run.replace((e.span, v)) {
                    if !tempos.contains(&last) {
                        tempos.push(last);
                    }
                }
            }
        }
    }
    if let Some((_, last)) = run {
        if !tempos.contains(&last) {
            tempos.push(last);
        }
    }
    tempos
}

/// 拍ごとに和音を推定し、同じ和音が続く拍をまとめる。
fn chords(song: &Song, spec: Option<&crate::SynthSpec>) -> Vec<ChordInfo> {
    let notes = crate::composer::analysis::notes(song, spec);
    if notes.is_empty() {
        return Vec::new();
    }
    let beat = song.meter.beat_ticks(song.ppq);
    let mut out: Vec<ChordInfo> = Vec::new();
    // 直前の拍の和音（まとめる相手）。和音にならない拍で切る
    let mut last: Option<String> = None;
    let mut tick = 0u64;
    while tick < song.length_ticks {
        match crate::composer::analysis::chord_at(&notes, tick, |_| true).map(|c| c.name()) {
            Some(name) if last.as_deref() == Some(name.as_str()) => {
                if let Some(c) = out.last_mut() {
                    c.beats += 1;
                }
            }
            Some(name) => {
                out.push(ChordInfo {
                    tick,
                    secs: ticks_to_secs(song, tick),
                    beats: 1,
                    name: name.clone(),
                });
                last = Some(name);
            }
            None => last = None,
        }
        tick += beat;
    }
    out
}

/// テンポの並びを JSON に書く。整数のテンポは整数（`120`）、小数のテンポは小数（`128.5`）。
#[cfg(feature = "serde")]
fn ser_tempos<S: serde::Serializer>(v: &[f64], s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeSeq;
    let mut seq = s.serialize_seq(Some(v.len()))?;
    for &t in v {
        if t.fract() == 0.0 && (0.0..=u32::MAX as f64).contains(&t) {
            seq.serialize_element(&(t as u32))?;
        } else {
            seq.serialize_element(&t)?;
        }
    }
    seq.end()
}
