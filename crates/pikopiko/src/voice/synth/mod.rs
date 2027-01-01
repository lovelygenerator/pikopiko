//! 歌わせる本体（[`render`]）。方式はモジュールの説明（`voice/mod.rs`）を参照。

use super::{Consonant, Nasal, Syllable, VoiceError, VoiceParams};
use pikopiko_runtime::kit::m;
use std::f32::consts::PI;

mod consonant;
mod filters;
mod glottal;

use consonant::*;
use filters::*;
use glottal::*;

pub(crate) use consonant::{closure_secs, sokuon_closure_at};
pub(crate) use glottal::harmonics;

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
/// 倍音の上限（Hz）。声の明るさに要る高さまで。ナイキストの手前でも切る。
const HARMONIC_TOP: f32 = 10_000.0;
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

/// 1 サンプルを歌うときの、今の音節とその中の位置。[`Singer::sample`] に渡す。
///
/// 何のためにあるか：音節の列を前もって全部知っている [`render`] と、音符が来るたびに 1 音ずつ歌う音源
/// （`#synth voice`）が、同じ歌い方の計算（[`Singer`]）を共有するため。どちらも「今どの音節のどこにいるか」と
/// 「次の音節がつながるか」だけを渡す。
#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    pub consonant: Consonant,
    pub vowel: super::Vowel,
    /// 今の目標の高さ（ノート番号、小数も可）。
    pub target: f32,
    /// 音節の頭からの秒（音節が終わった後も数え続ける）。
    pub tin: f32,
    /// 音節の長さ（秒）。
    pub seconds: f32,
    /// 音節が終わり、声を消している途中か。
    pub ended: bool,
    /// 音節が終わってからの秒（`ended` のときだけ使う）。
    pub since_end: f32,
    /// 歌い出し（前に声がない）の音節か。しゃくりを必ず入れ、音量の山を入り直す。
    pub first: bool,
    /// 次の音節が隙間なく続き、有声で始まるか（区切りで音量を落とさない。`smooth` のとき）。
    pub legato_next: bool,
    /// 拗音か（子音の後に「い」の口の形を通る）。
    pub palatal: bool,
    /// 促音の閉鎖が始まる時刻（音節の頭からの秒。ここから声を止める）。促音でなければ無限。
    /// 音節が終わった後も閉じたまま（最後の音節なら声門で急に止めた形になる）。
    pub closure_at: f32,
    /// 子音の頭から飛ばす秒（前の音節が促音で閉じているとき、子音の閉鎖の分。[`closure_secs`]）。
    pub skip: f32,
}

/// 歌う状態（声帯の位相・声道のフィルター・揺れの乱数など）。1 サンプルずつ進める。
///
/// 前もって確保するのは倍音の表だけ（作るときに 1 回）。[`Singer::sample`]・[`Singer::set_params`]・
/// [`Singer::set_harmonics`]・[`Singer::restart`] は確保しないので、音声スレッドから呼べる。
pub(crate) struct Singer {
    s: VoiceParams,
    sr: f32,
    harm: Box<[(f32, f32)]>,
    top: f32,
    vowel_glide: f32,
    cons_glide: f32,
    pitch_glide: f32,
    amp_glide: f32,
    bright_norm: f32,
    w0: f32,
    dt: f32,
    mean_note: f32,
    ring: Option<Peak>,
    air: Option<Peak>,
    presence: Option<Peak>,
    cur_f: [f32; 5],
    cur_b: [f32; 5],
    cur_f0: f32,
    semi: f32,
    semi_v: f32,
    motion: Motion,
}

/// 歌い始めに戻す状態：揺れの乱数・声道のフィルターの中身・揺らぎ・声帯の位相と揺れ・音量。
///
/// 何のためにあるか：作るとき（[`Singer::with_harmonics`]）と種を変えるとき（[`Singer::reseed`]）で同じ値に
/// 戻すため。戻す値は [`Motion::new`] の 1 か所に書く（`salt` 0 が作ったときの値）。
struct Motion {
    rng: Rng,
    tract: [Res2; 5],
    upper: [Res2; 2],
    fric: Res2,
    phase: f32,
    jit: f32,
    shim: f32,
    vib_ph: f32,
    prev_nz: f32,
    prev_y: f32,
    amp: f32,
    drift_rng: Rng,
    wander_slow: Wander,
    wander_fast: Wander,
    wander_vib: Wander,
}

impl Motion {
    /// 歌い始めの状態。乱数の種は `salt` でずらす（0 なら決まった種。確保しない）。
    fn new(salt: u32, sr: f32) -> Self {
        Motion {
            rng: Rng(777u32.wrapping_add(salt.wrapping_mul(7919)).max(1)),
            tract: Default::default(),
            upper: Default::default(),
            fric: Res2::default(),
            phase: 0.0,
            jit: 0.0,
            shim: 1.0,
            vib_ph: 0.0,
            prev_nz: 0.0,
            prev_y: 0.0,
            amp: 0.0,
            // 揺らぎは別の乱数で作る（`drift` 0 のとき、ほかの揺れの乱数の並びを変えない）
            drift_rng: Rng(4242u32.wrapping_add(salt.wrapping_mul(104_729)).max(1)),
            wander_slow: Wander::new(DRIFT_SLOW_HZ, sr),
            wander_fast: Wander::new(DRIFT_FAST_HZ, sr),
            wander_vib: Wander::new(DRIFT_SLOW_HZ, sr),
        }
    }
}

impl Singer {
    /// 歌い手 `params` で、母音 `vowel`・高さ `note` から歌い始める状態を作る。`mean_note` は音量の山（`swell`）で
    /// 高い音ほど強くする基準。倍音の表を作るので時間がかかり、確保する。
    pub(crate) fn new(
        params: &VoiceParams,
        sample_rate: u32,
        vowel: super::Vowel,
        note: f32,
        mean_note: f32,
    ) -> Self {
        let harm = glottal_harmonics(params.open_q);
        Self::with_harmonics(params, sample_rate, harm, vowel, note, mean_note)
    }

    /// [`Singer::new`] の、倍音の表（[`harmonics`]）を渡す形（同じ表を何人分も作らないため）。確保する。
    pub(crate) fn with_harmonics(
        params: &VoiceParams,
        sample_rate: u32,
        harm: Vec<(f32, f32)>,
        vowel: super::Vowel,
        note: f32,
        mean_note: f32,
    ) -> Self {
        let sr = sample_rate as f32;
        let k_of = |ms: f32| 1.0 - m::exp(-1.0 / (ms * 0.001 * sr));
        let mut me = Singer {
            s: *params,
            sr,
            harm: harm.into_boxed_slice(),
            top: HARMONIC_TOP.min(sr * 0.45),
            vowel_glide: k_of(25.0),
            cons_glide: k_of(8.0),
            pitch_glide: k_of(15.0),
            amp_glide: k_of(4.0),
            bright_norm: 1.0,
            w0: 2.0 * PI * PITCH_NATURAL_HZ,
            dt: 1.0 / sr,
            mean_note,
            ring: None,
            air: None,
            presence: None,
            cur_f: [0.0; 5],
            cur_b: [0.0; 5],
            cur_f0: 0.0,
            semi: 0.0,
            semi_v: 0.0,
            motion: Motion::new(0, sr),
        };
        me.set_params(params);
        me.restart(vowel, note);
        me
    }

    /// 揺れの乱数の種を変える（`salt` 0 で [`Singer::new`] と同じ）。同じ旋律を 2 人で歌うとき、揺れまでそろって
    /// 1 人の声に聞こえないようにする。フィルターなどの状態も初めに戻す。確保しない。
    pub(crate) fn reseed(&mut self, salt: u32) {
        self.motion = Motion::new(salt, self.sr);
        for p in [&mut self.ring, &mut self.air, &mut self.presence]
            .into_iter()
            .flatten()
        {
            p.z = [0.0; 2];
        }
    }

    /// 歌い手の値を変える（声帯の倍音の表は変えない。`oq` を変えたら [`Singer::set_harmonics`] も呼ぶ）。
    /// フィルターの状態は保つ。確保しない。
    pub(crate) fn set_params(&mut self, params: &VoiceParams) {
        let (s, sr) = (*params, self.sr);
        self.s = s;
        // 高域の持ち上げの、1kHz での大きさ（ここで 1 倍になるように割る。明るさを変えても声の芯の大きさが変わらない）
        let w1k = 2.0 * PI * 1000.0 / sr;
        let (re, im) = (1.0 - s.bright * m::cos(w1k), s.bright * m::sin(w1k));
        self.bright_norm = (re * re + im * im).sqrt().max(1e-3);
        self.ring =
            (s.ring > 0.0).then(|| Peak::new((3000.0 * s.tract).min(sr * 0.4), s.ring, 4.0, sr));
        self.air = (s.air > 10.0).then(|| Shelf::new(5000.0_f32.min(sr * 0.4), s.air - 10.0, sr));
        self.presence = (s.presence > 0.0)
            .then(|| Peak::new((2500.0 * s.tract.sqrt()).min(sr * 0.4), s.presence, 0.8, sr));
    }

    /// 声帯の倍音の表を差し替える（[`harmonics`] で作った表。長さが違えば何もしない）。確保しない。
    pub(crate) fn set_harmonics(&mut self, harm: &[(f32, f32)]) {
        if harm.len() == self.harm.len() {
            self.harm.copy_from_slice(harm);
        }
    }

    /// 声のないところから歌い始める：声道の形を母音 `vowel` に、高さを `note` に置く（前の音から滑らせない）。
    /// フィルターと乱数の状態は保つ。確保しない。
    pub(crate) fn restart(&mut self, vowel: super::Vowel, note: f32) {
        let (f, b) = VOWELS[vowel.index()];
        self.cur_f = f.map(|x| x * self.s.tract);
        self.cur_b = b;
        self.cur_f0 = self.note_hz(note);
        self.semi = note;
        self.semi_v = 0.0;
    }

    /// 音量の山（`swell`）の基準の高さを変える。
    pub(crate) fn set_mean_note(&mut self, note: f32) {
        self.mean_note = note;
    }

    /// ノート番号 60 を `pitch` Hz で歌う。
    fn note_hz(&self, note: f32) -> f32 {
        self.s.pitch * m::powf(2.0, (note - 60.0) / 12.0)
    }

    /// 1 サンプル歌う。
    pub(crate) fn sample(&mut self, fr: &Frame) -> f32 {
        let s = self.s;
        let sr = self.sr;
        let tin = fr.tin;
        let c = syllable_state(fr, tin + fr.skip);
        let (tf, tb) = match c.shape {
            Some((f, b)) => (f.map(|x| x * s.tract), b),
            None => {
                let (f, b) = VOWELS[fr.vowel.index()];
                let b = if c.nasalized { NASALIZED_BW } else { b };
                (f.map(|x| x * s.tract), b)
            }
        };
        let g = if c.shape.is_some() {
            self.cons_glide
        } else {
            self.vowel_glide
        };
        for j in 0..5 {
            self.cur_f[j] += (tf[j] - self.cur_f[j]) * g;
            self.cur_b[j] += (tb[j] - self.cur_b[j]) * g;
        }
        // 音の高さ：音の間は滑らせ、音の頭は少ししゃくり、伸ばすとビブラートがかかる
        let target = fr.target;
        self.cur_f0 += (self.note_hz(target) - self.cur_f0) * self.pitch_glide;
        // しゃくり：なめらかな抑揚では、歌い出しと無声の子音の後だけに残す（つながる音は追従が作る）
        let onset = fr.first
            || matches!(
                fr.consonant,
                Consonant::K
                    | Consonant::T
                    | Consonant::S
                    | Consonant::H
                    | Consonant::P
                    | Consonant::Sh
                    | Consonant::Ch
                    | Consonant::Ts
                    | Consonant::F
            );
        let scoop_amt = 1.0 - s.smooth + if onset { s.smooth } else { 0.0 };
        let scoop = -50.0 * scoop_amt * m::exp(-tin / 0.06);
        let (drift, vib_wob, rate_wob) = if s.drift > 0.0 {
            let slow = self.motion.wander_slow.next(&mut self.motion.drift_rng);
            let fast = self.motion.wander_fast.next(&mut self.motion.drift_rng);
            let vw = self.motion.wander_vib.next(&mut self.motion.drift_rng);
            (
                s.drift * (0.75 * slow + 0.35 * fast),
                1.0 + 0.25 * vw,
                1.0 + 0.08 * slow,
            )
        } else {
            (0.0, 1.0, 1.0)
        };
        self.motion.vib_ph = (self.motion.vib_ph + s.vib_rate * rate_wob / sr).fract();
        let vib_amt = ((tin - s.vib_delay) / 0.2).clamp(0.0, 1.0);
        let vib = s.vib_cents * vib_wob * vib_amt * m::sin(2.0 * PI * self.motion.vib_ph);
        let base = if s.smooth > 0.0 {
            // 2 次の追従（ばねと減衰）。半音の単位で動かし、1 次の滑らせとは `smooth` で混ぜる
            let w0 = self.w0;
            let acc = w0 * w0 * (target - self.semi) - 2.0 * PITCH_DAMPING * w0 * self.semi_v;
            self.semi_v += acc * self.dt;
            self.semi += self.semi_v * self.dt;
            let spring = self.note_hz(self.semi);
            self.cur_f0 * (1.0 - s.smooth) + spring * s.smooth
        } else {
            self.cur_f0
        };
        let f0 = base * m::powf(2.0, (scoop + vib + drift) / 1200.0) * (1.0 + self.motion.jit);
        let prev_phase = self.motion.phase;
        self.motion.phase = (self.motion.phase + f0 / sr).fract();
        if self.motion.phase < prev_phase {
            // 周期の頭で揺れを引き直す（一様乱数の標準偏差は幅の 1/√3 なので 1.7 倍する）
            self.motion.jit = self.motion.rng.next() * s.jitter * 1.7;
            self.motion.shim = 1.0 + self.motion.rng.next() * s.shimmer * 1.7;
        }
        // 声帯の音：倍音を回転の掛け算で順に作って足す（倍音ごとの三角関数を呼ばない）
        let phase = self.motion.phase;
        let (w_re, w_im) = (m::cos(2.0 * PI * phase), m::sin(2.0 * PI * phase));
        let (mut z_re, mut z_im) = (w_re, w_im);
        let mut glottal = 0.0;
        for (h, &(a_re, a_im)) in self.harm.iter().enumerate() {
            if (h + 1) as f32 * f0 > self.top {
                break;
            }
            // Re((a_re + i a_im)(z_re + i z_im))
            glottal += a_re * z_re - a_im * z_im;
            let nr = z_re * w_re - z_im * w_im;
            z_im = z_re * w_im + z_im * w_re;
            z_re = nr;
        }
        glottal *= 0.25 * self.motion.shim;
        let nz = self.motion.rng.next();
        let open = if phase < s.open_q { 1.0 } else { 0.3 };
        let breath = (nz - self.motion.prev_nz * 0.5) * s.breath * open;
        self.motion.prev_nz = nz;
        // 音節の終わりで少し弱め（音節の区切り）、歌の終わりで消す
        let rel = if fr.ended {
            (1.0 - fr.since_end / 0.15).max(0.0)
        } else {
            // なめらかな抑揚では、次の音節が母音・有声の子音で始まるなら区切りで音量を落とさない（レガート）
            let floor = if fr.legato_next {
                0.6 + 0.4 * s.smooth
            } else {
                0.6
            };
            ((fr.seconds - tin) / 0.04).clamp(floor, 1.0)
        };
        // 音節の中の音量の山（`swell`）：入りを柔らかく膨らませ、後半で少し落とし、高い音ほど少し強く
        let shape_amt = if s.swell > 0.0 {
            // なめらかにつながって入る音節では入り直さない
            let from_legato =
                s.smooth > 0.0 && !fr.first && !fr.ended && voiced_start(fr.consonant);
            let rise = if from_legato {
                1.0
            } else {
                1.0 - m::exp(-tin / 0.03)
            };
            let u = (tin / fr.seconds).clamp(0.0, 1.0);
            let fall = 1.0 - 0.25 * ((u - 0.5) / 0.5).clamp(0.0, 1.0);
            let lift = m::powf(10.0, 0.04 * (target - self.mean_note)).clamp(0.6, 1.6);
            1.0 - s.swell + s.swell * rise * fall * lift
        } else {
            1.0
        };
        // 促音の閉鎖：声を止める（音量の追従は 4ms なので、止まり方は急）
        let gate = if tin >= fr.closure_at { 0.0 } else { 1.0 };
        self.motion.amp += (c.voice * rel * shape_amt * gate - self.motion.amp) * self.amp_glide;
        let mut y = (glottal + breath) * self.motion.amp;
        // 高い音域の補正（`high`）：共鳴の幅を声の高さに合わせて広げ、第 1 フォルマントを声の高さの少し上に保つ。
        // 0 なら声道の値をそのまま使う（前と同じ音）
        let (mut ff, mut fb) = (self.cur_f, self.cur_b);
        if s.high > 0.0 {
            let f1_floor = 1.15 * base;
            ff[0] += (ff[0].max(f1_floor) - ff[0]) * s.high;
            let bw_floor = 0.5 * base;
            for b in fb.iter_mut() {
                *b += (b.max(bw_floor) - *b) * s.high;
            }
        }
        for (r, j) in self.motion.tract.iter_mut().zip(0..5) {
            y = r.low_pass(y, ff[j].min(sr * 0.45), fb[j], sr);
        }
        // 第 6・第 7 フォルマント（`air`）：縦につなぐ声道は第 5 より上が急に落ちるので、その上の山を足して
        // 高域の空気感を戻す（Klatt 型の合成器の高い次の補正と同じ考え）。`air` の量だけ混ぜる
        if s.air > 0.0 {
            let mut h = y;
            for (r, (hz, bw)) in self
                .motion
                .upper
                .iter_mut()
                .zip([(4950.0 * s.tract, 450.0), (5900.0 * s.tract, 600.0)])
            {
                h = r.low_pass(h, hz.min(sr * 0.45), bw, sr);
            }
            y += (h - y) * (s.air / 10.0);
        }
        // 高域の持ち上げ（1kHz で 1 倍。低域は下がり、高域は上がる）
        let bright = (y - s.bright * self.motion.prev_y) / self.bright_norm;
        self.motion.prev_y = y;
        let noise_hz = (c.noise_hz * s.tract).min(sr * 0.45);
        let noise = self
            .motion
            .fric
            .band_pass(self.motion.rng.next(), noise_hz, c.noise_bw, sr)
            * c.noise
            * 0.6
            * s.cons;
        let mut v = (bright + noise) * OUTPUT_GAIN;
        if let Some(p) = self.presence.as_mut() {
            v = p.run(v);
        }
        if let Some(p) = self.ring.as_mut() {
            v = p.run(v);
        }
        if let Some(p) = self.air.as_mut() {
            v = p.run(v);
        }
        if v.is_finite() {
            v
        } else {
            0.0
        }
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
    let sr = sample_rate as f32;
    let total: f32 = syllables.iter().map(|x| x.seconds).sum::<f32>() + TAIL;
    let n = (total * sr) as usize;
    let first = syllables[0];
    // 音節の中の音量の山（`swell`）：高い音ほど少し強くする基準（音節の高さの平均）
    let mean_note = syllables.iter().map(|x| x.note).sum::<f32>() / syllables.len() as f32;
    let mut singer = Singer::new(params, sample_rate, first.vowel, first.note, mean_note);
    let (mut start, mut idx) = (0.0_f32, 0_usize);
    let mut out = vec![0.0_f32; n];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        while idx < syllables.len() && t >= start + syllables[idx].seconds {
            start += syllables[idx].seconds;
            idx += 1;
        }
        let ended = idx >= syllables.len();
        let cur = idx.min(syllables.len() - 1);
        let syl = syllables[cur];
        let tin = if ended {
            syl.seconds + t - start
        } else {
            t - start
        };
        // 音節の中の高さの線（`end_note`）：始めから終わりへ、なめらかに（smoothstep）
        let target = match syl.end_note {
            Some(e) if !ended => {
                let u = (tin / syl.seconds).clamp(0.0, 1.0);
                syl.note + (e - syl.note) * u * u * (3.0 - 2.0 * u)
            }
            Some(e) => e,
            None => syl.note,
        };
        *o = singer.sample(&Frame {
            consonant: syl.consonant,
            vowel: syl.vowel,
            target,
            tin,
            seconds: syl.seconds,
            ended,
            since_end: t - start,
            first: idx == 0,
            legato_next: !ended
                && !syl.sokuon
                && syllables
                    .get(idx + 1)
                    .is_some_and(|n| voiced_start(n.consonant)),
            palatal: syl.palatal,
            closure_at: if syl.sokuon {
                sokuon_closure_at(syl.seconds)
            } else {
                f32::INFINITY
            },
            skip: if cur > 0 && syllables[cur - 1].sokuon {
                closure_secs(syl.consonant)
            } else {
                0.0
            },
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
