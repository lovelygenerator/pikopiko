//! # pikopiko-visualizer
//!
//! ## Overview (English)
//!
//! Display-free calculations for audio visualizers: it turns waveforms and peaks into numbers that
//! the drawing side can use as is (spectrum bars and peaks, bass pulse, bands, beats, brightness,
//! chroma, stereo, loudness, level meters, oscilloscope triggering). It has no shapes, colors or
//! coordinates and depends on no UI library. The documentation below is written in Japanese; the
//! main items start with an English summary.
//!
//! オーディオビジュアライザーの**画面を持たない計算**。波形やピークを受け取り、描画する側が
//! そのまま使える数値にする。図形・色・座標は持たない（見た目は使う側のアプリが決める）。
//! UI のライブラリにも依存せず、`pikopiko` 本体も `mixer` 機能を入れたときだけ使う。
//!
//! 部品は入力の出どころが違うので、互いに独立している。
//!
//! | 部品 | 入力 | 出力 |
//! | --- | --- | --- |
//! | [`Analyzer`] | 波形（[`Analyzer::window_len`] サンプル、既定は [`FFT_SIZE`]、モノラル） | 周波数ごとのバー [`Frame::bars`] とピークの印 [`Frame::peaks`]、低音の脈動 [`Frame::pulse`]、低・中・高の帯域 [`Frame::bands`]、ビート [`Frame::hits`]・[`Frame::onsets`]、音の明るさ [`Frame::centroid`]、音の急な変化 [`Frame::flux`]、音名ごとの強さ [`Frame::chroma`] |
//! | [`StereoSpectrum`] | 左右の波形（[`StereoSpectrum::window_len`] サンプルずつ） | 左右別のバー（[`StereoSpectrum::bars_left`]・[`StereoSpectrum::bars_right`]）と、バーごとの左右の偏り [`StereoSpectrum::balance`]（-1 左 〜 +1 右）。周波数ごとの定位を描く用 |
//! | [`Meter`] | 直近のピーク（左右） | 保持した値・クリップの印（[`level_fraction`] で dB の位置に） |
//! | [`Stereo`]・[`measure_stereo`]・[`goniometer`] | 左右の波形 | 相関・偏り・広がり ([`StereoFrame`])、ゴニオメーターの点 |
//! | [`Loudness`]・[`rms_db`] | 左右の波形（出た順に全部） | LUFS の瞬間・短期・統合 ([`Levels`])、RMS |
//! | [`TrackBoard`] | トラックごとの発音の状態 ([`TrackSample`]) | 大きさ・光・音の高さ・前の音からの動き・和音の形・音の終わり・休みの長さ ([`TrackView`])。演奏の情報から読んだ値で、音を測ったものではない |
//! | [`BeatClock`]・[`BeatTracker`] | 再生位置（tick）と拍子・マーカー | 拍・小節・セクションの位置と、拍・小節の頭・セクションの切り替わりの印 ([`BeatFrame`]) |
//! | [`Energy`] | 短期ラウドネス・音の急な変化・明るさ・低音の脈動（[`EnergyInput`]、または [`Frame`] と [`Levels`]） | 曲の盛り上がり 0〜1（数秒かけて上がり、もっとゆっくり下がる）。楽譜を持つなら、先読みできる本体の `composer::energy` のほうが向く |
//! | [`dissonance`]・[`dissonance_levels`]・[`Tension`] | 和音の構成音の音名（[`TrackSample::chord_pcs`]）か、音名ごとの強さ（[`Frame::chroma`]） | 不協和度 0〜1（調は見ない）と、なめらかにした緊張度・解決の印 |
//! | [`Delay`]・[`FrameSnapshot`] | 分析の結果と時間 | 出力デバイスの遅れの分だけ遅らせた値（映像を耳に合わせる） |
//! | [`trigger_start`] | 波形 | 止まって見える描き始めの位置（オシロスコープ） |
//!
//! ## 約束
//!
//! - **時間は呼び出し側が渡す**：`update` の `dt`（秒）は、画面のフレームの間隔でも、固定間隔の
//!   オフライン書き出しでも構わない。内部で時計を読まない。
//! - **値は 0〜1 に正規化する**：バー・ピーク・脈動・帯域・ビート・メーターの位置は 0〜1。NaN や無限大の入力は 0 として扱う。
//! - **見るための値**：標準ライブラリの三角関数・対数を使うので、機種ごとに最後の桁がずれうる。
//!   再生の音そのものには関わらず、決定性は約束しない。
//! - **既定値は公開 API 相当**：[`Config`]・[`MeterConfig`] の既定値と、バー・脈動・帯域・ビート・メーターの意味
//!   （低音の範囲・高域の持ち上げ・dB の位置・時定数）を変えると、使うアプリすべての見た目が変わる。
//! - **項目は増えることがある**：0.x の間は、[`Frame`]・[`Config`] に項目が増える（読むだけなら影響しない。
//!   `Config` は `..Config::default()` で書けば影響しない）。
//!
//! ## 使い方（スペクトラムとメーター）
//!
//! ```
//! use pikopiko_visualizer::{Analyzer, Config, Meter, MeterConfig, FFT_SIZE};
//!
//! let mut analyzer = Analyzer::new(48_000, Config::default());
//! let mut meter = Meter::new(MeterConfig::default());
//!
//! // 画面のフレームごとに：直近の波形と、その間のピークを渡す
//! let wave = vec![0.0f32; FFT_SIZE];
//! analyzer.update(&wave, 1.0 / 60.0);
//! meter.update([0.0, 0.0], 1.0 / 60.0);
//!
//! let frame = analyzer.frame();
//! assert_eq!(frame.bars.len(), Config::default().bars);
//! assert_eq!(frame.peaks.len(), frame.bars.len());
//! assert_eq!(frame.pulse, 0.0);
//! assert_eq!(frame.onsets, [false; 3]); // キックなど「叩いた瞬間」を拾うと true（低・中・高の順）
//! ```

#![cfg_attr(docsrs, feature(doc_cfg))]

/// 設定の型に `with_…` を足すマクロ（クレートの中だけ）。設定の型は項目が増えても使う側のコードが
/// 壊れないよう `#[non_exhaustive]` にしてあり、`Default::default()` から `with_項目(値)` でつないで作る。
/// 形は `pikopiko-runtime` の同じ名前のマクロと同じ（このクレートは本体に依存しないので写しを持つ）。
macro_rules! with_setters {
    (impl<$lt:lifetime> $ty:ty { $($method:ident => $field:ident : $fty:ty),* $(,)? }) => {
        impl<$lt> $ty {
            $(
                #[doc = concat!("`", stringify!($field), "` を変えた値を返す（項目の意味は型の項目の説明を参照）。")]
                #[must_use]
                pub fn $method(mut self, value: $fty) -> Self {
                    self.$field = value;
                    self
                }
            )*
        }
    };
    (impl $ty:ty { $($method:ident => $field:ident : $fty:ty),* $(,)? }) => {
        impl $ty {
            $(
                #[doc = concat!("`", stringify!($field), "` を変えた値を返す（項目の意味は型の項目の説明を参照）。")]
                #[must_use]
                pub fn $method(mut self, value: $fty) -> Self {
                    self.$field = value;
                    self
                }
            )*
        }
    };}
pub(crate) use with_setters;

mod analyzer;
mod beat;
mod delay;
mod energy;
mod fft;
mod loudness;
mod meter;
mod scope;
mod stereo;
mod stereo_spectrum;
mod tension;
mod tracks;

#[cfg(feature = "mixer")]
#[cfg_attr(docsrs, doc(cfg(feature = "mixer")))]
pub mod mixer;

pub use analyzer::{
    Analyzer, Config, Frame, BANDS, FFT_SIZE, MAX_FFT_SIZE, MIN_FFT_SIZE, PITCH_CLASSES,
};
pub use beat::{BeatClock, BeatFrame, BeatPosition, BeatTracker};
pub use delay::{Delay, FrameSnapshot, MAX_DELAY_SECS};
pub use energy::{Energy, EnergyConfig, EnergyInput};
pub use loudness::{lufs_fraction, rms_db, Levels, Loudness};
pub use meter::{level_fraction, Meter, MeterConfig};
pub use scope::trigger_start;
pub use stereo::{goniometer, measure as measure_stereo, Stereo, StereoFrame};
pub use stereo_spectrum::StereoSpectrum;
pub use tension::{dissonance, dissonance_levels, Tension};
pub use tracks::{TrackBoard, TrackSample, TrackView, MAX_TRACK_VOLUME};
