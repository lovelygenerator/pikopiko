//! 試聴フレーズの曲を作って鳴らし、測って目安と比べる（[`audition_mml`]・[`audition`]・[`report`]）。

#[cfg(feature = "serde")]
use super::short;
use super::*;

/// 試聴フレーズの後ろに置く休符（t120 で 1 小節 = [`AFTER_SECS`] 秒）。音を離した後の余韻を
/// 曲の中で鳴らすため。チップの音源（`basic`・AY など）は曲の終わりで余韻も止めるので、休符がないと
/// `@env` の余韻（`/` の後ろ）やドラムの響きが測れない。音を離した位置（`release`）は休符の前。
pub const AFTER: &str = "r1";
/// [`AFTER`] の長さ（秒、t120）。
pub const AFTER_SECS: f64 = 2.0;

/// 音色の中身から、試聴フレーズで鳴らす曲（MML）を作る。
///
/// `timbre` の最後の行が音色の中身（`@n %…`。`$名前 = …` のマクロの行でもよく、そのときは `=` の右
/// だけを使う）。それより前の行は、音色が使う定義（`@env 名前 = …` などの定義の行・`#include` の行・
/// 別のマクロの行）として、`#synth` の行の後ろにそのまま置く。`basic` や AY の音色は `@env` などの
/// 定義を名前で呼ぶので、定義の行も一緒に渡せないと測れないため。1 行だけなら前と同じ曲になる。
pub fn audition_mml(category: Category, synth: &str, timbre: &str) -> String {
    audition_mml_with(category, synth, timbre, &AuditionOptions::default())
}

/// [`audition_mml`] の曲を、設定のトラック（[`AuditionOptions::track`]）と高さ
/// （[`AuditionOptions::octave`]）で鳴らす。チップの音源のノイズのように決まったトラックでしか出ない音や、
/// 低い音の出ない音源のベースを測るため。
pub fn audition_mml_with(
    category: Category,
    synth: &str,
    timbre: &str,
    options: &AuditionOptions,
) -> String {
    let track = options.track;
    let lines: Vec<&str> = timbre
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let (body, defs) = lines.split_last().map_or(("", &[][..]), |(b, d)| (*b, d));
    let body = match body.strip_prefix('$') {
        Some(rest) => rest.split_once('=').map_or(body, |(_, b)| b.trim()),
        None => body,
    };
    let mut mml = format!("#synth {synth}\n");
    // `#` で始まる行（`#include`・`#sample`）は定義より前にしか置けないので先に並べる
    let (heads, rest): (Vec<&&str>, Vec<&&str>) = defs.iter().partition(|d| d.starts_with('#'));
    for d in heads.into_iter().chain(rest) {
        mml.push_str(d);
        mml.push('\n');
    }
    // 高さは移調（`k`）で動かす。フレーズは `o` で始まるので、オクターブの記号では動かせない
    let shift = match options.octave {
        0 => String::new(),
        n => format!("k{} ", i32::from(n) * 12),
    };
    mml.push_str(&format!(
        "$tone = {body}\n{track} t120 {shift}$tone {} {AFTER}\n",
        category.phrase()
    ));
    mml
}

/// 試聴フレーズで鳴らして測った結果。
///
/// [`audition`]・[`report`] などが作る。`#[non_exhaustive]` なのは、返すものを後から足しても
/// 使う側を壊さないため（[`ToneMetrics`] と同じ）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct ToneReport {
    pub category: Category,
    pub metrics: ToneMetrics,
    /// 目安から外れた項目（なければ空）。
    pub deviations: Vec<Deviation>,
    /// 目安の音量の真ん中との差（dB。正なら大きくする）。音源に `%gain` がないときは `None`
    /// （音量は曲の `v` で決める音源なので、音色では直さない）。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub gain_db: Option<f32>,
    /// 音色の `%gain` に掛ける倍率（`gain_db` を倍率にしたもの）。音源に `%gain` がないときは `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub gain_factor: Option<f32>,
    /// 目安の音量にそろえる `%gain` の値（測った音色の `%gain`（書いていなければ既定値）に倍率を掛け、
    /// 音源の範囲に収めた整数）。そのまま書き込めばよいので、使う側が既定値や上限を調べなくて済む。
    /// 範囲の端で止まったときは、書き込んでも目安に届かない。音源に `%gain` がないときは `None`。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub gain: Option<u32>,
    /// 層（`@layer2 名前`・`@layer3 名前`）のある音色で、層ごとの目安にそろえる `%gain` の値。
    ///
    /// トラックの `%gain`（[`ToneReport::gain`]）は層 1 にだけ効き、層は自分の `%gain` で音量が
    /// 決まる。音色全体の音量を目安にそろえるには、層の `%gain` にも同じ倍率（`gain_factor`）を掛ける
    /// 必要があるので、その値を層ごとに返す（`gain` と同じく、層に書いた `%gain`（書いていなければ
    /// 既定値）に倍率を掛けて範囲に収めた整数）。層がない・音源に `%gain` がないときは空で、JSON には
    /// 出さない。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub layer_gains: Vec<LayerGain>,
    /// 同じ種類の既存の音色のうち近いもの（距離の近い順。[`similar`]）。[`report`] は空で返し、
    /// 比べる相手を持つ使う側（`synth::tones::compare` など）が埋める。
    pub similar: Vec<Similar>,
    /// 測るために鳴らした曲（MML）。
    pub mml: String,
    /// 書き出した波形（`serde` の JSON には入れない）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub samples: Vec<[f32; 2]>,
    /// 音を離したフレーム。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub release: usize,
    /// 書き出した波形のサンプルレート（Hz）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub sample_rate: u32,
}

/// 層の目安にそろえる `%gain` の値（[`ToneReport::layer_gains`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct LayerGain {
    /// 層の番号（`@layer2` なら 2、`@layer3` なら 3）。
    pub layer: u8,
    /// その層の定義に書き込む `%gain` の値。
    pub gain: u32,
}

/// 試聴で測るときの設定（[`audition_with`]・[`report_with`]）。既定（`Default`）は [`audition`]・
/// [`report`] と同じ測り方。
///
/// 重い測り方を選んだときだけ行うための口。設定を足すときは項目を足す（`#[non_exhaustive]` なので、
/// 使う側は `AuditionOptions { alias: true, ..Default::default() }` の形で書けず、
/// `AuditionOptions::default().with_alias(true)` で作る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct AuditionOptions {
    /// 折り返し雑音（[`ToneMetrics::alias_db`]・[`ToneMetrics::rate_diff`]）も測る。同じ曲を 4 倍の
    /// レートでも鳴らすので、鳴らす量がおよそ 5 倍になる。
    pub alias: bool,
    /// 試聴フレーズを鳴らすトラック（`'A'`〜。既定は `'A'`）。チップの音源のノイズのように、決まった
    /// トラックでしか出ない音を測るとき変える（`sn76489`・`2a03`・`dmg` のノイズは `'D'`）。
    pub track: char,
    /// 試聴フレーズの高さをずらすオクターブ（既定は 0）。低い音の出ない音源（`sn76489` は o2a より
    /// 下が出ない）のベースを測るとき上げる。倍音（`harm`）の基音も同じだけずらす。
    pub octave: i8,
}

impl Default for AuditionOptions {
    fn default() -> Self {
        Self {
            alias: false,
            track: 'A',
            octave: 0,
        }
    }
}

impl AuditionOptions {
    /// 選べるオクターブのずらし（[`octave`](Self::octave)）。試聴フレーズ（o1〜o6）が音域の外へ出ないところまで。
    pub const OCTAVES: std::ops::RangeInclusive<i8> = -4..=4;

    /// 使う側が書いたトラックの名前（`D`・`d`）を、試聴で鳴らすトラック（[`track`](Self::track)）にする。
    /// 1 文字の英字だけを受け付け、大文字にそろえる。それ以外は `None`。
    pub fn track_from_name(name: &str) -> Option<char> {
        let mut chars = name.trim().chars();
        let c = chars.next()?;
        (chars.next().is_none() && c.is_ascii_alphabetic()).then(|| c.to_ascii_uppercase())
    }

    /// 試聴フレーズを鳴らすトラック（[`AuditionOptions::track`]）。
    pub const fn with_track(mut self, track: char) -> Self {
        self.track = track;
        self
    }

    /// 試聴フレーズの高さをずらすオクターブ（[`AuditionOptions::octave`]）。
    pub const fn with_octave(mut self, octave: i8) -> Self {
        self.octave = octave;
        self
    }

    /// 試聴フレーズの基音（Hz。[`Category::fundamental_hz`] を [`octave`](Self::octave) だけずらす）。
    pub fn fundamental_hz(&self, category: Category) -> Option<f64> {
        category
            .fundamental_hz()
            .map(|hz| hz * 2f64.powi(i32::from(self.octave)))
    }

    /// 折り返し雑音も測るか（[`AuditionOptions::alias`]）。
    pub const fn with_alias(mut self, alias: bool) -> Self {
        self.alias = alias;
        self
    }
}

/// 音色の中身を、`synth` の音源で試聴フレーズに乗せて鳴らし、測って目安と比べる。
/// 曲に誤りがあれば診断を返す。音源は [`crate::synth::ALL`]（機能で入っているもの）から選ぶ。
pub fn audition(
    category: Category,
    synth: &str,
    timbre: &str,
    sample_rate: u32,
) -> Result<ToneReport, Vec<Diagnostic>> {
    audition_with(
        category,
        synth,
        timbre,
        sample_rate,
        AuditionOptions::default(),
    )
}

/// [`audition`] に設定（[`AuditionOptions`]）を足したもの。
pub fn audition_with(
    category: Category,
    synth: &str,
    timbre: &str,
    sample_rate: u32,
    options: AuditionOptions,
) -> Result<ToneReport, Vec<Diagnostic>> {
    let mml = audition_mml_with(category, synth, timbre, &options);
    let (song, diags) = crate::synth::compile(&mml);
    match song {
        Some(song) => Ok(report_with(category, &song, mml, sample_rate, options)),
        None => Err(diags),
    }
}

/// 音量を決めるパラメータの名前。これを持つ音源（`va`）だけ、音量の目安と比べて直し方を返す。
pub const GAIN_PARAM: &str = "gain";

/// `%gain` を持たない音源で目安と比べない項目：音量・最大値（曲の `v` で決める）と帯域の割合
/// （矩形波や LFSR のノイズの帯域の分かれ方は `va` 向けの目安と違い、音色のパラメータでは動かせない）。
pub const NOT_FOR_FIXED_LEVEL: [Metric; 5] = [
    Metric::LoudDb,
    Metric::Lufs,
    Metric::PeakDb,
    Metric::Low,
    Metric::High,
];

/// [`audition_mml`] の曲を解析した後の部分：鳴らして測り、目安と比べる（使う側が自分の設定で
/// 解析したとき用。MCP サーバーは診断の出し方をそろえるため、解析を自分で行う）。
///
/// 曲の音源が `%gain`（[`GAIN_PARAM`]）を持てば、音量の直し方（`gain_db`・`gain_factor`・`gain`）を
/// 返す。持たなければ直し方は `None` にし、[`NOT_FOR_FIXED_LEVEL`] の項目は外れに入れない。
pub fn report(category: Category, song: &crate::Song, mml: String, sample_rate: u32) -> ToneReport {
    report_with(category, song, mml, sample_rate, AuditionOptions::default())
}

/// [`report`] に設定（[`AuditionOptions`]）を足したもの。
pub fn report_with(
    category: Category,
    song: &crate::Song,
    mml: String,
    sample_rate: u32,
    options: AuditionOptions,
) -> ToneReport {
    let secs = crate::report::info::describe(song).duration_secs - AFTER_SECS;
    let release = (secs.max(0.0) * f64::from(sample_rate)).round() as usize;
    let samples = crate::synth::render(song, sample_rate, 0);
    let edges = note_edges(song, sample_rate);
    let mut metrics = measure_at(
        &samples,
        sample_rate,
        release,
        options.fundamental_hz(category),
        &edges,
    );
    if let Some(held) = first_note_held(song) {
        // 立ち上がりは、最初の音を最後まで伸ばした曲で測る（旋律では、短い音で途中までしか
        // 上がらないことや、ポリフォニックで前の音の余韻が次の音に重なって包絡が下がらないことで、
        // 音色の立ち上がりと違う値になるため）
        let samples = crate::synth::render(&held, sample_rate, 0);
        metrics.attack_ms = measure(
            &samples,
            sample_rate,
            release,
            options.fundamental_hz(category),
        )
        .attack_ms;
    }
    if options.alias {
        let (alias_db, rate_diff) = alias(song, &samples, sample_rate);
        metrics.alias_db = Some(alias_db);
        metrics.rate_diff = rate_diff;
    }
    let mut deviations = category.check(&metrics);
    let gain_param = crate::synth::find(crate::synth::ALL, &song.primary_synth().name)
        .and_then(|spec| Some((spec.param_index(GAIN_PARAM)?, spec)));
    let mut layer_gains = Vec::new();
    let (gain_db, gain_factor, gain) = match gain_param {
        Some((idx, spec)) => {
            let db = round(f64::from(category.target_lufs() - metrics.lufs), 10.0);
            let factor = 10f64.powf(db / 20.0);
            let info = &spec.params[idx];
            let scaled = |track: usize| {
                let current = first_param(song, track, idx).unwrap_or(info.default);
                ((f64::from(current) * factor).round() as u32).clamp(info.min, info.max)
            };
            // 層はトラック A の後ろに `A:2`・`A:3` の名前で置かれる（`Song::layer_parent`）
            for track in 1..song.tracks.len() {
                if song.layer_parent(track) == Some(0) {
                    let layer = song.tracks[track]
                        .rsplit_once(':')
                        .and_then(|(_, n)| n.parse().ok())
                        .unwrap_or(0);
                    layer_gains.push(LayerGain {
                        layer,
                        gain: scaled(track),
                    });
                }
            }
            (
                Some(db as f32),
                Some(round(factor, 100.0) as f32),
                Some(scaled(0)),
            )
        }
        None => {
            deviations.retain(|d| !NOT_FOR_FIXED_LEVEL.contains(&d.metric));
            (None, None, None)
        }
    };
    ToneReport {
        category,
        metrics,
        deviations,
        gain_db,
        gain_factor,
        gain,
        layer_gains,
        similar: Vec::new(),
        mml,
        samples,
        release,
        sample_rate,
    }
}

/// 試聴フレーズの各音の頭（`NoteOn`・和音）と終わり（`NoteOff`）のフレーム。試聴フレーズは
/// t120 の一定のテンポ（[`audition_mml`]）なので、tick をそのまま秒に直す。
/// 最初の音（単音か和音）だけを、最後の音を離すところまで伸ばした曲（立ち上がりを測るため）。
/// 2 つ目から先の音と、最後のもの以外の `NoteOff` を除く（音色を決めるイベントは残す）。
/// 音が 1 つもなければ `None`。
fn first_note_held(song: &crate::Song) -> Option<crate::Song> {
    use crate::EventKind;
    let is_note = |k: &EventKind| matches!(k, EventKind::NoteOn { .. } | EventKind::Chord { .. });
    let first = song.events.iter().position(|e| is_note(&e.kind))?;
    let last_off = song
        .events
        .iter()
        .rposition(|e| matches!(e.kind, EventKind::NoteOff));
    let mut held = song.clone();
    held.events = song
        .events
        .iter()
        .enumerate()
        .filter(|(i, e)| match e.kind {
            EventKind::NoteOn { .. } | EventKind::Chord { .. } => *i == first,
            EventKind::NoteOff => Some(*i) == last_off,
            _ => true,
        })
        .map(|(_, e)| *e)
        .collect();
    Some(held)
}

fn note_edges(song: &crate::Song, sample_rate: u32) -> Vec<usize> {
    use crate::EventKind;
    let frames_per_tick = f64::from(sample_rate) * 0.5 / f64::from(crate::PPQ);
    let mut edges: Vec<usize> = song
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.kind,
                EventKind::NoteOn { .. } | EventKind::Chord { .. } | EventKind::NoteOff
            )
        })
        .map(|e| (e.tick as f64 * frames_per_tick).round() as usize)
        .collect();
    edges.dedup();
    edges
}

/// 4 倍のレートと比べた折り返し雑音（`alias_db`）とレートによる違い（`rate_diff`）。
///
/// 4 倍のレートでは折り返しがほぼ可聴域の外に出るので、20kHz までの帯域の割合が指定のレートで
/// 増えた分を折り返しとみなす。帯域の力はどちらも 20kHz までの合計で割ってから比べる（レートで
/// 音量がわずかに違っても差に入れない）。音源がレートによらない作り（時間はミリ秒、周波数は Hz）で
/// あることが前提で、その前提が崩れた所は 2kHz 未満の分布の差（`rate_diff`）に出る。
fn alias(song: &crate::Song, samples: &[[f32; 2]], sample_rate: u32) -> (f32, Option<f32>) {
    const ALIAS_LIMIT_HZ: f64 = 20_000.0;
    const RATE_DIFF_HZ: f64 = 2_000.0;
    let high_rate = sample_rate.saturating_mul(4);
    let high = crate::synth::render(song, high_rate, 0);
    let (base, _) = band_powers(samples, f64::from(sample_rate), 0..0, 1);
    let (over, _) = band_powers(&high, f64::from(high_rate), 0..0, 1);
    // 指定のレートで測れる帯域（ナイキストの 0.45 倍まで）で 20kHz 以下だけを比べる
    let usable =
        |i: usize| band_hz(i) <= ALIAS_LIMIT_HZ && band_hz(i) < f64::from(sample_rate) * 0.45;
    let pick = |v: &[f64; BANDS], lim: &dyn Fn(usize) -> bool| -> Vec<f64> {
        (0..BANDS)
            .map(|i| if lim(i) { v[i] } else { 0.0 })
            .collect()
    };
    let (b, o) = (pick(&base, &usable), pick(&over, &usable));
    let (tb, to) = (b.iter().sum::<f64>(), o.iter().sum::<f64>());
    let alias_db = if tb > 0.0 && to > 0.0 {
        let extra: f64 = b
            .iter()
            .zip(&o)
            .map(|(p, q)| (p / tb - q / to).max(0.0))
            .sum();
        (10.0 * extra.max(1e-12).log10()).max(-80.0)
    } else {
        -80.0
    };
    let low = |i: usize| band_hz(i) < RATE_DIFF_HZ;
    let rate_diff =
        hellinger(&pick(&base, &low), &pick(&over, &low)).map(|d| round(d, 100.0) as f32);
    (round(alias_db, 10.0) as f32, rate_diff)
}

/// トラック `track` の最初の音より前（同じ位置を含む）に書いた、パラメータ `idx` の最後の値。
fn first_param(song: &crate::Song, track: usize, idx: usize) -> Option<u32> {
    use crate::EventKind;
    let first_note = song
        .events
        .iter()
        .filter(|e| usize::from(e.track) == track)
        .find(|e| matches!(e.kind, EventKind::NoteOn { .. } | EventKind::Chord { .. }))
        .map_or(u64::MAX, |e| e.tick);
    song.events
        .iter()
        .filter(|e| usize::from(e.track) == track && e.tick <= first_note)
        .filter_map(|e| match e.kind {
            EventKind::Param { id, value } if usize::from(id) == idx => Some(value),
            _ => None,
        })
        .next_back()
}
