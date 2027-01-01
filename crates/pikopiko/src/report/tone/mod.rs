//! # 音色を数値で測る（`pikopiko::report::tone`）
//!
//! ## 何のためにあるか
//!
//! 耳で確かめられない利用者（生成AI・CLI のスクリプト・テスト）と、音色を見比べて調整する人が、
//! 1 つの音色の性格を数値で確かめるための部品。音色の中身（`@n %…`）を、種類（[`Category`]）ごとに
//! 決めた短い**試聴フレーズ**で鳴らし、音量・立ち上がり・伸び・余韻・帯域・倍音・広がりを測って、
//! 種類ごとの**目安**から外れた項目と、目安の音量にそろえるための音量の差を返す。
//!
//! - 「パッドなのに立ち上がりが速い」「ベースが左右に広がってスマホで消える」「同じ種類の中で
//!   音量が 10dB 以上ばらつく」といったことを、聴かずに見つける。
//! - プリセットや音色集をまとめて調整するときに、全部の音色を同じ物差しで並べる。
//!
//! ## 使い方
//!
//! ```
//! use pikopiko::report::tone::{self, Category};
//! let report = tone::audition(Category::Lead, "basic", "@1", 48_000).unwrap();
//! assert!(report.metrics.loud_db < 0.0);
//! println!("{}", report.mml); // 測るために鳴らした曲
//! ```
//!
//! 曲を自分で鳴らした波形を測るときは [`measure`]（音を離した位置と基音を渡す。音の境目が分かれば
//! [`measure_at`]）、目安と比べるときは [`Category::check`]。
//!
//! 静的な数（全体を 1 つにまとめた音量・帯域など）のほかに、時間の動き（[`ToneMetrics::motion`]・
//! [`ToneMetrics::flux`]・[`ToneMetrics::amp_mod`]）と音の境目のクリック（[`ToneMetrics::click_db`]）も
//! 測る。「動きがない」「キラキラ感が足りない」「プチッと鳴る」を、聴けない利用者が数で確かめるため。
//! 折り返し雑音（[`ToneMetrics::alias_db`]・[`ToneMetrics::rate_diff`]）は同じ曲を 4 倍のレートでも
//! 鳴らすので重く、選んだときだけ測る（[`audition_with`]・[`report_with`] と [`AuditionOptions`]）。
//!
//! ## なぜこの形か
//!
//! - **試聴フレーズで鳴らしてから測る**：同じ音色でも、短い音と伸ばした音、高い音と低い音で数値が
//!   変わる。種類ごとに鳴らし方を決めておけば、音色どうしを同じ条件で比べられる。フレーズは t120 で
//!   最後の音を離すところで終わり、その後の余韻（音源の `tail_frames`）まで書き出して測る。
//! - **依存を足さない**：帯域は FFT を使わず、1/3 オクターブの帯域通過フィルター（双 2 次）を
//!   30 本並べて力を取る。コアの依存を増やさないため。
//! - **結果は丸める**：dB は 0.1、時間はミリ秒の整数・秒は 0.01、割合は 0.01（帯域は 0.0001）。
//!   浮動小数点の最後の桁の違いで結果が揺れないようにし、JSON を読みやすくするため。
//! - **新しい項目は知らせるだけ**：時間の動き・クリック・折り返しには、まだ種類ごとの目安を置かず、
//!   似すぎの判定（[`distance`]）にも入れない。既存の音色集の距離と目安を変えないため。全部の音色を
//!   測った値がそろってから目安を決める。
//! - **目安は叩き台**：既存のプリセットを 1 音ずつ測った値から取った（[`Category::rules`]）。
//!   聴感とあわせて直していく前提で、外れても誤りにはせず「外れた項目」として知らせるだけにする。
//! - **音量は %gain の値で提案する**：目安の音量の真ん中との差を dB と倍率で返し、音色の `%gain`
//!   （書いていなければ既定値）に倍率を掛けて音源の範囲に収めた値も返す（そのまま書き込める）。
//!   `%gain` を持たない音源（`basic`・AY など。音量は曲の `v` で決める）では、音量・最大値・帯域の
//!   割合を目安と比べず、直し方も返さない。
//!
//! ## 守っている約束
//!
//! - 同じ波形からは同じ結果（乱数・時刻を使わない）。
//! - 音を出すのは [`crate::synth::ALL`] の音源（機能で入っているもの）。
//!
//! ## ファイルの分け方
//!
//! 公開のパスは `pikopiko::report::tone` の直下にそろえ、部品は非公開のファイルに分ける。
//!
//! - `metrics`：波形を測る（[`measure`]・[`ToneMetrics`]）。
//! - `targets`：種類（[`Category`]）と種類ごとの目安（[`Rule`]・[`Metric`]・[`Deviation`]）。
//! - `audition`：試聴フレーズの曲を作って鳴らし、測って目安と比べる（[`audition_mml`]・[`audition`]・[`report`]）。
//! - `similar`：似すぎの判定（[`distance`]・[`similar`]）。
//! - `compare`：参照音と比べる（[`compare`]・[`Comparison`]）。参照音は使う側が読んで測る。

use crate::Diagnostic;

/// JSON に書くときの小数の形。値は測った時点で丸めてある（dB は 0.1 など）が、`f32` をそのまま
/// `f64` にすると `2.5999999046` のように最後の桁が出て読みにくく、生成AI に渡す文字数も増える。
/// `f32` の一番短い 10 進の表し（`2.6`）を `f64` として書く。
#[cfg(feature = "serde")]
mod short {
    use serde::Serializer;

    fn f(x: f32) -> f64 {
        x.to_string().parse().unwrap_or(f64::from(x))
    }

    pub fn one<S: Serializer>(x: &f32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(f(*x))
    }

    pub fn opt<S: Serializer>(x: &Option<f32>, s: S) -> Result<S::Ok, S::Error> {
        match x {
            Some(v) => s.serialize_some(&f(*v)),
            None => s.serialize_none(),
        }
    }

    pub fn seq<S: Serializer>(x: &[f32], s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(x.iter().map(|v| f(*v)))
    }
}

mod audition;
mod compare;
mod loudness;
mod metrics;
mod similar;
mod targets;

pub use audition::*;
pub use compare::*;
pub use metrics::*;
pub use similar::*;
pub use targets::*;
