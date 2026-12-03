//! オーディオスレッドで鳴らすクリップ（作っておいた音）の 1 本ぶんの状態。
//!
//! 音を作る処理はなく、[`super::Clip`] の音を読んで、音量・再生速度・定位をかけて足すだけ。
//! 再生速度とサンプルレートの違いは、まとめて線形補間で合わせる（速さ 1.0 でレートが同じなら、
//! 位置が整数のまま進むので補間はかからず、元の音がそのまま出る）。確保も解放もしない
//! （音の `Arc` は鳴り終わったら呼び出し側へ戻して、そこで手放す）。

use std::sync::Arc;

use super::gain::Gain;
use super::ClipId;
use crate::mixer::pan::Pan;

/// 鳴っているクリップ 1 本。
pub(super) struct ClipVoice {
    pub(super) id: ClipId,
    pub(super) data: Arc<[[f32; 2]]>,
    /// 読んでいる位置（元の音のフレーム。端数は補間の割合）。
    pos: f64,
    /// 1 出力フレームで進むフレーム数（再生速度 × 元のレート ÷ 出力のレート）。
    step: f64,
    /// 定位（モノの成分は等パワー、広がりの成分はバランス方式。中央はそのまま。[`Pan`]）。
    pan: Pan,
    pub(super) gain: Gain,
    pub(super) bus: u8,
    looping: bool,
    /// 鳴らし始めた順の通し番号（入れ替えるときに古いものを選ぶ）。
    pub(super) order: u64,
}

impl ClipVoice {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        id: ClipId,
        data: Arc<[[f32; 2]]>,
        step: f64,
        pan: f32,
        volume: f32,
        bus: u8,
        looping: bool,
        order: u64,
    ) -> ClipVoice {
        ClipVoice {
            id,
            data,
            pos: 0.0,
            step,
            pan: Pan::at(pan),
            gain: Gain::at(volume),
            bus,
            looping,
            order,
        }
    }

    /// `out` に音を足す。鳴り終わった（または止めるフェードが終わった）ら `true`。
    pub(super) fn mix(&mut self, out: &mut [[f32; 2]]) -> bool {
        let len = self.data.len();
        if len == 0 {
            return true;
        }
        let lenf = len as f64;
        for o in out.iter_mut() {
            if self.pos >= lenf {
                if self.looping {
                    self.pos %= lenf;
                } else {
                    return true;
                }
            }
            let i = self.pos as usize;
            let frac = (self.pos - i as f64) as f32;
            let a = self.data[i];
            let s = if frac == 0.0 {
                a
            } else {
                let b = if i + 1 < len {
                    self.data[i + 1]
                } else if self.looping {
                    self.data[0]
                } else {
                    [0.0, 0.0]
                };
                [a[0] + (b[0] - a[0]) * frac, a[1] + (b[1] - a[1]) * frac]
            };
            let g = self.gain.next();
            let s = self.pan.apply(s);
            o[0] += s[0] * g;
            o[1] += s[1] * g;
            self.pos += self.step;
            if self.gain.is_done() {
                return true;
            }
        }
        !self.looping && self.pos >= lenf
    }
}
