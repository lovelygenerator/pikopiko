//! 音量のフェード（曲ごと・クリップごと・バスの音量と一時停止）。1 フレームごとに直線で動かす。
//!
//! オーディオスレッドで使う小さな値で、確保しない。

/// 音量とフェードの状態。`value` から `target` へ、残り `remaining` フレームかけて直線で動く。
#[derive(Clone, Copy, Debug)]
pub(super) struct Gain {
    value: f32,
    target: f32,
    step: f32,
    remaining: u32,
    /// 着いたら（無音まで下げきったら）取り除く。
    stop: bool,
}

impl Gain {
    pub(super) const UNITY: Gain = Gain {
        value: 1.0,
        target: 1.0,
        step: 0.0,
        remaining: 0,
        stop: false,
    };

    /// 無音から始まる（フェードインの前の状態）。
    pub(super) const SILENT: Gain = Gain {
        value: 0.0,
        target: 0.0,
        step: 0.0,
        remaining: 0,
        stop: false,
    };

    /// 決まった値で動かない状態。
    pub(super) fn at(value: f32) -> Gain {
        Gain {
            value,
            target: value,
            ..Gain::UNITY
        }
    }

    /// いまの値から `target` へ、`frames` フレームかけて直線で動かし始める。0 フレームならすぐ変わる。
    /// `stop` なら、着いたときに持ち主を取り除く印になる（[`Gain::is_done`]）。
    pub(super) fn start(&mut self, target: f32, frames: u32, stop: bool) {
        self.target = target;
        self.stop = stop;
        self.remaining = frames;
        if frames == 0 {
            self.value = target;
            self.step = 0.0;
        } else {
            self.step = (target - self.value) / frames as f32;
        }
    }

    /// 次のフレームの音量。
    #[inline]
    pub(super) fn next(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            // 最後のフレームでは誤差を残さず目標に合わせる
            self.value = if self.remaining == 0 {
                self.target
            } else {
                self.value + self.step
            };
        }
        self.value
    }

    /// `n` フレームぶん進める（鳴らすものがないバスでも、フェードの時間は進める）。
    pub(super) fn advance(&mut self, n: u32) {
        if self.remaining == 0 {
            return;
        }
        if n >= self.remaining {
            self.remaining = 0;
            self.value = self.target;
        } else {
            self.remaining -= n;
            self.value += self.step * n as f32;
        }
    }

    /// いまの値。
    pub(super) fn value(&self) -> f32 {
        self.value
    }

    /// 動いていないか（フェードの途中でない）。
    pub(super) fn is_still(&self) -> bool {
        self.remaining == 0
    }

    /// 等倍のまま動かないか（掛け算を省ける）。
    pub(super) fn is_unity(&self) -> bool {
        self.remaining == 0 && self.value == 1.0
    }

    /// フェードアウトして止める指示が、下げきって終わったか。
    pub(super) fn is_done(&self) -> bool {
        self.stop && self.remaining == 0
    }
}
