//! シマー（`%shimmer`）のピッチシフター。残響を 1 オクターブ上へずらす。
//!
//! ずらした音をリバーブへ戻す帰還と、戻す量は [`super::reverb`] が持つ。
//!
//! ## なぜ読み始めをばらすか
//!
//! 読み始めの遅れを決まった値にすると、粒の間隔が一定になり、ずらした音は「1 ÷ 間隔」の整数倍の
//! 高さにしか出ない。入った音がその格子に合う高さのときは粒どうしの山と谷がそろって 1 本の細い音に
//! なり、合わないときより大きい（1 回で約 5dB）。シマーはずらした音をリバーブへ戻してまたずらすので、
//! 格子に合った音は 2 倍・4 倍・8 倍の高さでも必ずそろい、回るたびに差が開いて、曲の間じゅう高い音が
//! 細く鳴り続ける（キンキンした耳鳴りのような音）。合わない音は音程もずれる。
//! 読み始めを粒ごとに乱数でばらすと山と谷の関係が毎回変わり、どの高さの音も同じ大きさで、正しい
//! 1 オクターブ上に出る（下のテストが見張る）。

use crate::mixer::dsp::{DelayLine, Svf};
use pikopiko_runtime::kit::Rng;

/// シマー用のピッチシフター。入った音を 1 オクターブ上にずらして返す。
///
/// 短い区間（粒）を 2 倍の速さで読み、[`Self::GRAINS`] 本を等間隔にずらして重ねる。粒は山の形の窓で
/// 立ち上げて消すので、読む位置が飛ぶところは聞こえない。
///
/// 四則演算とシード固定の乱数だけで、どの環境でも同じ値になる。ずらした音は低音と高音を削ってから
/// 返す（何度も戻すうちに低音が濁らず、高音は少しずつ消えていく）。
pub struct Shimmer {
    line: DelayLine,
    /// 粒の長さと、読み始めの遅れをばらす幅（サンプル）。
    window: f32,
    spread: f32,
    grains: [Grain; Shimmer::GRAINS],
    rng: Rng,
    hp: Svf,
    lp: Svf,
}

/// シマーの粒 1 本。
#[derive(Clone, Copy, Default)]
struct Grain {
    /// 粒の中の位置（0〜1）。
    phase: f32,
    /// 読み終わりの遅れ（サンプル）。粒の頭で選び直す。
    delay: f32,
}

impl Shimmer {
    /// 重ねる粒の本数。
    const GRAINS: usize = 4;
    /// ずらす音をためる長さ（秒）。粒の長さと、読み始めをばらす幅の和。長いほど音程がはっきりするが、
    /// ずれた音が遅れて出る。
    ///
    /// 残響の尾の見張り（[`super::tail`]）は状態の全体の長さで走査の速さを決めるので、ここを変えると、
    /// シマーを使わない曲でも、聞こえないほど小さい尾を 0 にする時刻が変わる。
    const LINE_SECS: f32 = 0.06;
    /// 読み始めをばらす幅（秒）。残す一番低い音（ずらす前で約 150Hz）の 2 周期ぶんで、どの音も山と谷が
    /// 均等にばらける。
    const SPREAD_SECS: f32 = 0.015;
    /// 重ねた後の大きさ。上げるたびに確実に弱くなり、`shimmer` 100 で最も長い残響でも鳴りやむように決めた。
    const GAIN: f32 = 0.4;
    const SEED: u64 = 0x5348_494d;

    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate.max(1) as f32;
        let length = Self::LINE_SECS * sr;
        let spread = Self::SPREAD_SECS * sr;
        let mut hp = Svf::default();
        hp.set(300.0, 1.4, sr);
        let mut lp = Svf::default();
        lp.set(7000.0, 1.4, sr);
        let mut shimmer = Shimmer {
            line: DelayLine::new(length as usize + 4),
            window: length - spread,
            spread,
            grains: [Grain::default(); Self::GRAINS],
            rng: Rng::new(Self::SEED),
            hp,
            lp,
        };
        shimmer.restart();
        shimmer
    }

    /// 粒の並びと乱数を曲の頭の状態にする。
    fn restart(&mut self) {
        self.rng = Rng::new(Self::SEED);
        for (i, g) in self.grains.iter_mut().enumerate() {
            g.phase = i as f32 / Self::GRAINS as f32;
            g.delay = Self::random_delay(&mut self.rng, self.spread);
        }
    }

    fn random_delay(rng: &mut Rng, spread: f32) -> f32 {
        rng.range(0, 0xffff) as f32 / 65536.0 * spread
    }

    pub fn process(&mut self, x: f32) -> f32 {
        self.line.push(x);
        let step = 1.0 / self.window;
        let mut y = 0.0;
        for g in &mut self.grains {
            // 窓は 0 → 1 → 0 のなめらかな山（傾きも両端と頂点で 0）
            let t = 1.0 - (2.0 * g.phase - 1.0).abs();
            let win = t * t * (3.0 - 2.0 * t);
            y += win * self.line.tap_frac(g.delay + (1.0 - g.phase) * self.window);
            g.phase += step;
            if g.phase >= 1.0 {
                g.phase -= 1.0;
                g.delay = Self::random_delay(&mut self.rng, self.spread);
            }
        }
        let y = self.hp.process(y * Self::GAIN).hp;
        self.lp.process(y).lp
    }

    pub(super) fn regions(&self, f: &mut dyn FnMut(&[f32])) {
        f(self.line.raw());
        f(&[self.hp.max_abs(), self.lp.max_abs()]);
    }

    pub fn clear(&mut self) {
        self.flush();
        self.restart();
    }

    /// 尾を 0 にする。粒の位置と乱数は止めない（尾を 0 にしたあとに音が来ても、尾を続けていた場合と
    /// 同じ位置でずれた音が出る）。
    pub(super) fn flush(&mut self) {
        self.line.clear();
        self.hp.clear();
        self.lp.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: u32 = 44_100;

    /// 高さ `hz` のサイン波を 1 オクターブ上げた音の、`2 * hz` の近く（±40Hz）の力と、力の重心の高さ。
    fn octave_up(hz: f32) -> (f32, f32) {
        let mut shimmer = Shimmer::new(SR);
        let cycle = |f: f32, i: usize| {
            (f as f64 * i as f64 / SR as f64).fract() as f32 * core::f32::consts::TAU
        };
        // 遅延線が埋まるまで捨ててから測る
        let skip = SR as usize / 5;
        let out: Vec<f32> = (0..skip + SR as usize * 2)
            .map(|i| shimmer.process(cycle(hz, i).sin()))
            .skip(skip)
            .collect();
        let (mut power, mut center) = (0.0, 0.0);
        for step in -80..=80 {
            let f = 2.0 * hz + step as f32 * 0.5;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, y) in out.iter().enumerate() {
                let phase = cycle(f, i);
                re += y * phase.cos();
                im += y * phase.sin();
            }
            let p = (re * re + im * im) / (out.len() as f32).powi(2);
            power += p;
            center += p * f;
        }
        (power, center / power)
    }

    #[test]
    fn every_note_rises_by_the_same_amount() {
        // a4〜a5 の 13 音。決まった遅れから読み始めると、音によって約 5dB 違い、音程も半音の
        // 3 割ほどずれる（大きい音が残響の中を回るうちに鳴り続ける）
        let levels: Vec<f32> = (0..13)
            .map(|n| {
                let hz = 440.0 * 2f32.powf(n as f32 / 12.0);
                let (power, center) = octave_up(hz);
                let cents = 1200.0 * (center / (2.0 * hz)).log2();
                assert!(cents.abs() < 12.0, "{hz}Hz: {cents} セントずれた");
                10.0 * power.log10()
            })
            .collect();
        let max = levels.iter().copied().fold(f32::MIN, f32::max);
        let min = levels.iter().copied().fold(f32::MAX, f32::min);
        assert!(max - min < 3.0, "{levels:?}");
    }
}
