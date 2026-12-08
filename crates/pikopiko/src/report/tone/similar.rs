//! 似すぎの判定：測った数値どうしの距離（[`distance`]）と、近い順の候補（[`similar`]）。音量は数えない。

#[cfg(feature = "serde")]
use super::short;
use super::*;

/// これより近い（[`distance`] が小さい）音色を「似すぎ」とみなす距離。
///
/// 既存の `va` のプリセットと音色集の音色を、同じ種類どうしで比べた距離から決めた：別の音色として
/// 作られたものどうしはほとんどが 0.15 以上（多くは 0.2〜0.4）。リードのフィルターを少し閉じる
/// （`%cutoff` 95 → 90）だけで 0.09、`%res`・`%rev`・`%osc2_mix` を少し動かしただけなら 0.04 前後。
pub const TOO_CLOSE: f32 = 0.1;

/// 比べる相手の音色のうち、近いと分かった 1 つ。
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Similar {
    /// 相手の名前（プリセットや音色集の `$` の後ろの名前）。
    pub name: String,
    /// 距離（[`distance`]、0.001 で丸める）。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub distance: f32,
    /// [`TOO_CLOSE`] より近いか。
    pub too_close: bool,
}

/// 2 つの音色の測った数値の距離（0 以上。0 で同じ、だいたい 1 を超えればまったく別の音）。
///
/// 生成AI がパラメータを少し変えただけの候補を並べるのを防ぐため、「聴いて違いが分かるか」を
/// 1 つの数にする。音量（`loud_db`・`peak_db`）は `%gain` でそろえられるので数えない。
///
/// - 帯域の形：[`ToneMetrics::bands`] を分布とみなしたヘリンジャー距離（0〜1）の 2 倍。
/// - 時間の形：`attack_ms`・`tail_s` は比の対数（16 倍違えば 1）、`sustain` は差。
/// - 倍音と広がり：`harm` は比の対数（4 倍違えば 1。どちらかがなければ数えない）、`width` は差（1 で止める）。
///
/// これらを 2 乗して足した平方根。どの項も「はっきり違う」でおよそ 1 になるようにそろえてある。
pub fn distance(a: &ToneMetrics, b: &ToneMetrics) -> f32 {
    let d = distance_terms(a, b)
        .iter()
        .map(|(_, t)| t * t)
        .sum::<f64>()
        .sqrt();
    round(d, 1000.0) as f32
}

/// [`distance`] の項（名前と、「はっきり違う」でおよそ 1 になる大きさ）。参照音との比較
/// （[`compare`]）も同じ項を使うので分けてある。並びと計算は [`distance`] の値を変えないよう保つ。
pub(super) fn distance_terms(a: &ToneMetrics, b: &ToneMetrics) -> Vec<(&'static str, f64)> {
    // 帯域は丸めてあり合計がちょうど 1 にならないので、比べる前に合計で割る（同じ音で 0 にするため）
    let total = |v: &[f32]| {
        v.iter()
            .map(|&x| f64::from(x.max(0.0)))
            .sum::<f64>()
            .max(1e-12)
    };
    let (ta, tb) = (total(&a.bands), total(&b.bands));
    let bc: f64 = a
        .bands
        .iter()
        .zip(&b.bands)
        .map(|(&p, &q)| (f64::from(p.max(0.0)) / ta * f64::from(q.max(0.0)) / tb).sqrt())
        .sum();
    let hellinger = (1.0 - bc.min(1.0)).max(0.0).sqrt();
    let log_ratio = |x: f64, y: f64, span: f64| ((x / y).log2() / span).abs();
    let mut terms = vec![
        ("bands", 2.0 * hellinger),
        (
            "attack_ms",
            log_ratio(
                f64::from(a.attack_ms) + 10.0,
                f64::from(b.attack_ms) + 10.0,
                4.0,
            ),
        ),
        (
            "tail_s",
            log_ratio(f64::from(a.tail_s) + 0.05, f64::from(b.tail_s) + 0.05, 4.0),
        ),
        ("sustain", f64::from((a.sustain - b.sustain).abs())),
        ("width", f64::from((a.width - b.width).abs().min(1.0))),
    ];
    if let (Some(x), Some(y)) = (a.harm, b.harm) {
        terms.push((
            "harm",
            log_ratio(f64::from(x.max(0.01)), f64::from(y.max(0.01)), 2.0),
        ));
    }
    terms
}

/// `m` を、名前つきの相手 `others` と比べ、近い順に並べる（同じ距離なら渡した順）。
pub fn similar<'a>(
    m: &ToneMetrics,
    others: impl IntoIterator<Item = (&'a str, &'a ToneMetrics)>,
) -> Vec<Similar> {
    let mut v: Vec<Similar> = others
        .into_iter()
        .map(|(name, o)| {
            let distance = distance(m, o);
            Similar {
                name: name.to_string(),
                distance,
                too_close: distance < TOO_CLOSE,
            }
        })
        .collect();
    v.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    v
}
