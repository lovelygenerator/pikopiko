//! ボコーダーの設定と、設定の誤り。

use pikopiko_runtime::kit::m;
use std::fmt;

/// ノイズゲートを使わないときの `gate_db`（これ以下ではゲートの計算を飛ばす）。
pub const GATE_OFF_DB: f32 = -120.0;

/// `cute_voice` のフォルマントシフト（半音）。
const CUTE_FORMANT: f32 = 6.0;

/// ボコーダーの設定。`new` で既定値を作り、項目を書き換えて [`crate::vocoder::Vocoder::new`] に渡す。
///
/// 単位：周波数は Hz、時間はミリ秒、量は 0〜1 の割合（`gain` だけ倍率）。
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct VocoderConfig {
    /// サンプルレート（Hz）。モジュレーターとキャリアで同じにする。
    pub sample_rate: f32,
    /// 帯域の数（4〜64）。多いほど言葉がはっきりし、少ないほどロボットらしくなる。既定 16。
    pub bands: usize,
    /// いちばん低い帯域の中心周波数（Hz）。既定 120。
    pub freq_low: f32,
    /// いちばん高い帯域の中心周波数（Hz、ナイキスト未満）。既定 7000。
    pub freq_high: f32,
    /// 帯域の鋭さ Q（0 で自動、または 0.5〜30）。既定 0（自動）。
    ///
    /// 自動では、帯域の幅を帯域の間隔（オクターブ）の 1.4 倍にする。隣の帯域と隙間なく重なり、
    /// 周波数特性がほぼ平らになる（帯域の数と範囲を変えても保たれる）。数を書くとその Q の細さに固定する。
    /// 間隔より細くすると帯域の間に隙間ができ、キャリアの倍音が帯域ごとに 1 本ずつ鳴るロボットらしい音になる。
    pub q: f32,
    /// 包絡線の立ち上がり（ms、0.1〜500）。既定 3。
    pub attack_ms: f32,
    /// 包絡線の立ち下がり（ms、0.1〜2000）。既定 40。
    pub release_ms: f32,
    /// 包絡線の検出の前の平滑化（Hz、20〜2000）。帯域通過後の信号に残る声の基本周波数の波打ちを
    /// ならし、キャリアが音程の速さで震えて「キンキン」鳴るのを防ぐ。声の高さより低くする。既定 150。
    /// 帯域ごとに「その帯域の中心周波数の半分」を超えないよう自動で下げ、2 段で平滑化する
    /// （低い帯域で、中心周波数の 2 倍の波打ちが包絡に乗らないように）。
    pub smooth_hz: f32,
    /// これより高い帯域のキャリアの量を周波数に反比例して下げる（Hz。0 で下げない）。
    /// 高域の細い帯域がキャリアの倍音 1 本だけを拾って笛のように鳴るのを抑える。既定 0。
    pub taper_hz: f32,
    /// 子音（息の音）の量（0〜1）。既定 0（なし）。モジュレーターの高域の強さに合わせて、ボコーダー自身が作るノイズを足す割合。
    /// 声の高域をそのまま通さないので、有声音の高い倍音が声の高さの笛のように鳴ることはない。声の種類・録音によっては子音が規則的な「シュッ」に聞こえるため、必要なときだけ足す。
    pub sibilance: f32,
    /// 子音として取り出す高域のカットオフ（Hz）。既定 5000。`freq_high` の 0.8 倍を超えないよう自動で下げる
    /// （帯域のないところにだけノイズが浮かないように）。
    pub sibilance_freq: f32,
    /// フォルマントシフト（半音、-24〜24）。既定 0。
    ///
    /// 合成側（キャリア）の帯域の中心周波数だけを、この半音ぶん上下にずらす。声の帯域の強さを、ずらした高さの
    /// キャリアの帯域に写すので、声の高さ（キャリアの音程）は変えずに声色だけが変わる。上げると声道の短い
    /// 子どもや小柄な人のような声（かわいい声）、下げると太く大きな声になる。
    /// ずらした後のいちばん高い帯域（`freq_high` × 2^(半音/12)）がナイキスト未満、いちばん低い帯域が 20Hz 以上になる範囲で使う。
    pub formant: f32,
    /// 高域の強調（dB/オクターブ、0〜12）。既定 0。
    ///
    /// 合成側の帯域の量を、1kHz を境に 1 オクターブあたりこの dB だけ傾ける（1kHz より上を持ち上げ、下を下げる）。
    /// 平坦化（`flatten`）で声のスペクトルをそのまま写すと、声の自然な高域の落ち込みもそのまま出て、
    /// 声が奥に引っ込んで聞こえる。一般的なボコーダーの高域の強調と同じく、明瞭さの帯域（2〜5kHz）を前に出す。
    /// 境は合成側の周波数（`formant` でずらした後）で決める。
    pub emphasis: f32,
    /// キャリアを帯域ごとに平坦にする量（0〜1）。既定 1。
    ///
    /// 1 では、キャリアの各帯域を自分の強さで割ってからモジュレーターの強さを掛ける。SuperSaw のように高い帯域ほど
    /// 弱いキャリアでも、声のスペクトル（明るさ・フォルマント）がそのまま写り、言葉が聞き取りやすい。
    /// 0 では、キャリア全体の強さで割るだけにして、キャリアの傾き（音色の明るさ）を残す。
    /// どちらでも出力の大きさはキャリアの大きさによらず、モジュレーターの大きさにほぼそろう。
    pub flatten: f32,
    /// 原音（モジュレーターのまま）の混ぜ具合（0〜1）。0 で完全にボコーダーの音、1 で原音だけ。既定 0。
    /// 原音はボコーダーの音と同じ大きさにそろえてから混ぜるので、0.5 で両方が同じくらいに聞こえ、
    /// 値を動かしても出力の大きさはほぼ変わらない（一般的なボコーダーの Dry/Wet と同じ）。
    pub dry: f32,
    /// 出力の倍率（0〜100）。既定 1（出力の大きさはモジュレーターとほぼ同じ）。子音の経路にも掛かる。
    pub gain: f32,
    /// ノイズゲートのしきい値（dBFS、-120〜0）。既定 -120（ゲートなし）。
    ///
    /// 声の録音に残る部屋の音やマイクのノイズが、声のない間もキャリアを鳴らし続けるのを防ぐ（一般的なボコーダーの
    /// Gate と同じく、しきい値より弱い帯域を鳴らさない）。帯域ごとの強さ（実効値）・子音の経路の強さ・原音（`dry`）
    /// の全体の強さを、それぞれこのしきい値と比べる。切り替えは柔らかく（しきい値ちょうどで -6dB、それより
    /// 弱いほど 2 乗で下がる）、強さは包絡と同じ立ち上がり・立ち下がりで動くので、開け閉めでプチッと鳴らない。
    /// -120 では計算を飛ばし、出力はゲートのないときと同じ。
    pub gate_db: f32,
    /// 出力のソフトクリップ。既定 false。
    ///
    /// `gain` や `emphasis` を上げたときに出力が ±1 を超えて割れるのを防ぐ。絶対値 0.8（約 -1.9dBFS）までは
    /// そのまま通し、その上はなめらかに曲げて ±1 に収める。0.8 までの音は変えない。
    /// 既定で切っているのは、平坦化したキャリア（鋸歯状波など）の出力は山が鋭く、実効値が普通の大きさでも
    /// 山が 0.8 を超えて音が変わるため（一般的なボコーダーも出力を曲げない）。`gain`・`emphasis` を上げるときに使う。
    pub soft_clip: bool,
}

impl VocoderConfig {
    /// かわいい（高く明るい）声のプリセット。女性らしいかわいい声を、高い音程のキャリアで歌わせる用。
    /// 帯域は多め（28 本、250〜10000 Hz。幅は自動）で、立ち上がり・立ち下がりは短く、
    /// 帯域の高いところは減らし（`taper_hz`）、包絡線をなめらかにして（`smooth_hz`）、子音は足さない。
    /// フォルマントを 6 半音上げて声道の短い声にし、高域を 4dB/オクターブ強調して声を前に出す。
    /// サンプルレートが低く、ずらした帯域（10kHz × 2^(6/12) ≒ 14kHz）がナイキストに届くときは、
    /// 届かない範囲までフォルマントの量を下げる。
    /// キャリアは声より 1〜2 オクターブ高く、明るさを抑えた（高域の少ない）SuperSaw を勧める。
    pub fn cute_voice(sample_rate: f32) -> Self {
        let freq_high = 10_000.0;
        // ずらした最上の帯域をナイキストの 0.95 倍までに収める
        let fit = 12.0 * m::log2(sample_rate * 0.5 * 0.95 / freq_high);
        VocoderConfig {
            formant: CUTE_FORMANT.min(fit.max(0.0)),
            emphasis: 4.0,
            bands: 28,
            freq_low: 250.0,
            freq_high,
            q: 0.0,
            attack_ms: 2.0,
            release_ms: 20.0,
            smooth_hz: 120.0,
            taper_hz: 2500.0,
            sibilance: 0.0,
            ..Self::new(sample_rate)
        }
    }

    /// 既定の設定（16 帯域、120〜7000 Hz、子音なし）。
    pub fn new(sample_rate: f32) -> Self {
        VocoderConfig {
            sample_rate,
            bands: 16,
            freq_low: 120.0,
            freq_high: 7000.0,
            q: 0.0,
            attack_ms: 3.0,
            release_ms: 40.0,
            smooth_hz: 150.0,
            taper_hz: 0.0,
            sibilance: 0.0,
            sibilance_freq: 5000.0,
            formant: 0.0,
            emphasis: 0.0,
            flatten: 1.0,
            dry: 0.0,
            gain: 1.0,
            gate_db: GATE_OFF_DB,
            soft_clip: false,
        }
    }

    /// フォルマントシフトの周波数の倍率（`formant` の半音を倍率に直したもの）。
    pub fn formant_ratio(&self) -> f32 {
        m::exp2(self.formant / 12.0)
    }

    /// 値の範囲を確かめる。
    pub fn validate(&self) -> Result<(), VocoderError> {
        let nyq = self.sample_rate / 2.0;
        let bad = |name: &'static str| Err(VocoderError::OutOfRange(name));
        if !(self.sample_rate.is_finite() && self.sample_rate >= 8000.0) {
            return bad("sample_rate");
        }
        if !(4..=64).contains(&self.bands) {
            return bad("bands");
        }
        if !(self.freq_low.is_finite() && self.freq_low >= 20.0) {
            return bad("freq_low");
        }
        if !(self.freq_high.is_finite() && self.freq_high > self.freq_low && self.freq_high < nyq) {
            return bad("freq_high");
        }
        if !(self.q == 0.0 || (0.5..=30.0).contains(&self.q)) {
            return bad("q");
        }
        if !(0.1..=500.0).contains(&self.attack_ms) {
            return bad("attack_ms");
        }
        if !(0.1..=2000.0).contains(&self.release_ms) {
            return bad("release_ms");
        }
        if !(20.0..=2000.0).contains(&self.smooth_hz) {
            return bad("smooth_hz");
        }
        if !(self.taper_hz == 0.0 || (self.taper_hz >= 200.0 && self.taper_hz < nyq)) {
            return bad("taper_hz");
        }
        if !(0.0..=1.0).contains(&self.sibilance) {
            return bad("sibilance");
        }
        if !(self.sibilance_freq >= 20.0 && self.sibilance_freq < nyq) {
            return bad("sibilance_freq");
        }
        let shift = self.formant_ratio();
        if !((-24.0..=24.0).contains(&self.formant)
            && self.freq_high * shift < nyq
            && self.freq_low * shift >= 20.0)
        {
            return bad("formant");
        }
        if !(0.0..=12.0).contains(&self.emphasis) {
            return bad("emphasis");
        }
        if !(0.0..=1.0).contains(&self.flatten) {
            return bad("flatten");
        }
        if !(0.0..=1.0).contains(&self.dry) {
            return bad("dry");
        }
        if !(self.gain.is_finite() && (0.0..=100.0).contains(&self.gain)) {
            return bad("gain");
        }
        if !(GATE_OFF_DB..=0.0).contains(&self.gate_db) {
            return bad("gate_db");
        }
        Ok(())
    }
}

/// 設定の誤り。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum VocoderError {
    /// 項目（名前）が範囲の外。
    OutOfRange(&'static str),
}

impl crate::text::Localized for VocoderError {
    fn text_key(&self) -> &'static str {
        match self {
            VocoderError::OutOfRange(_) => "err-vocoder-out-of-range",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        match self {
            VocoderError::OutOfRange(name) => f("name", crate::text::TextArg::Str(name)),
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl fmt::Display for VocoderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for VocoderError {}
