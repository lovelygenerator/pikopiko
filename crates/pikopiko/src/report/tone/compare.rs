//! 参照音と比べる（[`compare`]・[`Comparison`]）。
//!
//! 作者が求める音は、言葉より実在の音（参考の曲や紹介の音）で示されることが多い。聴けない利用者
//! （生成AI）が、自分の音色と参照音のどこがどれだけ違うか（どの帯域が何 dB 足りないか、動きが何倍
//! 足りないか）を数で確かめて直せるようにするための部品。参照音の読み込み（WAV）は使う側
//! （`pikopiko-cli`）が行い、ここは測った数値どうしを比べるだけ。
//!
//! - 似すぎの判定（[`distance`]）とは別の距離にする：時間の動き・クリックの項を足すと、既存の音色集
//!   どうしの距離と [`TOO_CLOSE`] が変わってしまうため。
//! - 文の助言は返さない（数値だけ）。どのパラメータで直すかは、使う側が音源の説明（つまみ）から
//!   決める。音源ごとの対応表をここに持つと、音源を足すたびに直す場所が増えるため。

#[cfg(feature = "serde")]
use super::short;
use super::*;

/// 音色と参照音の比較の結果（[`compare`]）。差はどれも「こちら − 参照」。
///
/// `#[non_exhaustive]` なのは、返すものを後から足しても使う側を壊さないため（[`MetricDiff`] も同じ）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Comparison {
    /// 距離（0 以上、0.001 で丸める）。[`distance`] の項に、時間の動き（`motion`・`flux`・`amp_mod`）と
    /// クリック（`click_db`）の項を足したもの（どちらかで測れていない項は数えない）。音量は数えない。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub distance: f32,
    /// 音量の差（dB、`loud_db` の差）。正ならこちらが大きい。直すのは `%gain` なので距離には入れない。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub gain_db: f32,
    /// 帯域ごとの割合の差（dB、[`BANDS`] 本、0.1 で丸める）。それぞれ全体の力で割ってから比べるので、
    /// 音量の差は入らない。負ならこちらの方がその帯域が足りない。どちらも力がなければ 0。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::seq"))]
    pub bands_db: Vec<f32>,
    /// 項目ごとの差。違いの大きい（[`MetricDiff::score`] の大きい）順。直す順番の手がかり。
    pub diffs: Vec<MetricDiff>,
}

/// 1 つの項目の差（[`Comparison::diffs`]）。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct MetricDiff {
    /// 項目の名前（[`ToneMetrics`] の項目名。`bands` は帯域の形全体）。
    pub metric: &'static str,
    /// こちらの値（`bands` はヘリンジャー距離の項なので 0）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub ours: f32,
    /// 参照の値。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub reference: f32,
    /// 差（こちら − 参照。`bands` は帯域の形の違い（0〜1）。単位は項目と同じ）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub diff: f32,
    /// 違いの大きさ（「はっきり違う」でおよそ 1。0.01 で丸める）。距離の項と同じ物差し。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub score: f32,
}

/// 時間の動き・クリックの項の物差し（この差でおよそ「はっきり違う」）。
const MOTION_SPAN: f64 = 0.5; // オクターブ
const FLUX_SPAN: f64 = 0.2;
const AMP_MOD_SPAN: f64 = 0.5;
const CLICK_SPAN: f64 = 12.0; // dB
/// 帯域の割合の差を dB にするときの下限（割合）。0 の帯域で無限大にしない（-60dB）。
const BAND_FLOOR: f64 = 1e-6;

/// 音色 `ours` を参照音 `reference` と比べる。どちらも [`measure`]・[`measure_at`] などで測った数値。
///
/// 参照音の切り出しの長さや鳴らし方が試聴フレーズと違っても比べられるよう、音量・帯域は割合で比べる。
/// 基音を知らない参照音（`harm` が `None`）は倍音を比べない。
pub fn compare(ours: &ToneMetrics, reference: &ToneMetrics) -> Comparison {
    let mut terms = distance_terms(ours, reference);
    let opt_term = |a: Option<f32>, b: Option<f32>, span: f64| {
        a.zip(b)
            .map(|(x, y)| (f64::from(x) - f64::from(y)).abs() / span)
    };
    for (name, a, b, span) in [
        ("motion", ours.motion, reference.motion, MOTION_SPAN),
        ("flux", ours.flux, reference.flux, FLUX_SPAN),
        ("amp_mod", ours.amp_mod, reference.amp_mod, AMP_MOD_SPAN),
        ("click_db", ours.click_db, reference.click_db, CLICK_SPAN),
    ] {
        if let Some(t) = opt_term(a, b, span) {
            terms.push((name, t));
        }
    }
    let distance = terms.iter().map(|(_, t)| t * t).sum::<f64>().sqrt();
    let value = |m: &ToneMetrics, name: &str| -> Option<f32> {
        Some(match name {
            "attack_ms" => m.attack_ms as f32,
            "tail_s" => m.tail_s,
            "sustain" => m.sustain,
            "width" => m.width,
            "harm" => m.harm?,
            "motion" => m.motion?,
            "flux" => m.flux?,
            "amp_mod" => m.amp_mod?,
            "click_db" => m.click_db?,
            _ => 0.0,
        })
    };
    let mut diffs: Vec<MetricDiff> = terms
        .iter()
        .map(|&(name, score)| {
            let (a, b) = if name == "bands" {
                (0.0, 0.0)
            } else {
                (
                    value(ours, name).unwrap_or(0.0),
                    value(reference, name).unwrap_or(0.0),
                )
            };
            let diff = if name == "bands" {
                round(score / 2.0, 100.0) as f32
            } else {
                a - b
            };
            MetricDiff {
                metric: name,
                ours: a,
                reference: b,
                diff,
                score: round(score, 100.0) as f32,
            }
        })
        .collect();
    // 違いの大きい順（同じなら距離の項の順）
    diffs.sort_by(|x, y| y.score.total_cmp(&x.score));
    let share = |v: &[f32]| -> Vec<f64> {
        let t = v.iter().map(|&x| f64::from(x.max(0.0))).sum::<f64>();
        v.iter()
            .map(|&x| {
                if t > 0.0 {
                    f64::from(x.max(0.0)) / t
                } else {
                    0.0
                }
            })
            .collect()
    };
    let (sa, sb) = (share(&ours.bands), share(&reference.bands));
    let bands_db = sa
        .iter()
        .zip(&sb)
        .map(|(&p, &q)| {
            if p <= 0.0 && q <= 0.0 {
                0.0
            } else {
                let db = 10.0 * (p.max(BAND_FLOOR) / q.max(BAND_FLOOR)).log10();
                round(db, 10.0) as f32
            }
        })
        .collect();
    Comparison {
        distance: round(distance, 1000.0) as f32,
        gain_db: round(f64::from(ours.loud_db - reference.loud_db), 10.0) as f32,
        bands_db,
        diffs,
    }
}

/// 試聴の結果（[`ToneReport`]）を参照音と比べる。
///
/// クリック（[`ToneMetrics::click_db`]）は見る境目の数で値が変わる。試聴は各音の頭と終わりを見るが、
/// 参照音は音の位置が分からず、鳴り始めと離した位置の 2 か所だけを見る。同じ物差しにするため、
/// 試聴の波形を参照音と同じ見方（[`measure`]）で測り直してから比べる。折り返し（`alias_db`・
/// `rate_diff`）は波形だけでは測れないので、試聴の値をそのまま使う。
pub fn compare_audition(report: &ToneReport, reference: &ToneMetrics) -> Comparison {
    let mut ours = measure(
        &report.samples,
        report.sample_rate,
        report.release,
        report.category.fundamental_hz(),
    );
    ours.alias_db = report.metrics.alias_db;
    ours.rate_diff = report.metrics.rate_diff;
    compare(&ours, reference)
}
