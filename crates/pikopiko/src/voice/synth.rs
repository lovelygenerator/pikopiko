//! 歌わせる本体（[`render`]）。方式はモジュールの説明（`voice/mod.rs`）を参照。

use super::{Consonant, Syllable, VoiceError, VoiceParams};
use std::f32::consts::PI;

/// 日本語の成人男性の母音のおおよその平均（F1〜F5、Hz）と帯域幅（Hz）。あ・い・う・え・お の順。
/// 周波数には `tract` を掛けて使う（帯域幅は掛けない）。
const VOWELS: [([f32; 5], [f32; 5]); 5] = [
    (
        [750.0, 1200.0, 2500.0, 3300.0, 3800.0],
        [80.0, 100.0, 150.0, 200.0, 250.0],
    ),
    (
        [300.0, 2200.0, 2900.0, 3300.0, 3800.0],
        [60.0, 120.0, 170.0, 200.0, 250.0],
    ),
    (
        [350.0, 1300.0, 2300.0, 3300.0, 3800.0],
        [60.0, 110.0, 150.0, 200.0, 250.0],
    ),
    (
        [480.0, 1900.0, 2500.0, 3300.0, 3800.0],
        [70.0, 110.0, 160.0, 200.0, 250.0],
    ),
    (
        [500.0, 850.0, 2500.0, 3300.0, 3800.0],
        [70.0, 90.0, 150.0, 200.0, 250.0],
    ),
];
/// 子音の区間の帯域幅。
const BW: [f32; 5] = [80.0, 110.0, 160.0, 200.0, 250.0];
/// 鼻音の帯域幅（鼻腔で山が広く低くなる）。
const NASAL_BW: [f32; 5] = [100.0, 300.0, 300.0, 300.0, 300.0];
/// 軟口蓋（k・g）・歯茎（t・n・s）で口を閉じたときの声道の形。母音はここから滑って始まる。
const VELAR: [f32; 5] = [300.0, 1700.0, 2200.0, 3300.0, 3800.0];
const ALVEOLAR: [f32; 5] = [300.0, 1600.0, 2500.0, 3300.0, 3800.0];

/// 倍音の上限（Hz）。声の明るさに要る高さまで。ナイキストの手前でも切る。
const HARMONIC_TOP: f32 = 10_000.0;
/// 表に持つ倍音の数（ド＝60Hz の声でも上限まで届く数）。
const HARMONICS: usize = 170;
/// 歌の終わりに付ける余白（秒）。余韻が切れないように。
const TAIL: f32 = 0.3;
/// 出力の倍率。組み込みの声と歌で、最大がおよそ 0.35〜0.55 になる（ほかの音と混ぜても割れにくい大きさ）。
const OUTPUT_GAIN: f32 = 0.28;

/// なめらかな抑揚（`smooth`）の音程の 2 次の追従：固有の速さ（Hz）と減衰の割合。
/// 減衰 0.6 で約 10% 行き過ぎて戻る（人の歌声の音の移りに近い）。
const PITCH_NATURAL_HZ: f32 = 9.0;
const PITCH_DAMPING: f32 = 0.6;
/// 揺らぎ（`drift`）の 2 つの速さ（Hz）。
const DRIFT_SLOW_HZ: f32 = 0.8;
const DRIFT_FAST_HZ: f32 = 2.5;

/// 1 次の平滑化の係数（`hz` で 1 次の低域通過）。
fn lp_k(hz: f32, sr: f32) -> f32 {
    1.0 - (-2.0 * PI * hz / sr).exp()
}

/// ゆっくりした揺らぎ：白色雑音を 1 次の低域通過に通し、標準偏差が約 1 になるよう倍率を掛ける。
struct Wander {
    y: f32,
    k: f32,
    norm: f32,
}

impl Wander {
    fn new(hz: f32, sr: f32) -> Self {
        let k = lp_k(hz, sr);
        // 一様乱数（-1〜1、標準偏差 1/√3）を通した後の標準偏差は (1/√3)·√(k/(2−k))
        let sd = (k / (2.0 - k)).sqrt() / 3f32.sqrt();
        Wander {
            y: 0.0,
            k,
            norm: 1.0 / sd,
        }
    }
    fn next(&mut self, rng: &mut Rng) -> f32 {
        self.y += self.k * (rng.next() - self.y);
        self.y * self.norm
    }
}

/// 山形の持ち上げ（RBJ のピーキング）。明瞭さの帯域（`presence`）に使う。
struct Peak {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Peak {
    fn new(hz: f32, db: f32, q: f32, sr: f32) -> Self {
        let amp = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / sr;
        let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al / amp;
        Peak {
            b: [
                (1.0 + al * amp) / a0,
                -2.0 * w.cos() / a0,
                (1.0 - al * amp) / a0,
            ],
            a: [-2.0 * w.cos() / a0, (1.0 - al / amp) / a0],
            z: [0.0; 2],
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// 高域の棚（RBJ のハイシェルフ、傾き 1）。`air` に使う。係数の形は [`Peak`] と同じ。
struct Shelf;

impl Shelf {
    #[allow(clippy::new_ret_no_self)]
    fn new(hz: f32, db: f32, sr: f32) -> Peak {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / sr;
        let (c, sn) = (w.cos(), w.sin());
        let al = sn / 2.0 * 2f32.sqrt();
        let sq = 2.0 * a.sqrt() * al;
        let a0 = (a + 1.0) - (a - 1.0) * c + sq;
        Peak {
            b: [
                a * ((a + 1.0) + (a - 1.0) * c + sq) / a0,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * c) / a0,
                a * ((a + 1.0) + (a - 1.0) * c - sq) / a0,
            ],
            a: [
                2.0 * ((a - 1.0) - (a + 1.0) * c) / a0,
                ((a + 1.0) - (a - 1.0) * c - sq) / a0,
            ],
            z: [0.0; 2],
        }
    }
}

/// 2 次の共振器。係数をサンプルごとに作り直せる（フォルマントを滑らせるため）。
#[derive(Default)]
struct Res2 {
    z1: f32,
    z2: f32,
}

impl Res2 {
    fn coef(hz: f32, bw: f32, sr: f32) -> (f32, f32, f32) {
        let r = (-PI * bw / sr).exp();
        (-2.0 * r * (2.0 * PI * hz / sr).cos(), r * r, r)
    }
    /// 直流で 1 倍の共振（声道として縦につなぐ用）。
    fn low_pass(&mut self, x: f32, hz: f32, bw: f32, sr: f32) -> f32 {
        let (a1, a2, _) = Self::coef(hz, bw, sr);
        self.run((1.0 + a1 + a2) * x, a1, a2)
    }
    /// 山の高さがおよそ 1 倍の帯域通過（子音のノイズを色づける用）。
    fn band_pass(&mut self, x: f32, hz: f32, bw: f32, sr: f32) -> f32 {
        let (a1, a2, r) = Self::coef(hz, bw, sr);
        self.run((1.0 - r) * x, a1, a2)
    }
    fn run(&mut self, x: f32, a1: f32, a2: f32) -> f32 {
        let y = x - a1 * self.z1 - a2 * self.z2;
        self.z2 = self.z1;
        self.z1 = y;
        y
    }
}

/// シード固定の乱数（-1〜1）。同じ入力から同じ音にするため。
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Rosenberg のパルスの微分を 1 周期の表にして、倍音ごとの `(振幅×cos 位相, 振幅×sin 位相)` に分ける
/// （歌う前に 1 回）。最大の倍音の振幅で割ってそろえる。
fn glottal_harmonics(open_q: f32) -> Vec<(f32, f32)> {
    const N: usize = 4096;
    let (tp, tn) = (open_q * 0.6, open_q * 0.4); // 開いていく時間・閉じていく時間（周期に対する割合）
    let flow: Vec<f32> = (0..N)
        .map(|i| {
            let t = i as f32 / N as f32;
            if t < tp {
                0.5 * (1.0 - (PI * t / tp).cos())
            } else if t < tp + tn {
                (PI * (t - tp) / (2.0 * tn)).cos()
            } else {
                0.0
            }
        })
        .collect();
    let d: Vec<f32> = (0..N).map(|i| flow[(i + 1) % N] - flow[i]).collect();
    let h: Vec<(f32, f32)> = (1..=HARMONICS)
        .map(|h| {
            let (mut re, mut im) = (0.0_f32, 0.0_f32);
            for (i, x) in d.iter().enumerate() {
                let w = 2.0 * PI * ((h * i) % N) as f32 / N as f32;
                re += x * w.cos();
                im -= x * w.sin();
            }
            (re, im)
        })
        .collect();
    let peak = h
        .iter()
        .map(|(re, im)| (re * re + im * im).sqrt())
        .fold(0.0, f32::max)
        .max(1e-9);
    h.into_iter()
        .map(|(re, im)| (re / peak, im / peak))
        .collect()
}

/// 子音の区間のある時点の状態。
struct ConsState {
    /// 声の大きさ（1 で母音と同じ）。
    voice: f32,
    /// 破裂・摩擦のノイズの大きさと、その中心（Hz）・幅（Hz）。
    noise: f32,
    noise_hz: f32,
    noise_bw: f32,
    /// 声道の形（母音の代わりに向かう値。`None` は母音に向かう）。
    shape: Option<([f32; 5], [f32; 5])>,
}

const VOWEL_STATE: ConsState = ConsState {
    voice: 1.0,
    noise: 0.0,
    noise_hz: 1000.0,
    noise_bw: 1000.0,
    shape: None,
};

/// 子音の時間の形（音節の頭からの秒 `t`）。値は成人男性の声道（`tract` を掛ける前）。
fn cons_state(c: Consonant, t: f32) -> ConsState {
    let ms = t * 1000.0;
    let st = |voice, noise, noise_hz, noise_bw, shape: [f32; 5], bw: [f32; 5]| ConsState {
        voice,
        noise,
        noise_hz,
        noise_bw,
        shape: Some((shape, bw)),
    };
    match c {
        Consonant::K | Consonant::T => {
            let (close, burst, asp, hz, loc) = if c == Consonant::K {
                (45.0, 10.0, 30.0, 2200.0, VELAR)
            } else {
                (40.0, 8.0, 20.0, 4000.0, ALVEOLAR)
            };
            if ms < close {
                st(0.0, 0.0, hz, 1500.0, loc, BW)
            } else if ms < close + burst {
                st(0.0, 1.2, hz, 1800.0, loc, BW)
            } else if ms < close + burst + asp {
                st(0.15, 0.35, hz * 0.8, 2500.0, loc, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::G => {
            if ms < 30.0 {
                let closed = [200.0, 1700.0, 2200.0, 3300.0, 3800.0];
                st(0.12, 0.0, 2000.0, 1500.0, closed, BW)
            } else if ms < 37.0 {
                st(0.3, 0.5, 2000.0, 1500.0, VELAR, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::R => {
            if ms < 25.0 {
                let flap = [300.0, 1400.0, 1900.0, 3100.0, 3700.0];
                st(0.35, 0.0, 1000.0, 1000.0, flap, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::N | Consonant::M => {
            let f2 = if c == Consonant::N { 1400.0 } else { 1000.0 };
            if ms < 60.0 {
                let nasal = [250.0, f2, 2300.0, 3300.0, 3800.0];
                st(0.35, 0.0, 1000.0, 1000.0, nasal, NASAL_BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::Y | Consonant::W => {
            // 接近音：「い」「う」の口の形を短く保ってから母音へ滑る（滑りは母音の 25ms の追従が作る）
            if ms < 45.0 {
                let shape = if c == Consonant::Y {
                    [300.0, 2200.0, 2900.0, 3300.0, 3800.0]
                } else {
                    [320.0, 700.0, 2300.0, 3300.0, 3800.0]
                };
                st(0.8, 0.0, 1000.0, 1000.0, shape, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::S | Consonant::H => {
            let (hz, bw, lvl) = if c == Consonant::S {
                (6000.0, 3500.0, 0.45)
            } else {
                (1800.0, 3000.0, 0.25)
            };
            if ms < 90.0 {
                let w = (PI * ms / 90.0).sin();
                st(0.0, lvl * w, hz, bw, ALVEOLAR, BW)
            } else {
                VOWEL_STATE
            }
        }
        Consonant::None => VOWEL_STATE,
    }
}

/// 音節の列を歌い、モノラルの波形（`sample_rate` Hz）を返す。終わりに 0.3 秒の余白を付ける。
///
/// 大きさは最大がおよそ 0.35〜0.55（値と歌で変わる）。使う側で必要ならそろえる。
/// 誤り：値が範囲の外（[`VoiceParams::validate`]）、音節がない、サンプルレートが 8000Hz 未満。
pub fn render(
    syllables: &[Syllable],
    params: &VoiceParams,
    sample_rate: u32,
) -> Result<Vec<f32>, VoiceError> {
    params.validate()?;
    if syllables.is_empty() {
        return Err(VoiceError::Empty);
    }
    if sample_rate < 8000 {
        return Err(VoiceError::SampleRate(sample_rate));
    }
    let s = params;
    let sr = sample_rate as f32;
    let harm = glottal_harmonics(s.open_q);
    let top = HARMONIC_TOP.min(sr * 0.45);
    let total: f32 = syllables.iter().map(|x| x.seconds).sum::<f32>() + TAIL;
    let n = (total * sr) as usize;
    let k_of = |ms: f32| 1.0 - (-1.0 / (ms * 0.001 * sr)).exp();
    let (vowel_glide, cons_glide, pitch_glide, amp_glide) =
        (k_of(25.0), k_of(8.0), k_of(15.0), k_of(4.0));
    // ノート番号 60 を `pitch` Hz で歌う
    let note_hz = |m: f32| s.pitch * 2f32.powf((m - 60.0) / 12.0);
    let scale = |f: [f32; 5]| f.map(|x| x * s.tract);
    let first = syllables[0];
    let (mut cur_f, mut cur_b) = (
        scale(VOWELS[first.vowel.index()].0),
        VOWELS[first.vowel.index()].1,
    );
    let mut cur_f0 = note_hz(first.note);
    let mut rng = Rng(777);
    let mut tract: [Res2; 5] = Default::default();
    let mut upper: [Res2; 2] = Default::default();
    let mut fric = Res2::default();
    let (mut phase, mut jit, mut shim, mut vib_ph) = (0.0_f32, 0.0_f32, 1.0_f32, 0.0_f32);
    let (mut prev_nz, mut prev_y, mut amp) = (0.0_f32, 0.0_f32, 0.0_f32);
    // 高域の持ち上げの、1kHz での大きさ（ここで 1 倍になるように割る。明るさを変えても声の芯の大きさが変わらない）
    let w1k = 2.0 * PI * 1000.0 / sr;
    let bright_norm = ((1.0 - s.bright * w1k.cos()).powi(2) + (s.bright * w1k.sin()).powi(2))
        .sqrt()
        .max(1e-3);
    // なめらかな抑揚：音程（半音）の 2 次の追従の状態。0 番目の音節の高さから始める
    let (mut semi, mut semi_v) = (first.note, 0.0_f32);
    let w0 = 2.0 * PI * PITCH_NATURAL_HZ;
    let dt = 1.0 / sr;
    // 揺らぎは別の乱数で作る（`drift` 0 のとき、ほかの揺れの乱数の並びを変えない）
    let mut drift_rng = Rng(4242);
    let (mut wander_slow, mut wander_fast, mut wander_vib) = (
        Wander::new(DRIFT_SLOW_HZ, sr),
        Wander::new(DRIFT_FAST_HZ, sr),
        Wander::new(DRIFT_SLOW_HZ, sr),
    );
    // 音節の中の音量の山（`swell`）：高い音ほど少し強くする基準（音節の高さの平均）
    let mean_note = syllables.iter().map(|x| x.note).sum::<f32>() / syllables.len() as f32;
    let voiced_start = |c: Consonant| {
        matches!(
            c,
            Consonant::None
                | Consonant::N
                | Consonant::M
                | Consonant::R
                | Consonant::Y
                | Consonant::W
                | Consonant::G
        )
    };
    let mut ring =
        (s.ring > 0.0).then(|| Peak::new((3000.0 * s.tract).min(sr * 0.4), s.ring, 4.0, sr));
    let mut air = (s.air > 10.0).then(|| Shelf::new(5000.0_f32.min(sr * 0.4), s.air - 10.0, sr));
    let mut presence = (s.presence > 0.0)
        .then(|| Peak::new((2500.0 * s.tract.sqrt()).min(sr * 0.4), s.presence, 0.8, sr));
    let (mut start, mut idx) = (0.0_f32, 0_usize);
    let mut out = vec![0.0_f32; n];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        while idx < syllables.len() && t >= start + syllables[idx].seconds {
            start += syllables[idx].seconds;
            idx += 1;
        }
        let ended = idx >= syllables.len();
        let syl = syllables[idx.min(syllables.len() - 1)];
        let tin = if ended {
            syl.seconds + t - start
        } else {
            t - start
        };
        let c = cons_state(syl.consonant, tin);
        let (tf, tb) = match c.shape {
            Some((f, b)) => (scale(f), b),
            None => (
                scale(VOWELS[syl.vowel.index()].0),
                VOWELS[syl.vowel.index()].1,
            ),
        };
        let g = if c.shape.is_some() {
            cons_glide
        } else {
            vowel_glide
        };
        for j in 0..5 {
            cur_f[j] += (tf[j] - cur_f[j]) * g;
            cur_b[j] += (tb[j] - cur_b[j]) * g;
        }
        // 音の高さ：音の間は滑らせ、音の頭は少ししゃくり、伸ばすとビブラートがかかる
        // 音節の中の高さの線（`end_note`）：始めから終わりへ、なめらかに（smoothstep）
        let target = match syl.end_note {
            Some(e) if !ended => {
                let u = (tin / syl.seconds).clamp(0.0, 1.0);
                syl.note + (e - syl.note) * u * u * (3.0 - 2.0 * u)
            }
            Some(e) => e,
            None => syl.note,
        };
        cur_f0 += (note_hz(target) - cur_f0) * pitch_glide;
        // しゃくり：なめらかな抑揚では、歌い出しと無声の子音の後だけに残す（つながる音は追従が作る）
        let onset = idx == 0
            || matches!(
                syl.consonant,
                Consonant::K | Consonant::T | Consonant::S | Consonant::H
            );
        let scoop_amt = 1.0 - s.smooth + if onset { s.smooth } else { 0.0 };
        let scoop = -50.0 * scoop_amt * (-tin / 0.06).exp();
        let (drift, vib_wob, rate_wob) = if s.drift > 0.0 {
            let slow = wander_slow.next(&mut drift_rng);
            let fast = wander_fast.next(&mut drift_rng);
            let vw = wander_vib.next(&mut drift_rng);
            (
                s.drift * (0.75 * slow + 0.35 * fast),
                1.0 + 0.25 * vw,
                1.0 + 0.08 * slow,
            )
        } else {
            (0.0, 1.0, 1.0)
        };
        vib_ph = (vib_ph + s.vib_rate * rate_wob / sr).fract();
        let vib_amt = ((tin - s.vib_delay) / 0.2).clamp(0.0, 1.0);
        let vib = s.vib_cents * vib_wob * vib_amt * (2.0 * PI * vib_ph).sin();
        let base = if s.smooth > 0.0 {
            // 2 次の追従（ばねと減衰）。半音の単位で動かし、1 次の滑らせとは `smooth` で混ぜる
            let acc = w0 * w0 * (target - semi) - 2.0 * PITCH_DAMPING * w0 * semi_v;
            semi_v += acc * dt;
            semi += semi_v * dt;
            let spring = note_hz(semi);
            cur_f0 * (1.0 - s.smooth) + spring * s.smooth
        } else {
            cur_f0
        };
        let f0 = base * 2f32.powf((scoop + vib + drift) / 1200.0) * (1.0 + jit);
        let prev_phase = phase;
        phase = (phase + f0 / sr).fract();
        if phase < prev_phase {
            // 周期の頭で揺れを引き直す（一様乱数の標準偏差は幅の 1/√3 なので 1.7 倍する）
            jit = rng.next() * s.jitter * 1.7;
            shim = 1.0 + rng.next() * s.shimmer * 1.7;
        }
        // 声帯の音：倍音を回転の掛け算で順に作って足す（倍音ごとの三角関数を呼ばない）
        let (w_re, w_im) = ((2.0 * PI * phase).cos(), (2.0 * PI * phase).sin());
        let (mut z_re, mut z_im) = (w_re, w_im);
        let mut glottal = 0.0;
        for (h, &(a_re, a_im)) in harm.iter().enumerate() {
            if (h + 1) as f32 * f0 > top {
                break;
            }
            // Re((a_re + i a_im)(z_re + i z_im))
            glottal += a_re * z_re - a_im * z_im;
            let nr = z_re * w_re - z_im * w_im;
            z_im = z_re * w_im + z_im * w_re;
            z_re = nr;
        }
        glottal *= 0.25 * shim;
        let nz = rng.next();
        let open = if phase < s.open_q { 1.0 } else { 0.3 };
        let breath = (nz - prev_nz * 0.5) * s.breath * open;
        prev_nz = nz;
        // 音節の終わりで少し弱め（音節の区切り）、歌の終わりで消す
        let rel = if ended {
            (1.0 - (t - start) / 0.15).max(0.0)
        } else {
            // なめらかな抑揚では、次の音節が母音・有声の子音で始まるなら区切りで音量を落とさない（レガート）
            let legato = syllables.get(idx + 1).is_some_and(|n| {
                matches!(
                    n.consonant,
                    Consonant::None
                        | Consonant::N
                        | Consonant::M
                        | Consonant::R
                        | Consonant::Y
                        | Consonant::W
                        | Consonant::G
                )
            });
            let floor = if legato { 0.6 + 0.4 * s.smooth } else { 0.6 };
            ((syl.seconds - tin) / 0.04).clamp(floor, 1.0)
        };
        // 音節の中の音量の山（`swell`）：入りを柔らかく膨らませ、後半で少し落とし、高い音ほど少し強く
        let shape_amt = if s.swell > 0.0 {
            // なめらかにつながって入る音節では入り直さない
            let from_legato = s.smooth > 0.0 && idx > 0 && !ended && voiced_start(syl.consonant);
            let rise = if from_legato {
                1.0
            } else {
                1.0 - (-tin / 0.03).exp()
            };
            let u = (tin / syl.seconds).clamp(0.0, 1.0);
            let fall = 1.0 - 0.25 * ((u - 0.5) / 0.5).clamp(0.0, 1.0);
            let lift = 10f32.powf(0.04 * (target - mean_note)).clamp(0.6, 1.6);
            1.0 - s.swell + s.swell * rise * fall * lift
        } else {
            1.0
        };
        amp += (c.voice * rel * shape_amt - amp) * amp_glide;
        let mut y = (glottal + breath) * amp;
        for (r, j) in tract.iter_mut().zip(0..5) {
            y = r.low_pass(y, cur_f[j].min(sr * 0.45), cur_b[j], sr);
        }
        // 第 6・第 7 フォルマント（`air`）：縦につなぐ声道は第 5 より上が急に落ちるので、その上の山を足して
        // 高域の空気感を戻す（Klatt 型の合成器の高い次の補正と同じ考え）。`air` の量だけ混ぜる
        if s.air > 0.0 {
            let mut h = y;
            for (r, (hz, bw)) in upper
                .iter_mut()
                .zip([(4950.0 * s.tract, 450.0), (5900.0 * s.tract, 600.0)])
            {
                h = r.low_pass(h, hz.min(sr * 0.45), bw, sr);
            }
            y += (h - y) * (s.air / 10.0);
        }
        // 高域の持ち上げ（1kHz で 1 倍。低域は下がり、高域は上がる）
        let bright = (y - s.bright * prev_y) / bright_norm;
        prev_y = y;
        let noise_hz = (c.noise_hz * s.tract).min(sr * 0.45);
        let noise = fric.band_pass(rng.next(), noise_hz, c.noise_bw, sr) * c.noise * 0.6 * s.cons;
        let mut v = (bright + noise) * OUTPUT_GAIN;
        if let Some(p) = presence.as_mut() {
            v = p.run(v);
        }
        if let Some(p) = ring.as_mut() {
            v = p.run(v);
        }
        if let Some(p) = air.as_mut() {
            v = p.run(v);
        }
        *o = if v.is_finite() { v } else { 0.0 };
    }
    Ok(out)
}
