//! `va` 音源(バーチャルアナログ)。鋸歯状波・スーパーソウ・フィルター・サイドチェイン・
//! ドラムの合成・リバーブ・ディレイ・リミッターを持つ、シンセ音楽向けの音源（最初の用途はトランス）。
//!
//! 1 トラックの音の流れ：発振器（＋2 つ目の発振器・和音の音・弓のノイズ）→ フィルター（`VoiceFilter`）
//! → 共有の音作り（フォルマント → 弦楽器の胴の共鳴 → 歪み、`VaSynth::shape`）→ サブオシレーター
//! → 音量（エンベロープ・`v`・`gain`・LFO）→ トラックのエフェクト（`fx::FxChain`）→ パン・サイドチェイン・送り。
//!
//! ファイルの分け方：このファイルは音源の顔（音色の番号 `tone`・パラメータの番号 `param` と一覧・
//! `VA`・`VaSynth` と `Synth` の実装・余韻の見積もり）だけを持ち、音作りの部品は次に分ける。
//! 発振器 `osc`、フィルターとフォルマント `filter`、変調（LFO）`mods`、音程のつなぎ `pitch`、
//! 弦楽器の部品 `strings`、和音 `poly`、トラックの状態 `channel`、1 サンプルを作る処理 `voice`、ドラムの合成 `drums`。
//! エフェクトは `super::fx`（トラック・マスター・センド）。
//!
//! 和音には 2 つの形がある。既定のパラフォニックは、2 音目から先の発振器だけを `ChordSlot` に持ち、
//! エンベロープとフィルターをトラックで共有する（パッド・コードスタブ向けで軽い）。`%poly=1` の
//! ポリフォニックは、音ごとに `PolyVoice` がエンベロープとフィルターを持ち、和音の音が別々に始まり・
//! 消える（重音・ディヴィジ・ピアノ向け）。新しいパラメータは既定値で今までの音を 1 サンプルも変えない
//! （`tests/va_determinism.rs` のハッシュが見張る）。

use crate::synth::va::dsp::{self, Lfo, Noise, Svf};
use crate::synth::va::fx::send::{self, Chorus, SendBus, SendCtx, Sends};
use crate::synth::va::fx::{drive, granular, FxChain, Params};
use crate::synth::va::m;
use crate::synth::va::sample::{DrumSample, SampleError};
use crate::synth::{OptionInfo, ParamInfo, Scope, Synth, SynthConfig, SynthSpec, ToneInfo};

// 1 トラックの音作りの部品。どれもこのモジュールの中だけで使う（公開するのは `VaSynth`・`VA`・
// `tone`・`param`）。部品どうしは、このファイルの `use` を通して名前を共有する。
mod additive;
mod channel;
mod drums;
mod env;
mod filter;
mod fmx;
mod mods;
mod mono;
mod osc;
mod pitch;
mod poly;
mod seqmod;
mod shared;
mod state;
mod strings;
mod voice;
mod wavetable;

use additive::*;
use channel::*;
use env::*;
use filter::*;
pub(crate) use fmx::dx7_carrier_mask;
use fmx::*;
use mods::*;
use osc::*;
use pitch::*;
use poly::*;
use seqmod::*;
use shared::*;
use state::*;
use strings::*;
use wavetable::{warp, UserWave, Wavetables, COLS as WT_COLS, TABLES as WT_TABLES};

/// `cutoff` の目盛りから周波数への換算（トラックのエフェクトの EQ・ディレイのローカットも使う）。
pub(crate) use filter::cutoff_hz;

mod ids;
mod spec;

/// 音色の番号（`@n`）とパラメータの番号（`%名前` の内部番号）。
pub use ids::{param, tone};
/// `va` 音源の説明（`#synth va`）。
pub use spec::VA;
use spec::{PARAMS, UNPITCHED_TONES};

/// トラックで鳴っている音の高さ（Hz、低い順ではなく鳴らした順。最大 8）。グラニュラーの `gr_voices` が読む。
fn grain_voices(c: &Channel) -> ([f32; 8], usize) {
    let mut out = [0.0f32; 8];
    let mut n = 0;
    if c.poly_active {
        for v in &c.poly {
            if v.is_active() && v.gate && n < out.len() {
                out[n] = v.freq;
                n += 1;
            }
        }
    } else {
        out[0] = c.freq;
        n = 1;
        for s in &c.chord {
            if s.is_active() && s.target > 0.0 && n < out.len() {
                out[n] = s.freq;
                n += 1;
            }
        }
    }
    (out, n)
}

/// `bus` で送り先にできるトラックの数（`audible` のビットと同じ 32）。
const BUS_TRACKS: usize = 32;

/// サンプラー（`@14`）に登録できる録音の数。
pub const SAMPLE_SLOTS: usize = 8;

/// シマー 100 のときに、余韻の見積もりに足す秒数。
const SHIMMER_TAIL_SECS: f32 = 4.0;

/// 余韻(`Synth::tail_frames`)の上限(秒)。
const MAX_TAIL_SECS: f32 = 20.0;

/// フィルターの係数を更新する間隔(サンプル)。
pub(crate) const FILTER_UPDATE: u32 = 16;

/// プチノイズ対策の、途切れた音を 0 に戻す時定数(秒)。
const DECLICK_SECS: f32 = 0.002;
/// 矩形波・ランダムの LFO をなめらかにする時定数(秒)。
const LFO_SLEW_SECS: f32 = 0.001;
/// 表情（`expr`）の音量を、段から段へなめらかにつなぐ時間（秒）。`%expr=値,音長` の段（数十 ms）より
/// 短く、段ごとの音量の跳ね（ジッパーノイズ）が聞こえない長さ。
const EXPR_SLEW_SECS: f32 = 0.01;
/// サイドチェインの音量の変化の角(沈み終わり・戻り始め)を丸める時間の、沈む時間(`duck_attack`)に対する比。
const DUCK_SMOOTH_RATIO: f32 = 0.8;

/// `va` 音源の実体。
pub struct VaSynth {
    sample_rate: f32,
    seeds: Vec<u32>,
    channels: Vec<Channel>,
    /// トラックごとのインサートのエフェクト（`channels` と同じ数）。
    fx: Vec<FxChain>,
    /// 音源全体のパラメータの値（音源全体のものだけを使う）。
    synth_params: [u32; param::COUNT],
    /// パラメータの値と録音の世代。書くたびに進め、エフェクトが `update` を飛ばしてよいかの
    /// 判断に使う（`Params::with_gen`）。
    fx_gen: u32,
    bpm: f32,
    duck: f32,
    /// サイドチェインが沈んでいく途中か(キックが鳴った直後)。
    duck_attack: bool,
    /// `duck` の角を丸めた値。実際に音量にかけるのはこちら。
    duck_smooth: f32,
    /// センド（ディレイ・リバーブ・コーラス）。全トラックから送られた音を受けて戻りを返す。
    sends: SendBus,
    /// マスターの仕上げ（重低音 → サチュレーション → リミッター）。
    master_fx: FxChain,
    /// ドラムの音色ごとの録音（`tone::KICK` からの添字）。`None` なら合成する。
    drum_samples: [Option<DrumSample>; DRUM_TONES],
    /// サンプラー（`@14`）に登録した録音。
    samples: [Option<DrumSample>; SAMPLE_SLOTS],
    /// 次の `next` で、全体の仕上げ（重低音・歪み・リミッター）の前に足す音（ショット、[`Synth::mix_input`]）。
    input: [f32; 2],
    /// 逆再生リバーブの先読み（`rrev_lead` を書いた曲だけ）。
    rrev: Option<crate::synth::va::rrev::RrevBank>,
}

/// 録音に差し替えられるドラムの音色の数（`tone::KICK`〜`tone::KICK808`）。
const DRUM_TONES: usize = (tone::KICK808 - tone::KICK + 1) as usize;

/// ウェーブテーブルの表をもう作ったか（使わない曲では作らないことの確かめ用）。
#[doc(hidden)]
pub fn wavetables_built() -> bool {
    wavetable::built()
}

impl VaSynth {
    pub fn new(cfg: &SynthConfig, sample_rate: u32, channels: usize) -> Self {
        let sr = sample_rate.max(1);
        let seeds: Vec<u32> = (0..channels as u32)
            .map(|i| 0x1234_5678 ^ (i.wrapping_mul(0x9E37_79B9)))
            .collect();
        let mut synth = VaSynth {
            sample_rate: sr as f32,
            channels: seeds.iter().map(|&s| Channel::new(s)).collect(),
            fx: (0..channels).map(|_| FxChain::standard(sr)).collect(),
            seeds,
            synth_params: [0; param::COUNT],
            fx_gen: 0,
            // 再生側が `set_tempo` で曲のテンポを知らせる。それまでは曲の既定のテンポ
            bpm: 120.0,
            duck: 0.0,
            duck_attack: false,
            duck_smooth: 0.0,
            sends: SendBus::standard(sr),
            master_fx: FxChain::master(sr),
            drum_samples: Default::default(),
            samples: Default::default(),
            input: [0.0; 2],
            rrev: crate::synth::va::rrev::RrevBank::new(
                cfg.get_u32("rrev_lead").unwrap_or(0),
                sr,
                channels,
            ),
        };
        // `#sample` で読み込んだ録音を登録する（読めない WAV は、そのスロットを空のままにする）
        for a in &cfg.samples {
            if let Ok(s) = DrumSample::from_wav(&a.data) {
                let s = match a.root_key {
                    Some(k) => s.with_root_key(k),
                    None => s,
                };
                let _ = synth.set_sample(a.slot, Some(s));
            }
        }
        synth.reset();
        synth
    }

    /// ドラムの音色 `tone`（`tone::KICK`〜`tone::KICK808`）を、録音した音に差し替える。
    /// `None` で合成の音に戻す。次に鳴らす音から効く。曲を鳴らす前（`Player` を作る前）に呼ぶ。
    /// 音量のエンベロープ（`decay`）は使わず、録音を最後まで鳴らす。フィルターなどの
    /// トラックのエフェクト、パン、サイドチェイン（キックなら沈める側）は合成のドラムと同じにかかる。
    pub fn set_drum_sample(
        &mut self,
        tone: u8,
        sample: Option<DrumSample>,
    ) -> Result<(), SampleError> {
        let i = tone
            .checked_sub(tone::KICK)
            .filter(|&i| (i as usize) < DRUM_TONES)
            .ok_or(SampleError::NotDrum(tone))?;
        self.drum_samples[i as usize] = sample;
        self.fx_gen = self.fx_gen.wrapping_add(1);
        Ok(())
    }

    /// [`VaSynth::set_drum_sample`] の続けて書ける形。
    pub fn with_drum_sample(mut self, tone: u8, sample: DrumSample) -> Result<Self, SampleError> {
        self.set_drum_sample(tone, Some(sample))?;
        Ok(self)
    }

    /// サンプラー（音色 `@14`）のスロット `slot`（0〜[`SAMPLE_SLOTS`] 未満）に録音を登録する。`None` で空にする。
    /// 鳴らす音から効く。曲を鳴らす前（`Player` を作る前）に呼ぶ。元の高さは [`DrumSample::with_root_key`]
    /// （既定は `o4 c`）。パラメータ `smp` でスロットを選ぶ。
    pub fn set_sample(&mut self, slot: u8, sample: Option<DrumSample>) -> Result<(), SampleError> {
        let s = self
            .samples
            .get_mut(slot as usize)
            .ok_or(SampleError::BadSlot(slot))?;
        *s = sample;
        self.fx_gen = self.fx_gen.wrapping_add(1);
        Ok(())
    }

    /// [`VaSynth::set_sample`] の続けて書ける形。
    pub fn with_sample(mut self, slot: u8, sample: DrumSample) -> Result<Self, SampleError> {
        self.set_sample(slot, Some(sample))?;
        Ok(self)
    }

    /// スロット `slot` に登録した録音。
    pub fn sample(&self, slot: u8) -> Option<&DrumSample> {
        self.samples.get(slot as usize)?.as_ref()
    }

    /// 音色 `tone` に登録した録音。
    pub fn drum_sample(&self, tone: u8) -> Option<&DrumSample> {
        let i = tone.checked_sub(tone::KICK)? as usize;
        self.drum_samples.get(i)?.as_ref()
    }

    fn synth_param(&self, i: u8) -> f32 {
        self.synth_params[i as usize] as f32
    }

    /// 番号が 256 以上のパラメータ（2 ページ目）の、音源全体の値。
    fn synth_param_hi(&self, i: u16) -> f32 {
        self.synth_params[usize::from(i)] as f32
    }

    /// 曲の終わりから、音が十分小さく(約 -60dB)なるまでの秒数の見積もり。
    /// 音の消え際(release・ドラムの decay)→ ディレイの繰り返し → リバーブの残響、の順に足す。
    fn tail_secs(&self) -> f32 {
        // dsp::coef の時定数(秒)から、-60dB まで(約 6.9 倍)
        const TO_60DB: f32 = 6.9;
        let mut release = 0.0f32;
        let (mut rev, mut dly) = (false, false);
        for c in &self.channels {
            let t = if c.is_drum() {
                c.param(param::DECAY)
            } else {
                c.param(param::RELEASE)
            };
            release = release.max(t * 0.01 / 4.0 * TO_60DB);
            if let Some(s) = &c.sample {
                // 録音は最後まで鳴らす（いちばん遅く鳴らしたときの長さ）
                release = release
                    .max(s.len() as f32 / (c.sample_step.max(1e-3) as f32) / self.sample_rate);
            }
            rev |= c.param(param::REV) > 0.0;
            dly |= c.param(param::DLY) > 0.0;
        }
        let mut secs = release;
        // グラニュラーは録ってある音を粒で読み終えるまで鳴る（トラックごとに見積もり、長いほう）
        let grain = self
            .channels
            .iter()
            .filter(|c| c.param(param::GRAIN) > 0.0)
            .map(|c| granular::tail_secs(&Params::new(&c.params)))
            .fold(0.0f32, f32::max);
        secs += grain;
        if dly {
            let step = self.delay_samples() as f32 / self.sample_rate;
            let fb = self.synth_param(param::DLY_FB) / 100.0;
            let repeats = if fb > 0.0 {
                (m::ln(0.001f32) / m::ln(fb)).ceil()
            } else {
                1.0
            };
            secs += step * repeats;
        }
        if self.channels.iter().any(|c| c.param_hi(param::RESO) > 0.0) {
            secs +=
                send::resonance_tail_secs(self.synth_params[usize::from(param::RESO_DECAY)] as f32);
        }
        let cho = self.channels.iter().any(|c| c.param(param::CHO) > 0.0);
        if cho {
            secs += Chorus::LONGEST_SECS;
        }
        // フランジャーの帰還は短い遅れの繰り返しなので、0.1 秒あれば十分小さくなる
        if self.channels.iter().any(|c| c.param(param::FLANGER) > 0.0) {
            secs += 0.1;
        }
        if rev || dly {
            secs += self.synth_param(param::REV_PRE) / 1000.0;
            let size = self.synth_param(param::REV_SIZE) / 100.0;
            if self.synth_param_hi(param::REV_TYPE) as u32 == 4 {
                // ホール：残響が -60dB になる時間は `rev_size` から決めてある
                secs += send::hall_rt60(size) + send::HALL_LONGEST_SECS;
            } else {
                // Freeverb の櫛形フィルターの最も長い遅れと帰還量から、残響が -60dB になる時間
                let comb = send::REVERB_LONGEST_COMB as f32 / 44_100.0;
                let fb = send::reverb_feedback(size);
                secs += 3.0 * comb / -m::log10(fb);
            }
            // シマーは残響を何度も戻すので、そのぶん長く鳴る
            secs += self.synth_param(param::SHIMMER) / 100.0 * SHIMMER_TAIL_SECS;
            // リバースは 1 区間ぶん遅れて響く
            if self.synth_param_hi(param::REV_TYPE) as u32 == 3 {
                secs += self.synth_param_hi(param::REV_LEN) / 100.0;
            }
        }
        secs.min(MAX_TAIL_SECS)
    }

    /// ディレイの間隔(サンプル)。曲のテンポの 16 分音符 × `dly_steps`。
    fn delay_samples(&self) -> usize {
        // 左右で間隔が違うときは長いほう（余韻の見積もり）。付点・3 連も掛ける
        let steps = send::delay_steps(
            self.synth_param(param::DLY_STEPS),
            self.synth_param_hi(param::DLY_STEPS_R),
            self.synth_param_hi(param::DLY_FEEL),
        );
        send::delay_samples(self.bpm, steps[0].max(steps[1]), self.sample_rate)
    }
}

impl VaSynth {
    /// パラメータ `i`（`PARAMS` の添字。256 以上は 2 ページ目）を書く。`Synth::set_param`・
    /// `set_param_hi` の共通の本体。範囲外は何もしない。
    fn write_param(&mut self, ch: usize, i: usize, value: u32) {
        self.fx_gen = self.fx_gen.wrapping_add(1);
        match PARAMS.get(i).map(|p| p.scope) {
            Some(Scope::Track) => {
                if let Some(c) = self.channels.get_mut(ch) {
                    c.params[i] = value;
                    if i == usize::from(param::EXPR) {
                        c.set_expr(value);
                    } else if i == usize::from(param::PEDAL) {
                        c.set_pedal(value > 0);
                    }
                }
            }
            Some(_) => self.synth_params[i] = value,
            None => {}
        }
    }

    /// パラメータ `i` の今の値（[`Self::write_param`] の読み）。
    fn read_param(&self, ch: usize, i: usize) -> Option<u32> {
        match PARAMS.get(i)?.scope {
            Scope::Track => self.channels.get(ch).map(|c| c.params[i]),
            _ => Some(self.synth_params[i]),
        }
    }
}

impl Synth for VaSynth {
    fn channels(&self) -> usize {
        self.channels.len()
    }

    fn reset(&mut self) {
        self.fx_gen = self.fx_gen.wrapping_add(1);
        for (c, &s) in self.channels.iter_mut().zip(&self.seeds) {
            *c = Channel::new(s);
        }
        for f in &mut self.fx {
            f.clear();
        }
        for (v, info) in self.synth_params.iter_mut().zip(&PARAMS) {
            *v = info.default;
        }
        self.duck = 0.0;
        self.duck_attack = false;
        self.duck_smooth = 0.0;
        self.sends.clear();
        self.master_fx.clear();
        self.input = [0.0; 2];
        if let Some(b) = &mut self.rrev {
            b.reset();
        }
    }

    fn is_unpitched(&self, ch: usize) -> bool {
        // 音の高さを持たない音色（ノイズ・クラップ・ハット・スネア・シンバル）は移調しない
        self.channels
            .get(ch)
            .is_some_and(|c| UNPITCHED_TONES.contains(&c.tone))
    }

    fn prepare_tone(&mut self, tone: u8) {
        // ウェーブテーブルの表は、使う曲だけが作る。`render()` で作らないよう、再生の前に知らせてもらう
        if tone == tone::WAVETABLE {
            let _ = wavetable::tables();
        }
    }

    fn set_wave(&mut self, ch: usize, wave: &[i8]) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.wave.set(wave);
        }
    }

    fn set_tone(&mut self, ch: usize, tone: u8) {
        // 知らせがなかったときの保険：音は正しいが、その 1 回だけ表を作る時間がかかる
        self.prepare_tone(tone);
        if let Some(c) = self.channels.get_mut(ch) {
            if c.tone != tone && (c.stage != Stage::Idle || c.poly_active) {
                // 鳴っている途中で音色を変えると波形が途切れる
                c.declick_pending = true;
            }
            if c.tone != tone {
                c.sample = None;
            }
            c.tone = tone;
            match tone {
                tone::CLAP => c.drum_filt.set(1400.0, 1.2, self.sample_rate),
                tone::HAT => c.drum_filt.set(7500.0, 1.4, self.sample_rate),
                tone::SNARE => {
                    // ノイズは 1.8kHz 以上を通し、7kHz より上は丸める（帯域を絞ってスネアらしくする）
                    c.drum_filt.set(1800.0, 1.4, self.sample_rate);
                    c.drum_filt2.set(7000.0, 1.6, self.sample_rate);
                }
                tone::CYMBAL => c.drum_filt.set(6500.0, 1.2, self.sample_rate),
                // キックのクリックは高域だけにする
                tone::KICK => c.drum_filt.set(3500.0, 1.4, self.sample_rate),
                _ => {}
            }
        }
    }

    fn set_param(&mut self, ch: usize, param: u8, value: u32) {
        self.write_param(ch, usize::from(param), value);
    }

    fn param(&self, ch: usize, param: u8) -> Option<u32> {
        self.read_param(ch, usize::from(param))
    }

    fn set_param_hi(&mut self, ch: usize, param: u8, value: u32) {
        self.write_param(
            ch,
            usize::from(pikopiko_runtime::PARAM_PAGE) + usize::from(param),
            value,
        );
    }

    fn param_hi(&self, ch: usize, param: u8) -> Option<u32> {
        self.read_param(
            ch,
            usize::from(pikopiko_runtime::PARAM_PAGE) + usize::from(param),
        )
    }

    fn note_on(&mut self, ch: usize, key: u8, vel: u8) {
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if !c.gate {
            // 新しい音の頭（つないだ音は含めない）。逆再生リバーブが読む
            c.rrev_onset = true;
        }
        if !c.gate || c.is_drum() {
            // 新しい音は、本体が直前に渡した音程のずれの高さから始める（前の音から滑らせない）。
            // つないだ音（&）は、つないでいる途中の値のまま続ける
            let target = c.pitch_glide.target;
            c.snap_pitch(target);
        }
        if c.params[param::POLY as usize] > 0 && !c.is_drum() {
            // つないだ音（&）は鳴っている音の高さだけを変える（単音と同じ）
            if c.gate && c.poly_active {
                c.key = key;
                c.vel = vel;
                let cents = c.cents_q8;
                let mut first = true;
                let pedal = c.pedal;
                for v in &mut c.poly {
                    if v.gate {
                        if first {
                            v.key = key;
                            v.freq = key_freq(key, cents);
                            first = false;
                        } else {
                            v.release(pedal);
                        }
                    }
                }
                if !first {
                    return;
                }
            }
            self.poly_notes(ch, &[key], vel, false);
            return;
        }
        if c.poly_active {
            // ポリフォニックの音からの切り替え：鳴っていた音を止め、途切れるところをなめらかにする
            c.declick_pending = true;
            for v in &mut c.poly {
                v.stage = Stage::Idle;
                v.level = 0.0;
                v.gate = false;
            }
            c.poly_active = false;
            c.poly_declick = [0.0; 2];
            // 形が変わったので、つないだ音でも新しい音として鳴らす
            c.gate = false;
        }
        // 和音の後の単音：和音で足していた音はなめらかに外す
        if c.chord_active {
            for s in &mut c.chord {
                s.target = 0.0;
            }
        }
        c.key = key;
        c.vel = vel;
        c.update_freq();
        if c.gate && !c.is_drum() {
            // つないだ音(&)は高さだけ変える
            return;
        }
        c.gate = true;
        c.stage = Stage::Attack;
        for (lp, lfo) in LFOS.iter().zip([&mut c.lfo, &mut c.lfo2]) {
            if c.params[lp.key as usize] > 0 {
                lfo.restart(c.params[lp.wave as usize]);
            }
        }
        if c.is_drum() {
            // 前の音が鳴っていれば、途切れるところをなめらかにする
            c.declick_pending = c.stage != Stage::Idle;
            c.level = 1.0;
            c.stage = Stage::Decay;
            c.env.t = 0.0;
            c.osc.phases = [0.0; MAX_VOICES];
            c.drum_filt.clear();
            c.drum_filt2.clear();
            // 叩いた強さと、叩くたびのばらつき（`humanize` が 0 なら毎回同じ。シード固定の乱数）
            c.drum_vel = c.vel.min(15) as f32 / 15.0;
            let h = c.param(param::HUMANIZE) / 100.0;
            for v in &mut c.drum_var {
                *v = c.humanize.next() * h;
            }
            // 録音に差し替えた音色なら、頭から鳴らす（`Arc` を複製するだけで確保はしない）
            let slot = (c.tone - tone::KICK) as usize;
            c.sample = self.drum_samples[slot].clone();
            if let Some(s) = &c.sample {
                let pitch = s.root_key.map_or(1.0, |root| {
                    m::exp2((key as f32 - root as f32 + c.cents_q8 as f32 / 25600.0) / 12.0) as f64
                });
                c.sample_pos = 0.0;
                c.sample_step = s.rate as f64 / self.sample_rate as f64 * pitch;
            }
            if matches!(c.tone, tone::KICK | tone::KICK808) {
                self.duck_attack = true;
            }
        } else if c.level < 1e-3 {
            c.sample = None;
            // 無音からの発音では位相をそろえ、毎回同じ音にする
            c.osc.start(c.tone);
            c.layer.start();
            c.filter.clear();
            for f in c.formant.iter_mut().flatten() {
                f.clear();
            }
            c.body.clear();
        }
        if c.tone == tone::SAMPLER {
            // 登録した録音を、音を鳴らすたびに頭（`smp_start`）から鳴らす。高さは鳴らしている間に追従させる
            // （`Arc` を複製するだけで確保はしない）
            c.sample = self.samples[(c.params[param::SMP as usize] as usize).min(SAMPLE_SLOTS - 1)]
                .clone();
            if let Some(s) = &c.sample {
                c.sample_pos =
                    s.data.len() as f64 * c.params[param::SMP_START as usize] as f64 / 100.0;
                c.sample_root_hz = 440.0 * m::exp2((s.root_key.unwrap_or(60) as f32 - 69.0) / 12.0);
            }
        } else if !c.is_drum() {
            c.sample = None;
        }
        c.env.start(c.param_hi(param::FATTACK));
        for (n, e) in c.menv.iter_mut().enumerate() {
            e.start(c.params[usize::from(MENV_PARAMS[n][0])] as f32);
        }
        c.mseg.start();
        if c.params[usize::from(param::STEP_KEY)] > 0 {
            c.step_mod.restart();
        }
        c.counter = 0;
        c.mod_rand = c.mod_noise.next();
    }

    /// 和音。1 音目はトラックの発振器で `note_on` と同じに鳴らし、2 音目から先を
    /// 和音用の発振器で重ねる。`legato` なら（前の音を離していないので）エンベロープを始め直さず、
    /// 続く音は位相を戻さずに高さだけ変え、足した音・外した音は短い時間で音量を動かす。
    fn chord_on(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        let Some(c) = self.channels.get(ch) else {
            return;
        };
        if c.params[param::POLY as usize] > 0 && !c.is_drum() && !keys.is_empty() {
            self.poly_notes(ch, keys, vel, legato);
            return;
        }
        if c.is_drum() || keys.len() < 2 {
            // ドラムは音の高さで和音にしない（1 音目だけ鳴らす）
            if legato {
                self.note_off(ch);
            }
            if let Some(&k) = keys.first() {
                self.note_on(ch, k, vel);
            }
            return;
        }
        // 無音から鳴らすなら、重ねる音もすぐに鳴らす（エンベロープが 0 から上がるので、つなぎ目はない）
        let from_silence = !legato && c.level < 1e-3;
        self.note_on(ch, keys[0], vel);
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        let n = keys.len().min(POLYPHONY);
        let cents = c.cents_q8;
        for (i, s) in c.chord.iter_mut().enumerate() {
            let Some(&key) = keys.get(i + 1).filter(|_| i + 1 < n) else {
                s.target = 0.0;
                continue;
            };
            if !s.is_active() {
                *s = ChordSlot::OFF;
                s.osc.start(c.tone);
                s.gain = if from_silence { 1.0 } else { 0.0 };
            }
            s.key = key;
            s.freq = key_freq(key, cents);
            s.target = 1.0;
        }
        c.chord_active = c.chord.iter().any(|s| s.is_active());
    }

    fn note_off(&mut self, ch: usize) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.gate = false;
            if !c.is_drum() && c.stage != Stage::Idle {
                c.stage = Stage::Release;
            }
            if c.poly_active {
                let pedal = c.pedal;
                for v in &mut c.poly {
                    v.release(pedal);
                }
            }
        }
    }

    fn set_volume(&mut self, ch: usize, vel: u8) {
        if let Some(c) = self.channels.get_mut(ch) {
            if c.stage != Stage::Idle || c.poly_active {
                c.vel = vel;
            }
        }
    }

    fn set_pitch(&mut self, ch: usize, cents_q8: i32) {
        let sr = self.sample_rate;
        if let Some(c) = self.channels.get_mut(ch) {
            c.set_pitch_target(cents_q8, sr);
        }
    }

    fn set_tempo(&mut self, bpm_milli: u32) {
        if bpm_milli > 0 {
            self.bpm = bpm_milli as f32 / 1000.0;
        }
    }

    fn shot_duck(&mut self) {
        // キックの音色（`@5`・`@11`）を鳴らしたときと同じに沈める
        self.duck_attack = true;
    }

    fn mix_input(&mut self, frame: [f32; 2]) -> bool {
        // ショットは全体の音量（master）を通さず、重低音・歪み・リミッターの前に足す
        // （リミッターの後に足すと、上限まで鳴っている曲で割れる）
        self.input = frame;
        true
    }

    fn tail_frames(&self) -> u32 {
        // 先読みのリミッターの遅れの分も鳴らして、最後の音を出し切る
        (self.tail_secs() * self.sample_rate) as u32 + self.latency_frames()
    }

    fn latency_frames(&self) -> u32 {
        crate::synth::va::fx::lookahead_frames(self.sample_rate as u32) as u32
            + self.rrev.as_ref().map_or(0, |b| b.delay_frames())
    }

    fn next(&mut self, audible: u32) -> [f32; 2] {
        let sr = self.sample_rate;
        let bpm = self.bpm;
        let duck_k = dsp::coef(self.synth_param(param::DUCK_RELEASE) * 0.01 / 3.0, sr);
        let smoothing = Smoothing {
            declick: dsp::coef(DECLICK_SECS, sr),
            lfo: dsp::coef(LFO_SLEW_SECS, sr),
            expr: dsp::coef(EXPR_SLEW_SECS, sr),
        };
        // 沈む速さ(秒)。速すぎると、音量の急な変化が歪みのように聞こえる
        let duck_attack = self.synth_param(param::DUCK_ATTACK) / 1000.0;
        if self.duck_attack {
            // キックの直後は、短い時間で沈める
            self.duck += (1.0 - self.duck) * dsp::coef(duck_attack, sr);
            if self.duck > 0.99 {
                self.duck_attack = false;
            }
        }
        // 沈み終わりと戻り始めの角を丸める(折れ曲がる所で音量が急に変わらないように)
        self.duck_smooth +=
            (self.duck - self.duck_smooth) * dsp::coef(duck_attack * DUCK_SMOOTH_RATIO, sr);
        let mut dry = [0.0f32; 2];
        let mut rev_in = 0.0;
        let mut dly_in = 0.0;
        let mut cho_in = 0.0;
        let mut res_in = 0.0;
        let mut res_free = 0u128;
        // バス：`bus` で送り先に決めたトラックの、エフェクトの前に足す音（左右）。送り先は送り元より後ろの
        // トラックだけなので、1 サンプルのうちに順番に処理できる（帰還はしない）
        let mut bus_in = [[0.0f32; 2]; BUS_TRACKS];
        for (i, (c, fx)) in self.channels.iter_mut().zip(&mut self.fx).enumerate() {
            c.advance_pitch();
            let [mut l, mut r] = Self::voice(c, sr, bpm, &smoothing);
            // 表情（`expr`）の音量。エフェクトの前に掛ける（弱く弾けば `tdrive` の歪みも浅くなる）。
            // 既定（100）では係数が 1 のままなので掛けない（音を 1 サンプルも変えない）
            let target = channel::expr_gain_target(c.param(param::EXPR).min(100.0));
            if c.expr_gain != target {
                c.expr_gain += (target - c.expr_gain) * smoothing.expr;
                if (c.expr_gain - target).abs() < 1e-6 {
                    c.expr_gain = target;
                }
            }
            if c.expr_gain != 1.0 {
                l *= c.expr_gain;
                r *= c.expr_gain;
            }
            if let Some(b) = bus_in.get(i) {
                // バスで送られてきた音を、このトラックの音と一緒にエフェクトへ通す
                l += b[0];
                r += b[1];
            }
            let mut fp = Params::new(&c.params).with_gen(self.fx_gen);
            if c.mods.has(LFO_EQ_FREQ) {
                // ワウ：LFO で EQ の 1 バンド目の周波数を揺らす（`cutoff` と同じ ±64）
                fp = fp.with_eq_freq_mod(c.mods.sum[LFO_EQ_FREQ] * 64.0);
            }
            if c.mods.has(LFO_DRIVE) {
                // 歪みの量を LFO・スロットで動かす（深さ 100 で ±50）
                fp = fp.with_drive_mod(c.mods.sum[LFO_DRIVE] * 50.0);
            }
            if c.params[param::GRAIN as usize] > 0
                || c.params[param::HARM as usize] > 0
                || c.params[usize::from(param::STUT)] > 0
            {
                // グラニュラーは拍（`gr_sync`）と鳴らしている音の高さ（`gr_track`）を読む
                fp = fp.with_grain_ctx(bpm, c.freq);
                let src = c.params[param::GR_SRC as usize] as usize;
                if src > 0 {
                    // 録音から粒を読む（`#sample` のスロット番号 + 1。空なら粒は鳴らない）
                    fp = fp.with_grain_src(self.samples.get(src - 1).and_then(|s| s.as_ref()));
                }
                if c.params[param::GR_VOICES as usize] > 0 {
                    let (hz, n) = grain_voices(c);
                    fp = fp.with_chord_hz(hz, n);
                }
            }
            let [l, r] = fx.process(&fp, [l, r], sr);
            let onset = std::mem::take(&mut c.rrev_onset);
            if i >= 32 || audible & (1 << i) == 0 {
                if let Some(b) = &mut self.rrev {
                    // 鳴らさないトラックも遅延線は進める（あとで鳴らしたとき古い音が出ないように）
                    b.track(i, [0.0; 5], false, 0.0, 0.0);
                }
                continue;
            }
            let duck = 1.0 - c.param(param::DUCK) / 100.0 * self.duck_smooth;
            let mut pan = c.param(param::PAN);
            if c.mods.has(LFO_PAN) {
                pan = (pan + c.mods.sum[LFO_PAN] * 8.0).clamp(0.0, 16.0);
            }
            let gl = ((16.0 - pan) / 8.0).min(1.0);
            let gr = (pan / 8.0).min(1.0);
            let (l, r) = (l * duck * gl, r * duck * gr);
            let mono = (l + r) * 0.5;
            // `bus` の送り先が自分より後ろのトラックなら、全体へは直接出さずにそこへ送る
            // （送った音は、送り先のトラックで遅らせる）
            let to = c.params[param::BUS as usize] as usize;
            let (dl, dr) = if to > i + 1 && to <= BUS_TRACKS {
                bus_in[to - 1][0] += l;
                bus_in[to - 1][1] += r;
                (0.0, 0.0)
            } else {
                (l, r)
            };
            // リバーブ・ディレイへの送り。LFO・スロットで動かせる（深さ 100 で ±50%）
            let mut rev = c.param(param::REV);
            if c.mods.has(LFO_REV) {
                rev = (rev + c.mods.sum[LFO_REV] * 50.0).clamp(0.0, 100.0);
            }
            let mut dly = c.param(param::DLY);
            if c.mods.has(LFO_DLY) {
                dly = (dly + c.mods.sum[LFO_DLY] * 50.0).clamp(0.0, 100.0);
            }
            let mut frame = [
                dl,
                dr,
                mono * rev / 100.0,
                mono * dly / 100.0,
                mono * c.param(param::CHO) / 100.0,
            ];
            if let Some(b) = &mut self.rrev {
                frame = b.track(
                    i,
                    frame,
                    onset,
                    c.param(param::RREV) / 100.0,
                    c.param(param::RREV_LEN),
                );
            }
            // 共鳴へは常に送る。どの弦が応えるかは、ダンパーが上がっている弦で決まる（ペダルを
            // 踏んでいれば全部、そうでなければ鍵を押さえている弦だけ）
            let reso = c.param_hi(param::RESO);
            if reso > 0.0 {
                res_in += mono * reso / 100.0;
                res_free |= if c.pedal {
                    send::ALL_FREE
                } else {
                    c.held_strings()
                };
            }
            dry[0] += frame[0];
            dry[1] += frame[1];
            rev_in += frame[2];
            dly_in += frame[3];
            cho_in += frame[4];
        }
        if !self.duck_attack {
            self.duck -= self.duck * duck_k;
        }

        let params = Params::new(&self.synth_params).with_gen(self.fx_gen);
        let returns = self.sends.process(
            &params,
            Sends {
                delay: dly_in,
                reverb: rev_in,
                chorus: cho_in,
                resonance: res_in,
                resonance_free: res_free,
            },
            &SendCtx {
                sample_rate: sr,
                bpm,
            },
        );
        let master = self.synth_param(param::MASTER) / 100.0 * 0.5;
        let mut mix = returns.mix(dry, master);
        let mut input = std::mem::take(&mut self.input);
        if let Some(b) = &mut self.rrev {
            // ショットも、トラックと同じだけ遅らせて位置をそろえる。1 フレームの処理が終わったので時刻を進める
            input = b.input(input);
            b.tick();
        }
        if input != [0.0, 0.0] {
            mix[0] += input[0];
            mix[1] += input[1];
        }
        self.master_fx.process(&params, mix, sr)
    }
}
