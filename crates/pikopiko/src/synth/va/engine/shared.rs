//! 単音・パラフォニック（`voice.rs` の `voice_raw`）とポリフォニック（`poly.rs` の `poly_raw`）、
//! 和音の音が同じ式で計算する部品。
//!
//! 2 つの経路は処理の順番が違う（単音は発振器を足してから共有のフィルターを通し、ポリフォニックは
//! 音ごとにフィルターを通してから足す）ので 1 つにはまとめない。同じ式が 2 か所に書き写されて
//! いて、片方だけ直すと音が食い違うものだけをここに置く。どれも元の式をそのまま移したもので、
//! 浮動小数点の計算の順番は変えない（`tests/va_determinism.rs` のハッシュが見張る）。

use super::*;

/// 音量エンベロープの減衰・余韻の速さの係数（`decay`・`release` の `id`）。ブリッジミュートの
/// 強さに応じて時間を縮める。
pub(super) fn env_coef(params: &[u32; param::COUNT], id: u8, vel: u8, sr: f32) -> f32 {
    let mute = mute_amount(params, vel);
    dsp::coef(
        params[id as usize] as f32 * 0.01 / 4.0 * (1.0 - MUTE_SHORTEN * mute),
        sr,
    )
}

/// 減衰の行き先（`sustain` の高さ。ブリッジミュートが強いほど下がる）。ドラムは使わない。
pub(super) fn sustain_target(params: &[u32; param::COUNT], vel: u8) -> f32 {
    let mute = mute_amount(params, vel);
    params[param::SUSTAIN as usize] as f32 / 100.0 * (1.0 - mute)
}

/// 音色がサブオシレーターを重ねられる発振器か（ドラム・サンプラー・ノイズは重ねない）。
pub(super) fn has_sub_tone(tone: u8) -> bool {
    matches!(
        tone,
        tone::SAW
            | tone::SUPERSAW
            | tone::SQUARE
            | tone::SINE
            | tone::FM
            | tone::FMX
            | tone::ADD
            | tone::WAVETABLE
    )
}

/// 弓のノイズ（`bow`）とこすれる音（`scratch`）の量。表情（`expr`）に比例させる（弓を軽く当てるほど
/// こすれる音も小さい。`expr` 100 では 1 を掛けるだけで、音は変わらない）。
pub(super) fn bow_amounts(c: &Channel) -> (f32, f32) {
    let expr = c.param(param::EXPR).min(100.0) / 100.0;
    (
        c.param(param::BOW) / 100.0 * expr,
        c.param(param::SCRATCH) / 100.0 * expr,
    )
}

/// LFO の行き先が音程のときの、発振器の高さの倍率（±200 セント）。
pub(super) fn lfo_pitch_k(md: &Mods) -> f32 {
    if md.has(LFO_PITCH) {
        m::exp2(md.sum[LFO_PITCH] * 200.0 / 1200.0)
    } else {
        1.0
    }
}

/// 強さ `v`（0〜15）の音量。v15 = 0dB、1 段ごとに -1.5dB。`v0` は無音。
pub(super) fn vel_gain(vel: u8) -> f32 {
    if vel == 0 {
        0.0
    } else {
        m::powf(10.0, (vel as f32 - 15.0) * 1.5 / 20.0)
    }
}

/// 最後にかける音量。`lead` は先にかける分（単音は `level * vel_gain`、ポリフォニックは `vel_gain`。
/// ポリフォニックの音ごとの音量は足すときに掛け終えている）。
pub(super) fn final_gain(lead: f32, c: &Channel, md: &Mods) -> f32 {
    let mut g = lead * c.param(param::GAIN) / 100.0;
    if md.has(LFO_VOLUME) {
        g *= md.vol;
    }
    g
}

/// 2 つ目の発振器（層）を `base`（左右）に足す。`osc2` が 0 なら何もしない。ドラム以外に使う。
pub(super) fn add_osc2(
    tone: u8,
    params: &[u32; param::COUNT],
    osc2_state: &mut Osc2,
    dt: f32,
    md: &Mods,
    osc2: u32,
    base: (f32, f32),
) -> (f32, f32) {
    let (mut l, mut r) = base;
    if osc2 > 0 {
        let carrier = 0.5 * (l + r);
        let (vl, vr) = layer(tone, params, osc2_state, dt, md, carrier);
        l += vl;
        r += vr;
    }
    (l, r)
}
