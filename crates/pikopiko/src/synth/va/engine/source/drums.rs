//! ドラムの合成（キック・クラップ・ハット・スネア・タム・シンバル・808 キック・リム・カウベル・シェイカー・
//! タンバリン・ライド）の 1 サンプル。`voice_raw`（`voice.rs`）の発振器の分岐から呼ばれる。録音のドラムは
//! ここではなく `voice_raw` で再生する。
//!
//! 音は音色ごとの式だけで決まり、ドラムの強さ（`DrumState::vel`）と叩くたびのばらつき（`DrumState::var`）、鳴らして
//! からの秒数（`env.t`）、ノイズ・フィルターの状態を読み書きする。全体の長さは音量のエンベロープ（`%decay`、
//! `mono.rs` の `step_amp`）が決め、ここで掛ける減衰は層ごとの形（頭だけの成分・高い部分音を先に消すなど）だけ。
//! フィルターの係数は音色を選んだときに決める（`synth_impl.rs` の `set_tone`）。どれもモノラル（左右に同じ音）。
//!
//! 作りの考え方：
//! - 金属の音（ハット・シンバル・ライド・カウベル・タンバリン）は 808 系の矩形波を PolyBLEP（`dsp::pulse`）で作り、
//!   折り返し（エイリアス）を減らしてから、帯域フィルターで金属らしさを作る。
//! - 膜の音（スネア・タム・キック）は、円形の膜のモードの比（1・1.59・2.14・2.65）のサイン波を、高いモードほど
//!   早く消して重ねる。
//! - 位相 `c.osc.phases` の使い方は音色ごとに決まっていて（矩形波は 0〜5、サイン波は 3〜8）、叩くたびに 0 に戻す
//!   （`notes.rs`）。サイン波は 0 から始まるので、鳴らし直しで跳ばない。
//!
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。三角関数・指数関数は
//! `m` だけを使う（`tests/va/determinism.rs` のハッシュが見張る）。

use super::*;

/// 808 系のシンバルの 6 つの矩形波の周波数(Hz)。ハット・シンバル・ライド・タンバリンが倍率を掛けて使う。
const CYMBAL_HZ: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

/// 円形の膜のモードの比（基本の振動に対する高さ）。スネア・タム・キックが使う。
const MEMBRANE: [f32; 4] = [1.0, 1.594, 2.136, 2.653];

/// 金属の音の矩形波 6 本の、叩いたときの位相（1 周を 1 とする）。
///
/// 全部 0 から始めると 6 本が同時に同じ向きへ跳び、ハイパスを通した頭に大きな山ができる（音量の割に最大値が
/// 大きくなり、音色集の音量をそろえられない）。決まった値でずらして山を抑える。毎回同じ値なので、
/// 叩くたびの音は `%humanize` が 0 なら同じ。
const METAL_PHASES: [f32; 6] = [0.0, 0.37, 0.71, 0.13, 0.58, 0.89];

/// 叩いたときの位相を決める（`notes.rs` が全部 0 にした後に呼ぶ）。金属の音（矩形波を使う音色）だけ
/// [`METAL_PHASES`] でずらす。サイン波の膜の音は 0 から始める（無音から跳ばないように）。
pub(in crate::synth::va::engine) fn strike_phases(tone: u8, phases: &mut [f32]) {
    if matches!(
        tone,
        tone::HAT | tone::CYMBAL | tone::RIDE | tone::TAMBOURINE | tone::COWBELL
    ) {
        phases[..6].copy_from_slice(&METAL_PHASES);
    }
}

/// 折り返しを抑えた矩形波（PolyBLEP）の 1 サンプルを返し、位相を進める。`hz` はナイキストの手前で止める。
#[inline(always)]
fn square(phase: &mut f32, hz: f32, sr: f32) -> f32 {
    let dt = (hz / sr).min(0.49);
    let v = dsp::pulse(*phase, dt, 0.5);
    dsp::advance(phase, dt);
    v
}

/// サイン波の 1 サンプルを返し、位相を進める。
#[inline(always)]
fn sine(phase: &mut f32, hz: f32, sr: f32) -> f32 {
    let v = m::sin(*phase * core::f32::consts::TAU);
    dsp::advance(phase, (hz / sr).min(0.49));
    v
}

/// 808 系の金属の成分：`CYMBAL_HZ` に `ratio` を掛けた矩形波 6 本の平均（-1〜1）。位相は `phases[0..6]`。
#[inline(always)]
fn metal(phases: &mut [f32], ratio: f32, sr: f32) -> f32 {
    let mut v = 0.0;
    for (ph, hz) in phases.iter_mut().zip(CYMBAL_HZ) {
        v += square(ph, hz * ratio, sr);
    }
    v / 6.0
}

impl VaSynth {
    /// ドラムの音色 `c.tone` の 1 サンプル（左右）。`freq` は LFO・音程のエンベロープを掛けた高さ（Hz）。
    /// ドラム以外の音色は無音。
    pub(in crate::synth::va::engine) fn drum_raw(
        c: &mut Channel,
        freq: f32,
        sr: f32,
    ) -> (f32, f32) {
        let t = c.env.t;
        let (vv, [d0, d1, d2]) = (c.drum.vel, c.drum.var);
        let ph = &mut c.osc.phases;
        let v = match c.tone {
            tone::KICK => {
                // 4 層：胴（サイン。はじめの数 ms で急降下してから、ゆっくり下がる 2 段）、胴の 2 つ目のモード
                // （約 1.6 倍。すぐ消えて「ドッ」の芯になる）、ビーターの音（約 4kHz のノイズ。強く叩くほど大きい）、
                // 1 オクターブ下のサブ
                let depth = 6.0 * (0.65 + 0.35 * vv) * (1.0 + 0.2 * d0);
                let f = freq
                    * (1.0 + depth * (0.55 * m::exp(-t / 0.007) + 0.45 * m::exp(-t / 0.032)))
                    * (1.0 + 0.02 * d1);
                let body = sine(&mut ph[3], f, sr);
                let knock = sine(&mut ph[5], f * 1.6, sr) * m::exp(-t / 0.018) * (0.12 + 0.18 * vv);
                let sub = sine(&mut ph[4], f * 0.5, sr) * m::exp(-t / 0.12);
                let beater =
                    c.drum.filt.process(c.noise.next()).bp * m::exp(-t / 0.002) * (0.3 + 0.8 * vv);
                m::tanh((body + knock + sub * 0.22 + beater) * (1.3 + 0.4 * vv))
            }
            tone::CLAP => {
                // 約 9ms おきに 4 回はじけ（最後が一番強い）、最後のはじけから短い残響の尾を引く。
                // 帯域は 2 本（約 1.1kHz と約 2.4kHz）で、尾は低いほうを多めにする。間隔と強さは叩くたびに少しずれる
                let gap = 0.009 * (1.0 + 0.3 * d0);
                let burst = if t < 4.0 * gap {
                    let i = ((t / gap) as usize).min(3);
                    let g = [0.75, 0.85 + 0.1 * d1, 0.7 + 0.1 * d2, 1.0][i];
                    g * m::exp(-(t % gap) / 0.0025)
                } else {
                    0.0
                };
                // 尾は最後のはじけの頭から数 ms かけて立ち上げる（はじけの山に重ねて山を高くしない）
                let tail = if t >= 3.0 * gap {
                    let u = t - 3.0 * gap;
                    (0.2 + 0.55 * m::exp(-u / 0.09)) * (1.0 - m::exp(-u / 0.004))
                } else {
                    0.0
                };
                let raw = c.noise.next();
                let lo = c.drum.filt.process(raw).bp;
                let hi = c.drum.filt2.process(raw).bp;
                let n = (lo * 0.45 + hi * 0.45) * burst + (lo * 0.9 + hi * 0.4) * tail;
                n * 5.5 * (0.6 + 0.4 * vv)
            }
            tone::HAT => {
                // 808 系：金属的な矩形波 6 つにノイズを足し、2 本のバンドパス（約 7.5kHz と約 10.5kHz。強く叩くほど
                // 高いほうが多い）に並べて通してから、ハイパスで仕上げる。頭の 10ms ほどを持ち上げて（2 段の減衰）、
                // 短い `decay`（クローズ）の歯切れをよくする
                let x = metal(&mut ph[..6], 2.4 * (1.0 + 0.02 * d0), sr) * (0.5 + 0.5 * vv)
                    + c.noise.next() * 0.45;
                let tick = if t < 0.0015 {
                    c.noise.next() * 0.3 * vv
                } else {
                    0.0
                };
                let lo = c.drum.filt.process(x).bp;
                let hi = c.drum.filt2.process(x).bp;
                let y = c
                    .drum
                    .filt3
                    .process(lo * 0.8 + hi * (0.4 + 0.6 * vv) + tick)
                    .hp;
                y * (0.75 + 0.25 * m::exp(-t / 0.008)) * 2.0
            }
            tone::SNARE => {
                // 胴：膜のモード 4 本（約 185Hz から。高いモードほど早く消える）。
                // 響き線：広い帯域（約 1.5〜9kHz）と高い帯域（約 6kHz。強く叩くほど多い）の 2 本のノイズを、
                // 頭の速い減衰＋胴に合わせた減衰＋残り（長さは `decay`）で動かす。
                // 弱く叩くと胴が控えめで響き線が勝つ（ゴーストノート）
                let f1 = 185.0 * (1.0 + 0.5 * m::exp(-t / 0.01)) * (1.0 + 0.04 * d0);
                let amp = [0.8, 0.4, 0.22, 0.15];
                let dec = [0.07, 0.045, 0.03, 0.022];
                let mut body = 0.0;
                for i in 0..4 {
                    body +=
                        sine(&mut ph[3 + i], f1 * MEMBRANE[i], sr) * amp[i] * m::exp(-t / dec[i]);
                }
                let raw = c.noise.next();
                let wide = c.drum.filt2.process(c.drum.filt.process(raw).hp).lp;
                let sizzle = c.drum.filt3.process(raw).bp;
                let wenv = 0.4 * m::exp(-t / 0.012) + 0.35 * m::exp(-t / 0.07) + 0.25;
                let wires = (wide * 0.85 + sizzle * (0.25 + 0.45 * vv))
                    * wenv
                    * (0.75 + 0.25 * vv)
                    * (1.0 + 0.1 * d1);
                let click = if t < 0.0015 { raw * 0.3 * vv } else { 0.0 };
                m::tanh(body * (0.55 + 0.45 * vv) + wires * 0.9 + click)
            }
            tone::TIMPANI => {
                let n = c.noise.next();
                c.drum
                    .timp
                    .tick(ParamView::of::<Timpani>(&c.params), freq, n, sr)
            }
            tone::TOM => {
                // 膜のモード 3 本（基本・約 1.59 倍・約 2.14 倍。高いほど早く消え、強く叩くほど大きい）に、
                // ローパスを通したノイズの「どすっ」を頭に足す（ローパスを通すので、鳴らし直しでも跳ばない）
                let f = freq * (1.0 + 1.0 * m::exp(-t / 0.05)) * (1.0 + 0.03 * d0);
                let v1 = sine(&mut ph[3], f * MEMBRANE[0], sr);
                let v2 = sine(&mut ph[4], f * MEMBRANE[1], sr) * m::exp(-t / 0.04);
                let v3 = sine(&mut ph[5], f * MEMBRANE[2], sr) * m::exp(-t / 0.025);
                let thump = c.drum.filt.process(c.noise.next()).lp * m::exp(-t / 0.03);
                m::tanh(
                    (v1 + v2 * (0.15 + 0.2 * vv)
                        + v3 * (0.06 + 0.12 * vv)
                        + thump * (0.5 + 0.8 * vv))
                        * 1.3,
                )
            }
            tone::CYMBAL => {
                // クラッシュ：金属成分にノイズを混ぜ、高い帯域（ハイパス）と低い帯域（約 3.5kHz）に分ける。
                // 高い帯域を先に減らす（高い部分音ほど早く消える）。強く叩くほど金属成分が多い
                let x = metal(&mut ph[..6], 1.7 * (1.0 + 0.02 * d0), sr) * (0.6 + 0.4 * vv)
                    + c.noise.next() * 0.3;
                let hi = c.drum.filt.process(x).hp;
                let lo = c.drum.filt2.process(x).bp;
                hi * (0.5 + 0.5 * m::exp(-t / 0.4)) * 1.5 + lo * 0.35
            }
            tone::KICK808 => {
                // はじめだけ少し高く（強く叩くほど深く）、あとは鳴らした高さで長く伸びる。
                // 鳴らし直しでプチノイズにならないよう、クリックは足さない
                let f =
                    freq * (1.0 + 2.0 * (0.4 + 0.6 * vv) * m::exp(-t / 0.03)) * (1.0 + 0.01 * d0);
                m::tanh(sine(&mut ph[3], f, sr) * 2.0)
            }
            tone::RIM => {
                // 808 系のリム：2 つの共振（約 455Hz と約 1.67kHz。すぐ消える）にハイパスを通したクリック
                let a = sine(&mut ph[3], 455.0 * (1.0 + 0.02 * d0), sr) * m::exp(-t / 0.018);
                let b = sine(&mut ph[4], 1667.0, sr) * m::exp(-t / 0.009);
                let click =
                    c.drum.filt.process(c.noise.next()).hp * m::exp(-t / 0.0015) * (0.3 + 0.5 * vv);
                m::tanh(((a * 0.8 + b * 0.6) * (0.7 + 0.5 * vv) * 1.6 + click) * 2.5)
            }
            tone::COWBELL => {
                // 808 系のカウベル：540Hz と 800Hz の矩形波をバンドパス（約 1kHz）に通し、低域を切る。
                // 頭の速い減衰と、`decay` で決まる残りの 2 段
                let x = (square(&mut ph[0], 540.0 * (1.0 + 0.01 * d0), sr)
                    + square(&mut ph[1], 800.0 * (1.0 + 0.01 * d0), sr))
                    * 0.5;
                let y = c.drum.filt2.process(c.drum.filt.process(x).bp).hp;
                y * (0.55 * m::exp(-t / 0.012) + 0.45) * (0.7 + 0.3 * vv) * 2.8
            }
            tone::SHAKER => {
                // 高い帯域（約 7kHz のバンドパスとハイパス）のノイズ。立ち上がりを数 ms 丸めて、
                // 振った粒が当たる柔らかい頭にする
                let y = c
                    .drum
                    .filt2
                    .process(c.drum.filt.process(c.noise.next()).bp)
                    .hp;
                y * (1.0 - m::exp(-t / (0.0025 * (1.0 + 0.3 * d0)))) * (0.6 + 0.4 * vv) * 2.4
            }
            tone::TAMBOURINE => {
                // 高い金属成分（鈴）とノイズを高い帯域に通し、間隔のずれた 3 回のバーストで鳴らしてから、
                // 鈴の残り（長さは `decay`）を引く
                let x =
                    metal(&mut ph[..6], 4.3 * (1.0 + 0.02 * d0), sr) * 0.6 + c.noise.next() * 0.5;
                let y = c.drum.filt2.process(c.drum.filt.process(x).bp).hp;
                let gap = 0.012 * (1.0 + 0.3 * d0);
                let burst = if t < 3.0 * gap {
                    let i = ((t / gap) as usize).min(2);
                    let g = [1.0, 0.7 + 0.1 * d1, 0.5 + 0.1 * d2][i];
                    g * m::exp(-(t % gap) / 0.004)
                } else {
                    0.0
                };
                y * (burst + 0.35) * (0.6 + 0.4 * vv) * 3.0
            }
            tone::RIDE => {
                // ライド：クラッシュより低い比の金属成分（ノイズは控えめ）の高い帯域を、ゆっくり減らす。
                // ベル（非整数比のサイン波 3 本。強く叩くほど大きい）と、撥の当たりの短い高域を足す
                let x = metal(&mut ph[..6], 1.31 * (1.0 + 0.02 * d0), sr) * (0.6 + 0.4 * vv)
                    + c.noise.next() * 0.12;
                // ハイパスを 2 段（24dB/オクト）にして、低い比の矩形波の低い倍音を抑える（低い所はベルに任せる）
                let hi = c.drum.filt2.process(c.drum.filt.process(x).hp).hp;
                let bell = (sine(&mut ph[6], 742.0, sr)
                    + sine(&mut ph[7], 742.0 * 1.51, sr) * 0.6
                    + sine(&mut ph[8], 742.0 * 2.27, sr) * 0.4)
                    * 0.5
                    * (0.015 + 0.045 * vv)
                    * m::exp(-t / 0.9);
                let ping = c.drum.filt3.process(c.noise.next()).bp * m::exp(-t / 0.004) * 0.3 * vv;
                (hi * (0.7 + 0.3 * m::exp(-t / 0.6)) * 1.4 + bell + ping) * 1.6
            }
            _ => 0.0,
        };
        (v, v)
    }
}

/// ドラム（`@5`〜`@11`・`@21`〜`@25`）とティンパニ（`@19`）のトラックの状態。ほかの音色では使わない。
///
/// 何のためにあるか：ドラムだけが使う状態を `Channel` の中で 1 つにまとめ、どの項目がドラムのものかを
/// 型で分かるようにする。叩き始めの共通の部分（[`DrumState::strike`]）もここに置く。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct DrumState {
    /// ドラムのフィルター（クラップ・ハット・スネア・シンバルのノイズの帯域、キックのクリック）。
    /// 係数は音色を選んだときに決める（`set_tone`）。
    pub(in crate::synth::va::engine) filt: Svf,
    /// 2 つ目のフィルター（音色ごとに役目が違う。スネアの響き線の高域を丸める、ハットの高いほうの帯域など）。
    pub(in crate::synth::va::engine) filt2: Svf,
    /// 3 つ目のフィルター（スネアの高い響き線の帯域、ハットの仕上げのハイパスなど）。
    /// 係数は 3 つとも音色を選んだときに決める（`synth_impl.rs` の `set_tone`）。
    pub(in crate::synth::va::engine) filt3: Svf,
    /// 同じチョークの番号（`%choke`）のほかのトラックが叩かれ、止めている途中か。叩き直すと消える。
    /// 止め方（約 10ms で 0 へ）は `mono.rs` の `step_amp`。
    pub(in crate::synth::va::engine) choked: bool,
    /// 叩いた強さ（`v` を 0〜1 にしたもの）。音量だけでなく明るさ・クリック・降下の深さに効かせる。
    pub(in crate::synth::va::engine) vel: f32,
    /// 叩くたびのばらつき（−1〜1 の乱数に `humanize` を掛けたもの。0 のときは常に 0 で毎回同じ音）。
    pub(in crate::synth::va::engine) var: [f32; 3],
    /// ティンパニ（`@19`）の共振器。モード 8 本分の状態（約 0.2KB）を `Channel` に直接置くとスタックに
    /// 置かれる大きさが増えるので、作るときにヒープに置く（`render` の中では確保しない）。
    pub(in crate::synth::va::engine) timp: Box<Timpani>,
    /// ティンパニで最後に叩いた鍵盤（違う高さに移ったら共振器を空にする）。
    pub(in crate::synth::va::engine) timp_key: u8,
}

impl DrumState {
    pub(in crate::synth::va::engine) fn new() -> Self {
        DrumState {
            filt: Svf::default(),
            filt2: Svf::default(),
            filt3: Svf::default(),
            choked: false,
            vel: 1.0,
            var: [0.0; 3],
            timp: Box::default(),
            timp_key: u8::MAX,
        }
    }

    /// 叩いた強さとばらつきを決める（ドラム・ティンパニで共通）。`vel` は `v`（0〜15）、
    /// `humanize` は 0〜100。乱数は `var` の順に 1 つずつ引く（引く数と順番は音に効くので変えない）。
    pub(in crate::synth::va::engine) fn strike(&mut self, vel: u8, humanize: f32, rng: &mut Noise) {
        self.vel = vel.min(15) as f32 / 15.0;
        let h = humanize / 100.0;
        for v in &mut self.var {
            *v = rng.next() * h;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 矩形波 1 本を `n` サンプル作る（`blep` が偽なら段差のままの素朴な形）。
    fn wave(hz: f32, sr: f32, n: usize, blep: bool) -> Vec<f32> {
        let mut ph = 0.0;
        (0..n)
            .map(|_| {
                if blep {
                    square(&mut ph, hz, sr)
                } else {
                    let v = if ph < 0.5 { 1.0 } else { -1.0 };
                    dsp::advance(&mut ph, hz / sr);
                    v
                }
            })
            .collect()
    }

    /// 本来の倍音（奇数倍、ナイキストまで）の外にある力の割合（dB）。ハン窓の素朴な DFT で測る。
    fn alias_db(x: &[f32], hz: f64, sr: f64) -> f64 {
        use std::f64::consts::PI;
        let n = x.len();
        let res = sr / n as f64;
        let (mut total, mut outside) = (0.0, 0.0);
        for k in 1..n / 2 {
            let f = k as f64 * res;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let w = 0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos();
                let a = 2.0 * PI * (k * i) as f64 / n as f64;
                re += *v as f64 * w * a.cos();
                im -= *v as f64 * w * a.sin();
            }
            let e = re * re + im * im;
            total += e;
            let h = f / hz;
            let odd = h.round() as i64 % 2 == 1;
            if !(odd && ((h - h.round()) * hz).abs() <= 3.0 * res) {
                outside += e;
            }
        }
        10.0 * (outside / total).log10()
    }

    /// 金属の音（ハット・シンバル・ライドなど）の矩形波は PolyBLEP で作り、折り返しが段差のままの形より
    /// ずっと小さい（ハットの一番高い 1 本 800Hz × 2.4 の近くで、素朴な形の約 -15dB に対して約 -29dB）。
    #[test]
    fn square_aliases_much_less_than_a_naive_one() {
        let (hz, sr, n) = (1920.0 * 1.003, 48_000.0, 4_800);
        let naive = alias_db(&wave(hz, sr, n, false), f64::from(hz), f64::from(sr));
        let blep = alias_db(&wave(hz, sr, n, true), f64::from(hz), f64::from(sr));
        assert!(
            blep < -25.0 && blep < naive - 10.0,
            "blep {blep} naive {naive}"
        );
    }
}
