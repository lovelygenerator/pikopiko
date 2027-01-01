//! 音色の種類（[`Category`]）と、種類ごとの目安（[`Rule`]・[`Metric`]・[`Deviation`]）。
//!
//! 目安は既存のプリセットを 1 音ずつ測った値から取った叩き台で、聴感とあわせて直していく前提。

#[cfg(feature = "serde")]
use super::short;
use super::*;

/// 音色の種類。試聴フレーズと目安が決まっている。ドラムは目安が大きく違うので小分類に分ける。
///
/// 種類は今後も増える（`#[non_exhaustive]`）。`match` では残りを受ける腕（`_ =>`）を書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[non_exhaustive]
pub enum Category {
    Lead,
    Pluck,
    Pad,
    Chord,
    Bell,
    Keys,
    Vocal,
    /// 弦楽器（ヴァイオリン・チェロ・合奏など）。弓で弾くので立ち上がりの上限を置かない。
    Strings,
    /// ギター（歪ませた音など）。o3〜o4 のリフで測る。
    Guitar,
    Bass,
    Kick,
    /// スネアとクラップ。
    Snare,
    /// ハイハットとライド。
    Hat,
    Crash,
    Tom,
    /// 展開の効果音（ライザーなど）。
    Fx,
    /// 音程のある打楽器（ティンパニなど）。ドラムキットとは別に、o2 の音程で測る。
    Perc,
    /// 金管（トランペット・ホルン・トロンボーン・セクション）。o4 の旋律で測る。
    Brass,
    /// 笛・リード（ティンホイッスル・パイプ・アコーディオンなど）。o5 の旋律で測る。笛はほぼ純音なので
    /// 倍音の多さの下限は置かない。
    Wind,
}

/// 測る数値の名前（目安の規則と、外れた項目で使う）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum Metric {
    LoudDb,
    /// 聞こえる大きさ（音量の目安はこれで見る）。
    Lufs,
    PeakDb,
    AttackMs,
    Sustain,
    TailS,
    Low,
    High,
    Harm,
    MonoLossDb,
    Width,
}

impl Metric {
    /// JSON・表示での名前（[`ToneMetrics`] の項目名と同じ）。
    pub const fn name(self) -> &'static str {
        match self {
            Metric::LoudDb => "loud_db",
            Metric::Lufs => "lufs",
            Metric::PeakDb => "peak_db",
            Metric::AttackMs => "attack_ms",
            Metric::Sustain => "sustain",
            Metric::TailS => "tail_s",
            Metric::Low => "low",
            Metric::High => "high",
            Metric::Harm => "harm",
            Metric::MonoLossDb => "mono_loss_db",
            Metric::Width => "width",
        }
    }

    /// `m` の中のこの数値（`harm` がないときは `None`）。
    pub fn value(self, m: &ToneMetrics) -> Option<f32> {
        Some(match self {
            Metric::LoudDb => m.loud_db,
            Metric::Lufs => m.lufs,
            Metric::PeakDb => m.peak_db,
            Metric::AttackMs => m.attack_ms as f32,
            Metric::Sustain => m.sustain,
            Metric::TailS => m.tail_s,
            Metric::Low => m.low,
            Metric::High => m.high,
            Metric::Harm => return m.harm,
            Metric::MonoLossDb => m.mono_loss_db,
            Metric::Width => m.width,
        })
    }
}

/// 目安の 1 つ（`min` 以上・`max` 以下）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Rule {
    pub metric: Metric,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub min: Option<f32>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub max: Option<f32>,
}

const fn rule(metric: Metric, min: Option<f32>, max: Option<f32>) -> Rule {
    Rule { metric, min, max }
}

/// 目安から外れた項目。
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Deviation {
    pub metric: Metric,
    /// 測った値。
    #[cfg_attr(feature = "serde", serde(serialize_with = "short::one"))]
    pub value: f32,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub min: Option<f32>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", serialize_with = "short::opt")
    )]
    pub max: Option<f32>,
}

/// 全部の種類（一覧の順）。
pub const ALL: [Category; 19] = [
    Category::Lead,
    Category::Pluck,
    Category::Pad,
    Category::Chord,
    Category::Bell,
    Category::Keys,
    Category::Vocal,
    Category::Strings,
    Category::Guitar,
    Category::Bass,
    Category::Kick,
    Category::Snare,
    Category::Hat,
    Category::Crash,
    Category::Tom,
    Category::Fx,
    Category::Perc,
    Category::Brass,
    Category::Wind,
];

/// どの種類にもかかる目安：最大値は -1dB 以下（重ねたときの余裕）。
const PEAK: Rule = rule(Metric::PeakDb, None, Some(-1.0));

/// 旋律を弾く種類（リード・声・弦・ギター・金管・笛・ベル・鍵盤）の聞こえる大きさ（LUFS）。
/// 旋律を別の種類の音色に差し替えても、`v` を書き直さずに済むように 1 つの値にする。
const MELODY_LUFS: f32 = -12.0;
/// 旋律の後ろで鳴らす種類（プラック・パッド・和音）の聞こえる大きさ（LUFS）。旋律より 3dB 小さくして、
/// 同じ `v` で重ねたときに旋律が前に出るようにする。
const BACKING_LUFS: f32 = -15.0;

impl Category {
    /// 名前（`lead` など。JSON・CLI・MCP で使う）。
    pub const fn name(self) -> &'static str {
        match self {
            Category::Lead => "lead",
            Category::Pluck => "pluck",
            Category::Pad => "pad",
            Category::Chord => "chord",
            Category::Bell => "bell",
            Category::Keys => "keys",
            Category::Vocal => "vocal",
            Category::Strings => "strings",
            Category::Guitar => "guitar",
            Category::Bass => "bass",
            Category::Kick => "kick",
            Category::Snare => "snare",
            Category::Hat => "hat",
            Category::Crash => "crash",
            Category::Tom => "tom",
            Category::Fx => "fx",
            Category::Perc => "perc",
            Category::Brass => "brass",
            Category::Wind => "wind",
        }
    }

    /// 名前から探す。
    pub fn from_name(name: &str) -> Option<Self> {
        ALL.into_iter().find(|c| c.name() == name)
    }

    /// 試聴フレーズ（音色を呼んだ後に続ける MML。t120 で、最後の音を離すところで終わる）。
    /// ドラムは音の高さを使わないので、どの音でもよい（`a`）。
    pub const fn phrase(self) -> &'static str {
        match self {
            // o5 の旋律。最後の音を伸ばして、伸び（sustain）と余韻を測る
            Category::Lead | Category::Vocal => "o5 l8 c d e g a4 g4 e2",
            // o5 の 16 分のアルペジオ。最後は 4 分で、減衰の形を測る
            Category::Pluck => "o5 l16 c e g > c < e g > c e < c4",
            // 全音符の和音
            Category::Pad => "o4 'c e g'1",
            // 和音のリズム
            Category::Chord => "o4 l8 'c e g' r 'c e g' 'c e g' r 'c e g' r 'c e g'",
            // o4 の旋律（チェロやヴィオラも鳴らせる高さ）。最後の音を伸ばして、伸びと余韻を測る
            Category::Strings => "o4 l8 c d e g a4 g4 e2",
            // o3 のリフ。最後の音を伸ばす
            Category::Guitar => "o3 l8 e e g e a4 g4 e2",
            // o5 の単音の旋律
            Category::Bell => "o5 l8 c e g > c < g e c4",
            // 和音と単音
            Category::Keys => "o4 l4 'c e g' 'f a > c' l8 > c e c4",
            // o2 のリフ
            Category::Bass => "o2 l8 c c g c d f g c4",
            // 拍ごとに 1 打
            Category::Kick => "o1 l4 a a a a",
            // 2・4 拍
            Category::Snare => "o1 l4 r a r a",
            // 8 分と 16 分
            Category::Hat => "o1 l8 a a a a l16 a a a a a a a a",
            // 1 打。ドラムは離しても鳴り続けるので、すぐ離して響きの長さを余韻として測る
            // （長く伸ばすと、離す前に響きが消えて余韻が 0 に近く出る）
            Category::Crash => "o1 a16",
            // フィル
            Category::Tom => "o1 l16 a a a a l8 a a a4",
            // 4 小節
            Category::Fx => "o4 l1 c c c c",
            // 主な音と 5 度下。最後は 1 打をすぐ離し、余韻を測る（ドラムと同じく離しても鳴り続ける）
            Category::Perc => "o2 l4 d d < a > d16",
            // o4 の金管らしい跳躍の旋律。最後の音を伸ばして、伸びと余韻を測る
            Category::Brass => "o4 l8 c e g > c4 < g4 e2",
            // o5 の旋律（リードと同じ）。最後の音を伸ばして、伸びと余韻を測る
            Category::Wind => "o5 l8 c d e g a4 g4 e2",
        }
    }

    /// 試聴フレーズの最後の音（`harm` の基音、Hz）。ドラムは `None`。
    pub const fn fundamental_hz(self) -> Option<f64> {
        match self {
            Category::Lead | Category::Vocal | Category::Wind => Some(659.255), // e5
            Category::Strings | Category::Brass => Some(329.628),               // e4
            Category::Guitar => Some(164.814),                                  // e3
            Category::Pluck | Category::Bell | Category::Keys => Some(523.251), // c5
            Category::Pad | Category::Chord | Category::Fx => Some(261.626),    // c4
            Category::Bass => Some(65.406),                                     // c2
            Category::Kick
            | Category::Snare
            | Category::Hat
            | Category::Crash
            | Category::Tom
            | Category::Perc => None,
        }
    }

    /// 目安（叩き台）。どれにも最大値 -1dB 以下が付く。
    pub fn rules(self) -> Vec<Rule> {
        use Metric::*;
        // 音量は、曲での役目が同じ種類どうしを同じ値にする（[`MELODY_LUFS`]・[`BACKING_LUFS`]）
        let loud = |c: f32, w: f32| rule(Lufs, Some(c - w), Some(c + w));
        let mut r = match self {
            Category::Lead => vec![
                loud(MELODY_LUFS, 3.0),
                rule(AttackMs, None, Some(400.0)),
                rule(Sustain, Some(0.4), None),
                rule(TailS, Some(0.5), Some(1.5)),
                // 素直な鋸歯状波・矩形波のリードは 1.4〜1.6 になるので、それを下限にする
                rule(Harm, Some(1.4), None),
            ],
            Category::Pluck => vec![
                loud(BACKING_LUFS, 3.0),
                rule(AttackMs, None, Some(20.0)),
                rule(Sustain, None, Some(0.2)),
                rule(TailS, None, Some(0.8)),
                rule(MonoLossDb, Some(-1.5), None),
            ],
            Category::Pad => vec![
                loud(BACKING_LUFS, 3.0),
                rule(AttackMs, Some(200.0), None),
                rule(Sustain, Some(0.4), None),
                rule(TailS, Some(0.8), None),
                rule(MonoLossDb, Some(-1.5), None),
            ],
            Category::Chord => vec![loud(BACKING_LUFS, 3.0), rule(MonoLossDb, Some(-1.5), None)],
            Category::Bell => vec![
                loud(MELODY_LUFS, 3.0),
                rule(AttackMs, None, Some(20.0)),
                // 長く響くベルもあるので、プラックより少し緩い
                rule(Sustain, None, Some(0.3)),
            ],
            Category::Keys => vec![loud(MELODY_LUFS, 3.0), rule(AttackMs, None, Some(30.0))],
            Category::Vocal => vec![loud(MELODY_LUFS, 3.0)],
            // 弓で弾くので立ち上がりはゆっくりでよく、倍音の多さも楽器で大きく違うので置かない
            Category::Strings => vec![
                loud(MELODY_LUFS, 3.0),
                rule(Sustain, Some(0.3), None),
                rule(TailS, Some(0.3), Some(1.5)),
            ],
            // 歪ませた音は伸び続けるので、音量だけを見る
            Category::Guitar => vec![loud(MELODY_LUFS, 3.0)],
            Category::Bass => vec![
                loud(-10.0, 3.0),
                rule(TailS, None, Some(0.3)),
                rule(Low, Some(0.9), None),
                rule(Width, None, Some(0.05)),
            ],
            Category::Kick => vec![
                loud(-11.0, 3.0),
                rule(AttackMs, None, Some(30.0)),
                rule(Low, Some(0.5), None),
            ],
            Category::Snare => vec![loud(-14.5, 3.0), rule(AttackMs, None, Some(30.0))],
            Category::Hat => vec![
                loud(-17.5, 3.0),
                rule(AttackMs, None, Some(10.0)),
                rule(High, Some(0.8), None),
            ],
            Category::Crash => vec![
                loud(-17.5, 3.0),
                rule(AttackMs, None, Some(10.0)),
                rule(TailS, Some(0.8), None),
                rule(High, Some(0.8), None),
            ],
            Category::Tom => vec![loud(-15.5, 3.0), rule(AttackMs, None, Some(30.0))],
            Category::Fx => vec![loud(-15.5, 6.0)],
            // 吹いて伸ばすので伸びがある。ブラッシー（`brass`）は吹き切ってから明るく大きくなる
            // （ふくらむ）ので、立ち上がりの上限は置かない
            Category::Brass => vec![
                loud(MELODY_LUFS, 3.0),
                rule(Sustain, Some(0.4), None),
                rule(TailS, Some(0.1), Some(1.5)),
            ],
            // 息・ふいごで伸ばすので伸びがある。笛は息の立ち上がり、蛇腹はふいごのふくらみがあるので
            // 立ち上がりの上限は置かない。笛はほぼ純音なので倍音の下限も置かない
            Category::Wind => vec![
                loud(MELODY_LUFS, 3.0),
                rule(Sustain, Some(0.4), None),
                rule(TailS, Some(0.1), Some(1.5)),
            ],
            Category::Perc => vec![
                loud(-15.5, 3.0),
                rule(AttackMs, None, Some(30.0)),
                rule(TailS, Some(0.5), None),
            ],
        };
        r.push(PEAK);
        r
    }

    /// 目安の音量（聞こえる大きさ、LUFS）の真ん中。
    pub fn target_lufs(self) -> f32 {
        self.rules()
            .iter()
            .find(|r| r.metric == Metric::Lufs)
            .and_then(|r| Some((r.min? + r.max?) / 2.0))
            .unwrap_or(BACKING_LUFS)
    }

    /// 測った数値を目安と比べ、外れた項目を返す（値のない `harm` は比べない）。
    pub fn check(self, m: &ToneMetrics) -> Vec<Deviation> {
        self.rules()
            .into_iter()
            .filter_map(|r| {
                let v = r.metric.value(m)?;
                let out = r.min.is_some_and(|lo| v < lo) || r.max.is_some_and(|hi| v > hi);
                out.then_some(Deviation {
                    metric: r.metric,
                    value: v,
                    min: r.min,
                    max: r.max,
                })
            })
            .collect()
    }
}
