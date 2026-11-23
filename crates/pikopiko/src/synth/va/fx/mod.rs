//! # エフェクト（インサートとセンド）
//!
//! 音を受けて加工した音を返すエフェクト（インサート）を 1 つずつのファイルに分けて置き、
//! [`FxChain`] に並べてかける。チェーンは 2 か所で使う。
//!
//! - トラック（音量のあと、パン・サイドチェイン・送りの前）：[`FxChain::standard`]
//! - マスター（全トラックとセンドの戻りを混ぜたあとの仕上げ）：[`FxChain::master`]
//!
//! ```text
//! let track = FxChain::new().crusher().eq().comp().phaser().flanger(sample_rate);
//! let master = FxChain::new().bass_boost(sample_rate).saturate().limiter(sample_rate);
//! ```
//!
//! ディレイ・リバーブ・コーラスは、全トラックから送られた音を受けて戻りを返すセンドで、口が違う
//! ので [`send`] に分けた。
//!
//! ## なぜこの形か
//!
//! - エフェクトはこれからも増える（EQ のバンド、歪み、アンプ、キャビネットなど）。1 つ足すたびに
//!   エンジンの構造体・初期化・クリア・処理の 4 か所を直す形だと、足すほど読みにくくなる。
//!   ここでは、エフェクト 1 つ = ファイル 1 つ（合成の部品と、チェーンに入れるための [`Effect`] の
//!   実装）にし、足すときは「ファイルを足す → [`FxSlot`] に 1 行 → [`FxChain`] にメソッド 1 つ」で済む。
//! - チェーンは固定長の配列（[`MAX_FX`]）と列挙型 [`FxSlot`] で持ち、`match` で振り分ける。
//!   `Box<dyn Effect>` は使わない。音を作る処理（`render()`）でメモリを確保しないこと、
//!   どの環境でも同じ音になること（決定性）を守るため。メモリを確保するのはチェーンを作るとき
//!   （遅延線など）だけ。
//! - 1 つのエフェクトの仕事を「パラメータを読んで、かけるかどうかを決める（[`Effect::update`]）」と
//!   「1 サンプルを処理する（[`Effect::process`]）」に分ける。パラメータの目盛り（`%eq_gain` の 24 が
//!   0dB など）はエフェクトのファイルの中だけで知っていればよく、エンジンは目盛りを知らない。
//!
//! ## 守っている約束
//!
//! - [`FxChain::standard`] の順（グラニュラー → EQ（歪みの前のバンド）→ ウェーブフォルダー →
//!   歪み `tdrive` → ビットクラッシャー → EQ（歪みの後のバンド）→ トランジェントシェイパー →
//!   コンプレッサー → マルチバンドコンプ → フェイザー → フランジャー → コムフィルター →
//!   ハーモナイザー → ロータリー → テープストップ → テープ。実際の位置は `%ord_*` の既定で決まる）と [`FxChain::master`] の順（重低音 → クラックル → サチュレーション →
//!   マルチバンドコンプ → リミッター）は、既定値ではチェーンに分ける前の音と 1 サンプルも
//!   違わない（グラニュラー・歪み・歪みの前の EQ は既定で何もしない）（`tests/va_determinism.rs`・`tests/va_effects.rs`
//!   が見張る）。
//! - パラメータの番号は [`engine::param`](super::engine::param) に置いたまま（公開している番号で、
//!   変えられない）。エフェクトのファイルはそこから読む。トラックのチェーンにはトラックの
//!   パラメータ、マスターのチェーンには音源全体のパラメータを [`Params`] で渡す。
//! - マスターのチェーンは、リミッターを最後に置く（その前で音量が上がっても割れないように）。
//! - トラックのチェーンの順番は、MML の `%ord_tdrive`〜`%ord_flanger`・`%ord_grain`・`%ord_harm`（[`FxChain::order_by`]）で
//!   変えられる。文法は変えず、エフェクトごとの「並ぶ位置」をパラメータにした（小さいほど先、
//!   同じ値なら既定の順）。既定値は今の順そのままなので、書かなければ音は変わらない。
//!   歪みの前の EQ のバンドは歪みと同じ位置を読み、いつも歪みの直前に付いて動く（歪みの前で音を
//!   整えるという役目を、並べ替えても保つため）。マスターのチェーンは並べ替えない（リミッターを
//!   最後に置く約束を守るため）。

mod bass_boost;
mod comb;
mod comp;
mod crackle;
mod crusher;
mod deess;
pub(crate) mod drive;
mod eq;
mod exciter;
mod flanger;
mod fold;
mod fshift;
mod gate;
pub(crate) mod granular;
mod harmonizer;
mod imager;
mod limiter;
mod mbc;
mod phaser;
mod rotary;
mod saturate;
pub(crate) mod send;
mod stutter;
mod tape;
mod transient;
mod tstop;

pub(crate) use bass_boost::BassBoostFx;
pub(crate) use comb::CombFx;
pub(crate) use comp::CompFx;
pub(crate) use crackle::CrackleFx;
pub(crate) use crusher::CrusherFx;
pub(crate) use deess::DeessFx;
pub(crate) use drive::DriveFx;
pub(crate) use eq::EqFx;
pub(crate) use exciter::ExciterFx;
pub(crate) use flanger::FlangerFx;
pub(crate) use fold::FoldFx;
pub(crate) use fshift::FshiftFx;
pub(crate) use gate::GateFx;
pub(crate) use granular::GranularFx;
pub(crate) use harmonizer::HarmonizerFx;
pub(crate) use imager::ImagerFx;
pub(crate) use limiter::{lookahead_frames, LimiterFx};
pub(crate) use mbc::MbcFx;
pub(crate) use phaser::PhaserFx;
pub(crate) use rotary::RotaryFx;
pub(crate) use saturate::SaturateFx;
pub(crate) use stutter::StutterFx;
pub(crate) use tape::TapeFx;
pub(crate) use transient::TransientFx;
pub(crate) use tstop::TstopFx;

/// 1 つのトラックのチェーンに並べられるエフェクトの数の上限。
/// 作るときに超えたらパニックする（音を作る途中では増やさないので、作るときに気づける）。
pub(crate) const MAX_FX: usize = 22;

/// エフェクトが読むパラメータ（`%名前=値` の生の値の並び。添字は
/// [`engine::param`](super::engine::param) の番号）。トラックのチェーンにはトラックの値、
/// マスターのチェーンとセンドには音源全体の値を渡す。
///
/// パラメータのほかに、トラックの LFO がエフェクトへ向けた揺れ（今は EQ の 1 バンド目の周波数、
/// ワウ）も運ぶ。マスターのチェーンとセンドでは 0。
pub(crate) struct Params<'a> {
    values: &'a [u32],
    /// EQ の 1 バンド目の周波数に足す揺れ（`cutoff` と同じ目盛り。LFO の行き先 8）。
    pub(crate) eq_freq_mod: f32,
    /// 歪み `tdrive` の量に足す揺れ（LFO の行き先 13、深さ 100 で ±50）。
    pub(crate) drive_mod: f32,
    /// 曲の今のテンポ（BPM）。グラニュラーが粒を拍に合わせる（`gr_sync`）ときに読む。
    pub(crate) bpm: f32,
    /// トラックが鳴らしている音の高さ（Hz、和音なら 1 音目。鳴らしていなければ最後の音）。
    /// グラニュラーが粒を音の高さの速さで並べる（`gr_track`）ときに読む。
    pub(crate) note_hz: f32,
    /// グラニュラーが粒を読む録音（`gr_src` で選んだスロット。空なら `None`）。
    pub(crate) grain_src: Option<&'a crate::synth::va::sample::DrumSample>,
    /// 鳴っている和音の音の高さ（Hz、`gr_voices` が粒ごとに選ぶ）と、その数。
    pub(crate) chord_hz: [f32; 8],
    pub(crate) chord_n: usize,
    /// 値と録音の「世代」。エンジンが値・録音を書くたびに進める。付けた（`Some`）ときだけ、
    /// チェーンは世代と揺れ・テンポ・音の高さが前と同じあいだ `update` を飛ばす（[`ParamsKey`]）。
    /// 付けない（`None`）なら毎回 `update` を呼ぶ（値の配列を直接差し替えるテストなど）。
    gen: Option<u32>,
}

/// `update` の入力のうち、変わりうるものをまとめた鍵。同じ鍵なら `update` を呼び直しても
/// 何も変わない（冪等）ので、チェーンは前回の結果を使い回す。
///
/// 浮動小数点は `to_bits` で比べる（`NaN`・`-0.0` も別の値として区別し、取りこぼさない）。
/// 録音（`grain_src`）は世代で見分ける（差し替えは世代を進める）。
#[derive(Clone, Copy, PartialEq)]
struct ParamsKey {
    gen: u32,
    sample_rate: u32,
    mods: [u32; 4],
    chord_hz: [u32; 8],
    chord_n: usize,
}

impl<'a> Params<'a> {
    /// パラメータの値だけ（揺れなし）。
    pub(crate) const fn new(values: &'a [u32]) -> Self {
        Params {
            values,
            eq_freq_mod: 0.0,
            drive_mod: 0.0,
            bpm: 120.0,
            note_hz: 0.0,
            grain_src: None,
            chord_hz: [0.0; 8],
            chord_n: 0,
            gen: None,
        }
    }

    /// グラニュラーが粒を読む録音（`gr_src`）を付ける。
    pub(crate) const fn with_grain_src(
        mut self,
        src: Option<&'a crate::synth::va::sample::DrumSample>,
    ) -> Self {
        self.grain_src = src;
        self
    }

    /// 鳴っている和音の音の高さを付ける（`gr_voices`）。
    pub(crate) const fn with_chord_hz(mut self, hz: [f32; 8], n: usize) -> Self {
        self.chord_hz = hz;
        self.chord_n = n;
        self
    }

    /// グラニュラーが読む、テンポと鳴らしている音の高さを付ける。
    pub(crate) const fn with_grain_ctx(mut self, bpm: f32, note_hz: f32) -> Self {
        self.bpm = bpm;
        self.note_hz = note_hz;
        self
    }

    /// EQ の 1 バンド目の周波数に足す揺れを付ける（ワウ）。
    pub(crate) const fn with_eq_freq_mod(mut self, v: f32) -> Self {
        self.eq_freq_mod = v;
        self
    }

    /// 歪みの量に足す揺れを付ける。
    pub(crate) const fn with_drive_mod(mut self, v: f32) -> Self {
        self.drive_mod = v;
        self
    }

    /// 値・録音の世代を付ける。付けると、チェーンは入力が変わらないあいだ `update` を飛ばす。
    pub(crate) const fn with_gen(mut self, gen: u32) -> Self {
        self.gen = Some(gen);
        self
    }

    /// `update` を飛ばしてよいかの鍵。世代がなければ `None`（飛ばさない）。
    fn key(&self, sample_rate: f32) -> Option<ParamsKey> {
        let gen = self.gen?;
        let mut chord_hz = [0u32; 8];
        for (o, v) in chord_hz.iter_mut().zip(self.chord_hz) {
            *o = v.to_bits();
        }
        Some(ParamsKey {
            gen,
            sample_rate: sample_rate.to_bits(),
            mods: [
                self.eq_freq_mod.to_bits(),
                self.drive_mod.to_bits(),
                self.bpm.to_bits(),
                self.note_hz.to_bits(),
            ],
            chord_hz,
            chord_n: self.chord_n,
        })
    }

    /// 生の値（整数）。
    pub(crate) fn raw(&self, id: impl Into<usize>) -> u32 {
        self.values[id.into()]
    }

    /// 浮動小数点にした値（目盛りの換算はエフェクトの側で行う）。
    pub(crate) fn get(&self, id: u8) -> f32 {
        self.values[id as usize] as f32
    }

    /// 2 ページ目（256 番以降）のパラメータの値。
    pub(crate) fn get_hi(&self, id: u16) -> f32 {
        self.values[usize::from(id)] as f32
    }
}

/// チェーンに入れるエフェクトの口。
///
/// 1 サンプルごとに、まず [`update`](Effect::update) でパラメータを読み、`true` のときだけ
/// [`process`](Effect::process) を呼ぶ。どちらもメモリを確保しない・パニックしない。
pub(crate) trait Effect {
    /// パラメータを読み、処理に使う値（係数の元）を覚える。かけるなら `true`。
    ///
    /// 使っていない間は `false` を返して計算を省き、音を 1 サンプルも変えない。遅延線や
    /// フィルターの状態を持つエフェクトは、一度でも使ったら（パラメータを戻しても）`true` を
    /// 返し続ける（状態を急に切って音がとぎれないように）。
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool;

    /// 1 サンプル（左右）を処理する。`update` が覚えた値を使う。
    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2];

    /// 状態を作ったときに戻す（曲の頭に戻すとき。`Synth::reset`）。
    fn clear(&mut self);
}

/// 入力が 1 秒続けて聞こえないほど小さい（絶対値 1e-20 未満）あいだの見張り。
///
/// フィードバックのあるフィルター（ヒルベルト変換のオールパス・ハイパス）は、入力が 0 になっても
/// 状態が厳密な 0 にならず、非正規化数（約 1e-45）の底で止まる。CPU によっては非正規化数の演算が
/// 桁違いに遅く、無音のあいだも毎サンプル重いままになる（`tests/va_silence.rs`）。そこで、無音が
/// 1 秒続いたら状態を 0 にして（このとき状態はとうに −400 dB 以下で、音は変わらない）、
/// 次の音が来るまで処理を飛ばして入力をそのまま返す。
#[derive(Default)]
pub(crate) struct SilenceGate {
    quiet: u32,
}

/// [`SilenceGate::tick`] の答え。
pub(crate) enum Quiet {
    /// 普通に処理する。
    Run,
    /// 無音が続いた：状態を 0 にして、この 1 サンプルは入力を返す。
    Flush,
    /// 状態を 0 にしたあと：処理を飛ばして入力を返す。
    Skip,
}

impl SilenceGate {
    /// 聞こえないとみなす絶対値。
    const SILENT: f32 = 1e-20;

    pub(crate) fn tick(&mut self, x: [f32; 2], sample_rate: f32) -> Quiet {
        if x[0].abs() >= Self::SILENT || x[1].abs() >= Self::SILENT {
            self.quiet = 0;
            return Quiet::Run;
        }
        let limit = sample_rate.max(1.0) as u32;
        if self.quiet < limit {
            self.quiet += 1;
            if self.quiet == limit {
                return Quiet::Flush;
            }
            return Quiet::Run;
        }
        Quiet::Skip
    }

    pub(crate) fn reset(&mut self) {
        self.quiet = 0;
    }
}

/// チェーンの 1 枠。新しいエフェクトはここに 1 行足す。
///
/// 枠ごとの大きさは違う（4 バンドの EQ が大きい）が、チェーンは作るときに一度だけ並べる固定長の
/// 配列なので、そのまま持つ（`Box` にすると、毎サンプルの処理に間接参照が 1 つ増える）。
#[allow(clippy::large_enum_variant)]
pub(crate) enum FxSlot {
    Crusher(CrusherFx),
    Drive(DriveFx),
    Eq(EqFx),
    Comp(CompFx),
    Phaser(PhaserFx),
    Flanger(FlangerFx),
    Granular(GranularFx),
    Harmonizer(HarmonizerFx),
    BassBoost(BassBoostFx),
    Saturate(SaturateFx),
    Limiter(LimiterFx),
    Mbc(MbcFx),
    Tape(TapeFx),
    Tstop(TstopFx),
    Crackle(CrackleFx),
    Rotary(RotaryFx),
    Transient(TransientFx),
    Fold(FoldFx),
    Comb(CombFx),
    Gate(GateFx),
    Deess(DeessFx),
    Exciter(ExciterFx),
    Imager(ImagerFx),
    Fshift(FshiftFx),
    Stutter(StutterFx),
}

impl Effect for FxSlot {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        match self {
            FxSlot::Crusher(f) => f.update(p, sample_rate),
            FxSlot::Drive(f) => f.update(p, sample_rate),
            FxSlot::Eq(f) => f.update(p, sample_rate),
            FxSlot::Comp(f) => f.update(p, sample_rate),
            FxSlot::Phaser(f) => f.update(p, sample_rate),
            FxSlot::Flanger(f) => f.update(p, sample_rate),
            FxSlot::Granular(f) => f.update(p, sample_rate),
            FxSlot::Harmonizer(f) => f.update(p, sample_rate),
            FxSlot::BassBoost(f) => f.update(p, sample_rate),
            FxSlot::Saturate(f) => f.update(p, sample_rate),
            FxSlot::Limiter(f) => f.update(p, sample_rate),
            FxSlot::Mbc(f) => f.update(p, sample_rate),
            FxSlot::Tape(f) => f.update(p, sample_rate),
            FxSlot::Tstop(f) => f.update(p, sample_rate),
            FxSlot::Crackle(f) => f.update(p, sample_rate),
            FxSlot::Rotary(f) => f.update(p, sample_rate),
            FxSlot::Transient(f) => f.update(p, sample_rate),
            FxSlot::Fold(f) => f.update(p, sample_rate),
            FxSlot::Comb(f) => f.update(p, sample_rate),
            FxSlot::Gate(f) => f.update(p, sample_rate),
            FxSlot::Deess(f) => f.update(p, sample_rate),
            FxSlot::Exciter(f) => f.update(p, sample_rate),
            FxSlot::Imager(f) => f.update(p, sample_rate),
            FxSlot::Fshift(f) => f.update(p, sample_rate),
            FxSlot::Stutter(f) => f.update(p, sample_rate),
        }
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        match self {
            FxSlot::Crusher(f) => f.process(x, sample_rate),
            FxSlot::Drive(f) => f.process(x, sample_rate),
            FxSlot::Eq(f) => f.process(x, sample_rate),
            FxSlot::Comp(f) => f.process(x, sample_rate),
            FxSlot::Phaser(f) => f.process(x, sample_rate),
            FxSlot::Flanger(f) => f.process(x, sample_rate),
            FxSlot::Granular(f) => f.process(x, sample_rate),
            FxSlot::Harmonizer(f) => f.process(x, sample_rate),
            FxSlot::BassBoost(f) => f.process(x, sample_rate),
            FxSlot::Saturate(f) => f.process(x, sample_rate),
            FxSlot::Limiter(f) => f.process(x, sample_rate),
            FxSlot::Mbc(f) => f.process(x, sample_rate),
            FxSlot::Tape(f) => f.process(x, sample_rate),
            FxSlot::Tstop(f) => f.process(x, sample_rate),
            FxSlot::Crackle(f) => f.process(x, sample_rate),
            FxSlot::Rotary(f) => f.process(x, sample_rate),
            FxSlot::Transient(f) => f.process(x, sample_rate),
            FxSlot::Fold(f) => f.process(x, sample_rate),
            FxSlot::Comb(f) => f.process(x, sample_rate),
            FxSlot::Gate(f) => f.process(x, sample_rate),
            FxSlot::Deess(f) => f.process(x, sample_rate),
            FxSlot::Exciter(f) => f.process(x, sample_rate),
            FxSlot::Imager(f) => f.process(x, sample_rate),
            FxSlot::Fshift(f) => f.process(x, sample_rate),
            FxSlot::Stutter(f) => f.process(x, sample_rate),
        }
    }

    fn clear(&mut self) {
        match self {
            FxSlot::Crusher(f) => f.clear(),
            FxSlot::Drive(f) => f.clear(),
            FxSlot::Eq(f) => f.clear(),
            FxSlot::Comp(f) => f.clear(),
            FxSlot::Phaser(f) => f.clear(),
            FxSlot::Flanger(f) => f.clear(),
            FxSlot::Granular(f) => f.clear(),
            FxSlot::Harmonizer(f) => f.clear(),
            FxSlot::BassBoost(f) => f.clear(),
            FxSlot::Saturate(f) => f.clear(),
            FxSlot::Limiter(f) => f.clear(),
            FxSlot::Mbc(f) => f.clear(),
            FxSlot::Tape(f) => f.clear(),
            FxSlot::Tstop(f) => f.clear(),
            FxSlot::Crackle(f) => f.clear(),
            FxSlot::Rotary(f) => f.clear(),
            FxSlot::Transient(f) => f.clear(),
            FxSlot::Fold(f) => f.clear(),
            FxSlot::Comb(f) => f.clear(),
            FxSlot::Gate(f) => f.clear(),
            FxSlot::Deess(f) => f.clear(),
            FxSlot::Exciter(f) => f.clear(),
            FxSlot::Imager(f) => f.clear(),
            FxSlot::Fshift(f) => f.clear(),
            FxSlot::Stutter(f) => f.clear(),
        }
    }
}

/// トラックのエフェクトを並べた順にかけるチェーン。メソッドをつないで作る。
///
/// 作るとき（メソッドをつなぐとき）に並べ、音を作る途中では並べ替えない・増やさない。
pub(crate) struct FxChain {
    /// 枠（[`MAX_FX`] 個）。ヒープに置く：枠を全部並べると 45 KB ほどあり、メソッドをつなぐたびに
    /// 値で受け渡すと、最適化しないビルドでは呼び出しごとにスタックへ写しが積まれる。既定のチェーン
    /// （[`FxChain::standard`]）だけで数 MB になり、主スレッドのスタックが 1 MB の Windows で
    /// あふれていた。枠を確保するのは作るときだけで、音を作る途中では確保しない。
    slots: Box<[Option<FxSlot>]>,
    /// 枠ごとの「並ぶ位置」を読むパラメータの番号（[`FxChain::order_by`]）。どの枠にもなければ、
    /// 並べた順のまま（マスターのチェーン）。
    order: [Option<u16>; MAX_FX],
    /// 並べ替えを使うか（どれかの枠に `order` がある）。
    ordered: bool,
    /// 最後に並べた時の枠ごとの順番の値（[`FxChain::sort_key`]）。変わったときだけ並べ直す。
    keys: [u32; MAX_FX],
    /// 今かける順（枠の添字の並び）。
    perm: [u8; MAX_FX],
    /// 並べた枠の数。
    len: usize,
    /// 最後に `update` を呼んだときの入力の鍵。同じ鍵のあいだは `update` と並べ直しを飛ばす。
    last_key: Option<ParamsKey>,
    /// 最後の `update` の結果から作った、かける枠の添字（かける順）。同じ鍵のあいだはこれだけを回し、
    /// 使っていない枠を見回さない。
    run: [u8; MAX_FX],
    /// `run` の有効な数。
    run_n: usize,
}

impl FxChain {
    /// 空のチェーン（何もかけない）。
    pub(crate) fn new() -> Self {
        FxChain {
            slots: (0..MAX_FX).map(|_| None).collect(),
            order: [None; MAX_FX],
            ordered: false,
            keys: [u32::MAX; MAX_FX],
            perm: core::array::from_fn(|i| i as u8),
            len: 0,
            last_key: None,
            run: [0; MAX_FX],
            run_n: 0,
        }
    }

    /// `va` のトラックの既定のチェーン（グラニュラー → EQ（歪みの前のバンド）→ 歪み →
    /// ビットクラッシャー → EQ（歪みの後のバンド）→ コンプレッサー → フェイザー → フランジャー）。
    /// 発振器の音を粒に切ってから（colour bass などで、刻んだ音を歪みとコンプで太らせる流れ）、
    /// 歪ませる前に音を整え（ギターのアンプの前段）、歪ませ、音を粗くしてから音色を整え
    /// （キャビネット）、粒をそろえ、最後に揺らす順。グラニュラーは最後に足すが、並ぶ位置の既定が
    /// 0（`ord_grain`）なので先頭にかかる。
    ///
    /// どの枠も MML から位置を変えられる（`%ord_tdrive` など。[`FxChain::order_by`]）。歪みの前の
    /// EQ は歪みと同じ位置（`ord_tdrive`）を読み、歪みの直前に付いて動く。
    pub(crate) fn standard(sample_rate: u32) -> Self {
        use crate::synth::va::engine::param;
        Self::new()
            .eq_pre()
            .order_by(param::ORD_TDRIVE)
            .fold()
            .order_by(param::ORD_FOLD)
            .drive()
            .order_by(param::ORD_TDRIVE)
            .crusher()
            .order_by(param::ORD_CRUSH)
            .eq()
            .order_by(param::ORD_EQ)
            .transient()
            .order_by(param::ORD_TS)
            .comp()
            .order_by(param::ORD_COMP)
            .mbc()
            .order_by(param::ORD_MBC)
            .phaser()
            .order_by(param::ORD_PHASER)
            .flanger(sample_rate)
            .order_by(param::ORD_FLANGER)
            .comb(sample_rate)
            .order_by(param::ORD_COMB)
            .granular(sample_rate)
            .order_by(param::ORD_GRAIN)
            .harmonizer(sample_rate)
            .order_by(param::ORD_HARM)
            .rotary(sample_rate)
            .order_by(param::ORD_ROT)
            .tstop(sample_rate)
            .order_by(param::ORD_TSTOP)
            .tape(sample_rate)
            .order_by(param::ORD_TAPE)
            .gate()
            .order_by(param::ORD_GATE)
            .deess()
            .order_by(param::ORD_DEESS)
            .exciter()
            .order_by(param::ORD_EXC)
            .fshift()
            .order_by(param::ORD_FSHIFT)
            .imager()
            .order_by(param::ORD_IMG)
            .stutter(sample_rate)
            .order_by(param::ORD_STUT)
    }

    /// `va` のマスターの既定のチェーン（重低音 → サチュレーション → マルチバンドコンプ →
    /// リミッター）。低音を足してから歪ませ（足した低音にも倍音が乗って小さいスピーカーでも聞こえる）、
    /// 帯域ごとに音量をならしてから、最後にリミッターで上限を超えないようにする。
    /// リミッターは先読みの分だけ音を遅らせる（[`lookahead_frames`]）。
    pub(crate) fn master(sample_rate: u32) -> Self {
        Self::new()
            .bass_boost(sample_rate)
            .crackle()
            .saturate()
            .mbc_master()
            .limiter(sample_rate)
    }

    /// トラック単位の歪みを足す（[`DriveFx`]）。
    pub(crate) fn drive(self) -> Self {
        self.push(FxSlot::Drive(DriveFx::new()))
    }

    /// ウェーブフォルダーを足す（[`FoldFx`]）。
    pub(crate) fn fold(self) -> Self {
        self.push(FxSlot::Fold(FoldFx::new()))
    }

    /// ノイズゲートを足す（[`GateFx`]）。
    pub(crate) fn gate(self) -> Self {
        self.push(FxSlot::Gate(GateFx::new()))
    }

    /// ディエッサーを足す（[`DeessFx`]）。
    pub(crate) fn deess(self) -> Self {
        self.push(FxSlot::Deess(DeessFx::new()))
    }

    /// エキサイターを足す（[`ExciterFx`]）。
    pub(crate) fn exciter(self) -> Self {
        self.push(FxSlot::Exciter(ExciterFx::new()))
    }

    /// ステレオイメージャーを足す（[`ImagerFx`]）。
    pub(crate) fn imager(self) -> Self {
        self.push(FxSlot::Imager(ImagerFx::new()))
    }

    /// スタッターを足す（[`StutterFx`]。バッファをここで確保する）。
    pub(crate) fn stutter(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Stutter(StutterFx::new(sample_rate)))
    }

    /// 周波数シフターを足す（[`FshiftFx`]）。
    pub(crate) fn fshift(self) -> Self {
        self.push(FxSlot::Fshift(FshiftFx::new()))
    }

    /// トランジェントシェイパーを足す（[`TransientFx`]）。
    pub(crate) fn transient(self) -> Self {
        self.push(FxSlot::Transient(TransientFx::new()))
    }

    /// コムフィルターを足す（[`CombFx`]。遅延線をここで確保する）。
    pub(crate) fn comb(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Comb(CombFx::new(sample_rate)))
    }

    /// ロータリーを足す（[`RotaryFx`]。遅延線をここで確保する）。
    pub(crate) fn rotary(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Rotary(RotaryFx::new(sample_rate)))
    }

    /// ビットクラッシャーを足す（[`CrusherFx`]）。
    pub(crate) fn crusher(self) -> Self {
        self.push(FxSlot::Crusher(CrusherFx::new()))
    }

    /// 4 バンドの EQ のうち、歪みの後のバンド（`eqN_pre` = 0）を受け持つ段を足す（[`EqFx::post`]）。
    pub(crate) fn eq(self) -> Self {
        self.push(FxSlot::Eq(EqFx::post()))
    }

    /// 4 バンドの EQ のうち、歪みの前のバンド（`eqN_pre` = 1）を受け持つ段を足す（[`EqFx::pre`]）。
    pub(crate) fn eq_pre(self) -> Self {
        self.push(FxSlot::Eq(EqFx::pre()))
    }

    /// コンプレッサーを足す（[`CompFx`]）。
    pub(crate) fn comp(self) -> Self {
        self.push(FxSlot::Comp(CompFx::new()))
    }

    /// トラック用のマルチバンドコンプを足す（[`MbcFx::track`]）。
    pub(crate) fn mbc(self) -> Self {
        self.push(FxSlot::Mbc(MbcFx::track()))
    }

    /// マスター用のマルチバンドコンプを足す（[`MbcFx::master`]）。
    pub(crate) fn mbc_master(self) -> Self {
        self.push(FxSlot::Mbc(MbcFx::master()))
    }

    /// フェイザーを足す（[`PhaserFx`]）。
    pub(crate) fn phaser(self) -> Self {
        self.push(FxSlot::Phaser(PhaserFx::new()))
    }

    /// フランジャーを足す（[`FlangerFx`]。遅延線をここで確保する）。
    pub(crate) fn flanger(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Flanger(FlangerFx::new(sample_rate)))
    }

    /// グラニュラーを足す（[`GranularFx`]。録るバッファをここで確保する）。
    pub(crate) fn granular(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Granular(GranularFx::new(sample_rate)))
    }

    /// ハーモナイザーを足す（[`HarmonizerFx`]。遅延線をここで確保する）。
    pub(crate) fn harmonizer(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Harmonizer(HarmonizerFx::new(sample_rate)))
    }

    /// テープ風の揺れと飽和を足す（[`TapeFx`]。遅延線をここで確保する）。
    pub(crate) fn tape(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Tape(TapeFx::new(sample_rate)))
    }

    /// テープストップを足す（[`TstopFx`]。バッファをここで確保する）。
    pub(crate) fn tstop(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Tstop(TstopFx::new(sample_rate)))
    }

    /// レコードのクラックルを足す（[`CrackleFx`]。マスター用）。
    pub(crate) fn crackle(self) -> Self {
        self.push(FxSlot::Crackle(CrackleFx::new()))
    }

    /// 重低音の持ち上げを足す（[`BassBoostFx`]）。
    pub(crate) fn bass_boost(self, sample_rate: u32) -> Self {
        self.push(FxSlot::BassBoost(BassBoostFx::new(sample_rate)))
    }

    /// サチュレーションを足す（[`SaturateFx`]）。
    pub(crate) fn saturate(self) -> Self {
        self.push(FxSlot::Saturate(SaturateFx::new()))
    }

    /// リミッターを足す（[`LimiterFx`]）。マスターでは最後に置く。
    pub(crate) fn limiter(self, sample_rate: u32) -> Self {
        self.push(FxSlot::Limiter(LimiterFx::new(sample_rate)))
    }

    /// 直前に足した枠の「並ぶ位置」を、パラメータ `id` の値で決めるようにする（MML から順番を
    /// 変える口）。値が小さい枠ほど先にかかり、同じ値なら並べた順。
    ///
    /// 位置を持つチェーンでは、どの枠にも `order_by` を付ける（付けていない枠は位置 0 として
    /// 先頭に寄る）。空のチェーンに付けたらパニックする（作るときの誤り）。
    pub(crate) fn order_by(mut self, id: impl Into<u16>) -> Self {
        assert!(
            self.len > 0,
            "FxChain::order_by はエフェクトを足した後に呼ぶ"
        );
        self.order[self.len - 1] = Some(id.into());
        self.ordered = true;
        self
    }

    /// 空いている枠の先頭に入れる。[`MAX_FX`] を超えたらパニックする（作るときの誤り）。
    fn push(mut self, slot: FxSlot) -> Self {
        assert!(
            self.len < MAX_FX,
            "FxChain に MAX_FX より多くのエフェクトを並べた"
        );
        self.slots[self.len] = Some(slot);
        self.len += 1;
        self
    }

    /// 枠 `i` の順番の値。位置（パラメータの値、0〜9）を上の桁、並べた順を下の桁にするので、
    /// 同じ位置なら並べた順になり、値がすべて違う（並べ替えの結果が 1 つに決まる）。
    fn sort_key(&self, p: &Params<'_>, i: usize) -> u32 {
        let pos = self.order[i].map_or(0, |id| p.raw(id));
        pos * MAX_FX as u32 + i as u32
    }

    /// 位置のパラメータが変わっていたら、かける順を並べ直す。毎サンプル呼ぶが、並べ直すのは
    /// 値が変わったときだけ（8 個以下の挿入ソート。メモリは確保しない）。
    fn reorder(&mut self, p: &Params<'_>) {
        let mut keys = [u32::MAX; MAX_FX];
        for (i, k) in keys.iter_mut().enumerate().take(self.len) {
            *k = self.sort_key(p, i);
        }
        if keys == self.keys {
            return;
        }
        self.keys = keys;
        for (i, slot) in self.perm.iter_mut().enumerate() {
            *slot = i as u8;
        }
        for i in 1..self.len {
            let mut j = i;
            while j > 0 && keys[self.perm[j - 1] as usize] > keys[self.perm[j] as usize] {
                self.perm.swap(j - 1, j);
                j -= 1;
            }
        }
    }

    /// 並べた順（位置を持つチェーンでは位置の順）にかける。使っていないエフェクトは飛ばす。
    ///
    /// 順番を変えても各エフェクトの状態（遅延線・フィルター）はそのまま持ち越す（並べ替えた瞬間に
    /// 音がとぎれないように）。
    pub(crate) fn process(&mut self, p: &Params<'_>, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        // 入力が前と同じなら `update` と並べ直しを飛ばし、かける枠の一覧だけを回す
        let key = p.key(sample_rate);
        if key.is_some() && key == self.last_key {
            let mut y = x;
            for k in 0..self.run_n {
                if let Some(fx) = self.slots[self.run[k] as usize].as_mut() {
                    y = fx.process(y, sample_rate);
                }
            }
            return y;
        }
        self.last_key = None;
        self.run_n = 0;
        let mut y = x;
        if !self.ordered {
            for (i, slot) in self.slots.iter_mut().enumerate() {
                let Some(fx) = slot.as_mut() else { continue };
                if fx.update(p, sample_rate) {
                    self.run[self.run_n] = i as u8;
                    self.run_n += 1;
                    y = fx.process(y, sample_rate);
                }
            }
        } else {
            self.reorder(p);
            for k in 0..self.len {
                let i = self.perm[k] as usize;
                if let Some(fx) = self.slots[i].as_mut() {
                    if fx.update(p, sample_rate) {
                        self.run[self.run_n] = i as u8;
                        self.run_n += 1;
                        y = fx.process(y, sample_rate);
                    }
                }
            }
        }
        self.last_key = key;
        y
    }

    /// すべてのエフェクトを作ったときの状態に戻す。
    pub(crate) fn clear(&mut self) {
        for fx in self.slots.iter_mut().flatten() {
            fx.clear();
        }
        // `clear` は「使っているか」も戻すので、次の呼びでは必ず `update` する
        self.last_key = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::va::engine::param;
    use crate::synth::va::VA;

    /// `va` のパラメータの既定値の並び。
    fn defaults() -> Vec<u32> {
        VA.params.iter().map(|p| p.default).collect()
    }

    fn run(chain: &mut FxChain, params: &[u32], n: usize) -> Vec<[f32; 2]> {
        let p = Params::new(params);
        (0..n)
            .map(|i| {
                let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
                chain.process(&p, [x, -x], 48_000.0)
            })
            .collect()
    }

    #[test]
    fn empty_chain_passes_through() {
        let mut chain = FxChain::new();
        let out = run(&mut chain, &defaults(), 64);
        for (i, y) in out.iter().enumerate() {
            let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
            assert_eq!(*y, [x, -x]);
        }
    }

    #[test]
    fn standard_chain_with_defaults_changes_nothing() {
        let mut empty = FxChain::new();
        let mut standard = FxChain::standard(48_000);
        let d = defaults();
        assert_eq!(run(&mut empty, &d, 256), run(&mut standard, &d, 256));
    }

    /// 世代つき（`update` を飛ばす）と世代なし（毎回 `update`）で、同じ入力に対して全サンプルが
    /// 一致する。値の変更・揺れ・音の高さ・`clear` を途中で挟む。
    #[test]
    fn update_skip_is_bit_exact() {
        let mut slow = FxChain::standard(48_000);
        let mut fast = FxChain::standard(48_000);
        let mut vals = defaults();
        for (id, v) in [
            (param::TAPE, 60),
            (param::COMP, 50),
            (param::ROT, 70),
            (param::HARM, 50),
            (param::COMB, 40),
            (param::GRAIN, 60),
        ] {
            vals[usize::from(id)] = v;
        }
        let mut gen = 0u32;
        for i in 0..6_000usize {
            if i % 1_500 == 0 {
                // 値を書く（世代を進める）
                vals[usize::from(param::TAPE)] = (i / 1_500 * 25) as u32;
                vals[usize::from(param::ORD_GRAIN)] = (i / 1_500 % 3) as u32;
                gen += 1;
            }
            if i == 3_000 {
                slow.clear();
                fast.clear();
            }
            let hz = 220.0 + (i / 700) as f32 * 11.0;
            let m = (i / 300) as f32 * 0.5;
            let x = ((i % 37) as f32 / 18.0 - 1.0) * 0.8;
            let pa = Params::new(&vals)
                .with_grain_ctx(120.0, hz)
                .with_eq_freq_mod(m);
            let a = slow.process(&pa, [x, -x], 48_000.0);
            let pb = pa.with_gen(gen);
            let b = fast.process(&pb, [x, -x], 48_000.0);
            assert_eq!(a, b, "sample {i}");
        }
    }

    #[test]
    fn order_matters() {
        // 歪ませてから EQ と、EQ してから歪ませるのでは音が違う（並べた順にかかっている）
        let mut d = defaults();
        d[param::CRUSH_BITS as usize] = 3;
        d[param::EQ_GAIN as usize] = 40;
        let mut a = FxChain::new().crusher().eq();
        let mut b = FxChain::new().eq().crusher();
        assert_ne!(run(&mut a, &d, 256), run(&mut b, &d, 256));
    }

    #[test]
    fn clear_returns_to_unused_state() {
        let mut d = defaults();
        d[param::EQ_GAIN as usize] = 40;
        let mut chain = FxChain::standard(48_000);
        let first = run(&mut chain, &d, 128);
        chain.clear();
        assert_eq!(run(&mut chain, &d, 128), first);
    }

    #[test]
    fn master_chain_keeps_quiet_sound_with_defaults() {
        // 既定値では重低音 0dB・サチュレーションなし・マルチバンドコンプなし。リミッターは上限より
        // 小さい音を変えず、先読みの分（`lookahead_frames`）だけ遅らせる
        let mut master = FxChain::master(48_000);
        let mut empty = FxChain::new();
        let d = defaults();
        let n = lookahead_frames(48_000);
        let dry = run(&mut empty, &d, 256);
        let wet = run(&mut master, &d, 256);
        assert!(wet[..n].iter().all(|y| *y == [0.0, 0.0]));
        assert_eq!(&wet[n..], &dry[..256 - n]);
    }

    #[test]
    fn mbc_slots_are_off_by_default_and_work_when_asked() {
        // トラック用：既定（0）では音を変えず、強さを上げると変わる
        let d = defaults();
        let mut off = FxChain::new().mbc();
        assert_eq!(run(&mut FxChain::new(), &d, 256), run(&mut off, &d, 256));
        let mut on_params = defaults();
        on_params[param::MBC as usize] = 100;
        let mut on = FxChain::new().mbc();
        assert_ne!(
            run(&mut FxChain::new(), &on_params, 2048),
            run(&mut on, &on_params, 2048)
        );
        // マスター用は音源全体のパラメータ（`mst_mbc`）で動き、トラック用の `mbc` では動かない
        let mut master = FxChain::new().mbc_master();
        assert_eq!(
            run(&mut FxChain::new(), &on_params, 256),
            run(&mut master, &on_params, 256)
        );
        let mut master_on_params = defaults();
        master_on_params[param::MST_MBC as usize] = 100;
        let mut master = FxChain::new().mbc_master();
        assert_ne!(
            run(&mut FxChain::new(), &master_on_params, 2048),
            run(&mut master, &master_on_params, 2048)
        );
    }

    #[test]
    fn master_chain_ends_with_limiter() {
        // 重低音とサチュレーションで大きくしても、最後のリミッターで上限（0.95、丸めの誤差を除く）を超えない
        let mut d = defaults();
        d[param::BASS_BOOST as usize] = 24;
        d[param::SAT as usize] = 100;
        let mut master = FxChain::master(48_000);
        let p = Params::new(&d);
        for i in 0..4_800 {
            let x = if i % 40 < 20 { 0.9 } else { -0.9 };
            let y = master.process(&p, [x, x], 48_000.0);
            assert!(y[0].abs() <= 0.951 && y[1].abs() <= 0.951, "{y:?}");
        }
    }

    #[test]
    fn standard_order_params_follow_the_default_order() {
        // 既定値の位置では、並べた順（位置を持たない同じチェーン）と 1 サンプルも違わない
        let mut d = defaults();
        d[param::CRUSH_BITS as usize] = 4;
        d[param::EQ_GAIN as usize] = 40;
        d[param::COMP as usize] = 60;
        d[param::TDRIVE as usize] = 50;
        let mut plain = FxChain::new()
            .eq_pre()
            .drive()
            .crusher()
            .eq()
            .comp()
            .phaser()
            .flanger(48_000);
        let mut standard = FxChain::standard(48_000);
        assert_eq!(run(&mut plain, &d, 512), run(&mut standard, &d, 512));
    }

    #[test]
    fn order_params_move_effects() {
        // EQ を歪みの前（位置 0）へ動かすと、EQ → 歪みの順で並べたチェーンと同じ音
        let mut d = defaults();
        d[param::EQ_GAIN as usize] = 44;
        d[param::TDRIVE as usize] = 80;
        let mut expect = FxChain::new().eq().drive();
        let want = run(&mut expect, &d, 512);
        let mut standard = FxChain::standard(48_000);
        assert_ne!(run(&mut standard, &d, 512), want, "既定では歪みが先");
        d[param::ORD_EQ as usize] = 0;
        let mut moved = FxChain::standard(48_000);
        assert_eq!(run(&mut moved, &d, 512), want);
    }

    #[test]
    fn eq_pre_band_stays_just_before_drive() {
        // 歪みを最後（位置 9）へ動かしても、歪みの前のバンドは歪みの直前に付いて動く
        let mut d = defaults();
        d[param::EQ_TYPE as usize] = 5;
        d[param::EQ_FREQ as usize] = 40;
        d[param::EQ_PRE as usize] = 1;
        d[param::TDRIVE as usize] = 80;
        d[param::CRUSH_BITS as usize] = 4;
        d[param::ORD_TDRIVE as usize] = 9;
        let mut expect = FxChain::new().crusher().eq_pre().drive();
        let mut moved = FxChain::standard(48_000);
        assert_eq!(run(&mut moved, &d, 512), run(&mut expect, &d, 512));
    }

    #[test]
    #[should_panic(expected = "MAX_FX")]
    fn too_many_effects_panics_when_building() {
        let mut chain = FxChain::new();
        for _ in 0..=MAX_FX {
            chain = chain.crusher();
        }
    }
}
