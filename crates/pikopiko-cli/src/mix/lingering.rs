//! 同じ高さの細い音が、途切れずに鳴り続けている所を探す。
//!
//! ## 何のためにあるか
//!
//! 残響の帰還や発振で残った高い音は、曲の間じゅう鳴り続けて耳につくのに、音量や帯域の割合にはほとんど出ない
//! （力が小さいため）。短い窓のスペクトルでも、その瞬間の和音の倍音と区別できない。鳴り続けているか、つまり
//! 時間の長さで見ると見つかる。
//!
//! ## どう見つけるか
//!
//! 長い窓のスペクトルを少しずつずらして取り、1kHz より上で、周りより [`PROMINENCE_DB`] 以上高い山を「細い音」と
//! する。同じ高さの山が続いた時間を測り、長い順に返す（[`GAP_SECS`] より短い途切れはつなぐ。キックに合わせて
//! 音量が下がる曲で切れないように）。真ん中（ミッド）と左右の差（サイド）を別々に見る：広がった残響は、
//! 真ん中では打ち消し合って見えないことがある。
//!
//! 高い持続音を弾いている曲でも見つかる。意図した音かどうかは、使う側が聴いて決める。

use serde::Serialize;

/// 窓の長さ（サンプル、2 の冪）。44.1kHz で約 0.37 秒、高さの細かさは約 2.7Hz。
const WINDOW: usize = 16_384;
/// 窓をずらす幅。
const HOP: usize = WINDOW / 4;
/// 見る高さの範囲（Hz）。下は和音の基音が多く、鳴り続けて普通なので見ない。
const RANGE_HZ: (f32, f32) = (1_000.0, 14_000.0);
/// 周り（前後 100Hz の中央値）よりこれだけ高い山を細い音とみなす（dB）。
const PROMINENCE_DB: f32 = 10.0;
const NEIGHBOR_HZ: f32 = 100.0;
/// 曲を [`REFERENCE_LUFS`] にそろえたときに、これより小さい音は聞こえないとして見ない（dB。0 が振幅 2）。
const FLOOR_DB: f32 = -62.0;
const REFERENCE_LUFS: f32 = -14.0;
/// この長さ（秒）までの途切れは、鳴り続けているとみなす。
const GAP_SECS: f32 = 0.7;
/// 返す数と、別の音とみなす高さの差（割合）。
const MAX_TONES: usize = 3;
const SAME_PITCH: f32 = 0.02;

/// 鳴り続けた細い音 1 つ。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct LingeringTone {
    /// 高さ（Hz）。
    #[serde(serialize_with = "super::round1")]
    pub hz: f32,
    /// 鳴り始め（秒）。
    #[serde(serialize_with = "super::round1")]
    pub start_secs: f32,
    /// 途切れずに続いた長さ（秒）。
    #[serde(serialize_with = "super::round1")]
    pub secs: f32,
}

/// 続いている細い音の、窓の番号（始まり・最後に見えた所）。
#[derive(Clone, Copy)]
struct Run {
    from: usize,
    last: usize,
}

impl Run {
    fn len(self) -> usize {
        self.last + 1 - self.from
    }
}

/// `samples`（`rate` で書き出した曲）から、長く続いた順に [`MAX_TONES`] 個まで返す。`lufs` は曲の
/// ラウドネス（測れなければ何も返さない）。
pub(super) fn find(samples: &[[f32; 2]], rate: u32, lufs: Option<f32>) -> Vec<LingeringTone> {
    let Some(lufs) = lufs else {
        return Vec::new();
    };
    let floor = FLOOR_DB - (REFERENCE_LUFS - lufs);
    let mut runs = longest_runs(samples, rate, floor, |[l, r]| (l + r) / 2.0);
    runs.extend(longest_runs(samples, rate, floor, |[l, r]| (l - r) / 2.0));
    runs.sort_by_key(|&(_, run)| std::cmp::Reverse(run.len()));
    let mut out: Vec<LingeringTone> = Vec::new();
    let secs = |windows: usize| (windows * HOP) as f32 / rate as f32;
    for (hz, run) in runs {
        if out.iter().all(|t| (hz / t.hz - 1.0).abs() > SAME_PITCH) {
            out.push(LingeringTone {
                hz,
                start_secs: secs(run.from),
                secs: secs(run.len()),
            });
        }
        if out.len() == MAX_TONES {
            break;
        }
    }
    out
}

/// 左右から `pick` で作った 1 本の波形で、高さ（ビン）ごとの最も長く続いた区間を求める。
fn longest_runs(
    samples: &[[f32; 2]],
    rate: u32,
    floor_db: f32,
    pick: impl Fn([f32; 2]) -> f32,
) -> Vec<(f32, Run)> {
    let bin_hz = rate as f32 / WINDOW as f32;
    let near = ((NEIGHBOR_HZ / bin_hz) as usize).max(1);
    let low = ((RANGE_HZ.0 / bin_hz) as usize).max(near);
    let high = ((RANGE_HZ.1 / bin_hz) as usize).min(WINDOW / 2 - near - 1);
    let max_gap = (GAP_SECS * rate as f32 / HOP as f32) as usize;
    let mut now: Vec<Option<Run>> = vec![None; WINDOW / 2];
    let mut best: Vec<Option<Run>> = vec![None; WINDOW / 2];
    let mut fft = Fft::new();
    let mut around = Vec::with_capacity(2 * near + 1);
    for w in 0..(samples.len().saturating_sub(WINDOW) / HOP + 1) {
        let block = samples[w * HOP..].iter().take(WINDOW).map(|&f| pick(f));
        let db = fft.spectrum_db(block);
        for b in low..=high {
            if db[b] < floor_db || db[b] < db[b - 1] || db[b] < db[b + 1] {
                continue;
            }
            around.clear();
            around.extend_from_slice(&db[b - near..=b + near]);
            let (_, median, _) = around.select_nth_unstable_by(near, f32::total_cmp);
            if db[b] - *median < PROMINENCE_DB {
                continue;
            }
            // 山は窓ごとに隣のビンへ揺れるので、隣も鳴っているとみなす
            for run_at in b - 1..=b + 1 {
                let run = match now[run_at] {
                    Some(r) if w - r.last <= max_gap + 1 => Run { last: w, ..r },
                    _ => Run { from: w, last: w },
                };
                now[run_at] = Some(run);
                if best[run_at].is_none_or(|r| run.len() > r.len()) {
                    best[run_at] = Some(run);
                }
            }
        }
    }
    best.into_iter()
        .enumerate()
        .filter_map(|(b, run)| Some((b as f32 * bin_hz, run?)))
        .collect()
}

/// 長さ [`WINDOW`] の FFT（基数 2、その場で計算）と、使い回す作業の配列。
struct Fft {
    window: Vec<f32>,
    /// 回転因子 `exp(-2πik/WINDOW)` の実部と虚部。
    twiddle: Vec<(f32, f32)>,
    re: Vec<f32>,
    im: Vec<f32>,
    db: Vec<f32>,
}

impl Fft {
    fn new() -> Self {
        let turn = |k: usize| std::f32::consts::TAU * k as f32 / WINDOW as f32;
        Fft {
            window: (0..WINDOW).map(|i| 0.5 - 0.5 * turn(i).cos()).collect(),
            twiddle: (0..WINDOW / 2)
                .map(|k| (turn(k).cos(), -turn(k).sin()))
                .collect(),
            re: vec![0.0; WINDOW],
            im: vec![0.0; WINDOW],
            db: vec![0.0; WINDOW / 2],
        }
    }

    /// 波形（足りない分は 0）のスペクトルを dB で返す。振幅 2 のサイン波が 0dB。
    fn spectrum_db(&mut self, block: impl Iterator<Item = f32>) -> &[f32] {
        let shift = usize::BITS - WINDOW.trailing_zeros();
        self.re.fill(0.0);
        self.im.fill(0.0);
        for (i, (x, w)) in block.zip(&self.window).enumerate() {
            self.re[i.reverse_bits() >> shift] = x * w;
        }
        let mut half = 1;
        while half < WINDOW {
            let step = WINDOW / 2 / half;
            for start in (0..WINDOW).step_by(2 * half) {
                for k in 0..half {
                    let (c, s) = self.twiddle[k * step];
                    let (a, b) = (start + k, start + k + half);
                    let re = self.re[b] * c - self.im[b] * s;
                    let im = self.re[b] * s + self.im[b] * c;
                    self.re[b] = self.re[a] - re;
                    self.im[b] = self.im[a] - im;
                    self.re[a] += re;
                    self.im[a] += im;
                }
            }
            half *= 2;
        }
        // ハン窓の和は WINDOW / 2
        let scale = (2.0 / WINDOW as f32).powi(2);
        for (i, db) in self.db.iter_mut().enumerate() {
            let power = self.re[i] * self.re[i] + self.im[i] * self.im[i];
            *db = 10.0 * (power * scale + 1e-18).log10();
        }
        &self.db
    }
}
