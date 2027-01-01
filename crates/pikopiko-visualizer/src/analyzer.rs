//! スペクトラム（周波数ごとのバー）・ピークの印・帯域の強さ・ビートと、低音の脈動。
//!
//! - 窓は既定で [`FFT_SIZE`] サンプル（ハン窓。[`Config::fft_size`] で変えられる）。48kHz で約 43 ミリ秒、
//!   周波数の刻みは約 23Hz。低音の見分けには足りるので、遅れの少なさを優先して既定は長くしない。
//!   音名（[`Frame::chroma`]）を低い音まで読みたいときは、窓を 4096〜8192 にする（刻みが細かくなるかわりに、
//!   動きが約 2〜4 倍遅れる）。
//! - バーは [`Config::bars`] 本。周波数は [`Config::min_hz`]〜[`Config::max_hz`] を対数で割り、
//!   低音を広く見せる。
//! - 強さは dB で見て 0〜1 にする。見た目の値で、音量の測定には使わない。高い音ほど音量が小さく
//!   見えるので、バーには周波数の高さに応じた持ち上げ（[`Config::tilt_db_per_octave`]）をかける。
//!   帯域・ビート・脈動には持ち上げをかけない（音そのものの強さを見る）。
//! - ピーク（[`Frame::peaks`]）は、バーの高さに細い印を残し、しばらく止めてからゆっくり落とす。
//! - 音の明るさ（[`Frame::centroid`]、スペクトルの重心）、音色や全体の急な変化（[`Frame::flux`]、
//!   スペクトルフラックス）、音名ごとの強さ（[`Frame::chroma`]）も同じ窓から求める。
//! - 帯域（[`Frame::bands`]）は低・中・高の 3 つ。ビート（[`Frame::hits`]・[`Frame::onsets`]）は、
//!   帯域ごとに「ふだんより急に強くなった」瞬間を拾う。
//! - 脈動は「低音の強さ」と「ふだんの低音より急に強くなった分」の合成。鳴りっぱなしの低音で
//!   張り付かず、キックの瞬間に大きく立ち上がり、ゆっくり戻る。

use crate::fft::{hann, RealFft};

/// FFT の窓の長さの既定（2 の冪。[`Config::fft_size`] の既定値）。[`Analyzer::update`] に渡す波形の長さは
/// [`Analyzer::window_len`]（設定を変えなければこの値）。
pub const FFT_SIZE: usize = 2048;

/// [`Config::fft_size`] の下限。
pub const MIN_FFT_SIZE: usize = 256;

/// [`Config::fft_size`] の上限。本体のミキサーの音の流れから読める長さ（16384 − 余裕 4096）に収まる大きさ。
pub const MAX_FFT_SIZE: usize = 8192;

/// 音名（ピッチクラス）の数。[`Frame::chroma`] の長さ。0 = C、1 = C#、…、11 = B。
pub const PITCH_CLASSES: usize = 12;

/// 帯域の数（低・中・高）。[`Frame::bands`] などの長さ。
pub const BANDS: usize = 3;

/// バーの本数の上限（これを超える指定は切り詰める）。
const MAX_BARS: usize = 512;
/// 時定数の下限（秒）。0 以下で割り算が壊れるのを防ぐ。
const MIN_TIME: f32 = 1e-3;
/// 傾きの絶対値の上限（dB/オクターブ）。
const MAX_TILT: f32 = 12.0;
/// ビートの強さの倍率と下限。立ち上がり 1 が最大のビートになる倍率と、検出したときの最小の強さ。
const HIT_GAIN: f32 = 2.5;
const HIT_MIN_STRENGTH: f32 = 0.3;
/// 基準のフレーム間隔（秒）。立ち上がりの大きさはこの間隔あたりに直して比べる。
const REF_DT: f32 = 1.0 / 60.0;
/// スペクトルフラックスの倍率。全バーの平均の立ち上がり 0.25（1 フレームで）が 1 になる倍率。
const FLUX_GAIN: f32 = 4.0;

/// 分析の設定。既定値は、スペクトラムのバーと低音の脈動の見え方を決める（変えると、使うアプリの
/// 見た目がすべて変わる）。値が不正なとき（範囲が逆・0 以下など）は [`Analyzer::new`] が直す。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Config {
    /// バーの本数。
    pub bars: usize,
    /// バーにする周波数の範囲（Hz）。
    pub min_hz: f32,
    pub max_hz: f32,
    /// 低音の範囲（Hz）。キックとベースの基音のあたり。脈動と、低域の帯域に使う。
    pub bass_lo_hz: f32,
    pub bass_hi_hz: f32,
    /// 中域の上端（Hz）。低域の上端（[`Config::bass_hi_hz`]）からここまでが中域。
    pub mid_hi_hz: f32,
    /// 高域の上端（Hz）。中域の上端からここまでが高域。
    pub high_hi_hz: f32,
    /// 下限（dB、負の値）。これ以下は 0、0dBFS の正弦波が 1。
    pub floor_db: f32,
    /// バーの持ち上げ（dB/オクターブ）。[`Config::tilt_ref_hz`] より高いバーを足し、低いバーを引く。
    /// 音楽の高域は低域より小さいので、0 のままだと右側のバーがほとんど動かない。ピンクノイズが
    /// 平らに見えるのが 3、0 で持ち上げなし。
    pub tilt_db_per_octave: f32,
    /// 持ち上げの基準の周波数（Hz）。この高さのバーは変わらない。
    pub tilt_ref_hz: f32,
    /// バーが立ち上がる時定数（秒）。
    pub bar_attack: f32,
    /// バーが戻る時定数（秒）。
    pub bar_release: f32,
    /// ピークの印を止めておく時間（秒）。
    pub peak_hold: f32,
    /// ピークの印が落ちる速さ（1 秒あたりの高さ。1 なら全高を 1 秒で落ちる）。
    pub peak_fall: f32,
    /// 脈動が戻る時定数（秒）。立ち上がりは即座。
    pub pulse_release: f32,
    /// ふだんの低音を追う速さ（60 フレーム/秒のときの 1 フレームあたりの残り率。0〜1、大きいほど遅い）。
    /// 帯域ごとの「ふだんの強さ」も同じ速さで追う。
    pub bass_average: f32,
    /// ビートとみなす、ふだんの強さからの立ち上がり（0〜1 の強さの差）。小さいほど敏感。
    pub hit_threshold: f32,
    /// 同じ帯域でビートを続けて拾わない間隔（秒）。
    pub hit_refractory: f32,
    /// ビートの印が戻る時定数（秒）。立ち上がりは即座。
    pub hit_release: f32,
    /// FFT の窓の長さ（サンプル数）。2 の冪（そうでなければ大きいほうの冪に直す）で、
    /// [`MIN_FFT_SIZE`]〜[`MAX_FFT_SIZE`]。長いほど周波数の刻みが細かく（低音・音名が読みやすく）なり、
    /// 動きは遅れる。[`Analyzer::update`] に渡す波形の長さがこの値になる。
    pub fft_size: usize,
    /// 音名（[`Frame::chroma`]）を読む周波数の範囲（Hz）。低い音は窓が短いと刻みが粗くて音名を取り違えるので、
    /// 既定は A2（110Hz）から。
    pub chroma_lo_hz: f32,
    pub chroma_hi_hz: f32,
}

crate::with_setters!(impl Config {
    with_bars => bars: usize,
    with_min_hz => min_hz: f32,
    with_max_hz => max_hz: f32,
    with_bass_lo_hz => bass_lo_hz: f32,
    with_bass_hi_hz => bass_hi_hz: f32,
    with_mid_hi_hz => mid_hi_hz: f32,
    with_high_hi_hz => high_hi_hz: f32,
    with_floor_db => floor_db: f32,
    with_tilt_db_per_octave => tilt_db_per_octave: f32,
    with_tilt_ref_hz => tilt_ref_hz: f32,
    with_bar_attack => bar_attack: f32,
    with_bar_release => bar_release: f32,
    with_peak_hold => peak_hold: f32,
    with_peak_fall => peak_fall: f32,
    with_pulse_release => pulse_release: f32,
    with_bass_average => bass_average: f32,
    with_hit_threshold => hit_threshold: f32,
    with_hit_refractory => hit_refractory: f32,
    with_hit_release => hit_release: f32,
    with_fft_size => fft_size: usize,
    with_chroma_lo_hz => chroma_lo_hz: f32,
    with_chroma_hi_hz => chroma_hi_hz: f32,
});

impl Default for Config {
    fn default() -> Self {
        Config {
            bars: 48,
            min_hz: 40.0,
            max_hz: 16_000.0,
            bass_lo_hz: 30.0,
            bass_hi_hz: 150.0,
            mid_hi_hz: 2_000.0,
            high_hi_hz: 12_000.0,
            floor_db: -66.0,
            tilt_db_per_octave: 3.0,
            tilt_ref_hz: 1_000.0,
            bar_attack: 0.025,
            bar_release: 0.16,
            peak_hold: 0.5,
            peak_fall: 0.9,
            pulse_release: 0.14,
            bass_average: 0.9,
            hit_threshold: 0.12,
            hit_refractory: 0.1,
            hit_release: 0.12,
            fft_size: FFT_SIZE,
            chroma_lo_hz: 110.0,
            chroma_hi_hz: 4_000.0,
        }
    }
}

impl Config {
    /// 不正な値を、使える範囲に直す。
    fn sanitized(mut self) -> Config {
        let d = Config::default();
        let ok = |v: f32| v.is_finite() && v > 0.0;
        self.bars = self.bars.clamp(1, MAX_BARS);
        if !ok(self.min_hz) {
            self.min_hz = d.min_hz;
        }
        if !ok(self.max_hz) || self.max_hz <= self.min_hz {
            self.max_hz = (self.min_hz * 2.0).max(d.max_hz);
        }
        if !ok(self.bass_lo_hz) {
            self.bass_lo_hz = d.bass_lo_hz;
        }
        if !ok(self.bass_hi_hz) || self.bass_hi_hz <= self.bass_lo_hz {
            self.bass_hi_hz = self.bass_lo_hz * 2.0;
        }
        if !ok(self.mid_hi_hz) || self.mid_hi_hz <= self.bass_hi_hz {
            self.mid_hi_hz = self.bass_hi_hz * 2.0;
        }
        if !ok(self.high_hi_hz) || self.high_hi_hz <= self.mid_hi_hz {
            self.high_hi_hz = self.mid_hi_hz * 2.0;
        }
        if !(self.floor_db.is_finite() && self.floor_db < 0.0) {
            self.floor_db = d.floor_db;
        }
        self.tilt_db_per_octave = if self.tilt_db_per_octave.is_finite() {
            self.tilt_db_per_octave.clamp(-MAX_TILT, MAX_TILT)
        } else {
            d.tilt_db_per_octave
        };
        if !ok(self.tilt_ref_hz) {
            self.tilt_ref_hz = d.tilt_ref_hz;
        }
        for t in [
            &mut self.bar_attack,
            &mut self.bar_release,
            &mut self.pulse_release,
            &mut self.hit_release,
        ] {
            *t = if t.is_finite() {
                t.max(MIN_TIME)
            } else {
                MIN_TIME
            };
        }
        // 0 は「止めない」「落とさない」「間隔なし」を表すので、0 以上ならそのまま使う
        for (v, default) in [
            (&mut self.peak_hold, d.peak_hold),
            (&mut self.peak_fall, d.peak_fall),
            (&mut self.hit_refractory, d.hit_refractory),
        ] {
            *v = if v.is_finite() { v.max(0.0) } else { default };
        }
        self.hit_threshold = if self.hit_threshold.is_finite() {
            self.hit_threshold.clamp(0.0, 1.0)
        } else {
            d.hit_threshold
        };
        self.fft_size = self
            .fft_size
            .clamp(1, MAX_FFT_SIZE)
            .next_power_of_two()
            .clamp(MIN_FFT_SIZE, MAX_FFT_SIZE);
        if !ok(self.chroma_lo_hz) {
            self.chroma_lo_hz = d.chroma_lo_hz;
        }
        if !ok(self.chroma_hi_hz) || self.chroma_hi_hz <= self.chroma_lo_hz {
            self.chroma_hi_hz = (self.chroma_lo_hz * 2.0).max(d.chroma_hi_hz);
        }
        self.bass_average = if self.bass_average.is_finite() {
            self.bass_average.clamp(0.0, 0.999)
        } else {
            d.bass_average
        };
        self
    }
}

/// The result of one analysis step of the [`Analyzer`].
///
/// 1 フレームぶんの分析結果。描く側はこれを読む。
///
/// 0.x の間は、項目が増えることがある（`Frame { .. }` を自分で組み立てる場合は、増えるたびに
/// 直す。読むだけなら影響しない）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Frame<'a> {
    /// 各バーの高さ（0〜1）。0 番が低音。
    pub bars: &'a [f32],
    /// 各バーのピークの印の高さ（0〜1）。`bars` と同じ長さで、いつも `bars` 以上。
    pub peaks: &'a [f32],
    /// 低音の脈動（0〜1）。
    pub pulse: f32,
    /// 低・中・高の帯域の強さ（0〜1）。順に [`Config::bass_lo_hz`]〜[`Config::bass_hi_hz`]、
    /// 〜[`Config::mid_hi_hz`]、〜[`Config::high_hi_hz`]。持ち上げはかけない。
    pub bands: [f32; BANDS],
    /// 帯域ごとのビートの印（0〜1）。ビートを拾った瞬間に強さへ跳ね、ゆっくり戻る。
    pub hits: [f32; BANDS],
    /// 帯域ごとに、このフレームでビートを拾ったか。ゲームで弾や光を 1 回だけ出す合図に使う。
    pub onsets: [bool; BANDS],
    /// 音の明るさ（スペクトルの重心。0〜1）。[`Config::min_hz`]〜[`Config::max_hz`] を対数で見た位置で、
    /// 高い音・シャリシャリした音ほど 1 に近い。無音は 0。バーと同じ速さでなめらかにする。
    pub centroid: f32,
    /// 音の急な変化（スペクトルフラックス。0〜1）。スペクトル全体が前のフレームより大きくなった分で、
    /// 打楽器・和音の入り・音色の変わり目で立ち上がり、ビートと同じ速さで戻る。鳴りっぱなしでは 0。
    pub flux: f32,
    /// 音名ごとの強さ（0〜1。0 = C、1 = C#、…、11 = B）。[`Config::chroma_lo_hz`]〜[`Config::chroma_hi_hz`]
    /// のスペクトルの山を、一番近い半音の音名に割り当てる。和音の色や調の表示に使う。
    /// 持ち上げはかけない。窓が短いと低い音の音名を取り違える（[`Config::fft_size`]）。
    pub chroma: [f32; PITCH_CLASSES],
}

crate::with_setters!(impl<'a> Frame<'a> {
    with_bars => bars: &'a [f32],
    with_peaks => peaks: &'a [f32],
    with_pulse => pulse: f32,
    with_bands => bands: [f32; BANDS],
    with_hits => hits: [f32; BANDS],
    with_onsets => onsets: [bool; BANDS],
    with_centroid => centroid: f32,
    with_flux => flux: f32,
    with_chroma => chroma: [f32; PITCH_CLASSES],
});

/// 何も鳴っていないときの値（バーとピークなし、ほかは 0）。描画の確かめや、使う側が値を組み立てるときの土台。
impl Default for Frame<'_> {
    fn default() -> Self {
        Self {
            bars: &[],
            peaks: &[],
            pulse: 0.0,
            bands: [0.0; BANDS],
            hits: [0.0; BANDS],
            onsets: [false; BANDS],
            centroid: 0.0,
            flux: 0.0,
            chroma: [0.0; PITCH_CLASSES],
        }
    }
}

/// Analyzes audio frames for visualizers: spectrum, peaks, bass pulse, bands, beat, brightness, flux and chroma. Draws nothing.
///
/// 周波数の分析と、バー・脈動・ビートの状態。
pub struct Analyzer {
    config: Config,
    sample_rate: f32,
    /// FFT の窓の長さ（[`Config::fft_size`]）。
    n: usize,
    window: Vec<f32>,
    /// 実数入力の FFT（表と作業用の配列を持つ）。窓をかけた波形から `power` を求める。長さ n の複素 FFT より
    /// 計算がおよそ半分で、結果は丸めの分だけ違う（`fft` モジュールの説明）。
    fft: RealFft,
    /// バーごとの FFT のビンの範囲（始め以上、終わり未満）。
    bar_bins: Vec<(usize, usize)>,
    /// バーごとの持ち上げ（dB）。バーの中心の周波数で決める。
    bar_tilt_db: Vec<f32>,
    /// 低・中・高の帯域の状態。
    band: [Band; BANDS],
    /// ビンごとのパワー（`|X[k]|²`、0..=n/2）。バー・重心・音名・帯域が同じ値を何度も求めないよう、
    /// FFT のあとに 1 回だけ求めて共有する。
    power: Vec<f32>,
    bars: Vec<f32>,
    peaks: Vec<f32>,
    /// ピークの印が止まってからの経過時間（秒）。
    peak_age: Vec<f32>,
    pulse: f32,
    /// 重心の計算に使うビンの範囲（始め以上、終わり未満）。
    centroid_bins: (usize, usize),
    /// 音名を読むビンの範囲（始め以上、終わり未満。山の判定に両隣を見るので、両端の外にも 1 ビン要る）。
    chroma_bins: (usize, usize),
    centroid: f32,
    flux: f32,
    chroma: [f32; PITCH_CLASSES],
    /// バーごとの、前のフレームの目標値（フラックスの立ち上がり）。
    prev_targets: Vec<f32>,
}

/// 帯域 1 つぶんの状態。0 番（低域）の `avg` は脈動にも使う。
#[derive(Clone, Copy)]
struct Band {
    /// FFT のビンの範囲（始め以上、終わり未満）。
    bins: (usize, usize),
    /// なめらかにした強さ（0〜1）。
    level: f32,
    /// ふだんの強さ（ゆっくり追う）。
    avg: f32,
    /// 前のフレームの強さ（立ち上がりの判定）。
    prev: f32,
    /// ビートの印（0〜1）。
    hit: f32,
    /// このフレームでビートを拾ったか。
    onset: bool,
    /// 前のビートからの経過時間（秒）。
    since_hit: f32,
}

impl Band {
    fn new(bins: (usize, usize)) -> Self {
        Band {
            bins,
            level: 0.0,
            avg: 0.0,
            prev: 0.0,
            hit: 0.0,
            onset: false,
            // 最初の音をすぐ拾えるよう、十分に経ったことにしておく
            since_hit: f32::INFINITY,
        }
    }
}

impl Analyzer {
    /// `sample_rate` は波形のサンプルレート（8000 未満は 8000 として扱う）。
    pub fn new(sample_rate: u32, config: Config) -> Self {
        let config = config.sanitized();
        let sample_rate = sample_rate.max(8_000) as f32;
        let n = config.fft_size;
        let bin_hz = sample_rate / n as f32;
        let nyquist_bin = n / 2;
        let to_bin = |hz: f32| ((hz / bin_hz).round() as usize).clamp(1, nyquist_bin);
        let max_hz = config.max_hz.min(sample_rate * 0.5);
        let bars = config.bars;
        // 対数で等分した境目。低い側は 1 本が 1 ビンより細かくなるので、最低でも 1 ビンにする
        let mut bar_bins = Vec::with_capacity(bars);
        let mut bar_tilt_db = Vec::with_capacity(bars);
        let mut prev = to_bin(config.min_hz);
        let span = (max_hz / config.min_hz).max(1.0);
        for i in 0..bars {
            let edge = |n: usize| config.min_hz * span.powf(n as f32 / bars as f32);
            let start = prev;
            let end = to_bin(edge(i + 1)).max(start + 1).min(nyquist_bin);
            let start = start.min(end - 1);
            bar_bins.push((start, end));
            // バーの中心（対数の真ん中）の周波数で持ち上げを決める
            let center_hz = (edge(i) * edge(i + 1)).sqrt();
            bar_tilt_db.push(config.tilt_db_per_octave * (center_hz / config.tilt_ref_hz).log2());
            prev = end.min(nyquist_bin - 1);
        }
        // 低・中・高。どれも最低 1 ビンにする
        let range = |lo_hz: f32, hi_hz: f32| {
            let lo = to_bin(lo_hz).min(nyquist_bin - 1);
            (lo, to_bin(hi_hz).max(lo + 1).min(nyquist_bin))
        };
        let band = [
            Band::new(range(config.bass_lo_hz, config.bass_hi_hz)),
            Band::new(range(config.bass_hi_hz, config.mid_hi_hz)),
            Band::new(range(config.mid_hi_hz, config.high_hi_hz)),
        ];
        Analyzer {
            config,
            sample_rate,
            n,
            window: hann(n),
            fft: RealFft::new(n),
            bar_bins,
            bar_tilt_db,
            band,
            power: vec![0.0; n / 2 + 1],
            bars: vec![0.0; bars],
            peaks: vec![0.0; bars],
            peak_age: vec![0.0; bars],
            pulse: 0.0,
            centroid_bins: (
                to_bin(config.min_hz),
                to_bin(max_hz).max(to_bin(config.min_hz) + 1),
            ),
            // 山の判定に両隣を見るので、1 ビン内側から始めて 1 ビン手前で止める
            chroma_bins: {
                let lo = to_bin(config.chroma_lo_hz).max(2);
                let hi = to_bin(config.chroma_hi_hz.min(sample_rate * 0.5)).min(nyquist_bin - 1);
                (lo.min(hi), hi.max(lo.min(hi)))
            },
            centroid: 0.0,
            flux: 0.0,
            chroma: [0.0; PITCH_CLASSES],
            prev_targets: vec![0.0; bars],
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate as u32
    }

    /// [`Analyzer::update`] に渡す波形の長さ（[`Config::fft_size`] を直した値）。
    pub fn window_len(&self) -> usize {
        self.n
    }

    /// 直したあとの設定。
    pub fn config(&self) -> &Config {
        &self.config
    }

    /// いまの分析結果。
    pub fn frame(&self) -> Frame<'_> {
        Frame {
            bars: &self.bars,
            peaks: &self.peaks,
            pulse: self.pulse,
            bands: self.bands(),
            hits: self.hits(),
            onsets: self.onsets(),
            centroid: self.centroid,
            flux: self.flux,
            chroma: self.chroma,
        }
    }

    /// 音の明るさ（スペクトルの重心。0〜1）。
    pub fn centroid(&self) -> f32 {
        self.centroid
    }

    /// 音の急な変化（スペクトルフラックス。0〜1）。
    pub fn flux(&self) -> f32 {
        self.flux
    }

    /// 音名ごとの強さ（0〜1。0 = C）。
    pub fn chroma(&self) -> [f32; PITCH_CLASSES] {
        self.chroma
    }

    /// 各バーの高さ（0〜1）。0 番が低音。
    pub fn bars(&self) -> &[f32] {
        &self.bars
    }

    /// 各バーのピークの印の高さ（0〜1）。
    pub fn peaks(&self) -> &[f32] {
        &self.peaks
    }

    /// 低音の脈動（0〜1）。
    pub fn pulse(&self) -> f32 {
        self.pulse
    }

    /// 低・中・高の帯域の強さ（0〜1）。
    pub fn bands(&self) -> [f32; BANDS] {
        self.band.map(|b| b.level)
    }

    /// 帯域ごとのビートの印（0〜1）。
    pub fn hits(&self) -> [f32; BANDS] {
        self.band.map(|b| b.hit)
    }

    /// 帯域ごとに、直前の [`Analyzer::update`] でビートを拾ったか。
    pub fn onsets(&self) -> [bool; BANDS] {
        self.band.map(|b| b.onset)
    }

    /// バー・ピーク・帯域・ビート・脈動のどれかが、まだ動いている（0 でない）か。描き続けるかの判断に使う。
    pub fn is_active(&self) -> bool {
        self.pulse > 0.0
            || self.bars.iter().any(|&b| b > 0.0)
            || self.peaks.iter().any(|&p| p > 0.0)
            || self.band.iter().any(|b| b.level > 0.0 || b.hit > 0.0)
            || self.centroid > 0.0
            || self.flux > 0.0
            || self.chroma.iter().any(|&c| c > 0.0)
    }

    /// 音が出ていないとき（止まっているとき）に、バー・帯域・ビート・脈動をなめらかに下げる。
    pub fn relax(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let k = (-dt / self.config.bar_release).exp();
        for b in &mut self.bars {
            *b *= k;
            if *b < 0.002 {
                *b = 0.0;
            }
        }
        self.fall_peaks(dt);
        self.pulse *= (-dt / self.config.pulse_release).exp();
        if self.pulse < 0.002 {
            self.pulse = 0.0;
        }
        let hit_k = (-dt / self.config.hit_release).exp();
        self.centroid *= k;
        if self.centroid < 0.002 {
            self.centroid = 0.0;
        }
        self.flux *= hit_k;
        if self.flux < 0.002 {
            self.flux = 0.0;
        }
        for c in &mut self.chroma {
            *c *= k;
            if *c < 0.002 {
                *c = 0.0;
            }
        }
        // 次に音が出たとき、止まっていた間の目標値を「前」にしない
        self.prev_targets.iter_mut().for_each(|t| *t = 0.0);
        for b in &mut self.band {
            b.level *= k;
            if b.level < 0.002 {
                b.level = 0.0;
            }
            b.hit *= hit_k;
            if b.hit < 0.002 {
                b.hit = 0.0;
            }
            b.avg *= k;
            b.prev *= k;
            b.since_hit += dt;
            b.onset = false;
        }
    }

    /// ピークの印を進める。バーより下には落ちない。止めている間は動かさない。
    fn fall_peaks(&mut self, dt: f32) {
        let (hold, fall) = (self.config.peak_hold, self.config.peak_fall);
        for ((peak, age), &bar) in self
            .peaks
            .iter_mut()
            .zip(&mut self.peak_age)
            .zip(&self.bars)
        {
            if bar >= *peak {
                *peak = bar;
                *age = 0.0;
            } else {
                *age += dt;
                if *age > hold {
                    *peak = (*peak - fall * dt).max(bar);
                }
            }
            // 0 に丸めるのは、バーも 0 のときだけ（印がバーより下に行かないため）
            if bar == 0.0 && *peak < 0.002 {
                *peak = 0.0;
            }
        }
    }

    /// 直近 [`Analyzer::window_len`] サンプル（古いものが先。既定は [`FFT_SIZE`]）で状態を進める。
    /// `dt` は前回からの秒。
    ///
    /// # Panics
    ///
    /// `samples.len() != self.window_len()` のとき。
    pub fn update(&mut self, samples: &[f32], dt: f32) {
        assert_eq!(samples.len(), self.n, "窓の長さが違う");
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        // 窓をかけ（有限でないサンプルは 0）、ビンごとのパワーを求める
        self.fft.power(samples, &self.window, &mut self.power);
        // 下の計算は `self` のほかの項目を書き換えるので、表をいったん外に出して読む（最後に戻す。確保はしない）
        let power = std::mem::take(&mut self.power);

        // 0dBFS の正弦波がハン窓で 1.0 になるよう、N/4 で割る
        let norm = 4.0 / self.n as f32;
        let floor = self.config.floor_db;
        // パワー（正規化前の大きさの 2 乗）と持ち上げ（dB）から、0〜1 の強さにする。
        // パワーについて単調に増える（減らない）ので、範囲の中で一番強いビンはパワーの最大で選べる
        let level = |p: f32, tilt_db: f32| {
            let m = p.sqrt() * norm;
            ((20.0 * m.max(1e-9).log10() + tilt_db - floor) / -floor).clamp(0.0, 1.0)
        };
        // 大きさ（パワーの平方根など）から強さにする。`level(x * x + 0.0 * 0.0, 0.0)` と同じ値
        let level_of = |x: f32| level(x * x + 0.0 * 0.0, 0.0);
        let up = 1.0 - (-dt / self.config.bar_attack).exp();
        let down = 1.0 - (-dt / self.config.bar_release).exp();
        let hit_k = (-dt / self.config.hit_release).exp();
        let dt_scale = REF_DT / dt.clamp(REF_DT / 4.0, REF_DT * 3.0);
        let mut rise_sum = 0.0f32;
        for (((bar, &(a, b)), &tilt), prev_target) in self
            .bars
            .iter_mut()
            .zip(&self.bar_bins)
            .zip(&self.bar_tilt_db)
            .zip(&mut self.prev_targets)
        {
            // 範囲の中で一番強いビン（山を見せる）。強さはパワーについて単調なので、パワーの最大を
            // 1 回だけ強さにする（ビンごとに対数を求めるのと同じ値になる）
            let target = level(power[a..b].iter().copied().fold(0.0f32, f32::max), tilt);
            let rate = if target > *bar { up } else { down };
            *bar += (target - *bar) * rate;
            rise_sum += (target - *prev_target).max(0.0);
            *prev_target = target;
        }
        self.fall_peaks(dt);

        // スペクトルフラックス：全バーの平均の立ち上がり。立ち上がりで跳ね、ビートと同じ速さで戻る
        let flux = (rise_sum / self.bars.len() as f32 * dt_scale * FLUX_GAIN).clamp(0.0, 1.0);
        self.flux = flux.max(self.flux * hit_k);
        if self.flux < 0.002 {
            self.flux = 0.0;
        }

        // 重心：min_hz〜max_hz のパワーで周波数を重みづけした平均を、対数の位置（0〜1）にする
        let bin_hz = self.sample_rate / self.n as f32;
        let (ca, cb) = self.centroid_bins;
        let (mut sum_p, mut sum_fp) = (0.0f32, 0.0f32);
        for (k, &p) in power.iter().enumerate().take(cb).skip(ca) {
            sum_p += p;
            sum_fp += p * k as f32 * bin_hz;
        }
        let audible = level_of((sum_p / (cb - ca) as f32).sqrt()) > 0.0;
        let centroid_target = if audible && sum_p > 0.0 {
            let span = (self.config.max_hz.min(self.sample_rate * 0.5) / self.config.min_hz)
                .max(1.0 + f32::EPSILON)
                .log2();
            ((sum_fp / sum_p / self.config.min_hz).max(1.0).log2() / span).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.centroid += (centroid_target - self.centroid) * down;
        if self.centroid < 0.002 {
            self.centroid = 0.0;
        }

        // 音名：スペクトルの山（両隣より大きいビン）の周波数を放物線で細かく求め、一番近い半音の音名の
        // 強さにする（同じ音名の中で一番強い山）
        let mut chroma_target = [0.0f32; PITCH_CLASSES];
        let (la, lb) = self.chroma_bins;
        // ビン k（la..lb）と両隣の 3 つずつを見る（la は 1 以上、lb の次のビンも表の中にある）
        for (k, w) in (la..).zip(power[la - 1..lb + 1].windows(3)) {
            let (m0, m1, m2) = (w[0].sqrt(), w[1].sqrt(), w[2].sqrt());
            if m1 <= 0.0 || m1 < m0 || m1 <= m2 {
                continue;
            }
            let denom = m0 - 2.0 * m1 + m2;
            let delta = if denom.abs() > f32::EPSILON {
                (0.5 * (m0 - m2) / denom).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let hz = (k as f32 + delta) * bin_hz;
            let midi = 69.0 + 12.0 * (hz / 440.0).log2();
            let pc = (midi.round() as i32).rem_euclid(PITCH_CLASSES as i32) as usize;
            let l = level(w[1], 0.0);
            if l > chroma_target[pc] {
                chroma_target[pc] = l;
            }
        }
        for (c, &t) in self.chroma.iter_mut().zip(&chroma_target) {
            *c += (t - *c) * if t > *c { up } else { down };
            if *c < 0.002 {
                *c = 0.0;
            }
        }

        // 帯域の強さ（範囲の 2 乗の平均の平方根。持ち上げはかけない）
        let mut raw = [0.0f32; BANDS];
        for (r, b) in raw.iter_mut().zip(&self.band) {
            let (a, e) = b.bins;
            let mean: f32 = power[a..e].iter().sum::<f32>() / (e - a) as f32;
            *r = level_of(mean.sqrt());
        }

        // 脈動は低音（0 番の帯域）の強さと立ち上がりから
        let rise = (raw[0] - self.band[0].avg).max(0.0);
        let pulse = (raw[0] * 0.45 + rise * 2.6).clamp(0.0, 1.0);
        if pulse > self.pulse {
            self.pulse = pulse;
        } else {
            self.pulse *= (-dt / self.config.pulse_release).exp();
        }

        // ビート：ふだんの強さより大きく立ち上がり、前のフレームからも立ち上がっているとき。
        // 鳴りっぱなしの音は、ふだんの強さが追いつくまでの間も、前のフレームと同じなので拾わない
        let threshold = self.config.hit_threshold;
        let refractory = self.config.hit_refractory;
        // ふだんの強さは、ゆっくり追う（フレームの間隔によらず同じ速さにする）
        let avg_k = self.config.bass_average.powf(dt * 60.0);
        for (b, &raw) in self.band.iter_mut().zip(&raw) {
            b.since_hit += dt;
            let over_average = raw - b.avg;
            let flux = (raw - b.prev) * dt_scale;
            b.onset =
                over_average > threshold && flux > threshold * 0.5 && b.since_hit >= refractory;
            if b.onset {
                b.since_hit = 0.0;
                b.hit = b
                    .hit
                    .max((over_average * HIT_GAIN).clamp(HIT_MIN_STRENGTH, 1.0));
            } else {
                b.hit *= hit_k;
                if b.hit < 0.002 {
                    b.hit = 0.0;
                }
            }
            b.prev = raw;
            // 帯域の強さは、バーと同じ立ち上がり・戻りでなめらかにする
            let rate = if raw > b.level { up } else { down };
            b.level += (raw - b.level) * rate;
            b.avg = b.avg * avg_k + raw * (1.0 - avg_k);
        }
        self.power = power;
    }
}

#[cfg(test)]
mod tests;
