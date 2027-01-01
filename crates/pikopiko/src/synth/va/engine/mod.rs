//! `va` 音源(バーチャルアナログ)。鋸歯状波・スーパーソウ・フィルター・サイドチェイン・
//! ドラムの合成・リバーブ・ディレイ・リミッターを持つ、シンセ音楽向けの音源（最初の用途はトランス）。
//!
//! 1 トラックの音の流れ：発振器（＋2 つ目の発振器・和音の音・弓のノイズ）→ フィルター（`VoiceFilter`）
//! → 共有の音作り（フォルマント → 弦楽器の胴の共鳴 → 歪み、`VaSynth::shape`）→ サブオシレーター
//! → 音量（エンベロープ・`v`・`gain`・LFO）→ トラックのエフェクト（`fx::FxChain`）→ パン・サイドチェイン・送り。
//!
//! ファイルの分け方：このファイルは音源の顔（`VA`・`VaSynth` と `Synth` の実装・余韻の見積もり）だけを持ち、
//! 音作りの部品は役目ごとのディレクトリに分ける（部品の項目は `pub(in crate::synth::va::engine)` で、ここで出し直して
//! 今までどおりの名前で使う）。
//! - `catalog/`：番号と説明。音色の番号 `ids`（`tone`・`ToneClass`）、パラメータの一覧 `params`（`param`・`PARAMS`・
//!   読む宣言 `ReadsParams`・口 `ParamView`）、音源の説明 `spec`（`VA`）。
//! - `source/`：音の源。発振器 `osc`、声を重ねる口 `unison`、ウェーブテーブル `wavetable`・`wtimport`、
//!   多オペレーターの FM `fmx`、加算合成 `additive`、ドラム `drums`・`timpani`、物理モデルの口 `physical`
//!   （弦 `waveguide`・管 `tube`）。
//! - `shape/`：源の後の音作りと変調。フィルター `filter`、エンベロープ `env`、変調 `mods`・`seqmod`、
//!   音程のつなぎ `pitch`、弦楽器の胴 `strings`。
//! - `articulation/`：奏法の口（`Articulation`・一覧 `articulations!`）と奏法（金管 `brass`・弓 `violin`）。
//! - 直下：トラックの状態 `channel`・音ごとの状態 `state`、1 つの音が通る段 `pipeline`、単音の流れ `voice`・`mono`、
//!   ポリフォニック `poly`・アンサンブル `ensemble`、層 `layer`、鳴らし始め・止め方 `notes`、`Synth` の実装 `synth_impl`、
//!   流れが共有する部品 `shared`。
//!
//! エフェクトは `super::fx`（トラック・マスター・センド）。
//!
//! 音の鳴らし方には 2 つの形がある。既定（`%poly=1`）のポリフォニックは、一般的なシンセと同じく
//! 音ごとに `PolyVoice` がエンベロープ・フィルター・変調のエンベロープを持ち、単音も和音の音も別々に
//! 始まり・消える（離した音の余韻は次の音と重なる）。`%poly=0` のパラフォニックは、単音は前の音を
//! 止めて鳴らし、和音は 2 音目から先の発振器だけを `ChordSlot` に持ってエンベロープとフィルターを
//! トラックで共有する（パッド・コードスタブ・単音の旋律向けで軽い）。新しいパラメータは既定値で今までの音を 1 サンプルも変えない
//! （`tests/va/determinism.rs` のハッシュが見張る）。

use crate::mixer::fx::send;
use crate::mixer::fx::{drive, Params};
use crate::mixer::{Strip, TrackMixer};
use crate::synth::va::dsp::{self, Lfo, Noise, Svf};
use crate::synth::va::m;
use crate::synth::va::sample::{DrumSample, SampleError};
use crate::synth::{OptionInfo, ParamInfo, Scope, Synth, SynthConfig, SynthSpec, ToneInfo};

// 1 トラックの音作りの部品。どれもこのモジュールの中だけで使う（公開するのは `VaSynth`・`VA`・
// `tone`・`param`）。部品どうしは、このファイルの `use` を通して名前を共有する。
mod articulation;
mod block;
mod catalog;
mod channel;
mod ensemble;
mod layer;
mod mono;
mod notes;
mod pipeline;
mod poly;
mod shape;
mod shared;
mod source;
mod state;
mod synth_impl;
mod voice;
use voice::{Joint, Splice};

use articulation::*;
// `MASK_WORDS` はエフェクトの開発のビルドの確かめだけが使う
#[cfg_attr(not(debug_assertions), allow(unused_imports))]
pub(crate) use catalog::{id16, id8, ReadsParams};
/// 音色の番号（`@n`）とパラメータの番号（`%名前` の内部番号）、`va` 音源の説明（`#synth va`）。
pub use catalog::{param, tone, VA};
use catalog::{
    read_part, tone_class, tone_def, Osc, ParamView, PartParams, StackVoicing, StackWave,
    ToneClass, PARAMS, UNPITCHED_TONES,
};
use channel::*;
use ensemble::Player;
use layer::*;
use pipeline::*;
use poly::*;
/// `cutoff` の目盛りから周波数への換算（トラックのエフェクトの EQ・ディレイのローカットも使う）。
/// エンベロープの形（エディタなどがグラフに描く値。音源と同じ部品で求める）。
pub use shape::graph::{envelope_shape, envelope_window, EnvKind, EnvShape};
use shape::*;
use shared::*;
pub(crate) use source::fmx::dx7_carrier_mask;
use source::*;
use state::*;

/// トラックで鳴っている音の高さ（Hz、低い順ではなく鳴らした順。最大 8）。グラニュラーの `gr_voices` が読む。
fn grain_voices(c: &Channel) -> ([f32; 8], usize) {
    let mut out = [0.0f32; 8];
    let mut n = 0;
    if c.poly.active {
        for v in &c.poly.voices {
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

/// サンプラー（`@14`）に登録できる録音の数。
pub const SAMPLE_SLOTS: usize = 8;

/// 余韻(`Synth::tail_frames`)の上限(秒)。
const MAX_TAIL_SECS: f32 = 20.0;

/// フィルターの係数を更新する間隔(サンプル)。本体はミキサーの部品（エフェクトも同じ間隔で更新する）。
pub(crate) use crate::mixer::dsp::FILTER_UPDATE;

/// プチノイズ対策の、途切れた音を 0 に戻す時定数(秒)。
const DECLICK_SECS: f32 = 0.002;
/// 矩形波・ランダムの LFO をなめらかにする時定数(秒)。
const LFO_SLEW_SECS: f32 = 0.001;
/// 表情（`expr`）の音量を、段から段へなめらかにつなぐ時間（秒）。`%expr=値,音長` の段（数十 ms）より
/// 短く、段ごとの音量の跳ね（ジッパーノイズ）が聞こえない長さ。
const EXPR_SLEW_SECS: f32 = 0.01;

/// `va` 音源の実体。
pub struct VaSynth {
    sample_rate: f32,
    seeds: Vec<u32>,
    /// 出力したフレーム数（`next` が数える）。スーパーソウの free-run の位相が曲の経過秒として使う。
    frames: u64,
    channels: Vec<Channel>,
    /// 音源全体のパラメータの値（音源全体のものだけを使う）。
    synth_params: [u32; param::COUNT],
    bpm: f32,
    /// トラックのミキサー（トラックごとのエフェクト・サイドチェイン・パン・センド・逆再生リバーブ・マスター）。
    /// 値と録音を書くたびに [`TrackMixer::touch`] で世代を進め、エフェクトが `update` を飛ばしてよいかの判断に使う。
    mixer: TrackMixer,
    /// ドラムの音色ごとの録音（`tone::KICK` からの添字）。`None` なら合成する。
    drum_samples: [Option<DrumSample>; DRUM_TONES],
    /// サンプラー（`@14`）に登録した録音。
    samples: [Option<DrumSample>; SAMPLE_SLOTS],
    /// トラックごとの、ミキサーへ渡す前の音（`channels` と同じ数。`next` の中だけで使う。作るときに確保する）。
    strip_in: Vec<synth_impl::StripIn>,
    /// 層の入力：層のトラックの音を、親のトラックの番号の所に足す（`channels` と同じ数。`layer.rs`）。
    layer_in: Vec<[f32; 2]>,
    /// 層（`lay_of` が 0 でないトラック）があるか。なければ層の処理を飛ばす。
    has_layers: bool,
    /// `#wavetable` で取り込んだ表（どのチャンネルも同じものを指す。チャンネルを作り直したら付け直す）。
    imported: Option<std::sync::Arc<wtimport::Slots>>,
    /// 曲が音色の使い方を知らせたか（`SynthConfig::track_tones` が空でない）。知らせのない使い方
    /// （音源を直接作って鳴らす）では、`prepare_tone` で `@17` を知らされたときに全部のトラックへ
    /// 弦の遅延線を確保する。
    tones_known: bool,
    /// `render_block` の作業用の置き場（`block.rs`）。
    block: block::BlockBuf,
}

/// 録音に差し替えられるドラムの音色の数（`tone::KICK`〜`tone::KICK808` と `tone::RIM`〜`tone::RIDE`）。
const DRUM_TONES: usize =
    (tone::KICK808 - tone::KICK + 1) as usize + (tone::RIDE - tone::RIM + 1) as usize;

/// ドラムの音色 `tone` の録音の置き場（`drum_samples` の添字）。ドラムの音色は番号が 2 か所に分かれている
/// （`@5`〜`@11` と、後から末尾に足した `@21`〜`@25`）ので、並べて 0 から数える。ドラムでなければ `None`。
pub(super) fn drum_slot(tone: u8) -> Option<usize> {
    let first = (tone::KICK808 - tone::KICK + 1) as usize;
    match tone {
        tone::KICK..=tone::KICK808 => Some((tone - tone::KICK) as usize),
        tone::RIM..=tone::RIDE => Some(first + (tone - tone::RIM) as usize),
        _ => None,
    }
}

/// `#wavetable` で読み込んだ表の中身を調べる（`SynthSpec::check_wavetable`）。表にできれば表が使う
/// メモリのバイト数、できなければ理由の文（E0605。WAV として読めないときは E0604 と同じ文）。
pub fn check_wavetable(
    a: &crate::synth::WavetableAsset,
) -> Result<usize, crate::compiler::diagnostic::Message> {
    wtimport::check(a).map_err(|e| e.message(&a.label()))
}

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
            seeds,
            frames: 0,
            synth_params: [0; param::COUNT],
            // 再生側が `set_tempo` で曲のテンポを知らせる。それまでは曲の既定のテンポ
            bpm: 120.0,
            mixer: TrackMixer::new(sr, channels).with_rrev(cfg.get_u32("rrev_lead").unwrap_or(0)),
            drum_samples: Default::default(),
            samples: Default::default(),
            strip_in: vec![Default::default(); channels],
            block: block::BlockBuf::new(channels),
            layer_in: vec![[0.0; 2]; channels],
            has_layers: false,
            imported: None,
            tones_known: !cfg.track_tones.is_empty(),
        };
        // `#wavetable` で読み込んだ表を作る（同じ中身なら作り直さない）。どのチャンネルも同じものを指す
        if !cfg.wavetables.is_empty() {
            synth.imported = Some(std::sync::Arc::new(wtimport::load_slots(&cfg.wavetables)));
        }
        // `#sample` で読み込んだ録音を登録する（読めない WAV は、そのスロットを空のままにする）
        for a in &cfg.samples {
            if let Ok(s) = DrumSample::from_wav(&a.data) {
                let s = match a.root_key {
                    Some(k) => s.with_root_key(k),
                    None => s,
                };
                // ループ点（`loop=` か WAV の `smpl` チャンク）。va は元の速さのまま持つので、WAV のフレームの位置をそのまま使う
                let s = match a.loop_frames(s.len() as u32) {
                    Some((start, end)) => s.with_loop(start, end),
                    None => s,
                };
                let _ = synth.set_sample(a.slot, Some(s));
            }
        }
        synth.reset();
        // 大きなバッファの要るエフェクトは、曲の中で使うトラックにだけ作る。曲の知らせがない使い方
        // （音源を直接作って `set_param` で鳴らす）では、どのトラックで使ってもよいよう全部に作る
        if cfg.track_params.is_empty() {
            synth.mixer.prepare_all();
        } else {
            for (i, ids) in cfg.track_params.iter().enumerate() {
                for &id in ids {
                    synth.mixer.prepare(i, usize::from(id), 1);
                }
            }
        }
        // 物理モデル（弦 `@17`・管 `@18`・リード `@26`）の状態は、曲の中で選ぶトラックにだけ作る
        for (c, tones) in synth.channels.iter_mut().zip(&cfg.track_tones) {
            for &t in tones {
                c.phys.prepare(tone_class(t), sr as f32);
            }
        }
        synth
    }

    /// トラックのエフェクトが作った大きなバッファ（グラニュラー・スタッター・テープストップ）の
    /// バイト数の合計。使うトラックにだけ作るので、曲によって変わる（メモリの見積もり・確認に使う）。
    pub fn effect_buffer_bytes(&self) -> usize {
        self.mixer.buffer_bytes()
    }

    /// ドラムの音色 `tone`（`tone::KICK`〜`tone::KICK808` と `tone::RIM`〜`tone::RIDE`）を、録音した音に差し替える。
    /// `None` で合成の音に戻す。次に鳴らす音から効く。曲を鳴らす前（`Player` を作る前）に呼ぶ。
    /// 音量のエンベロープ（`decay`）は使わず、録音を最後まで鳴らす。フィルターなどの
    /// トラックのエフェクト、パン、サイドチェイン（キックなら沈める側）は合成のドラムと同じにかかる。
    pub fn set_drum_sample(
        &mut self,
        tone: u8,
        sample: Option<DrumSample>,
    ) -> Result<(), SampleError> {
        let i = drum_slot(tone).ok_or(SampleError::NotDrum(tone))?;
        self.drum_samples[i] = sample;
        self.mixer.touch();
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
        self.mixer.touch();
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
        self.drum_samples.get(drum_slot(tone)?)?.as_ref()
    }

    /// 曲の終わりから、音が十分小さく(約 -60dB)なるまでの秒数の見積もり。
    /// 音の消え際(release・ドラムの decay)→ ディレイの繰り返し → リバーブの残響、の順に足す。
    fn tail_secs(&self) -> f32 {
        // dsp::coef の時定数(秒)から、-60dB まで(約 6.9 倍)
        const TO_60DB: f32 = 6.9;
        let mut release = 0.0f32;
        for c in &self.channels {
            let t = if c.is_drum() {
                c.param(param::DECAY)
            } else {
                c.param(param::RELEASE)
            };
            let len = c.raw(param::TONE_LEN) as f32 / 100.0;
            release = release.max(t * 0.01 / 4.0 * TO_60DB * len);
            if let Some(s) = &c.sample {
                // 録音は最後まで鳴らす（いちばん遅く鳴らしたときの長さ）
                release = release
                    .max(s.len() as f32 / (c.sample_step.max(1e-3) as f32) / self.sample_rate);
            }
        }
        let mut secs = release;
        // 共鳴弦は、弾いた音が消えた後も響く
        if self.channels.iter().any(|c| c.param(param::SYMP) > 0.0) {
            secs += SYMP_T60;
        }
        // ここから先（グラニュラー・ディレイ・共鳴・コーラス・フランジャー・リバーブ）はトラックのミキサーの見積もり
        let secs = self.mixer.tail_secs(
            secs,
            self.channels.iter().map(|c| &c.params[..]),
            &self.synth_params,
            self.bpm,
        );
        secs.min(MAX_TAIL_SECS)
    }
}

impl VaSynth {
    /// パラメータ `i`（`PARAMS` の添字。256 以上は 2 ページ目）を書く。`Synth::set_param`・
    /// `set_param_hi` の共通の本体。範囲外は何もしない。
    fn write_param(&mut self, ch: usize, i: usize, value: u32) {
        self.mixer.touch();
        match PARAMS.get(i).map(|p| p.scope) {
            Some(Scope::Track) => {
                if let Some(c) = self.channels.get_mut(ch) {
                    c.params[i] = value;
                    c.refresh_extras();
                    if i == usize::from(param::EXPR) {
                        c.set_expr(value);
                    } else if i == usize::from(param::PEDAL) {
                        c.set_pedal(value > 0);
                    } else if i == usize::from(param::LAY_CENT) {
                        Self::layer_cent_written(c);
                    } else if i == usize::from(param::LAY_OF) && value > 0 {
                        self.has_layers = true;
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
