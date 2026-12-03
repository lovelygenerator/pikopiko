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
//! let master = FxChain::new().bass_boost(sample_rate).saturate();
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
//!   実装）にし、足すときは「ファイルを足す → `fx_slots!` の一覧に 1 行 → [`FxChain`] にメソッド 1 つ
//!   （`chain.rs`）」で済む。[`FxSlot`] の振り分けはその一覧から作る。
//!
//! ## ファイルの分け方
//!
//! このファイルは口（[`Effect`]）・枠の種類（`fx_slots!` と [`FxSlot`]）・チェーンの大きさの上限
//! （[`MAX_FX`]）だけを持つ。チェーンの作り方とかけ方は `chain.rs`（[`FxChain`]）、エフェクトが読む
//! パラメータは `params.rs`（[`Params`]）、無音の見張りは `silence.rs`（[`SilenceGate`]）、
//! チェーンの単体テストは `tests.rs`。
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
//!   違わない（グラニュラー・歪み・歪みの前の EQ は既定で何もしない）（`tests/va/determinism.rs`・`tests/va/effects.rs`
//!   が見張る）。
//! - パラメータの番号は [`engine::param`](crate::mixer::param) に置いたまま（公開している番号で、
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
pub(crate) use mbc::MbcFx;
pub(crate) use phaser::PhaserFx;
pub(crate) use rotary::RotaryFx;
pub(crate) use saturate::SaturateFx;
pub(crate) use stutter::StutterFx;
pub(crate) use tape::TapeFx;
pub(crate) use transient::TransientFx;
pub(crate) use tstop::TstopFx;

mod chain;
mod params;
mod silence;
// `va` の曲で確かめるテスト（`va` の機能があるときだけ）
#[cfg(all(test, feature = "va"))]
mod tests;

pub(crate) use chain::FxChain;
#[cfg(test)]
pub(crate) use chain::FxChainReads;
use params::ParamsKey;
pub(crate) use params::{GrainSource, Params};
pub(crate) use silence::{Quiet, SilenceGate};

/// 1 つのトラックのチェーンに並べられるエフェクトの数の上限。
/// 作るときに超えたらパニックする（音を作る途中では増やさないので、作るときに気づける）。
///
/// 今の値は既定のトラックのチェーン（[`FxChain::standard`]、22 枠）とちょうど同じで、空きはない。
/// 既定のチェーンにエフェクトを足すときは、この値も上げる（チェーンの枠はトラックごとにヒープに
/// 置くので、1 つ上げるとトラックごとに 1 枠分（大きい枠で約 2KB）増える）。
pub(crate) const MAX_FX: usize = 22;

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

    /// 鳴らす前に、このトラックでパラメータ `param`（添字）が `value` になることを知らせる。大きな
    /// バッファ（録音・長い遅延線）が要るエフェクトは、使うと分かったここで作る（`Synth::prepare_param`
    /// から呼ぶ。**確保してよい**ので、音を作る途中では呼ばない）。作っていない間のエフェクトは
    /// `update` で `false` を返して素通しにする。既定は何もしない（小さな状態は作るときに持つ）。
    fn prepare(&mut self, _param: usize, _value: u32, _sample_rate: u32) {}

    /// 曲が使うパラメータの知らせがない使い方（音源を直接作って `set_param` で鳴らす）のために、
    /// 大きなバッファを今すぐ作る。既定は何もしない。
    fn prepare_all(&mut self, _sample_rate: u32) {}

    /// [`Effect::prepare`] で作った大きなバッファのバイト数（作っていなければ 0）。メモリを測る・
    /// 使うトラックにだけ作ったかを確かめるため。
    fn buffer_bytes(&self) -> usize {
        0
    }
}

/// エフェクトの種類の一覧から、チェーンの 1 枠 [`FxSlot`] と、その [`Effect`] の振り分けを作る。
///
/// なぜマクロか：枠は列挙型で持ち `match` で振り分ける（`Box<dyn Effect>` を使わない理由は
/// モジュールの説明）。手で書くと、エフェクトを 1 つ足すたびに列挙型と `update`・`process`・`clear`
/// の 3 つの `match` の計 4 か所に同じ形の行を足すことになり、1 か所でも抜けるとその枠だけ黙って
/// 何もしなくなる（コンパイルは `match` の漏れで止まるが、行の写し間違いには気づきにくい）。
/// ここでは種類の一覧を 1 か所にし、振り分けはどの種類にも同じ形（中身のメソッドをそのまま呼ぶ）で
/// 作る。展開した結果は手で書いた `match` と同じで、計算の順番も変わらない。
///
/// 書き方：`名前(型),` を並べる。並べた順に意味はない（チェーンの順は [`FxChain`] が決める）。
macro_rules! fx_slots {
    ($($name:ident($ty:ty)),+ $(,)?) => {
        /// チェーンの 1 枠（エフェクト 1 つ）。種類の一覧は下の `fx_slots!` にある。
        ///
        /// 枠ごとの大きさは違う（4 バンドの EQ が大きい）が、チェーンは作るときに一度だけ並べる固定長の
        /// 配列なので、そのまま持つ（`Box` にすると、毎サンプルの処理に間接参照が 1 つ増える）。
        #[allow(clippy::large_enum_variant)]
        pub(crate) enum FxSlot {
            $($name($ty),)+
        }

        /// エフェクトごとの（型の名前、読むパラメータ）。使われないパラメータを見つけるテストに使う。
        #[cfg(test)]
        pub(crate) const FX_USES: &[(&str, &[usize])] = &[
            $((stringify!($ty), <$ty as crate::mixer::param::ReadsParams>::USES),)+
        ];

        impl Effect for FxSlot {
            fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
                match self {
                    $(FxSlot::$name(f) => {
                        // 開発のビルドでは、エフェクトが宣言したパラメータだけを読めるようにする
                        #[cfg(debug_assertions)]
                        let p = &p.scoped::<$ty>();
                        f.update(p, sample_rate)
                    })+
                }
            }

            fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
                match self {
                    $(FxSlot::$name(f) => f.process(x, sample_rate),)+
                }
            }

            fn clear(&mut self) {
                match self {
                    $(FxSlot::$name(f) => f.clear(),)+
                }
            }

            fn prepare(&mut self, param: usize, value: u32, sample_rate: u32) {
                match self {
                    $(FxSlot::$name(f) => f.prepare(param, value, sample_rate),)+
                }
            }

            fn prepare_all(&mut self, sample_rate: u32) {
                match self {
                    $(FxSlot::$name(f) => f.prepare_all(sample_rate),)+
                }
            }

            fn buffer_bytes(&self) -> usize {
                match self {
                    $(FxSlot::$name(f) => f.buffer_bytes(),)+
                }
            }
        }
    };
}

// エフェクトの種類。新しいエフェクトは、ファイルを足し（`mod`・`use`）、ここに 1 行、
// `FxChain` に足すメソッドを 1 つ（`chain.rs`）、既定のチェーンに並べるならその位置を足す。
fx_slots! {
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
