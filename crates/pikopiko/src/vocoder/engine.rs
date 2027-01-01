//! ボコーダーの本体。

use super::biquad::{Biquad, Coef};
use super::config::{VocoderConfig, VocoderError, GATE_OFF_DB};
use pikopiko_runtime::kit::m;

/// 1 つの帯域。分析側（モジュレーター）と合成側（キャリア）のフィルターを、それぞれ 2 段重ねて切れ味を上げる。
/// 合成側の中心周波数は `formant` の半音だけずらす（0 なら分析側と同じ）。
#[derive(Clone, Debug)]
struct Band {
    /// 分析側の係数。
    coef: Coef,
    /// 合成側の係数（分析側の中心周波数を `formant` だけずらし、幅は同じ）。
    syn_coef: Coef,
    ana: [Biquad; 2],
    syn: [Biquad; 2],
    /// 分析信号の 2 乗を 2 段で平滑化した値（平方根が実効値）。キャリアと同じく実効値にするのは、
    /// 声も倍音の位相がそろっていて、整流の平均では高い帯域の強さを小さく見積もるため。
    smooth: [f32; 2],
    /// 平滑化の係数。`smooth_hz` と中心周波数の半分の小さいほう（低い帯域で、整流した信号に残る
    /// 中心周波数の 2 倍の波打ちが包絡に乗らないように）。
    sm: f32,
    env: f32,
    /// キャリアのこの帯域の 2 乗を 2 段で平滑化した値（平方根が実効値＝平坦化の分母）。
    /// 整流の平均ではなく実効値にするのは、倍音の位相がそろったキャリア（鋸歯状波など）は高い帯域で
    /// パルス状になり、整流の平均が実効値より大きく下がる（高い帯域ほど持ち上げすぎる）ため。
    car: [f32; 2],
    /// 合成側の量（`emphasis` による傾きと `taper_hz` による高域の減衰）。奇数番目の帯域は負にして極性を反転する
    /// （2 段の帯域通過は隣の帯域との境で位相がほぼ逆になり、反転しないと境の成分が打ち消し合う）。
    gain: f32,
}

/// チャンネルボコーダー。`process` は確保しない。
#[derive(Clone, Debug)]
pub struct Vocoder {
    cfg: VocoderConfig,
    bands: Vec<Band>,
    hp_coef: Coef,
    hp: [Biquad; 2],
    /// 子音の包絡線（高域の強さの追従）と、子音用の決定的なノイズの状態。
    /// 子音のノイズを高域に絞るフィルター（モジュレーターの高域抜き出しと同じカットオフ）。
    noise_hp: [Biquad; 2],
    hi_smooth: f32,
    hi_env: f32,
    /// 低域（1.2kHz 以下）の強さ。有声音のときは子音のノイズを減らすのに使う。
    lo_lp: f32,
    lo_env: f32,
    lo_k: f32,
    noise: u32,
    sm: f32,
    atk: f32,
    rel: f32,
    /// キャリアの強さの平滑化の係数（`CARRIER_FOLLOW_MS`）。
    cf: f32,
    /// キャリアの帯域の強さの実効値（前のサンプルの値。`flatten` 0 の分母）。
    car_all: f32,
    /// 原音の音量合わせ（`dry` が 0 より大きいときだけ使う）：ボコーダーの音と原音の 2 乗の平均と、
    /// 原音に掛ける倍率。[`Vocoder::process_sample`] の説明を参照。
    wet_ms: f32,
    dry_ms: f32,
    dry_match: f32,
    level_k: f32,
    match_k: f32,
    /// ノイズゲートのしきい値の 2 乗（振幅の 2 乗）。0 ならゲートなし（`gate_db` が -120）。
    gate_thr2: f32,
    /// 原音全体の強さ（ゲートの判定用。2 乗の平滑化と、立ち上がり・立ち下がり付きの実効値）。
    gate_ms: f32,
    gate_env: f32,
}

/// ノイズゲートの柔らかい切り替え：強さ `env`（実効値）としきい値の 2 乗 `thr2` から、掛ける倍率を求める。
/// しきい値ちょうどで 0.5（-6dB）、十分に強ければ 1、弱いほど (env/しきい値)^2 で下がる。
/// 段差がないので、強さがしきい値の前後を行き来しても開け閉めの音（チャタリング）が出ない。
#[inline]
fn gate_gain(env: f32, thr2: f32) -> f32 {
    let e2 = env * env;
    e2 / (e2 + thr2)
}

/// ソフトクリップ：絶対値 `SOFT_KNEE` まではそのまま、その上は tanh でなめらかに ±1 に収める
/// （つなぎ目で値も傾きも連続）。
#[inline]
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= SOFT_KNEE {
        x
    } else {
        let room = 1.0 - SOFT_KNEE;
        (SOFT_KNEE + room * m::tanh((a - SOFT_KNEE) / room)).copysign(x)
    }
}

/// 同じ係数の 2 段を直列に通す。
#[inline]
fn cascade(st: &mut [Biquad; 2], c: &Coef, x: f32) -> f32 {
    let y = st[0].tick(c, x);
    st[1].tick(c, y)
}

/// 高域の包絡線（絶対値の平均）から、一様なノイズの大きさへの換算（実効値をそろえる）。
const HISS_SCALE: f32 = 2.2;
/// 低域の強さを高域の強さの何倍として、有声音の判定に使うか。
const VOICED_REJECT: f32 = 4.0;

/// 自動の Q のとき、帯域の幅を帯域の間隔（オクターブ）の何倍にするか。
/// 奇数帯域の極性の反転と合わせて、帯域の和の凸凹がいちばん小さくなる値（帯域 8〜64 で 2dB 以内）。
const AUTO_WIDTH: f32 = 1.4;

/// キャリアの帯域の強さを追う平滑化の時間（ms、1 段あたり）。キャリア自身のゆっくりしたうなり
/// （SuperSaw のゆらぎ）まで平らにしないよう遅めにし、音の切り替わりには追いつく長さ。
const CARRIER_FOLLOW_MS: f32 = 15.0;
/// 平坦化の分母の下限（-60dB）。ほぼ無音のキャリアの帯域を持ち上げすぎない。
const CARRIER_FLOOR: f32 = 1e-3;

/// ソフトクリップがかかり始める絶対値（約 -1.9dBFS）。
const SOFT_KNEE: f32 = 0.8;

/// 原音の音量合わせで、大きさを測る時間（ms）。声の音節より長く、曲の盛り上がりより短い。
const LEVEL_MS: f32 = 80.0;
/// 原音に掛ける倍率を動かす速さ（ms）。速すぎると音節ごとに倍率が揺れて原音が波打つ。
const MATCH_MS: f32 = 50.0;
/// 原音がこれより小さい（2 乗の平均）ときは倍率を動かさない（無音の間に倍率が暴れないように）。
const SILENT_MS: f32 = 1e-8;
/// 原音に掛ける倍率の上限（+60dB）。キャリアが極端に小さいときの保険。
const MATCH_MAX: f32 = 1000.0;

/// 子音のノイズ（と子音の検出）の高域通過のカットオフ。帯域の上限より高くしない：
/// 帯域がないところにだけノイズが浮いて、キャリアに紛れず「シュッ」と別に聞こえるため。
fn hiss_cutoff(cfg: &VocoderConfig) -> f32 {
    cfg.sibilance_freq.min(cfg.freq_high * 0.8)
}

/// 周波数（Hz）で決める 1 次の平滑化の係数。
fn smoothing(hz: f32, sample_rate: f32) -> f32 {
    1.0 - m::exp(-2.0 * std::f32::consts::PI * hz / sample_rate)
}

fn one_pole(ms: f32, sample_rate: f32) -> f32 {
    1.0 - m::exp(-1.0 / (ms * 0.001 * sample_rate))
}

impl Vocoder {
    /// 設定を確かめて作る。
    pub fn new(cfg: VocoderConfig) -> Result<Self, VocoderError> {
        cfg.validate()?;
        let n = cfg.bands;
        let ratio = m::powf(cfg.freq_high / cfg.freq_low, 1.0 / (n as f32 - 1.0));
        let shift = cfg.formant_ratio();
        let design = |hz: f32| {
            if cfg.q == 0.0 {
                Coef::band_pass_octaves(cfg.sample_rate, hz, AUTO_WIDTH * m::log2(ratio))
            } else {
                Coef::band_pass(cfg.sample_rate, hz, cfg.q)
            }
        };
        let bands = (0..n)
            .map(|i| {
                let hz = cfg.freq_low * m::powf(ratio, i as f32);
                let syn_hz = hz * shift;
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                Band {
                    coef: design(hz),
                    syn_coef: design(syn_hz),
                    ana: [Biquad::default(); 2],
                    syn: [Biquad::default(); 2],
                    smooth: [0.0; 2],
                    sm: smoothing(cfg.smooth_hz.min(hz * 0.5), cfg.sample_rate),
                    env: 0.0,
                    car: [0.0; 2],
                    gain: sign
                        * m::powf(10.0, cfg.emphasis * m::log2(syn_hz / 1000.0) / 20.0)
                        * if cfg.taper_hz > 0.0 && syn_hz > cfg.taper_hz {
                            cfg.taper_hz / syn_hz
                        } else {
                            1.0
                        },
                }
            })
            .collect();
        Ok(Vocoder {
            hp_coef: Coef::high_pass(cfg.sample_rate, hiss_cutoff(&cfg), 0.707),
            hp: [Biquad::default(); 2],
            noise_hp: [Biquad::default(); 2],
            hi_smooth: 0.0,
            hi_env: 0.0,
            lo_lp: 0.0,
            lo_env: 0.0,
            lo_k: 1.0 - m::exp(-2.0 * std::f32::consts::PI * 1200.0 / cfg.sample_rate),
            noise: 0x9E37_79B9,
            sm: smoothing(cfg.smooth_hz, cfg.sample_rate),
            atk: one_pole(cfg.attack_ms, cfg.sample_rate),
            rel: one_pole(cfg.release_ms, cfg.sample_rate),
            cf: one_pole(CARRIER_FOLLOW_MS, cfg.sample_rate),
            car_all: 0.0,
            wet_ms: 0.0,
            dry_ms: 0.0,
            dry_match: 0.0,
            level_k: one_pole(LEVEL_MS, cfg.sample_rate),
            match_k: one_pole(MATCH_MS, cfg.sample_rate),
            gate_thr2: if cfg.gate_db > GATE_OFF_DB {
                m::powf(10.0, cfg.gate_db / 10.0)
            } else {
                0.0
            },
            gate_ms: 0.0,
            gate_env: 0.0,
            bands,
            cfg,
        })
    }

    /// 決定的なノイズ（xorshift32、-1〜1）。
    #[inline]
    fn next_noise(&mut self) -> f32 {
        let mut x = self.noise;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise = x;
        x as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// 設定。
    pub fn config(&self) -> &VocoderConfig {
        &self.cfg
    }

    /// 内部の状態（フィルター・包絡線）を 0 に戻す。
    pub fn reset(&mut self) {
        for b in &mut self.bands {
            b.ana.iter_mut().for_each(Biquad::reset);
            b.syn.iter_mut().for_each(Biquad::reset);
            b.env = 0.0;
            b.smooth = [0.0; 2];
            b.car = [0.0; 2];
        }
        self.car_all = 0.0;
        self.wet_ms = 0.0;
        self.dry_ms = 0.0;
        self.dry_match = 0.0;
        self.gate_ms = 0.0;
        self.gate_env = 0.0;
        self.hp.iter_mut().for_each(Biquad::reset);
        self.noise_hp.iter_mut().for_each(Biquad::reset);
        self.hi_smooth = 0.0;
        self.hi_env = 0.0;
        self.lo_lp = 0.0;
        self.lo_env = 0.0;
        self.noise = 0x9E37_79B9;
    }

    /// 1 サンプル処理する。
    ///
    /// `dry` が 0 より大きいときは、原音（モジュレーター）の大きさをボコーダーの音の大きさにそろえてから混ぜる。
    /// ボコーダーの音の大きさは `flatten`・`gain`・`emphasis`・キャリアで変わり（`flatten` を下げると原音より
    /// 数十 dB 小さいこともある）、そのまま混ぜると `dry` の値と聞こえる割合が合わないため。一般的なボコーダーの
    /// Dry/Wet と同じく、`dry = 0.5` で両方が同じくらいに聞こえ、`dry` を動かしても出力の大きさはほぼ変わらない
    /// （出力の大きさはボコーダーの音で決まる）。大きさは約 80ms の 2 乗の平均で測り、倍率は約 50ms かけて動かす。
    /// 原音が無音の間は倍率を保つ。`dry = 0` の出力は音量合わせを入れる前と同じ。
    #[inline]
    pub fn process_sample(&mut self, modulator: f32, carrier: f32) -> f32 {
        let mut sum = 0.0;
        let mut car_sq = 0.0;
        let fl = self.cfg.flatten;
        let gated = self.gate_thr2 > 0.0;
        // 平坦化の分母のうち、キャリア全体の強さの分（`flatten` 0 の側）
        let all = (1.0 - fl) * self.car_all;
        for b in &mut self.bands {
            let m = cascade(&mut b.ana, &b.coef, modulator);
            b.smooth[0] += b.sm * (m * m - b.smooth[0]);
            b.smooth[1] += b.sm * (b.smooth[0] - b.smooth[1]);
            let level = b.smooth[1].sqrt();
            let k = if level > b.env { self.atk } else { self.rel };
            b.env += k * (level - b.env);
            let c = cascade(&mut b.syn, &b.syn_coef, carrier);
            b.car[0] += self.cf * (c * c - b.car[0]);
            b.car[1] += self.cf * (b.car[0] - b.car[1]);
            car_sq += b.car[1];
            // キャリアを実効値 1 に平らにしてからモジュレーターの強さを掛ける
            let den = (all + fl * b.car[1].sqrt()).max(CARRIER_FLOOR);
            let gate = if gated {
                gate_gain(b.env, self.gate_thr2)
            } else {
                1.0
            };
            sum += c / den * b.env * b.gain * gate;
        }
        self.car_all = (car_sq / self.bands.len() as f32).sqrt();
        let hi = cascade(&mut self.hp, &self.hp_coef, modulator);
        // 子音：声の高域そのものは通さない（有声音の高い倍音が声の高さの笛のように鳴るため）。
        // 高域の強さだけを取り出し、自分で作るノイズに掛ける
        self.hi_smooth += self.sm * (hi.abs() - self.hi_smooth);
        let k = if self.hi_smooth > self.hi_env {
            self.atk
        } else {
            self.rel
        };
        self.hi_env += k * (self.hi_smooth - self.hi_env);
        // 有声音（低域が強い）のときはノイズを減らし、息だけの子音（低域が弱い）で出す
        self.lo_lp += self.lo_k * (modulator - self.lo_lp);
        self.lo_env += self.sm * (self.lo_lp.abs() - self.lo_env);
        let voiced_gate = self.hi_env / (self.hi_env + VOICED_REJECT * self.lo_env + 1e-9);
        let raw = self.next_noise();
        let shaped = cascade(&mut self.noise_hp, &self.hp_coef, raw);
        let mut hiss = shaped * self.hi_env * voiced_gate * HISS_SCALE;
        if gated {
            hiss *= gate_gain(self.hi_env, self.gate_thr2);
        }
        let wet = (sum + hiss * self.cfg.sibilance) * self.cfg.gain;
        let out = if self.cfg.dry > 0.0 {
            self.wet_ms += self.level_k * (wet * wet - self.wet_ms);
            self.dry_ms += self.level_k * (modulator * modulator - self.dry_ms);
            if self.dry_ms > SILENT_MS {
                let target = (self.wet_ms / self.dry_ms).sqrt().min(MATCH_MAX);
                self.dry_match += self.match_k * (target - self.dry_match);
            }
            let mut dry = modulator * self.dry_match * self.cfg.dry;
            if gated {
                // 原音全体の強さ（帯域の包絡と同じ平滑化と立ち上がり・立ち下がり）でゲートする
                self.gate_ms += self.sm * (modulator * modulator - self.gate_ms);
                let level = self.gate_ms.sqrt();
                let k = if level > self.gate_env {
                    self.atk
                } else {
                    self.rel
                };
                self.gate_env += k * (level - self.gate_env);
                dry *= gate_gain(self.gate_env, self.gate_thr2);
            }
            wet * (1.0 - self.cfg.dry) + dry
        } else {
            wet
        };
        let out = if self.cfg.soft_clip {
            soft_clip(out)
        } else {
            out
        };
        // 非正規化数と NaN の持ち越しを防ぐ
        if out.is_finite() {
            out
        } else {
            0.0
        }
    }

    /// 列を処理して `out` に書く。処理する長さは 3 つのうち最短（残りの `out` は変えない）。確保しない。
    /// 戻り値は処理したサンプル数。
    pub fn process(&mut self, modulator: &[f32], carrier: &[f32], out: &mut [f32]) -> usize {
        let n = modulator.len().min(carrier.len()).min(out.len());
        for i in 0..n {
            out[i] = self.process_sample(modulator[i], carrier[i]);
        }
        self.flush_denormals();
        n
    }

    /// 列を処理して新しい `Vec` で返す（長さは短いほう）。
    pub fn render(&mut self, modulator: &[f32], carrier: &[f32]) -> Vec<f32> {
        let n = modulator.len().min(carrier.len());
        let mut out = vec![0.0; n];
        self.process(modulator, carrier, &mut out);
        out
    }

    fn flush_denormals(&mut self) {
        for b in &mut self.bands {
            if b.env < 1e-20 {
                b.env = 0.0;
            }
            for c in b.smooth.iter_mut().chain(&mut b.car) {
                if *c < 1e-20 {
                    *c = 0.0;
                }
            }
        }
        for c in [
            &mut self.wet_ms,
            &mut self.dry_ms,
            &mut self.gate_ms,
            &mut self.gate_env,
        ] {
            if *c < 1e-20 {
                *c = 0.0;
            }
        }
    }
}
