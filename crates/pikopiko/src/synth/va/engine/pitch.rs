//! 音程：本体の音程エフェクト（ポルタメント・`@vib`・`@detune`）の小さな変化を、次の値が来るまでの
//! 間に直線でつなぐ（`PitchGlide`）。1 フレームごとの段（ジッパーノイズ）を消すため。大きな跳びと
//! 新しい音はすぐに切り替える。鍵盤の番号とセントから周波数を求める `key_freq` もここに置く。
//!
//! 途中の値は整数（セント × 256）で内分し、どの環境でも同じ音にする。

use super::*;

/// 音程の変化をなめらかにつなぐ上限（セント × 256）。
///
/// 本体の音程エフェクト（ポルタメント `{ }`・`@vib`・`@detune`）は 1 フレーム（既定 1/60 秒）ごとに
/// [`Synth::set_pitch`] を呼ぶ。そのたびに周波数を一気に変えると、なめらかに滑るはずの音程が階段になり、
/// 倍音の多い音ほど「ジリジリ」と歪んだように聞こえる（ジッパーノイズ）。そこで 1 フレーム分の小さな変化は、
/// 次の値が来るまでの間に直線でつなぐ。
///
/// 一方、アルペジオ（`@arp`）や `@detune` の大きな跳びは、わざと段で切り替える表現なので、つながずに
/// すぐ変える。その境目がこの値（150 セント）：アルペジオは多くが 3 半音以上、ポルタメントは 1 フレームで
/// 1.5 半音より大きく動くほど速いと段がほとんど聞こえない。1 半音のトリルは少しなめらかになる。
pub(super) const PITCH_GLIDE_MAX_Q8: i32 = 150 * 256;

/// 音程の変化をつなぐ時間の既定（秒）。1 フレーム（1/60 秒）。
pub(super) const PITCH_GLIDE_SECS: f32 = 1.0 / 60.0;

/// 前の [`Synth::set_pitch`] からの間隔をつなぐ時間に使う範囲（秒）。`#frame 50` の曲（1/50 秒）にも合わせる。
/// 範囲の外（変化が止まっていた後など）は既定の 1 フレームを使う。
pub(super) const PITCH_GLIDE_MIN_SECS: f32 = 0.010;

pub(super) const PITCH_GLIDE_MAX_SECS: f32 = 0.025;

/// つないでいる間に周波数を求め直す間隔（サンプル）。48kHz で約 0.17ms ごと。
pub(super) const PITCH_GLIDE_UPDATE: u32 = 8;

/// 音程のずれをつなぐ状態（[`Channel::set_pitch_target`]）。`len` が 0 ならつないでいない。
#[derive(Clone, Copy, Default)]
pub(super) struct PitchGlide {
    /// つなぎ始めの値と目標の値（セント × 256）。
    pub(super) start: i32,
    pub(super) target: i32,
    /// つなぐ長さと、進んだ量（サンプル）。
    pub(super) len: u32,
    pub(super) pos: u32,
    /// 前の `set_pitch` からのサンプル数（次につなぐ時間を決めるのに使う）。
    pub(super) since: u32,
}

/// 鍵と音程のずれ（セント × 256）から周波数。
pub(super) fn key_freq(key: u8, cents_q8: i32) -> f32 {
    let semis = key as f32 - 69.0 + cents_q8 as f32 / 25600.0;
    440.0 * m::exp2(semis / 12.0)
}
