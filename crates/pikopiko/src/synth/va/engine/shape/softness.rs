//! 強弱（`v`）で音の明るさを変える、どの音の作り方にも共通の部品（`vel_tone`）。
//!
//! 何のためにあるか：生の楽器は弱く鳴らすほど倍音が減って柔らかくなる。音の作り方ごとに別のつまみ
//! （フィルターの `vel_cutoff`・加算合成の `add_vel`・弦の `str_vel`）しかないと、同じ `v` でも音色によって
//! 効いたり効かなかったりし、FM（`@12`・`@15`）では強弱で明るさを変える手段がなかった。`vel_tone` は 1 つの値で、
//! それぞれの作り方に合った場所を動かす：
//!
//! | 音の作り方 | 動かすもの |
//! | --- | --- |
//! | FM（`@12`・`@15`） | 変調の深さ（出だしのエンベロープの分・帰還も）と、並べて鳴らす高いキャリアの音量 |
//! | 加算合成（`@16`） | 倍音の傾きと底打ち音（`add_vel` に足す） |
//! | 物理モデルの弦（`@17`） | 弾く硬さ（`str_vel` に足す）とフィルター |
//! | そのほか | フィルター。開ききった音色でも効くよう、鳴らす高さから決めた所まで先に下ろしてから閉じる |
//!
//! 約束：`v15` が基準で、`vel_tone` を足しても `v15` の音は 1 サンプルも変わらない。既定の 0 では何も変えない。

use super::*;

/// `vel_tone` が 100 のとき、一番弱い音で FM の深さを半分にする回数（`v8` で約 0.38 倍）。
const FM_HALVINGS: f32 = 3.0;

/// `vel_tone` が 100 のとき、一番弱い音でフィルターを閉じる量（`cutoff` の目盛り）。1 段で 4、
/// `vel_cutoff` の 100 と同じ。
const CLOSE: f32 = 60.0;

/// 閉じ始める所：鳴らす高さの何倍か。これより上はほとんどの音で倍音がないか小さく、そこを閉じても聞こえない。
const TOP_HARMONIC: f32 = 32.0;

/// 柔らかさ（0〜1）。`amount` は `vel_tone` の値（0〜100）、`vel` は強さ（0〜1、`v15` が 1）。
pub(in crate::synth::va::engine) fn softness(amount: u32, vel: f32) -> f32 {
    amount.min(100) as f32 / 100.0 * (1.0 - vel.clamp(0.0, 1.0))
}

/// FM の変調の深さに掛ける値。柔らかさが 0 なら 1（呼ぶ側は掛けても音が変わらない）。
pub(in crate::synth::va::engine) fn fm_depth(amount: u32, vel: f32) -> f32 {
    let soft = softness(amount, vel);
    if soft > 0.0 {
        m::exp2(-FM_HALVINGS * soft)
    } else {
        1.0
    }
}

/// 閉じた後の `cutoff`（0〜127 の目盛り）。`freq` は鳴らす高さ（Hz）。
///
/// 開ききったフィルターをそのまま閉じると、倍音のない高い所を通る間は何も聞こえない。そこで始めの 1/3 で
/// [`TOP_HARMONIC`] 倍音の高さまで下ろし（`v` が 1 段下がっただけで急にこもらないように少しずつ）、並行して閉じる。
pub(in crate::synth::va::engine) fn close_filter(cut: f32, soft: f32, freq: f32) -> f32 {
    let top = m::ln((freq * TOP_HARMONIC / 20.0).max(1.0)) * core::f32::consts::LOG2_E * 12.7;
    let over = (cut - top).max(0.0);
    (cut - over * (soft * 3.0).min(1.0) - soft * CLOSE).max(0.0)
}
