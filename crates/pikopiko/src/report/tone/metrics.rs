//! 試聴の波形を測る（[`measure`]）と、測った結果（[`ToneMetrics`]）。帯域は 1/3 オクターブの 30 本。

use super::loudness::max_momentary;
#[cfg(feature = "serde")]
use super::short;

/// 包絡（音量の形）を取る区間の長さ（秒）。
const FRAME_SECS: f64 = 0.010;
/// 音量（`loud_db`・`lufs`）を測る窓の長さ（包絡の区間の数。400ms）。
const LOUD_FRAMES: usize = 40;
/// 鳴り始め・鳴り終わりとみなす大きさ（包絡の最大からの比。-40dB）。
const EDGE: f64 = 0.01;
/// 1/3 オクターブの帯域の中心（1kHz × 2^(n/3)、n = -16〜13。約 25Hz〜20kHz の 30 本）。
const BAND_FIRST: i32 = -16;
/// 帯域の数。
pub const BANDS: usize = 30;
/// 1/3 オクターブの帯域通過フィルターの Q。
const BAND_Q: f64 = 4.318;
/// `low` と `high` の境（Hz）。
const LOW_HZ: f64 = 250.0;
const HIGH_HZ: f64 = 5000.0;
/// 立ち上がりの「最初の山」の終わりとみなす下がり方（山からの比。-6dB）。
const FIRST_PEAK_DROP: f64 = 0.5;
/// 広がり（`width`）の上限。
const MAX_WIDTH: f64 = 100.0;
/// 時間の動き（`motion`・`flux`）を測る区間の長さ（秒。50ms）。
const SEGMENT_SECS: f64 = 0.050;
/// 時間の動きを測るのに要る区間の数（持続部が 150ms に満たない音は測らない）。
const MIN_SEGMENTS: usize = 3;
/// クリック（`click_db`）を探す、音の境目の前後の幅（秒。5ms）。
const CLICK_SECS: f64 = 0.005;
/// クリックの比べる相手：持続部の隣り合うサンプルの差のこの分位点（99 パーセンタイル）。
const CLICK_PERCENTILE: f64 = 0.99;

/// 帯域 `i` の中心の周波数（Hz）。
pub fn band_hz(i: usize) -> f64 {
    1000.0 * 2f64.powf((BAND_FIRST + i as i32) as f64 / 3.0)
}

/// 1 つの音色を測った数値。
///
/// [`measure`]・[`measure_at`]・[`super::report`] が作る（使う側は構造体の式で作らない）。
/// `#[non_exhaustive]` なのは、測る項目を後から足しても使う側を壊さないため（項目は読むだけで、
/// 足すたびに版の互換性を崩さずに済む）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct ToneMetrics {
    /// 400ms の窓での最大の大きさ（左右の平均の力、dB）。短い音と長い音を比べられる音量の目安。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub loud_db: f32,
    /// 聞こえる大きさ（LUFS）：耳の感度の重み（K 特性）を掛けて 400ms の窓で測った最大。種類の目安と
    /// `%gain` の直し方はこの値で決める（`loud_db` は波形の力なので、低い音・明るい音で聞こえ方とずれる）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub lufs: f32,
    /// 最大値（dB。0 で振幅 1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub peak_db: f32,
    /// 鳴り始めから、包絡（10ms ごとの大きさ）が最初の山（またはふだんの大きさ）の 90% に届くまで
    /// （ミリ秒）。最初の山は、鳴り始めから山の 6dB 下まで下がるまでの最大（旋律の後の音やリバーブの
    /// 重なりを数えないため）。ふだんの大きさは鳴り始めから離すまでの中央値で、うなりで大きさが揺れる
    /// 音で揺れの山を待たないため、こちらが小さければこちらを使う。
    pub attack_ms: u32,
    /// 音を離す直前の大きさ ÷ 最大（0〜1）。伸ばした音がどれだけ残るか。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub sustain: f32,
    /// 音を離してから、最大の -40dB より小さくなるまで（秒。リバーブ・ディレイを含む）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub tail_s: f32,
    /// 250Hz 未満の力の割合（0〜1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub low: f32,
    /// 5kHz 超の力の割合（0〜1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub high: f32,
    /// スペクトルの重心 ÷ 基音。倍音の多さの目安（1 に近いほど純音）。基音がない（ドラム）ときは `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub harm: Option<f32>,
    /// モノラル（左右の平均）にしたときの音量の減り（dB、0 以下）。スマホのスピーカーで消える音の検出。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub mono_loss_db: f32,
    /// 広がり（サイド ÷ ミッドの大きさ。0 でモノラル、片側だけで 1、逆相で上限の 100）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub width: f32,
    /// 1/3 オクターブの帯域（[`BANDS`] 本、[`band_hz`]）ごとの力の割合（合わせて 1）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::seq"))]
    pub bands: Vec<f32>,
    /// 時間の動き：持続部（立ち上がりの後から音を離すまで）を 50ms ごとに区切った、スペクトルの重心
    /// （オクターブ）の標準偏差。フィルターの開閉・ウェーブテーブルの位置・グラニュラーの揺れの大きさ。
    /// 持続部が 150ms に満たない音（キック・プラックなど）は `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub motion: Option<f32>,
    /// 時間の動きの速さ（0〜1）：隣り合う 50ms の区間の帯域の分布の差（ヘリンジャー距離）の平均。
    /// キラキラ・粒感の目安。持続部が 150ms に満たない音は `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub flux: Option<f32>,
    /// 音量の揺れ（0〜）：持続部の包絡（10ms ごとの大きさ）の標準偏差 ÷ 平均。トレモロ・うなり・ゲート。
    /// 持続部が 150ms に満たない音は `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub amp_mod: Option<f32>,
    /// クリック（dB）：音の境目（鳴り始め・音を離した位置。試聴フレーズでは各音の頭と終わり）の前後
    /// 5ms の、隣り合うサンプルの差の最大を、持続部の同じ量の 99 パーセンタイルと比べた大きさ。
    /// 大きいほど「プチッ」が目立つ。打鍵音を持つ音色（ピアノ・プラック）は正しく大きくなる。
    /// 比べる相手が無音なら `None`。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub click_db: Option<f32>,
    /// 折り返し雑音（dB、-80 以上）：同じ曲を 4 倍のレートでも鳴らし、20kHz までの帯域ごとの割合が
    /// 指定のレートで増えた分の合計。測ると選んだとき（[`super::AuditionOptions::alias`]）だけ。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub alias_db: Option<f32>,
    /// レートによる違い（0〜1）：2kHz 未満の帯域の分布の、指定のレートと 4 倍のレートの差（ヘリンジャー
    /// 距離）。折り返しの出にくい帯域なので、大きければ係数をレートに合わせ忘れたなどの不具合の候補。
    /// `alias_db` と同じときだけ測る。
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub rate_diff: Option<f32>,
}

/// 波形を測る。
///
/// - `release`：音を離したフレーム（ここから後を余韻として `tail_s` を測り、直前の大きさで
///   `sustain` を測る）。波形の長さを超えたら最後のフレームとみなす。
/// - `fundamental_hz`：基音（Hz）。`harm` を出すときに使う。`None` なら `harm` も `None`。
pub fn measure(
    samples: &[[f32; 2]],
    sample_rate: u32,
    release: usize,
    fundamental_hz: Option<f64>,
) -> ToneMetrics {
    measure_at(samples, sample_rate, release, fundamental_hz, &[])
}

/// [`measure`] に、クリック（[`ToneMetrics::click_db`]）を探す音の境目（フレーム）を足したもの。
///
/// 試聴フレーズのように音の頭と終わりが分かるときは、それを `edges` に渡す（[`super::report`] が各音の
/// `NoteOn`・和音・`NoteOff` の位置を渡す）。空なら、鳴り始めと `release` の 2 か所だけを見る。
/// ほかの項目は [`measure`] と同じ値になる。
pub fn measure_at(
    samples: &[[f32; 2]],
    sample_rate: u32,
    release: usize,
    fundamental_hz: Option<f64>,
    edges: &[usize],
) -> ToneMetrics {
    let sr = f64::from(sample_rate.max(1));
    let frame = ((FRAME_SECS * sr) as usize).max(1);
    // 包絡（区間ごとの、左右の平均の力）と全体の力
    let mut env: Vec<f64> = Vec::with_capacity(samples.len() / frame + 1);
    let (mut peak, mut stereo, mut mid, mut side) = (0f64, 0f64, 0f64, 0f64);
    for chunk in samples.chunks(frame) {
        let mut p = 0.0;
        for f in chunk {
            let (l, r) = (f64::from(f[0]), f64::from(f[1]));
            peak = peak.max(l.abs()).max(r.abs());
            p += (l * l + r * r) * 0.5;
            let (m, s) = ((l + r) * 0.5, (l - r) * 0.5);
            mid += m * m;
            side += s * s;
        }
        stereo += p;
        env.push(p / chunk.len() as f64);
    }
    let amp: Vec<f64> = env.iter().map(|p| p.sqrt()).collect();
    let max_amp = amp.iter().copied().fold(0.0, f64::max);
    // 音量：400ms の窓の平均の力の最大（短い曲は全体）
    let win = LOUD_FRAMES.min(env.len()).max(1);
    let mut loud = 0f64;
    let mut sum: f64 = env.iter().take(win).sum();
    loud = loud.max(sum / win as f64);
    for i in win..env.len() {
        sum += env[i] - env[i - win];
        loud = loud.max(sum / win as f64);
    }
    // 立ち上がり：鳴り始め（最大の -40dB を超えた区間）から、最初の山の 90% に届くまで。
    // 最初の山は、鳴り始めから大きさを追い、山から 6dB（0.5 倍）下がったところ（または音を
    // 離したところ）までの最大。曲全体の最大を使うと、旋律の後の音やリバーブの重なりで大きく
    // なった所までを「立ち上がり」と数えてしまうため
    let onset = amp.iter().position(|&a| a > max_amp * EDGE).unwrap_or(0);
    let rel_frame = (release / frame).min(env.len().saturating_sub(1));
    // 和音やずらした発振器のうなりで 10ms ごとの大きさは揺れるので、前後 20ms をならした包絡で追う
    let smooth: Vec<f64> = (0..env.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(2), (i + 3).min(env.len()));
            (env[lo..hi].iter().sum::<f64>() / (hi - lo) as f64).sqrt()
        })
        .collect();
    let mut first_peak = 0f64;
    for &a in smooth.iter().take(rel_frame.max(onset) + 1).skip(onset) {
        if a < first_peak * FIRST_PEAK_DROP {
            break;
        }
        first_peak = first_peak.max(a);
    }
    // 届く先は、最初の山と、鳴り始めから離すまでの大きさの中央値の小さい方。ずらした発振器の
    // うなり（スーパーソウなど）で大きさが揺れる音は、揺れの山を待つと立ち上がりが長く出るため、
    // ふだんの大きさ（中央値）に届いたところを立ち上がりの終わりとみなす
    let mut held: Vec<f64> = smooth
        .iter()
        .take(rel_frame.max(onset) + 1)
        .skip(onset)
        .copied()
        .collect();
    held.sort_by(f64::total_cmp);
    let typical = held.get(held.len() / 2).copied().unwrap_or(first_peak);
    let target = first_peak.min(typical);
    let reach = smooth
        .iter()
        .skip(onset)
        .position(|&a| a >= target * 0.9)
        .map_or(onset, |i| onset + i);
    let attack_ms = ((reach.saturating_sub(onset)) as f64 * FRAME_SECS * 1000.0).round() as u32;
    // 伸び：音を離す直前の区間の大きさ ÷ 最大
    let before = rel_frame.saturating_sub(1);
    let sustain = if max_amp > 0.0 {
        amp.get(before).copied().unwrap_or(0.0) / max_amp
    } else {
        0.0
    };
    // 余韻：音を離してから、最後に最大の -40dB を超えていた区間の終わりまで
    let last = amp.iter().rposition(|&a| a > max_amp * EDGE).unwrap_or(0);
    let tail_s = if last >= rel_frame {
        (last + 1 - rel_frame) as f64 * FRAME_SECS
    } else {
        0.0
    };
    // 持続部：立ち上がり（最初の山の 90%）の後から、音を離すまで（サンプルの位置）
    let hold = (reach * frame).min(samples.len())..release.min(samples.len());
    let seg_len = ((SEGMENT_SECS * sr) as usize).max(1);
    // 帯域（左右の平均の音を 1/3 オクターブの帯域通過フィルターに通す）。持続部は 50ms ごとにも取る
    let (bands, segments) = band_powers(samples, sr, hold.clone(), seg_len);
    let total: f64 = bands.iter().sum();
    let share = |pick: &dyn Fn(f64) -> bool| -> f64 {
        if total <= 0.0 {
            return 0.0;
        }
        bands
            .iter()
            .enumerate()
            .filter(|(i, _)| pick(band_hz(*i)))
            .map(|(_, p)| p)
            .sum::<f64>()
            / total
    };
    let low = share(&|hz| hz < LOW_HZ);
    let high = share(&|hz| hz > HIGH_HZ);
    let harm = fundamental_hz
        .filter(|f| *f > 0.0 && total > 0.0)
        .map(|f0| {
            let centroid: f64 = bands
                .iter()
                .enumerate()
                .map(|(i, p)| band_hz(i) * p)
                .sum::<f64>()
                / total;
            round(centroid / f0, 100.0) as f32
        });
    let mono_loss_db = if stereo > 0.0 {
        db_power(mid / stereo).min(0.0)
    } else {
        0.0
    };
    // 左右が逆相でミッドがないときは上限の 100（割り算で無限大にしない）
    let width = if mid > 0.0 {
        (side / mid).sqrt().min(MAX_WIDTH)
    } else if side > 0.0 {
        MAX_WIDTH
    } else {
        0.0
    };
    let (motion, flux) = spectral_motion(&segments);
    // 音量の揺れ：持続部の包絡（10ms ごと）の標準偏差 ÷ 平均
    let hold_frames = (reach..rel_frame).filter(|&i| i < amp.len());
    let held: Vec<f64> = hold_frames.map(|i| amp[i]).collect();
    let amp_mod = if held.len() * frame >= MIN_SEGMENTS * seg_len {
        let (mean, sd) = mean_sd(&held);
        (mean > 0.0).then(|| round(sd / mean, 100.0) as f32)
    } else {
        None
    };
    let edge_list: Vec<usize> = if edges.is_empty() {
        vec![onset * frame, release]
    } else {
        edges.to_vec()
    };
    let click_db = click(samples, sr, &edge_list, hold, onset * frame..release);
    ToneMetrics {
        loud_db: round(db_power(loud), 10.0) as f32,
        lufs: round(max_momentary(samples, sr, frame, LOUD_FRAMES), 10.0) as f32,
        peak_db: round(db_amp(peak), 10.0) as f32,
        attack_ms,
        sustain: round(sustain.min(1.0), 100.0) as f32,
        tail_s: round(tail_s, 100.0) as f32,
        low: round(low, 100.0) as f32,
        high: round(high, 100.0) as f32,
        harm,
        mono_loss_db: round(mono_loss_db, 10.0) as f32,
        width: round(width, 100.0) as f32,
        bands: bands
            .iter()
            .map(|p| {
                if total > 0.0 {
                    round(p / total, 10_000.0) as f32
                } else {
                    0.0
                }
            })
            .collect(),
        motion,
        flux,
        amp_mod,
        click_db,
        alias_db: None,
        rate_diff: None,
    }
}

/// 平均と標準偏差（母集団）。空なら 0。
fn mean_sd(v: &[f64]) -> (f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0);
    }
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n;
    (mean, var.sqrt())
}

/// 2 つの帯域の力の並びを、それぞれ合計で割った分布どうしのヘリンジャー距離（0〜1）。
/// どちらかの合計が 0 なら `None`。
pub(super) fn hellinger(a: &[f64], b: &[f64]) -> Option<f64> {
    let (ta, tb) = (a.iter().sum::<f64>(), b.iter().sum::<f64>());
    if ta <= 0.0 || tb <= 0.0 {
        return None;
    }
    let bc: f64 = a
        .iter()
        .zip(b)
        .map(|(&p, &q)| (p.max(0.0) / ta * q.max(0.0) / tb).sqrt())
        .sum();
    Some((1.0 - bc.min(1.0)).max(0.0).sqrt())
}

/// 区間ごとの帯域の力から、時間の動き（重心の標準偏差、オクターブ）と速さ（隣り合う区間の
/// ヘリンジャー距離の平均）を求める。区間が [`MIN_SEGMENTS`] に満たなければどちらも `None`。
fn spectral_motion(segments: &[[f64; BANDS]]) -> (Option<f32>, Option<f32>) {
    if segments.len() < MIN_SEGMENTS {
        return (None, None);
    }
    // 重心をオクターブ（1kHz からの log2）で表す。低い音と高い音を同じ物差しで比べるため
    let centroids: Vec<f64> = segments
        .iter()
        .filter_map(|seg| {
            let total: f64 = seg.iter().sum();
            (total > 0.0).then(|| {
                seg.iter()
                    .enumerate()
                    .map(|(i, p)| (band_hz(i) / 1000.0).log2() * p)
                    .sum::<f64>()
                    / total
            })
        })
        .collect();
    let flux: Vec<f64> = segments
        .windows(2)
        .filter_map(|w| hellinger(&w[0], &w[1]))
        .collect();
    if centroids.len() < MIN_SEGMENTS {
        return (None, None);
    }
    let (_, sd) = mean_sd(&centroids);
    let (flux_mean, _) = mean_sd(&flux);
    (
        Some(round(sd, 100.0) as f32),
        Some(round(flux_mean, 100.0) as f32),
    )
}

/// クリックの大きさ（dB）：`edges` の前後 [`CLICK_SECS`] の、隣り合うサンプルの差（左右それぞれ）の
/// 最大を、比べる区間の同じ量の [`CLICK_PERCENTILE`] で割った大きさ。比べる区間は持続部 `hold`
/// （150ms に満たなければ鳴り始めから離すまで `sounding`）から境目の前後を除いたところ。
/// 比べる相手が 0（無音）なら `None`。
fn click(
    samples: &[[f32; 2]],
    sr: f64,
    edges: &[usize],
    hold: std::ops::Range<usize>,
    sounding: std::ops::Range<usize>,
) -> Option<f32> {
    let half = ((CLICK_SECS * sr) as usize).max(1);
    let jump = |i: usize| -> f64 {
        let (a, b) = (samples[i - 1], samples[i]);
        f64::from((b[0] - a[0]).abs().max((b[1] - a[1]).abs()))
    };
    let near_edge = |i: usize| edges.iter().any(|&e| i + half >= e && i <= e + half);
    let min_hold = ((SEGMENT_SECS * sr) as usize).max(1) * MIN_SEGMENTS;
    let range = if hold.end.saturating_sub(hold.start) >= min_hold {
        hold
    } else {
        sounding
    };
    let mut body: Vec<f64> = (range.start.max(1)..range.end.min(samples.len()))
        .filter(|&i| !near_edge(i))
        .map(jump)
        .collect();
    if body.is_empty() {
        return None;
    }
    body.sort_by(f64::total_cmp);
    let idx = ((body.len() - 1) as f64 * CLICK_PERCENTILE).round() as usize;
    let reference = body[idx];
    if reference <= 0.0 {
        return None;
    }
    let peak = edges
        .iter()
        .flat_map(|&e| e.saturating_sub(half).max(1)..(e + half + 1).min(samples.len()))
        .map(jump)
        .fold(0.0, f64::max);
    if peak <= 0.0 {
        return Some(-120.0);
    }
    Some(round(db_amp(peak / reference), 10.0) as f32)
}

/// 左右の平均の音を 1/3 オクターブの帯域通過フィルター（双 2 次、RBJ の 0dB ピーク）に通し、
/// 帯域ごとの力（2 乗の和）を返す。ナイキスト周波数に近すぎる帯域は 0。
///
/// あわせて、`hold`（サンプルの位置）の中を `seg_len` サンプルごとに区切った区間ごとの力も返す
/// （最後の半端な区間は捨てる）。全体の力の足し方は区間を取らないときと同じ（値を変えないため）。
pub(super) fn band_powers(
    samples: &[[f32; 2]],
    sr: f64,
    hold: std::ops::Range<usize>,
    seg_len: usize,
) -> ([f64; BANDS], Vec<[f64; BANDS]>) {
    let mut out = [0f64; BANDS];
    let n_seg = hold.end.saturating_sub(hold.start) / seg_len.max(1);
    let mut segments = vec![[0f64; BANDS]; n_seg];
    let seg_end = hold.start + n_seg * seg_len;
    for (i, power) in out.iter_mut().enumerate() {
        let hz = band_hz(i);
        if hz >= sr * 0.45 {
            continue;
        }
        let w0 = std::f64::consts::TAU * hz / sr;
        let alpha = w0.sin() / (2.0 * BAND_Q);
        let a0 = 1.0 + alpha;
        let (b0, b2) = (alpha / a0, -alpha / a0);
        let (a1, a2) = (-2.0 * w0.cos() / a0, (1.0 - alpha) / a0);
        let (mut x1, mut x2, mut y1, mut y2) = (0f64, 0f64, 0f64, 0f64);
        let mut p = 0.0;
        for (n, f) in samples.iter().enumerate() {
            let x = (f64::from(f[0]) + f64::from(f[1])) * 0.5;
            let y = b0 * x + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            p += y * y;
            if n >= hold.start && n < seg_end {
                segments[(n - hold.start) / seg_len][i] += y * y;
            }
        }
        *power = p;
    }
    (out, segments)
}

pub(super) fn round(v: f64, scale: f64) -> f64 {
    (v * scale).round() / scale
}

/// 力の比を dB に（0 なら -120）。
fn db_power(p: f64) -> f64 {
    if p > 0.0 {
        (10.0 * p.log10()).max(-120.0)
    } else {
        -120.0
    }
}

/// 振幅を dB に（0 なら -120）。
fn db_amp(a: f64) -> f64 {
    if a > 0.0 {
        (20.0 * a.log10()).max(-120.0)
    } else {
        -120.0
    }
}
