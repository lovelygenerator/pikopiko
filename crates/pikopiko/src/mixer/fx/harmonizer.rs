//! ハーモナイザー（`%harm`・`%harm_mode`・`%harm_int`・`%harm_int2`・`%harm_key`・`%harm_scale`・
//! `%harm_det`・`%harm_width`）。鳴らしている音に、音程をずらした音を最大 2 声重ねる。
//!
//! 合成の部品 [`PitchShifter`]（任意の比で音程をずらす）と、トラックのチェーンに入れるエフェクト
//! [`HarmonizerFx`] を置く。遅延線を持つので、作るとき（[`HarmonizerFx::new`]）にだけメモリを確保する。
//!
//! ## 2 つのずらし方（`harm_mode`）
//!
//! - **スケール追従（1、既定）**：鳴らしている音が `harm_key`・`harm_scale` のスケールの何番目の音かを
//!   求め、そこから `harm_int` 段ずれたスケール音へずらす。メロディが動いても重ねた声が調に収まる
//!   （+2 で 3 度上、+4 で 5 度上、+7 で 1 オクターブ上。7 音のスケールの場合）。スケールの外の音は、
//!   ひとつ下のスケール音から数える。
//! - **半音の固定（0）**：`harm_int` 半音ずつ、いつも同じだけずらす。
//!
//! `harm_int`・`harm_int2` は 24 が 0（ずらさない）で、0〜48 が -24〜+24。`harm_int2` が 24 の声は鳴らさない。
//!
//! ## なぜこの形か
//!
//! - 重ねる量はセンド型（`harm` 0〜100%、0 で何もしない）。`rev`・`dly` と流儀をそろえ、元の音は
//!   いつもそのまま残して、ずらした音を足す。ドライ／ウェットを別々に持たない。
//! - 音程は整数の半音で決め、ずらす比は `2^(半音/12)` で求める。鳴らしている音の高さ
//!   （[`Params::note_hz`]）から半音の番号を作る処理は、音が変わったときだけやり直す。
//! - ピッチシフターはシマーと同じ、遅延線の読み出し位置を動かして三角の窓で重ねる方式。四則演算と
//!   `libm` だけなので、どの環境でも同じ音になる。窓が長いので、低い音ではわずかに揺れる。
//!
//! ## 守っている約束
//!
//! - 既定（`harm` = 0）では何もせず、音を 1 サンプルも変えない。
//! - `render()` でメモリを確保しない。自己発振しない（出力を入力へ戻さない）。

use crate::mixer::dsp::DelayLine;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// スケール（鳴らす音の高さの集まり）。キーからの半音数を小さい順に並べる。
/// `harm_scale` の 0〜6：メジャー・ナチュラルマイナー・ドリアン・ミクソリディアン・ハーモニックマイナー・
/// メジャーペンタトニック・マイナーペンタトニック。
const SCALES: [&[i32]; 7] = [
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 2, 4, 5, 7, 9, 10],
    &[0, 2, 3, 5, 7, 8, 11],
    &[0, 2, 4, 7, 9],
    &[0, 3, 5, 7, 10],
];

/// `harm_int` の値が 0（ずらさない）になる値。
const INT_ZERO: i32 = 24;

/// 半音の番号（MIDI のノート番号。69 = 440Hz）を求める。音の高さが 0 以下なら `None`。
fn note_number(hz: f32) -> Option<i32> {
    if hz <= 0.0 {
        return None;
    }
    // 12 × log2(hz / 440) = 12 × ln(hz / 440) / ln 2
    let n = 69.0 + 12.0 * m::ln(hz / 440.0) / core::f32::consts::LN_2;
    Some(libm_round(n))
}

/// 四捨五入（`libm` の依存を足さず、符号に気をつけて整数にする）。
fn libm_round(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        -((-x + 0.5) as i32)
    }
}

/// 切り下げた商と、0 以上の余り。
fn div_mod_floor(a: i32, b: i32) -> (i32, i32) {
    let q = a.div_euclid(b);
    (q, a.rem_euclid(b))
}

/// スケールの中で `degrees` 段ずれた音へ、ノート番号 `note` をずらす半音数。
/// スケールの外の音は、ひとつ下のスケール音から数える。
pub(crate) fn scale_shift(note: i32, key: i32, scale: &[i32], degrees: i32) -> i32 {
    let (oct, pc) = div_mod_floor(note - key, 12);
    let mut idx = 0;
    for (i, &s) in scale.iter().enumerate() {
        if s <= pc {
            idx = i as i32;
        }
    }
    let len = scale.len() as i32;
    let (oct2, idx2) = div_mod_floor(idx + degrees, len);
    let target = (oct + oct2) * 12 + scale[idx2 as usize];
    target - (note - key)
}

/// 任意の比で音程をずらすピッチシフター。入った音を `ratio` 倍の周波数にして返す。
///
/// 読み出し位置を窓の中で動かし（遅れが `1 - ratio` ずつ変わる）、位置が半周ずれた 2 つの読み出しを
/// 三角形の窓で重ねてつなぎ目を消す。`ratio` を途中で変えても読み出し位置は連続なので、切り替えで
/// ぷつっとは鳴らない。
pub struct PitchShifter {
    line: DelayLine,
    /// 窓の長さ（サンプル）。
    window: f32,
    phase: f32,
}

impl PitchShifter {
    /// 窓の長さ（秒）。
    pub const WINDOW_SECS: f32 = 0.05;

    pub fn new(sample_rate: u32) -> Self {
        let window = Self::WINDOW_SECS * sample_rate.max(1) as f32;
        PitchShifter {
            line: DelayLine::new(window as usize + 4),
            window,
            phase: 0.0,
        }
    }

    pub fn process(&mut self, x: f32, ratio: f32) -> f32 {
        self.line.push(x);
        let w = self.window;
        let tri = |p: f32| 1.0 - (2.0 * p - 1.0).abs();
        let p1 = self.phase;
        let p2 = if p1 >= 0.5 { p1 - 0.5 } else { p1 + 0.5 };
        let y = self.line.tap_frac(p1 * w) * tri(p1) + self.line.tap_frac(p2 * w) * tri(p2);
        // 読み出しの遅れは 1 サンプルごとに (1 - ratio) 変わる。
        self.phase += (1.0 - ratio) / w;
        self.phase -= self.phase.floor();
        y
    }

    pub fn clear(&mut self) {
        self.line.clear();
        self.phase = 0.0;
    }
}

/// チェーンに入れるハーモナイザー。`harm`（0〜100）が重ねる量。一度でも使ったら通し続ける
/// （遅延線の中身を保つため）。
pub(crate) struct HarmonizerFx {
    shifters: [PitchShifter; 2],
    on: bool,
    mix: f32,
    /// 声ごとの周波数の比。
    ratios: [f32; 2],
    /// 声ごとに鳴らすか。
    active: [bool; 2],
    /// 左右に置く量（声 1 は左、声 2 は右へ寄せる。0〜1）。
    spread: f32,
    /// 比を求めたときの音の高さと設定。変わったときだけ求め直す。
    last: Option<[u32; 8]>,
}

impl HarmonizerFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        HarmonizerFx {
            shifters: [
                PitchShifter::new(sample_rate),
                PitchShifter::new(sample_rate),
            ],
            on: false,
            mix: 0.0,
            ratios: [1.0; 2],
            active: [false; 2],
            spread: 0.0,
            last: None,
        }
    }

    /// 声の半音のずれ（スケール追従なら鳴らしている音から求める）。
    fn semitones(p: &Params<'_>, int: u32, note: Option<i32>) -> i32 {
        let steps = int as i32 - INT_ZERO;
        if p.raw(param::HARM_MODE) == 0 {
            return steps.clamp(-24, 24);
        }
        let Some(note) = note else { return 0 };
        let scale = SCALES[(p.raw(param::HARM_SCALE) as usize).min(SCALES.len() - 1)];
        scale_shift(note, p.raw(param::HARM_KEY) as i32, scale, steps)
    }
}

impl Effect for HarmonizerFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        self.mix = p.get(param::HARM) / 100.0;
        self.on |= self.mix > 0.0;
        if !self.on {
            return false;
        }
        let state = [
            p.note_hz.to_bits(),
            p.raw(param::HARM_MODE),
            p.raw(param::HARM_INT),
            p.raw(param::HARM_INT2),
            p.raw(param::HARM_KEY),
            p.raw(param::HARM_SCALE),
            p.raw(param::HARM_DET),
            p.raw(param::HARM_WIDTH),
        ];
        if self.last != Some(state) {
            self.last = Some(state);
            let note = note_number(p.note_hz);
            let ints = [p.raw(param::HARM_INT), p.raw(param::HARM_INT2)];
            let det = p.get(param::HARM_DET) / 1200.0;
            for (v, &int) in ints.iter().enumerate() {
                // 2 声目は 24（ずらさない）なら鳴らさない
                self.active[v] = v == 0 || int as i32 != INT_ZERO;
                let cents = if v == 0 { det } else { -det };
                let semis = Self::semitones(p, int, note) as f32 / 12.0;
                self.ratios[v] = m::exp2(semis + cents);
            }
            self.spread = p.get(param::HARM_WIDTH) / 100.0;
        }
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        let mid = (x[0] + x[1]) * 0.5;
        let mut wet = [0.0f32; 2];
        let both = self.active[0] && self.active[1];
        for v in 0..2 {
            if !self.active[v] {
                continue;
            }
            let y = self.shifters[v].process(mid, self.ratios[v]) * self.mix;
            if both {
                // 声 1 は左、声 2 は右へ。広がり 0 なら中央
                let to_own = 0.5 + 0.5 * self.spread;
                let own = if v == 0 { 0 } else { 1 };
                wet[own] += y * to_own;
                wet[1 - own] += y * (1.0 - to_own);
            } else {
                wet[0] += y * 0.5 * core::f32::consts::SQRT_2;
                wet[1] += y * 0.5 * core::f32::consts::SQRT_2;
            }
        }
        [x[0] + wet[0], x[1] + wet[1]]
    }

    fn clear(&mut self) {
        for s in &mut self.shifters {
            s.clear();
        }
        self.on = false;
        self.last = None;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for HarmonizerFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::HARM),
        crate::mixer::param::id8(param::HARM_MODE),
        crate::mixer::param::id8(param::HARM_INT),
        crate::mixer::param::id8(param::HARM_INT2),
        crate::mixer::param::id8(param::HARM_KEY),
        crate::mixer::param::id8(param::HARM_SCALE),
        crate::mixer::param::id8(param::HARM_DET),
        crate::mixer::param::id8(param::HARM_WIDTH),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_number_of_a440_is_69() {
        assert_eq!(note_number(440.0), Some(69));
        assert_eq!(note_number(261.63), Some(60));
        assert_eq!(note_number(0.0), None);
    }

    #[test]
    fn scale_shift_goes_up_a_third_inside_major() {
        let major = SCALES[0];
        // C（60）の 3 度上は E（+4）、E（64）の 3 度上は G（+3）、B（71）の 3 度上は D（+3）
        assert_eq!(scale_shift(60, 0, major, 2), 4);
        assert_eq!(scale_shift(64, 0, major, 2), 3);
        assert_eq!(scale_shift(71, 0, major, 2), 3);
    }

    #[test]
    fn scale_shift_of_seven_degrees_is_an_octave() {
        // スケールの中の音なら、7 段ちょうどで 1 オクターブ（7 音のスケール）
        for note in 55..80 {
            if SCALES[0].contains(&(note % 12)) {
                assert_eq!(scale_shift(note, 0, SCALES[0], 7), 12);
                assert_eq!(scale_shift(note, 0, SCALES[0], -7), -12);
            }
        }
    }

    #[test]
    fn scale_shift_follows_the_key() {
        // ト長調（key 7）：G（67）の 3 度上は B（+4）
        assert_eq!(scale_shift(67, 7, SCALES[0], 2), 4);
        // ハ長調で F#（66）はスケールの外。F（5）から数えて 3 度上は A（69）なので +3
        assert_eq!(scale_shift(66, 0, SCALES[0], 2), 3);
    }

    #[test]
    fn shifter_doubles_the_frequency() {
        let sr = 48_000u32;
        let mut s = PitchShifter::new(sr);
        // 480Hz の正弦波を 2 倍にすると 960Hz。ゼロ交差の数で周波数を見る。
        let mut prev = 0.0f32;
        let mut crossings = 0;
        let n = sr as usize;
        for i in 0..n {
            let x = m::sin(core::f32::consts::TAU * 480.0 * i as f32 / sr as f32);
            let y = s.process(x, 2.0);
            if i > sr as usize / 4 && prev < 0.0 && y >= 0.0 {
                crossings += 1;
            }
            prev = y;
        }
        let hz = crossings as f32 / 0.75;
        assert!((hz - 960.0).abs() < 30.0, "{hz}");
    }
}
