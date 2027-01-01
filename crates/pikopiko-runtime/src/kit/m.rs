//! 浮動小数点の三角関数・指数関数（`libm` の pure Rust 実装）。
//!
//! 標準ライブラリの `f32::sin` などは OS や CPU の数学ライブラリを呼ぶことがあり、
//! 機種によって最後の桁が変わりうる。同じ MML から機種をまたいで同じ音（同じサンプル列）を
//! 出すため、`va`・`sfx-hd` の音作りではここの関数だけを使う。
//! 四則演算・`sqrt`・`floor`・`%`（`fmod`）などは IEEE 754 で結果がちょうど決まっているので、
//! そのまま使ってよい。

#[inline]
pub fn sin(x: f32) -> f32 {
    libm::sinf(x)
}

#[inline]
pub fn cos(x: f32) -> f32 {
    libm::cosf(x)
}

#[inline]
pub fn tan(x: f32) -> f32 {
    libm::tanf(x)
}

#[inline]
pub fn exp(x: f32) -> f32 {
    libm::expf(x)
}

#[inline]
pub fn exp2(x: f32) -> f32 {
    libm::exp2f(x)
}

#[inline]
pub fn ln(x: f32) -> f32 {
    libm::logf(x)
}

/// 2 を底とする対数。帯域の幅をオクターブで求めるのに使う（ボコーダー）。
#[inline]
pub fn log2(x: f32) -> f32 {
    libm::log2f(x)
}

#[inline]
pub fn log10(x: f32) -> f32 {
    libm::log10f(x)
}

/// 双曲線正弦。帯域通過フィルターの係数（幅をオクターブで決める形）に使う。
#[inline]
pub fn sinh(x: f32) -> f32 {
    libm::sinhf(x)
}

#[inline]
pub fn tanh(x: f32) -> f32 {
    libm::tanhf(x)
}

#[inline]
pub fn powf(x: f32, y: f32) -> f32 {
    libm::powf(x, y)
}

/// `y / x` の偏角（−π〜π）。倍音の位相を求めるのに使う（ウェーブテーブルのスペクトルのモーフ）。
#[inline]
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2f(y, x)
}
