//! コムフィルター（`%comb`・`%comb_fb`・`%comb_neg`・`%comb_track`・`%comb_hz`）。短い遅れと
//! 帰還で、音の高さに合わせた共鳴（櫛形の山と谷）を作る。金属的な響きや、弦をはじいたような共鳴
//! （カープラス・ストロング風）に使う。
//!
//! しくみ：帰還つきの遅延線（`y[n] = x[n] + fb × y[n - d]`）の出力を、`%comb`（0〜100）の割合で
//! 元の音と混ぜる。遅れ `d` は 1 周期の長さ：`%comb_track` が 1（既定）なら、鳴らしている音の高さ
//! （`Params::note_hz`）に合わせ（音がないあいだは `%comb_hz`）、0 なら `%comb_hz` で固定する。
//! 音の高さが変わったときの継ぎ目は、遅れを滑らかに動かして目立たなくする。
//!
//! `%comb_fb` は帰還の強さ（0〜99）。`%comb_neg` を 1 にすると帰還を逆相にする（奇数次の倍音が強まり、
//! 中空のような音になる）。
//!
//! 約束：`%comb` が 0 のあいだは何もせず、音を 1 サンプルも変えない。遅延線は作るときにだけ確保する。
//! 帰還は 0.99 までなので発散しない。

use crate::mixer::dsp::DelayLine;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::param;

/// 遅れにできる最も低い周波数（Hz）。遅延線の長さはこれで決まる。
const MIN_HZ: f32 = 20.0;
/// 遅れの最小（サンプル）。帰還の計算に 2 サンプルは要る。
const MIN_DELAY: f32 = 2.0;
/// 遅れを目標へ近づける係数（1 サンプルあたり）。小さいほどゆっくり動く。
const SLEW: f32 = 0.002;

/// チェーンに入れるコムフィルター。
pub(crate) struct CombFx {
    lines: [DelayLine; 2],
    delay: f32,
    target: f32,
    mix: f32,
    feedback: f32,
    on: bool,
}

impl CombFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let len = (sample_rate.max(1) as f32 / MIN_HZ) as usize + 4;
        CombFx {
            lines: [DelayLine::new(len), DelayLine::new(len)],
            delay: 100.0,
            target: 100.0,
            mix: 0.0,
            feedback: 0.0,
            on: false,
        }
    }
}

impl Effect for CombFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get(param::COMB) / 100.0;
        if amount <= 0.0 && !self.on {
            return false;
        }
        // 一度でも使ったら、`%comb` を 0 に戻しても通し続ける（遅延線の中身を急に切らない。
        // 混ぜる量 0 なら元の音のまま）
        self.on = true;
        self.mix = amount;
        let sign = if p.raw(param::COMB_NEG) != 0 {
            -1.0
        } else {
            1.0
        };
        self.feedback = sign * p.get(param::COMB_FB) / 100.0;
        let fixed_hz = p.get(param::COMB_HZ).max(MIN_HZ);
        let hz = if p.raw(param::COMB_TRACK) != 0 && p.note_hz > MIN_HZ {
            p.note_hz
        } else {
            fixed_hz
        };
        let max = self.lines[0].len() as f32 - 3.0;
        self.target = (sample_rate / hz).clamp(MIN_DELAY, max);
        true
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        self.delay += (self.target - self.delay) * SLEW;
        let mut out = [0.0; 2];
        for (side, line) in self.lines.iter_mut().enumerate() {
            // 1 周期（`delay` サンプル）前の出力を帰還する
            let past = line.tap_frac(self.delay - 1.0);
            let y = x[side] + self.feedback * past;
            line.push(y);
            // 帰還が強いほど出力が大きくなるので、聞こえる大きさをそろえる
            let wet = y * (1.0 - 0.5 * self.feedback.abs());
            out[side] = x[side] + (wet - x[side]) * self.mix;
        }
        out
    }

    fn clear(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.delay = self.target;
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for CombFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::COMB),
        crate::mixer::param::id8(param::COMB_FB),
        crate::mixer::param::id8(param::COMB_NEG),
        crate::mixer::param::id8(param::COMB_TRACK),
        crate::mixer::param::id8(param::COMB_HZ),
    ];
}
