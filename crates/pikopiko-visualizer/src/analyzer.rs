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

use crate::fft::{fft, hann, twiddles};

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

/// 1 フレームぶんの分析結果。描く側はこれを読む。
///
/// 0.x の間は、項目が増えることがある（`Frame { .. }` を自分で組み立てる場合は、増えるたびに
/// 直す。読むだけなら影響しない）。
#[derive(Debug, Clone, Copy, PartialEq)]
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

/// 周波数の分析と、バー・脈動・ビートの状態。
pub struct Analyzer {
    config: Config,
    sample_rate: f32,
    /// FFT の窓の長さ（[`Config::fft_size`]）。
    n: usize,
    window: Vec<f32>,
    twiddle: Vec<(f32, f32)>,
    /// バーごとの FFT のビンの範囲（始め以上、終わり未満）。
    bar_bins: Vec<(usize, usize)>,
    /// バーごとの持ち上げ（dB）。バーの中心の周波数で決める。
    bar_tilt_db: Vec<f32>,
    /// 低・中・高の帯域の状態。
    band: [Band; BANDS],
    re: Vec<f32>,
    im: Vec<f32>,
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
            twiddle: twiddles(n),
            bar_bins,
            bar_tilt_db,
            band,
            re: vec![0.0; n],
            im: vec![0.0; n],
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
        for (i, (&s, &w)) in samples.iter().zip(&self.window).enumerate() {
            self.re[i] = if s.is_finite() { s * w } else { 0.0 };
            self.im[i] = 0.0;
        }
        fft(&mut self.re, &mut self.im, &self.twiddle);

        // 0dBFS の正弦波がハン窓で 1.0 になるよう、N/4 で割る
        let norm = 4.0 / self.n as f32;
        let floor = self.config.floor_db;
        // 大きさ（正規化前）と持ち上げ（dB）から、0〜1 の強さにする
        let level = |re: f32, im: f32, tilt_db: f32| {
            let m = (re * re + im * im).sqrt() * norm;
            ((20.0 * m.max(1e-9).log10() + tilt_db - floor) / -floor).clamp(0.0, 1.0)
        };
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
            // 範囲の中で一番強いビン（山を見せる）
            let target = (a..b)
                .map(|k| level(self.re[k], self.im[k], tilt))
                .fold(0.0f32, f32::max);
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
        for k in ca..cb {
            let p = self.re[k] * self.re[k] + self.im[k] * self.im[k];
            sum_p += p;
            sum_fp += p * k as f32 * bin_hz;
        }
        let audible = level((sum_p / (cb - ca) as f32).sqrt(), 0.0, 0.0) > 0.0;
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
        let mag = |k: usize| (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt();
        for k in la..lb {
            let (m0, m1, m2) = (mag(k - 1), mag(k), mag(k + 1));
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
            let l = level(self.re[k], self.im[k], 0.0);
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
            let power: f32 = (a..e)
                .map(|k| self.re[k] * self.re[k] + self.im[k] * self.im[k])
                .sum::<f32>()
                / (e - a) as f32;
            *r = level(power.sqrt(), 0.0, 0.0);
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: u32 = 48_000;

    fn analyzer() -> Analyzer {
        Analyzer::new(SR, Config::default())
    }

    fn sine(hz: f32, amp: f32, offset: usize) -> Vec<f32> {
        (0..FFT_SIZE)
            .map(|i| amp * (TAU * hz * (i + offset) as f32 / SR as f32).sin())
            .collect()
    }

    fn settle(a: &mut Analyzer, mk: impl Fn(usize) -> Vec<f32>, frames: usize) {
        for f in 0..frames {
            a.update(&mk(f * 800), 1.0 / 60.0);
        }
    }

    #[test]
    fn fft_finds_a_single_tone() {
        let a = analyzer();
        let x = sine(1_000.0, 1.0, 0);
        let mut re: Vec<f32> = x.iter().zip(&a.window).map(|(s, w)| s * w).collect();
        let mut im = vec![0.0; FFT_SIZE];
        fft(&mut re, &mut im, &a.twiddle);
        let mag: Vec<f32> = (0..FFT_SIZE / 2)
            .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt())
            .collect();
        let peak = mag
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        let hz = peak as f32 * SR as f32 / FFT_SIZE as f32;
        assert!((hz - 1_000.0).abs() < 30.0, "{hz}");
        // 振幅 1 の正弦波は、N/4 で割ると 1 付近（ビンの間に落ちると少し下がる）
        let norm = mag[peak] * 4.0 / FFT_SIZE as f32;
        assert!((0.7..=1.05).contains(&norm), "{norm}");
    }

    #[test]
    fn bar_ranges_cover_the_band_in_order() {
        for sr in [22_050u32, 44_100, 48_000, 96_000] {
            let a = Analyzer::new(sr, Config::default());
            let mut prev_end = 0;
            for &(s, e) in &a.bar_bins {
                assert!(s < e, "{sr}: {s}..{e}");
                assert!(e <= FFT_SIZE / 2);
                assert!(s >= prev_end.min(s), "順序");
                prev_end = e;
            }
            assert_eq!(a.bar_bins.len(), Config::default().bars);
        }
    }

    #[test]
    fn a_tone_lights_the_bar_at_its_frequency() {
        let mut a = analyzer();
        settle(&mut a, |o| sine(2_000.0, 0.5, o), 30);
        let c = Config::default();
        let bars = a.frame().bars.to_vec();
        let top = bars
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(y.1))
            .unwrap()
            .0;
        // 2kHz は最小〜最大の対数でおよそ 6 割の位置
        let expect =
            ((2_000.0f32 / c.min_hz).ln() / (c.max_hz / c.min_hz).ln() * c.bars as f32) as isize;
        assert!(
            (top as isize - expect).abs() <= 2,
            "top={top} expect={expect}"
        );
        assert!(bars[top] > 0.7, "{}", bars[top]);
        // 遠いバー（低音側）はほとんど出ない
        assert!(bars[2] < 0.3, "{}", bars[2]);
    }

    #[test]
    fn silence_stays_flat_and_relaxes() {
        let mut a = analyzer();
        a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
        assert!(!a.is_active());
        assert_eq!(a.pulse(), 0.0);

        settle(&mut a, |o| sine(80.0, 0.8, o), 20);
        assert!(a.pulse() > 0.1);
        assert!(a.is_active());
        for _ in 0..180 {
            a.relax(1.0 / 60.0);
        }
        assert_eq!(a.pulse(), 0.0);
        assert!(!a.is_active());
    }

    #[test]
    fn bass_hit_pulses_then_fades() {
        let mut a = analyzer();
        // 無音の後にキック（60Hz の短いバースト）が来る
        settle(&mut a, |_| vec![0.0; FFT_SIZE], 10);
        let kick = sine(60.0, 0.9, 0);
        a.update(&kick, 1.0 / 60.0);
        let hit = a.pulse();
        assert!(hit > 0.6, "キックで大きく立ち上がる: {hit}");
        // 時定数 0.14 秒なので、8 フレーム（約 0.13 秒）で 4 割ほどまで戻る
        for _ in 0..8 {
            a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
        }
        assert!(a.pulse() < hit * 0.6, "戻る: {} → {hit}", a.pulse());
    }

    #[test]
    fn sustained_bass_does_not_pin_the_pulse() {
        let mut a = analyzer();
        settle(&mut a, |o| sine(55.0, 0.7, o), 10);
        let early = a.pulse();
        settle(&mut a, |o| sine(55.0, 0.7, o), 240);
        assert!(a.pulse() < early, "{} < {early}", a.pulse());
        // それでも低音が鳴っている分の底上げは残る
        assert!(a.pulse() > 0.1);
    }

    #[test]
    fn high_tones_do_not_move_the_pulse() {
        let mut a = analyzer();
        settle(&mut a, |o| sine(6_000.0, 0.8, o), 30);
        assert!(a.pulse() < 0.05, "{}", a.pulse());
    }

    #[test]
    fn non_finite_input_is_ignored() {
        let mut a = analyzer();
        let mut x = sine(440.0, 0.5, 0);
        x[10] = f32::NAN;
        x[20] = f32::INFINITY;
        a.update(&x, f32::NAN);
        assert!(a.bars().iter().all(|b| b.is_finite()));
        assert!(a.pulse().is_finite());
    }

    #[test]
    fn invalid_config_is_repaired() {
        let a = Analyzer::new(
            SR,
            Config {
                bars: 0,
                min_hz: -1.0,
                max_hz: 10.0,
                bass_lo_hz: f32::NAN,
                bass_hi_hz: 0.0,
                mid_hi_hz: -5.0,
                high_hi_hz: f32::INFINITY,
                floor_db: 6.0,
                tilt_db_per_octave: 1e9,
                tilt_ref_hz: 0.0,
                bar_attack: 0.0,
                bar_release: -3.0,
                peak_hold: f32::NAN,
                peak_fall: -1.0,
                pulse_release: f32::NAN,
                bass_average: 7.0,
                hit_threshold: 9.0,
                hit_refractory: f32::NAN,
                hit_release: 0.0,
                fft_size: 0,
                chroma_lo_hz: -1.0,
                chroma_hi_hz: f32::NAN,
            },
        );
        let c = a.config();
        assert_eq!(c.bars, 1);
        assert_eq!(c.fft_size, MIN_FFT_SIZE);
        assert!(c.chroma_lo_hz > 0.0 && c.chroma_hi_hz > c.chroma_lo_hz);
        assert!(c.min_hz > 0.0 && c.max_hz > c.min_hz);
        assert!(c.bass_hi_hz > c.bass_lo_hz);
        assert!(c.floor_db < 0.0);
        assert!(c.bar_attack > 0.0 && c.bar_release > 0.0 && c.pulse_release > 0.0);
        assert!(c.bass_average < 1.0);
        assert!(c.mid_hi_hz > c.bass_hi_hz && c.high_hi_hz > c.mid_hi_hz);
        assert!(c.tilt_db_per_octave.abs() <= MAX_TILT && c.tilt_ref_hz > 0.0);
        assert!(c.peak_hold >= 0.0 && c.peak_fall >= 0.0 && c.hit_refractory >= 0.0);
        assert!((0.0..=1.0).contains(&c.hit_threshold) && c.hit_release > 0.0);
        // 直した設定でも動く
        let mut a = a;
        let n = a.window_len();
        a.update(&tones(&[1_000.0], 0.5, n, 0), 1.0 / 60.0);
        assert!(a.bars().iter().all(|b| (0.0..=1.0).contains(b)));
    }

    #[test]
    fn custom_bar_count_and_low_sample_rate_work() {
        let mut a = Analyzer::new(
            22_050,
            Config {
                bars: 16,
                ..Config::default()
            },
        );
        assert_eq!(a.frame().bars.len(), 16);
        a.update(&vec![0.1; FFT_SIZE], 1.0 / 60.0);
        assert!(a.bars().iter().all(|b| b.is_finite()));
    }

    /// 一定の振幅のホワイトノイズに近い疑似乱数（再現できるよう決まった種から）。
    fn noise(amp: f32, seed: u32) -> Vec<f32> {
        let mut x = seed.max(1);
        (0..FFT_SIZE)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                amp * (x as f32 / u32::MAX as f32 * 2.0 - 1.0)
            })
            .collect()
    }

    fn silence() -> Vec<f32> {
        vec![0.0; FFT_SIZE]
    }

    #[test]
    fn tilt_lifts_high_bars_and_lowers_low_ones() {
        let flat = Config {
            tilt_db_per_octave: 0.0,
            ..Config::default()
        };
        let mut a = analyzer();
        let mut b = Analyzer::new(SR, flat);
        // どちらも同じ音量の高い音（8kHz）と低い音（100Hz）
        for hz in [8_000.0, 100.0] {
            a.update(&vec![0.0; FFT_SIZE], 1.0);
            b.update(&vec![0.0; FFT_SIZE], 1.0);
            settle(&mut a, |o| sine(hz, 0.05, o), 30);
            settle(&mut b, |o| sine(hz, 0.05, o), 30);
            let top = |x: &Analyzer| x.bars().iter().cloned().fold(0.0f32, f32::max);
            if hz > 1_000.0 {
                assert!(
                    top(&a) > top(&b),
                    "高い音は持ち上がる: {} > {}",
                    top(&a),
                    top(&b)
                );
            } else {
                assert!(
                    top(&a) < top(&b),
                    "低い音は下がる: {} < {}",
                    top(&a),
                    top(&b)
                );
            }
        }
    }

    #[test]
    fn tilt_makes_pink_like_input_flatter() {
        // 周波数が 2 倍になるごとに 3dB 下がる音（ピンクノイズ相当）を、バーの中心ごとに足した信号。
        // 低音側のバーは 1 ビンを分け合うので、20 番より上の高さを比べる
        let c = Config::default();
        let mut x = vec![0.0f32; FFT_SIZE];
        let n = c.bars;
        for i in (20..n).step_by(4) {
            let hz = c.min_hz * (c.max_hz / c.min_hz).powf((i as f32 + 0.5) / n as f32);
            let amp = 0.02 * (1_000.0 / hz).powf(0.5);
            for (j, v) in x.iter_mut().enumerate() {
                *v += amp * (TAU * hz * j as f32 / SR as f32).sin();
            }
        }
        let spread = |tilt: f32| {
            let mut a = Analyzer::new(
                SR,
                Config {
                    tilt_db_per_octave: tilt,
                    ..Config::default()
                },
            );
            for _ in 0..30 {
                a.update(&x, 1.0 / 60.0);
            }
            let lit: Vec<f32> = (20..n).step_by(4).map(|i| a.bars()[i]).collect();
            let max = lit.iter().cloned().fold(0.0f32, f32::max);
            let min = lit.iter().cloned().fold(1.0f32, f32::min);
            max - min
        };
        assert!(
            spread(3.0) < spread(0.0) * 0.5,
            "{} vs {}",
            spread(3.0),
            spread(0.0)
        );
    }

    #[test]
    fn peaks_hold_then_fall_and_never_go_below_the_bars() {
        let mut a = analyzer();
        settle(&mut a, |o| sine(2_000.0, 0.5, o), 20);
        let top = a
            .bars()
            .iter()
            .enumerate()
            .max_by(|x, y| x.1.total_cmp(y.1))
            .unwrap()
            .0;
        let peak = a.peaks()[top];
        assert!(peak >= a.bars()[top]);
        // 音が止まったあと、止めている間（0.5 秒）は印が動かず、バーだけ下がる
        for _ in 0..15 {
            a.update(&silence(), 1.0 / 60.0);
        }
        assert!(
            (a.peaks()[top] - peak).abs() < 1e-6,
            "止めている: {}",
            a.peaks()[top]
        );
        assert!(a.bars()[top] < peak - 0.2);
        // そのあとゆっくり落ち、やがて 0 になる
        for _ in 0..30 {
            a.update(&silence(), 1.0 / 60.0);
        }
        assert!(a.peaks()[top] < peak, "落ち始める");
        for _ in 0..120 {
            a.update(&silence(), 1.0 / 60.0);
            for (p, b) in a.peaks().iter().zip(a.bars()) {
                assert!(p >= b, "印はバーより下に行かない");
            }
        }
        assert!(a.peaks()[top] < 0.002, "{}", a.peaks()[top]);
    }

    #[test]
    fn peak_never_below_bar_in_frame() {
        let mut a = analyzer();
        for f in 0..60 {
            let amp = if f % 20 < 5 { 0.6 } else { 0.05 };
            a.update(&sine(1_500.0, amp, f * 800), 1.0 / 60.0);
            let fr = a.frame();
            assert_eq!(fr.peaks.len(), fr.bars.len());
            assert!(fr.peaks.iter().zip(fr.bars).all(|(p, b)| p >= b));
        }
    }

    #[test]
    fn bands_follow_where_the_energy_is() {
        for (hz, band) in [(80.0, 0usize), (700.0, 1), (5_000.0, 2)] {
            let mut a = analyzer();
            settle(&mut a, |o| sine(hz, 0.5, o), 30);
            let bands = a.bands();
            let top = (0..BANDS)
                .max_by(|&x, &y| bands[x].total_cmp(&bands[y]))
                .unwrap();
            assert_eq!(top, band, "{hz}Hz: {bands:?}");
            assert!(bands[band] > 0.5, "{hz}Hz: {bands:?}");
            for (i, &v) in bands.iter().enumerate() {
                if i != band {
                    assert!(v < 0.25, "{hz}Hz: {bands:?}");
                }
            }
        }
    }

    #[test]
    fn a_kick_fires_the_low_onset_once() {
        let mut a = analyzer();
        settle(&mut a, |_| silence(), 10);
        let mut fired = 0;
        let mut strongest = 0.0f32;
        // キックが 1 回来て、そのまま鳴り続ける（0.5 秒）
        for f in 0..30 {
            a.update(&sine(60.0, 0.9, f * 800), 1.0 / 60.0);
            if a.onsets()[0] {
                fired += 1;
            }
            strongest = strongest.max(a.hits()[0]);
            assert!(!a.onsets()[1] && !a.onsets()[2], "ほかの帯域は鳴らない");
        }
        assert_eq!(fired, 1, "立ち上がりの 1 回だけ拾う");
        assert!(strongest > 0.6, "強いキックは強く出る: {strongest}");
    }

    #[test]
    fn hits_fade_after_the_onset_and_repeat_for_a_new_hit() {
        let mut a = analyzer();
        settle(&mut a, |_| silence(), 5);
        a.update(&sine(60.0, 0.9, 0), 1.0 / 60.0);
        assert!(a.onsets()[0]);
        let hit = a.hits()[0];
        // 無音になると、印が戻る
        for _ in 0..30 {
            a.update(&silence(), 1.0 / 60.0);
        }
        assert!(a.hits()[0] < hit * 0.1, "{} → {hit}", a.hits()[0]);
        assert!(!a.onsets()[0]);
        // もう一度叩くと、また拾う
        a.update(&sine(60.0, 0.9, 0), 1.0 / 60.0);
        assert!(a.onsets()[0], "2 回目のキック");
    }

    #[test]
    fn the_refractory_time_blocks_a_second_onset() {
        let mut a = analyzer();
        let mut fired = 0;
        // 0.1 秒の間に、強弱を交互に 2 回叩く（間隔 3 フレーム = 0.05 秒）
        for f in 0..12 {
            let x = if f % 3 == 0 {
                sine(60.0, 0.9, 0)
            } else {
                silence()
            };
            a.update(&x, 1.0 / 60.0);
            if a.onsets()[0] {
                fired += 1;
            }
        }
        assert!(fired <= 2, "間隔を置かずに続けて拾わない: {fired}");
        assert!(fired >= 1);
    }

    #[test]
    fn hi_hat_noise_fires_the_high_band() {
        let mut a = analyzer();
        settle(&mut a, |_| silence(), 10);
        // 高域のノイズだけ（簡易に 6kHz の正弦波を重ねた短いバースト）
        let burst = |o: usize| {
            let mut x = sine(6_000.0, 0.4, o);
            for (v, n) in x.iter_mut().zip(noise(0.0, 7)) {
                *v += n;
            }
            x
        };
        a.update(&burst(0), 1.0 / 60.0);
        assert!(a.onsets()[2], "高域で拾う: {:?}", a.hits());
        assert!(!a.onsets()[0]);
    }

    #[test]
    fn frame_rate_does_not_change_whether_a_kick_is_found() {
        for fps in [30.0f32, 60.0, 144.0] {
            let mut a = analyzer();
            let dt = 1.0 / fps;
            for _ in 0..(fps as usize / 4) {
                a.update(&silence(), dt);
            }
            let mut fired = 0;
            for f in 0..(fps as usize / 2) {
                a.update(&sine(60.0, 0.9, f * 800), dt);
                if a.onsets()[0] {
                    fired += 1;
                }
            }
            assert_eq!(fired, 1, "{fps}fps");
        }
    }

    #[test]
    fn relax_clears_every_output() {
        let mut a = analyzer();
        settle(&mut a, |o| sine(60.0, 0.9, o), 5);
        assert!(a.is_active());
        for _ in 0..600 {
            a.relax(1.0 / 60.0);
        }
        assert!(!a.is_active());
        let f = a.frame();
        assert!(f.peaks.iter().all(|&p| p == 0.0));
        assert_eq!(f.bands, [0.0; BANDS]);
        assert_eq!(f.hits, [0.0; BANDS]);
        assert_eq!(f.onsets, [false; BANDS]);
    }

    #[test]
    fn low_sample_rate_keeps_every_band_non_empty() {
        let a = Analyzer::new(8_000, Config::default());
        for b in &a.band {
            let (s, e) = b.bins;
            assert!(s < e && e <= FFT_SIZE / 2, "{s}..{e}");
        }
    }

    #[test]
    fn non_finite_input_does_not_break_bands_and_hits() {
        let mut a = analyzer();
        let mut x = sine(440.0, 0.5, 0);
        x[3] = f32::NAN;
        a.update(&x, 0.0);
        a.update(&x, f32::INFINITY);
        assert!(a.bands().iter().chain(&a.hits()).all(|v| v.is_finite()));
        assert!(a.peaks().iter().all(|v| v.is_finite()));
    }

    // 任意の長さ・複数の音の合成（窓の長さの設定を試すため）
    fn tones(freqs: &[f32], amp: f32, len: usize, offset: usize) -> Vec<f32> {
        (0..len)
            .map(|i| {
                freqs
                    .iter()
                    .map(|&hz| amp * (TAU * hz * (i + offset) as f32 / SR as f32).sin())
                    .sum()
            })
            .collect()
    }

    fn settle_n(a: &mut Analyzer, freqs: &[f32], amp: f32, frames: usize) {
        let n = a.window_len();
        for f in 0..frames {
            a.update(&tones(freqs, amp, n, f * 800), 1.0 / 60.0);
        }
    }

    fn top_pitch_classes(c: [f32; PITCH_CLASSES], n: usize) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..PITCH_CLASSES).collect();
        idx.sort_by(|&a, &b| c[b].total_cmp(&c[a]));
        idx.truncate(n);
        idx.sort_unstable();
        idx
    }

    #[test]
    fn window_length_is_configurable_and_sanitized() {
        assert_eq!(analyzer().window_len(), FFT_SIZE);
        for (asked, expect) in [
            (0, MIN_FFT_SIZE),
            (100, MIN_FFT_SIZE),
            (1000, 1024),
            (4096, 4096),
            (5000, 8192),
            (1 << 20, MAX_FFT_SIZE),
        ] {
            let a = Analyzer::new(
                SR,
                Config {
                    fft_size: asked,
                    ..Config::default()
                },
            );
            assert_eq!(a.window_len(), expect, "{asked}");
        }
    }

    #[test]
    fn a_longer_window_separates_close_low_tones() {
        // 55Hz（ラ）と 82.4Hz（ミ）。8192 点（刻み約 5.9Hz）なら、2 つの山の間に谷が見える
        let mut a = Analyzer::new(
            SR,
            Config {
                fft_size: 8192,
                bars: 96,
                ..Config::default()
            },
        );
        settle_n(&mut a, &[55.0, 82.41], 0.35, 40);
        let bars = a.frame().bars.to_vec();
        let peaks = (1..bars.len() - 1)
            .filter(|&i| bars[i] > 0.3 && bars[i] > bars[i - 1] && bars[i] >= bars[i + 1])
            .count();
        assert_eq!(peaks, 2, "{:?}", &bars[..24]);
    }

    #[test]
    fn wrong_window_length_panics_with_the_configured_size() {
        let mut a = Analyzer::new(
            SR,
            Config {
                fft_size: 4096,
                ..Config::default()
            },
        );
        a.update(&vec![0.0; 4096], 1.0 / 60.0);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0)
        }));
        assert!(r.is_err());
    }

    #[test]
    fn centroid_follows_brightness_and_is_zero_in_silence() {
        let mut dark = analyzer();
        settle_n(&mut dark, &[200.0], 0.5, 30);
        let mut bright = analyzer();
        settle_n(&mut bright, &[6_000.0], 0.5, 30);
        let (d, b) = (dark.centroid(), bright.centroid());
        assert!(d > 0.0 && b > d + 0.3, "{d} {b}");
        assert!((0.0..=1.0).contains(&d) && (0.0..=1.0).contains(&b));
        // 6kHz は最小〜最大の対数でおよそ 8 割の位置
        let c = Config::default();
        let expect = (6_000.0f32 / c.min_hz).log2() / (c.max_hz / c.min_hz).log2();
        assert!((b - expect).abs() < 0.08, "{b} vs {expect}");
        let mut silent = analyzer();
        silent.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
        assert_eq!(silent.centroid(), 0.0);
        for _ in 0..180 {
            bright.relax(1.0 / 60.0);
        }
        assert_eq!(bright.centroid(), 0.0);
    }

    #[test]
    fn flux_spikes_on_change_and_stays_zero_when_steady() {
        let mut a = analyzer();
        a.update(&vec![0.0; FFT_SIZE], 1.0 / 60.0);
        assert_eq!(a.flux(), 0.0);
        // 無音から広い帯域が一度に出る（ノイズ状）
        let burst: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                let x = (i as u32).wrapping_mul(2_654_435_761) >> 16;
                (x as f32 / 32_768.0 - 1.0) * 0.6
            })
            .collect();
        a.update(&burst, 1.0 / 60.0);
        let hit = a.flux();
        assert!(hit > 0.5, "{hit}");
        // 同じ音が続けば、前のフレームと同じなので新しい立ち上がりはなく、印は戻っていく
        for _ in 0..90 {
            a.update(&burst, 1.0 / 60.0);
        }
        assert_eq!(a.flux(), 0.0);
        assert!(a.flux() < hit);
    }

    #[test]
    fn chroma_names_the_pitch_of_a_tone() {
        // A4 = 440Hz → ラ（9）。両隣の半音（8・10）より明らかに強い
        let mut a = analyzer();
        settle_n(&mut a, &[440.0], 0.5, 30);
        let c = a.chroma();
        assert_eq!(top_pitch_classes(c, 1), vec![9], "{c:?}");
        assert!(
            c[9] > 0.7 && c[8] < c[9] * 0.5 && c[10] < c[9] * 0.5,
            "{c:?}"
        );
        // 半音ずれた音（466.16Hz = A#4）
        let mut a = analyzer();
        settle_n(&mut a, &[466.16], 0.5, 30);
        assert_eq!(top_pitch_classes(a.chroma(), 1), vec![10]);
    }

    #[test]
    fn chroma_reads_a_chord_with_a_longer_window() {
        // C4・E4・G4 の和音。窓を長くすると低めの音も取り違えない
        let mut a = Analyzer::new(
            SR,
            Config {
                fft_size: 4096,
                ..Config::default()
            },
        );
        settle_n(&mut a, &[261.63, 329.63, 392.0], 0.25, 30);
        let c = a.chroma();
        assert_eq!(top_pitch_classes(c, 3), vec![0, 4, 7], "{c:?}");
        // 和音に含まれない音名は弱い
        for pc in [1, 2, 3, 5, 6, 8, 9, 10, 11] {
            assert!(c[pc] < c[0].min(c[4]).min(c[7]) * 0.6, "{pc}: {c:?}");
        }
        assert!(a.is_active());
        for _ in 0..240 {
            a.relax(1.0 / 60.0);
        }
        assert_eq!(a.chroma(), [0.0; PITCH_CLASSES]);
        assert!(!a.is_active());
    }

    #[test]
    fn chroma_range_is_sanitized() {
        let a = Analyzer::new(
            SR,
            Config {
                chroma_lo_hz: f32::NAN,
                chroma_hi_hz: 10.0,
                ..Config::default()
            },
        );
        let (lo, hi) = a.chroma_bins;
        assert!(2 <= lo && lo < hi && hi < a.window_len() / 2, "{lo}..{hi}");
    }
}
