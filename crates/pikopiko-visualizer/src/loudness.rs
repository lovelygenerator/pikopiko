//! ラウドネスの計算：LUFS（ITU-R BS.1770 / EBU R128）と RMS。
//!
//! なぜ必要か：ピークのメーターでは「どれだけ大きく聞こえるか」が分からない。配信やゲームの音量を
//! そろえるときの基準は LUFS なので、エディタでも同じ数字を見られるようにする。
//!
//! - **K 特性**：耳の感度に合わせた 2 段のフィルター（高域の持ち上げ＋低域のカット）を左右にかけ、
//!   二乗の平均から `−0.691 + 10·log10(Σ)` で LUFS にする。
//! - **瞬間**（[`Levels::momentary`]）：直近 400 ミリ秒。**短期**（[`Levels::short_term`]）：直近 3 秒。
//!   どちらも窓がそろうまでは値がない（`NEG_INFINITY`）。
//! - **統合**（[`Levels::integrated`]）：始めからの全体。100 ミリ秒ごとに 400 ミリ秒の塊を作り、
//!   −70 LUFS より小さい塊を捨て（絶対ゲート）、残りの平均より 10 LU 以上小さい塊も捨てて
//!   （相対ゲート）平均する。無音や小さな音が長く続いても、曲の大きさが薄まらない。
//!
//! 値がないときは [`f32::NEG_INFINITY`]。基準：1 kHz 近くの正弦波が左右同じで −23 dBFS（ピーク）なら
//! 約 −23 LUFS、片側だけなら約 3 dB 低い。入力は −1〜1 の波形で、サンプルレートは作るときに渡す。
//! 時間は入力のサンプル数で決まり、内部で時計を読まない。

/// 100 ミリ秒の小さな塊（サブブロック）を何個で 400 ミリ秒・3 秒にするか。
const MOMENTARY_SUBS: usize = 4;
const SHORT_TERM_SUBS: usize = 30;

/// 絶対ゲート（LUFS）と相対ゲート（統合の平均からの差、LU）。
const ABS_GATE: f64 = -70.0;
const REL_GATE: f64 = -10.0;

/// 統合のためのヒストグラムの範囲（LUFS）と刻み（0.1 LU）。上は、これを超える塊を最後の枠に入れる。
const HIST_LOW: f64 = -70.0;
const HIST_HIGH: f64 = 10.0;
const HIST_BINS: usize = ((HIST_HIGH - HIST_LOW) * 10.0) as usize;

/// 2 次の IIR フィルター（直接形 II 転置）。精度のため `f64`。
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }

    /// 段 1：高域を約 +4 dB 持ち上げる棚（頭部の影響）。
    fn shelf(fs: f64) -> Self {
        let (f0, gain_db, q) = (
            1_681.974_450_955_533,
            3.999_843_853_973_347,
            0.707_175_236_955_419_6,
        );
        let k = (std::f64::consts::PI * f0 / fs).tan();
        let vh = 10f64.powf(gain_db / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        Self {
            b: [
                (vh + vb * k / q + k * k) / a0,
                2.0 * (k * k - vh) / a0,
                (vh - vb * k / q + k * k) / a0,
            ],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
            z: [0.0; 2],
        }
    }

    /// 段 2：低域をカットするハイパス（RLB 重み付け）。
    fn high_pass(fs: f64) -> Self {
        let (f0, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
        let k = (std::f64::consts::PI * f0 / fs).tan();
        let a0 = 1.0 + k / q + k * k;
        Self {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
            z: [0.0; 2],
        }
    }
}

/// ラウドネスの測定値。値がないものは [`f32::NEG_INFINITY`]。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Levels {
    /// 瞬間のラウドネス（直近 400 ミリ秒、LUFS）。
    pub momentary: f32,
    /// 短期のラウドネス（直近 3 秒、LUFS）。
    pub short_term: f32,
    /// 統合のラウドネス（始めから、ゲートつき、LUFS）。
    pub integrated: f32,
}

crate::with_setters!(impl Levels {
    with_momentary => momentary: f32,
    with_short_term => short_term: f32,
    with_integrated => integrated: f32,
});

impl Default for Levels {
    fn default() -> Self {
        Self {
            momentary: f32::NEG_INFINITY,
            short_term: f32::NEG_INFINITY,
            integrated: f32::NEG_INFINITY,
        }
    }
}

/// 流れてくる左右の波形からラウドネスを測る測定器。
///
/// [`process`](Loudness::process) に、出た順に全サンプルを渡す（取りこぼすと、その分の時間が詰まる）。
/// 作るときにヒストグラムなどを確保し、`process` は確保しない。
#[derive(Debug, Clone)]
pub struct Loudness {
    sub_len: usize,
    shelf: [Biquad; 2],
    high_pass: [Biquad; 2],
    /// 作りかけの 100 ミリ秒の塊の、K 特性後の二乗の合計（左右の和）と、入ったサンプル数。
    acc: f64,
    acc_n: usize,
    /// 直近の 100 ミリ秒の塊の平均エネルギー（輪）と、これまでに閉じた塊の数。
    subs: [f64; SHORT_TERM_SUBS],
    closed: u64,
    /// 統合：枠ごとの塊の数とエネルギーの合計。
    hist_n: Vec<u32>,
    hist_sum: Vec<f64>,
}

impl Loudness {
    /// サンプルレート `sample_rate`（Hz）の測定器。0 は 1 として扱う。
    pub fn new(sample_rate: u32) -> Self {
        let fs = sample_rate.max(1) as f64;
        Self {
            sub_len: ((sample_rate / 10) as usize).max(1),
            shelf: [Biquad::shelf(fs); 2],
            high_pass: [Biquad::high_pass(fs); 2],
            acc: 0.0,
            acc_n: 0,
            subs: [0.0; SHORT_TERM_SUBS],
            closed: 0,
            hist_n: vec![0; HIST_BINS],
            hist_sum: vec![0.0; HIST_BINS],
        }
    }

    /// 始めの状態に戻す（フィルターも履歴も統合も）。曲を変えたときなどに使う。
    pub fn reset(&mut self) {
        let fresh = Self::new(0);
        let (shelf, hp) = (self.shelf, self.high_pass);
        *self = Self {
            sub_len: self.sub_len,
            shelf: [Biquad {
                z: [0.0; 2],
                ..shelf[0]
            }; 2],
            high_pass: [Biquad {
                z: [0.0; 2],
                ..hp[0]
            }; 2],
            hist_n: {
                self.hist_n.fill(0);
                std::mem::take(&mut self.hist_n)
            },
            hist_sum: {
                self.hist_sum.fill(0.0);
                std::mem::take(&mut self.hist_sum)
            },
            ..fresh
        };
    }

    /// 左右の波形を、出た順に渡す。長さは短いほうに合わせる。NaN や無限大は 0 として扱う。
    pub fn process(&mut self, left: &[f32], right: &[f32]) {
        for (&l, &r) in left.iter().zip(right) {
            let mut e = 0.0;
            for (ch, x) in [l, r].into_iter().enumerate() {
                let x = if x.is_finite() { x as f64 } else { 0.0 };
                let y = self.high_pass[ch].run(self.shelf[ch].run(x));
                e += y * y;
            }
            self.acc += e;
            self.acc_n += 1;
            if self.acc_n == self.sub_len {
                self.close_sub();
            }
        }
    }

    fn close_sub(&mut self) {
        let mean = self.acc / self.sub_len as f64;
        self.acc = 0.0;
        self.acc_n = 0;
        self.subs[(self.closed % SHORT_TERM_SUBS as u64) as usize] = mean;
        self.closed += 1;
        // 400 ミリ秒の塊は 100 ミリ秒ごとに 1 つ（75% 重ねる）
        if self.closed >= MOMENTARY_SUBS as u64 {
            let e = self.window_energy(MOMENTARY_SUBS);
            let l = to_lufs(e);
            if l > ABS_GATE {
                let i = (((l - HIST_LOW) * 10.0) as usize).min(HIST_BINS - 1);
                self.hist_n[i] += 1;
                self.hist_sum[i] += e;
            }
        }
    }

    /// 直近 `n` 個の塊の平均エネルギー。
    fn window_energy(&self, n: usize) -> f64 {
        let mut sum = 0.0;
        for k in 0..n as u64 {
            sum += self.subs[((self.closed - 1 - k) % SHORT_TERM_SUBS as u64) as usize];
        }
        sum / n as f64
    }

    /// いまの測定値。
    pub fn levels(&self) -> Levels {
        let window = |n: usize| {
            if self.closed >= n as u64 {
                to_lufs(self.window_energy(n)) as f32
            } else {
                f32::NEG_INFINITY
            }
        };
        Levels {
            momentary: window(MOMENTARY_SUBS),
            short_term: window(SHORT_TERM_SUBS),
            integrated: self.integrated(),
        }
    }

    fn integrated(&self) -> f32 {
        let (n, sum) = self
            .hist_n
            .iter()
            .zip(&self.hist_sum)
            .fold((0u64, 0.0f64), |(n, s), (&hn, &hs)| (n + hn as u64, s + hs));
        if n == 0 {
            return f32::NEG_INFINITY;
        }
        // 相対ゲート：絶対ゲートを通った塊の平均より 10 LU 小さい所
        let gate = to_lufs(sum / n as f64) + REL_GATE;
        let first = (((gate - HIST_LOW) * 10.0).ceil().max(0.0)) as usize;
        let (n, sum) = (first..HIST_BINS).fold((0u64, 0.0f64), |(n, s), i| {
            (n + self.hist_n[i] as u64, s + self.hist_sum[i])
        });
        if n == 0 {
            f32::NEG_INFINITY
        } else {
            to_lufs(sum / n as f64) as f32
        }
    }
}

/// 平均エネルギーを LUFS にする（0 以下は −∞ 側の十分小さい値）。
fn to_lufs(energy: f64) -> f64 {
    if energy > 0.0 {
        -0.691 + 10.0 * energy.log10()
    } else {
        f64::NEG_INFINITY
    }
}

/// 1 ブロックの左右の波形の RMS（実効値）を dBFS で返す。K 特性もゲートもかけない単純な値。
/// 全サンプルが 0 なら（空も含めて）`NEG_INFINITY`。0 dBFS は振幅 1 の方形波。
pub fn rms_db(left: &[f32], right: &[f32]) -> f32 {
    let n = left.len().min(right.len());
    if n == 0 {
        return f32::NEG_INFINITY;
    }
    let sum: f64 = left
        .iter()
        .zip(right)
        .map(|(&l, &r)| {
            let (l, r) = (finite(l), finite(r));
            l * l + r * r
        })
        .sum();
    if sum <= 0.0 {
        f32::NEG_INFINITY
    } else {
        (10.0 * (sum / (2 * n) as f64).log10()) as f32
    }
}

fn finite(x: f32) -> f64 {
    if x.is_finite() {
        x as f64
    } else {
        0.0
    }
}

/// LUFS を 0〜1 の位置にする（`low` LUFS が 0、`high` LUFS が 1。範囲外は端に止める。
/// 値がない・NaN は 0）。`low >= high` のときも 0。
pub fn lufs_fraction(lufs: f32, low: f32, high: f32) -> f32 {
    if !(lufs.is_finite() && low.is_finite() && high.is_finite() && low < high) {
        return 0.0;
    }
    ((lufs - low) / (high - low)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FS: u32 = 48_000;

    fn sine(secs: f32, freq: f32, dbfs: f32) -> Vec<f32> {
        let amp = 10f32.powf(dbfs / 20.0);
        (0..(FS as f32 * secs) as usize)
            .map(|i| amp * (std::f32::consts::TAU * freq * i as f32 / FS as f32).sin())
            .collect()
    }

    fn feed(m: &mut Loudness, l: &[f32], r: &[f32]) {
        // 小さな塊で渡しても同じ結果になること
        for (a, b) in l.chunks(701).zip(r.chunks(701)) {
            m.process(a, b);
        }
    }

    #[test]
    fn stereo_sine_reads_its_level_in_lufs() {
        let s = sine(5.0, 997.0, -23.0);
        let mut m = Loudness::new(FS);
        feed(&mut m, &s, &s);
        let v = m.levels();
        for (name, x) in [
            ("momentary", v.momentary),
            ("short", v.short_term),
            ("integrated", v.integrated),
        ] {
            assert!((x + 23.0).abs() < 0.1, "{name} = {x}");
        }
    }

    #[test]
    fn one_channel_reads_three_db_lower() {
        let s = sine(4.0, 997.0, -23.0);
        let z = vec![0.0; s.len()];
        let mut m = Loudness::new(FS);
        feed(&mut m, &s, &z);
        let v = m.levels().integrated;
        assert!((v + 26.01).abs() < 0.1, "{v}");
    }

    #[test]
    fn silence_has_no_value() {
        let mut m = Loudness::new(FS);
        let z = vec![0.0; FS as usize * 4];
        feed(&mut m, &z, &z);
        let v = m.levels();
        assert_eq!(v.momentary, f32::NEG_INFINITY);
        assert_eq!(v.short_term, f32::NEG_INFINITY);
        assert_eq!(v.integrated, f32::NEG_INFINITY);
    }

    #[test]
    fn windows_need_to_fill_first() {
        let s = sine(1.0, 997.0, -20.0);
        let mut m = Loudness::new(FS);
        feed(&mut m, &s[..FS as usize / 5], &s[..FS as usize / 5]);
        assert_eq!(
            m.levels().momentary,
            f32::NEG_INFINITY,
            "200ms では足りない"
        );
        feed(&mut m, &s[FS as usize / 5..], &s[FS as usize / 5..]);
        assert!(m.levels().momentary.is_finite());
        assert_eq!(m.levels().short_term, f32::NEG_INFINITY, "3 秒には足りない");
    }

    #[test]
    fn gating_ignores_long_quiet_parts() {
        // 大きい音 3 秒のあとに、ゲートより小さい音（−60 LUFS 付近）が 10 秒
        let loud = sine(3.0, 997.0, -20.0);
        let quiet = sine(10.0, 997.0, -60.0);
        let mut m = Loudness::new(FS);
        feed(&mut m, &loud, &loud);
        let before = m.levels().integrated;
        feed(&mut m, &quiet, &quiet);
        let after = m.levels();
        // 境目をまたぐ塊は残るので少し動くが、ゲートなしの平均（約 −27）には引きずられない
        assert!(
            (after.integrated - before).abs() < 0.5,
            "{before} → {}",
            after.integrated
        );
        assert!(after.momentary < -55.0, "瞬間は小さい音に追従する");
    }

    #[test]
    fn reset_forgets_everything() {
        let s = sine(4.0, 997.0, -20.0);
        let mut m = Loudness::new(FS);
        feed(&mut m, &s, &s);
        assert!(m.levels().integrated.is_finite());
        m.reset();
        assert_eq!(m.levels(), Levels::default());
        feed(&mut m, &s, &s);
        assert!((m.levels().integrated + 20.0).abs() < 0.1);
    }

    #[test]
    fn bad_samples_and_rates_do_not_break() {
        let mut m = Loudness::new(0);
        m.process(&[f32::NAN, f32::INFINITY, 0.5], &[0.5, f32::NEG_INFINITY]);
        let _ = m.levels();
    }

    #[test]
    fn rms_matches_known_values() {
        let s = sine(1.0, 1000.0, 0.0); // 正弦波の 0 dBFS（ピーク 1）の実効値は −3.01 dB
        assert!((rms_db(&s, &s) + 3.01).abs() < 0.01);
        assert_eq!(rms_db(&[], &[]), f32::NEG_INFINITY);
        assert_eq!(rms_db(&[0.0; 8], &[0.0; 8]), f32::NEG_INFINITY);
        assert!(rms_db(&[1.0; 8], &[1.0; 8]).abs() < 1e-6);
    }

    #[test]
    fn fraction_maps_and_clamps() {
        assert_eq!(lufs_fraction(-30.0, -60.0, 0.0), 0.5);
        assert_eq!(lufs_fraction(-90.0, -60.0, 0.0), 0.0);
        assert_eq!(lufs_fraction(6.0, -60.0, 0.0), 1.0);
        assert_eq!(lufs_fraction(f32::NEG_INFINITY, -60.0, 0.0), 0.0);
        assert_eq!(lufs_fraction(-30.0, 0.0, 0.0), 0.0);
    }
}
