//! 音ごとの状態の部品：発振器の束（`OscCore`）、重ねる層（`LayerState`）、音ごとのエンベロープ（`NoteEnv`）。
//!
//! 何のためにあるか：単音・パラフォニックの `Channel`、和音の 2 音目から先の `ChordSlot`、
//! ポリフォニックの `PolyVoice` は、同じ種類の状態（位相・FM・2 つ目の発振器・サブ・ノイズの層・
//! 音を鳴らしてからの時間とエンベロープ）を持つ。以前はそれぞれのフィールドを別々に持ち、
//! 鳴らし始めの片付けも 3 か所に書き写していたので、新しい状態を足したときに 1 か所だけ片付けを
//! 忘れると、無音から鳴らした音と続けて鳴らした音で音が変わる不具合になりやすかった。
//! 部品ごとに「新しく鳴らすときの片付け」（`start`）を 1 か所に置いて、3 つの型が同じ部品を使う。
//!
//! 守っている約束：状態の置き場所を変えただけで、計算（順番を含む）は変えない。
//! `tests/va/determinism.rs` のハッシュが見張る。大きさは `channel.rs` の `size_tests` が見張る。
//!
//! 持たせ方：
//! - `OscCore`：3 つの型すべて（和音の 2 音目から先も発振器だけは持つ）。
//! - `LayerState`：`Channel` と `PolyVoice`（サブとノイズの層は、和音の 2 音目から先には重ねない約束）。
//! - `NoteEnv`：`Channel` と `PolyVoice`。音量の段（`stage`・`level`）は、鳴らし始めの扱いが違う
//!   （単音は今の `level` から上げ、ポリフォニックは 0 から）ので、ここには入れない。

use super::*;

/// 発音の時点の情報（`OscCore::start` が最初の位相を決めるのに使う）。
pub(super) struct PhaseCtx<'a> {
    /// `phase_mode`。
    pub(super) mode: u32,
    pub(super) params: &'a [u32; param::COUNT],
    /// 鳴らす音の高さ（Hz）。
    pub(super) freq: f32,
    /// 曲の頭からの秒数（free-run）。
    pub(super) secs: f64,
    /// トラックごとのシードと、何音目か（ランダム）。
    pub(super) seed: u32,
    pub(super) seq: u32,
}

/// 発振器の位相と状態：スーパーソウなどの位相・FM の声ごとの状態・2 つ目の発振器。
#[derive(Clone, Copy)]
pub(super) struct OscCore {
    pub(super) phases: [f32; MAX_VOICES],
    pub(super) fmx: FmxState,
    pub(super) osc2: Osc2,
    /// サンプラー（`@14`）の和音・ポリフォニックの 1 音の、録音を読んでいる位置（録音のフレーム）。
    /// 負なら「まだ読み始めていない」で、最初に読むときに `smp_start` の位置から始める
    /// （録音の長さは鳴らすときにしか分からないため）。単音の 1 音目はトラックの `sample_pos` を使う。
    pub(super) smp_pos: f64,
}

impl OscCore {
    /// 一度も鳴らしていない状態。
    pub(super) const NEW: OscCore = OscCore {
        phases: SUPERSAW_PHASE,
        fmx: FmxState::new(),
        osc2: Osc2::NEW,
        smp_pos: -1.0,
    };

    /// 無音から鳴らすときの片付け。位相をそろえて、毎回同じ音にする。
    ///
    /// スーパーソウでは `phase_mode` で最初の位相を決める（0 = 固定表で毎回同じ、1 = 発音ごとにばらつく、
    /// 2 = free-run）。`ctx` は 1 と 2 が使う、発音の時点の情報。ほかの音色は今までどおり。
    pub(super) fn start(&mut self, tone: u8, ctx: &PhaseCtx) {
        self.phases = if tone_def(tone).osc.is_wide() {
            match ctx.mode {
                1 => random_phases(ctx.seed, ctx.seq),
                2 => free_run_phases(
                    ParamView::of::<UnisonParams>(ctx.params),
                    ctx.freq,
                    ctx.secs,
                ),
                _ => start_phases(tone),
            }
        } else {
            start_phases(tone)
        };
        self.fmx = FmxState::new();
        self.osc2.reset();
        self.smp_pos = -1.0;
    }

    /// 発振器の位相を全部 `turn` 周だけ回す（合奏の奏者ごとに出だしの波形をずらす。
    /// `ensemble::phase_offset`）。`start` の直後に呼ぶ。声どうしの位相の差は変えない。
    pub(super) fn rotate(&mut self, turn: f32) {
        for ph in self.phases.iter_mut().chain(self.osc2.phase.iter_mut()) {
            *ph = (*ph + turn).fract();
        }
    }
}

/// 発振器に重ねる層の状態：サブ発振器の位相と、ノイズの層の明るさのフィルター。
#[derive(Clone, Copy)]
pub(super) struct LayerState {
    pub(super) sub_phase: f32,
    /// ノイズの層の 1 次のローパスの状態（`noise_tone`）。
    pub(super) noise_lp: f32,
}

impl LayerState {
    pub(super) const NEW: LayerState = LayerState {
        sub_phase: 0.0,
        noise_lp: 0.0,
    };

    /// 無音から鳴らすときの片付け。
    pub(super) fn start(&mut self) {
        *self = Self::NEW;
    }
}

/// 音ごとの時間とエンベロープ：音を鳴らしてからの時間、フィルターのエンベロープ、音程と FM のエンベロープ。
#[derive(Clone, Copy)]
pub(super) struct NoteEnv {
    /// 音を鳴らしてからの時間（秒）。ドラムの音作りにも使う。
    pub(super) t: f32,
    /// フィルターのエンベロープ（`fattack`・`fdecay`・`fsustain`・`frelease`）。
    pub(super) fenv: ModEnv,
    /// 音程のエンベロープの今の値（1 から 0 へ。`penv`・`pdecay`）。
    pub(super) penv: f32,
    /// FM の深さのエンベロープの今の値（1 から 0 へ。`fm_env`・`fm_decay`）。
    pub(super) fm_env: f32,
}

impl NoteEnv {
    pub(super) const NEW: NoteEnv = NoteEnv {
        t: 0.0,
        fenv: ModEnv::IDLE,
        penv: 0.0,
        fm_env: 0.0,
    };

    /// 音を鳴らし始めるとき（つないだ音 `&` は始め直さないので呼ばない）。`fattack` はフィルターの
    /// エンベロープの立ち上がり（`fattack` の値）。
    pub(super) fn start(&mut self, fattack: f32) {
        self.t = 0.0;
        self.fenv.start(fattack);
        self.penv = 1.0;
        self.fm_env = 1.0;
    }
}
