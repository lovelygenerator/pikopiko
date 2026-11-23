//! ドラムの合成（キック・クラップ・ハット・スネア・タム・シンバル・808 キック）の 1 サンプル。
//! `voice_raw`（`voice.rs`）の発振器の分岐から呼ばれる。録音のドラムはここではなく `voice_raw` で再生する。
//!
//! 音は音色ごとの式だけで決まり、ドラムの強さ（`drum_vel`）と叩くたびのばらつき（`drum_var`）、鳴らして
//! からの秒数（`env.t`）、ノイズ・フィルターの状態を読み書きする。式は `voice_raw` から移しただけで、
//! 浮動小数点の計算の順番は変えていない（`tests/va_determinism.rs` のハッシュが見張る）。
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。

use super::*;

/// 808 系のシンバルの 6 つの矩形波の周波数(Hz)。ハットとシンバルが使う。
const CYMBAL_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

impl VaSynth {
    /// ドラムの音色 `c.tone` の 1 サンプル（左右）。`freq` は LFO・音程のエンベロープを掛けた高さ（Hz）。
    /// ドラム以外の音色は無音。
    pub(super) fn drum_raw(c: &mut Channel, freq: f32, sr: f32) -> (f32, f32) {
        match c.tone {
            tone::KICK => {
                // 3 層：胴（サイン。はじめの数 ms で急降下してから、ゆっくり下がる 2 段）、
                // 高域だけのクリック（強く叩くほど大きい）、1 オクターブ下のサブ
                let (vv, [d0, d1, _]) = (c.drum_vel, c.drum_var);
                let depth = 6.0 * (0.65 + 0.35 * vv) * (1.0 + 0.2 * d0);
                let f = freq
                    * (1.0
                        + depth
                            * (0.55 * m::exp(-c.env.t / 0.007) + 0.45 * m::exp(-c.env.t / 0.032)))
                    * (1.0 + 0.02 * d1);
                let body = m::sin(c.osc.phases[3] * core::f32::consts::TAU);
                dsp::advance(&mut c.osc.phases[3], (f / sr).min(0.49));
                let sub =
                    m::sin(c.osc.phases[4] * core::f32::consts::TAU) * m::exp(-c.env.t / 0.12);
                dsp::advance(&mut c.osc.phases[4], (f * 0.5 / sr).min(0.49));
                let click = c.drum_filt.process(c.noise.next()).hp
                    * m::exp(-c.env.t / 0.0012)
                    * (0.15 + 0.5 * vv);
                let v = m::tanh((body + sub * 0.22 + click) * (1.3 + 0.4 * vv));
                (v, v)
            }
            tone::CLAP => {
                // 10ms おきに 3 回はじけてから、尾を引く。間隔と強さは叩くたびに少しずれる
                let (vv, [d0, d1, d2]) = (c.drum_vel, c.drum_var);
                let gap = 0.01 * (1.0 + 0.3 * d0);
                let burst = if c.env.t < 3.0 * gap {
                    let i = (c.env.t / gap) as usize;
                    let g = [1.0, 0.9 + 0.1 * d1, 0.8 + 0.1 * d2][i.min(2)];
                    g * m::exp(-(c.env.t % gap) / 0.003)
                } else {
                    0.8
                };
                let n = c.drum_filt.process(c.noise.next()).bp * 7.0 * burst * (0.6 + 0.4 * vv);
                (n, n)
            }
            tone::HAT => {
                // 金属的な矩形波 6 つ（808 系の比率）にノイズを足し、高域だけを通す
                let (vv, [d0, ..]) = (c.drum_vel, c.drum_var);
                let mut metal = 0.0;
                for (i, hz) in CYMBAL_HZ.iter().enumerate() {
                    metal += if c.osc.phases[i] < 0.5 { 1.0 } else { -1.0 };
                    dsp::advance(
                        &mut c.osc.phases[i],
                        (hz * 2.4 * (1.0 + 0.02 * d0) / sr).min(0.49),
                    );
                }
                let x = metal / 6.0 * (0.5 + 0.5 * vv) + c.noise.next() * 0.55;
                let tick = if c.env.t < 0.0015 { 0.5 * vv } else { 0.0 };
                let n = c.drum_filt.process(x + c.noise.next() * tick).hp * 1.2;
                (n, n)
            }
            tone::SNARE => {
                // 胴鳴り 2 つ（約 185Hz と、非整数比の約 330Hz。別々に減衰）＋帯域を絞ったノイズ＋頭のクリック
                let (vv, [d0, d1, _]) = (c.drum_vel, c.drum_var);
                let f1 = 185.0 * (1.0 + 0.6 * m::exp(-c.env.t / 0.012)) * (1.0 + 0.04 * d0);
                let f2 = f1 * 1.78;
                let b1 = m::sin(c.osc.phases[3] * core::f32::consts::TAU) * m::exp(-c.env.t / 0.06);
                let b2 =
                    m::sin(c.osc.phases[4] * core::f32::consts::TAU) * m::exp(-c.env.t / 0.032);
                dsp::advance(&mut c.osc.phases[3], (f1 / sr).min(0.49));
                dsp::advance(&mut c.osc.phases[4], (f2 / sr).min(0.49));
                let raw = c.noise.next();
                let n = c.drum_filt2.process(c.drum_filt.process(raw).hp).lp;
                let n = n
                    * (0.5 + 0.5 * m::exp(-c.env.t / 0.02))
                    * (0.55 + 0.45 * vv)
                    * (1.0 + 0.1 * d1);
                let click = if c.env.t < 0.0015 {
                    raw * 0.3 * vv
                } else {
                    0.0
                };
                let v = m::tanh((b1 * 0.8 + b2 * 0.3) + n * 0.9 + click);
                (v, v)
            }
            tone::TOM => {
                // 膜の基本の振動に、少し高い第 2 モード（約 1.59 倍。強く叩くほど大きい）を足す
                let (vv, [d0, ..]) = (c.drum_vel, c.drum_var);
                let f = freq * (1.0 + 1.2 * m::exp(-c.env.t / 0.05)) * (1.0 + 0.03 * d0);
                let v1 = m::sin(c.osc.phases[3] * core::f32::consts::TAU);
                let v2 = m::sin(c.osc.phases[4] * core::f32::consts::TAU) * m::exp(-c.env.t / 0.04);
                dsp::advance(&mut c.osc.phases[3], (f / sr).min(0.49));
                dsp::advance(&mut c.osc.phases[4], (f * 1.59 / sr).min(0.49));
                let v = m::tanh((v1 + v2 * 0.25 * vv) * 1.3);
                (v, v)
            }
            tone::CYMBAL => {
                let (vv, [d0, ..]) = (c.drum_vel, c.drum_var);
                let mut v = 0.0;
                for (i, hz) in CYMBAL_HZ.iter().enumerate() {
                    v += if c.osc.phases[i] < 0.5 { 1.0 } else { -1.0 };
                    dsp::advance(
                        &mut c.osc.phases[i],
                        (hz * 1.7 * (1.0 + 0.02 * d0) / sr).min(0.49),
                    );
                }
                // ノイズを少し混ぜて、金属音だけの硬さを和らげる（強く叩くほど明るい）
                let x = v / 6.0 * (0.6 + 0.4 * vv) + c.noise.next() * 0.2;
                let n = c.drum_filt.process(x).hp * 1.5;
                (n, n)
            }
            tone::KICK808 => {
                // はじめだけ少し高く（強く叩くほど深く）、あとは鳴らした高さで長く伸びる。
                // 鳴らし直しでプチノイズにならないよう、クリックは足さない
                let (vv, [d0, ..]) = (c.drum_vel, c.drum_var);
                let f = freq
                    * (1.0 + 2.0 * (0.4 + 0.6 * vv) * m::exp(-c.env.t / 0.03))
                    * (1.0 + 0.01 * d0);
                let v = m::sin(c.osc.phases[3] * core::f32::consts::TAU);
                dsp::advance(&mut c.osc.phases[3], (f / sr).min(0.49));
                let v = m::tanh(v * 2.0);
                (v, v)
            }
            _ => (0.0, 0.0),
        }
    }
}
