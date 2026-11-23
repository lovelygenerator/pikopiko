//! 出力の EQ（`libm` 機能）。鳴らし終えたステレオの音に、帯域の補正をかける。
//!
//! # 何のためにあるか
//!
//! 曲（MML・イベント列バイナリ）は変えずに、**鳴らす側**で音の帯域を整えるための部品。
//! 再生機器の音質のつまみ（低音・高音）にあたる。
//!
//! - 実機の出力の再現：ファミコンの出力回路のように、本体の回路が音を少し削っていた機種に近づける
//!   （[`profile::FAMICOM`]）
//! - 機器ごとの補正：スマートフォンの小さいスピーカーでは鳴らない低音を削り、音量の余裕を作る
//!   （[`profile::SMALL_SPEAKER`]）
//! - 聞こえない超低音を削る（[`profile::SUBSONIC`]）
//!
//! 曲の中の音作り（トラックごとの EQ）は音源の役目で、ここは曲の外の補正だけを受け持つ。
//! そのため MML の記法はなく、API からだけ設定する。
//!
//! # 使い方
//!
//! ```
//! use pikopiko_runtime::output::{profile, EqSettings, OutputEq};
//!
//! // 係数は前もって作る（三角関数を使うのはここだけ）
//! let settings = EqSettings::new(profile::FAMICOM, 48_000).expect("バンドが多すぎる");
//! let mut eq = OutputEq::new(settings);
//!
//! // 音源や Sequencer が作った [左, 右] のフレームに順にかける
//! let mut frames = [[0.5f32, 0.5]; 64];
//! eq.process_block(&mut frames);
//! ```
//!
//! # 守っている約束
//!
//! - `no_std`・ヒープなし。[`OutputEq::process`] と [`OutputEq::process_block`] は掛け算と足し算だけで、
//!   確保・ロック・パニックをしない（オーディオスレッドで呼べる）
//! - 係数は [`crate::kit::m`]（`libm`）だけで計算するので、機種をまたいで同じ値になる
//! - 何もしない設定（[`EqSettings::flat`]）では入力をそのまま返す（音を変えない）
//! - バンドは最大 [`MAX_BANDS`] 個を直列につなぐ。1 バンドは双二次フィルター（biquad）1 段
//!
//! 音量の上げすぎによる割れは防がない（EQ で持ち上げた分だけ大きくなる）。持ち上げるときは
//! 後ろにリミッターか音量の調整を置く。

mod band;
mod biquad;
pub mod profile;
mod settings;

pub use band::{Band, GAIN_DB_RANGE, MAX_HZ_RATIO, MIN_HZ, Q_RANGE};
pub use settings::EqSettings;

use biquad::State;

/// 1 つの EQ に並べられるバンドの最大数。出力の補正には十分で、大きさの決まった配列に収めるための上限。
pub const MAX_BANDS: usize = 6;

/// 出力の EQ の本体（設定と、左右・バンドごとの状態）。
///
/// 1 つの出力（ミキサーの最後など）に 1 つ置き、全部のフレームを順に通す。
/// 状態を持つので、別の音の流れに同じものを使い回さない。
#[derive(Clone, Debug)]
pub struct OutputEq {
    settings: EqSettings,
    state: [[State; 2]; MAX_BANDS],
}

impl OutputEq {
    /// 設定から作る。状態は無音から始める。
    pub fn new(settings: EqSettings) -> Self {
        OutputEq {
            settings,
            state: [[State::default(); 2]; MAX_BANDS],
        }
    }

    /// 何もしない EQ を作る。
    pub fn flat(sample_rate: u32) -> Self {
        OutputEq::new(EqSettings::flat(sample_rate))
    }

    /// 設定を差し替える。確保せず、オーディオスレッドで呼べる。
    ///
    /// 残るバンドの状態は引き継ぎ（音が途切れにくい）、使わなくなったバンドの状態は消す。
    /// 係数が大きく変わると小さなプチッという音が出ることがある。曲の切れ目など、
    /// 目立たないところで差し替える。
    pub fn set(&mut self, settings: EqSettings) {
        for s in &mut self.state[settings.band_count()..] {
            s[0].clear();
            s[1].clear();
        }
        self.settings = settings;
    }

    /// 今の設定。
    pub fn settings(&self) -> &EqSettings {
        &self.settings
    }

    /// 1 フレーム（[左, 右]）を処理する。
    #[inline]
    pub fn process(&mut self, frame: [f32; 2]) -> [f32; 2] {
        let [mut l, mut r] = frame;
        for (c, s) in self.settings.stages().iter().zip(&mut self.state) {
            l = s[0].process(c, l);
            r = s[1].process(c, r);
        }
        [l, r]
    }

    /// フレームの並びをその場で処理する。何もしない設定なら何もしない。
    pub fn process_block(&mut self, frames: &mut [[f32; 2]]) {
        if self.settings.is_flat() {
            return;
        }
        for f in frames {
            *f = self.process(*f);
        }
    }

    /// 状態を消す（再生を始め直すとき）。設定は残す。
    pub fn clear(&mut self) {
        for s in &mut self.state {
            s[0].clear();
            s[1].clear();
        }
    }
}
