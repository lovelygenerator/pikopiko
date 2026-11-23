//! 和音：パラフォニック（2 音目から先の発振器だけを `ChordSlot` に持ち、エンベロープとフィルターは
//! トラックで共有する）と、ポリフォニック（`%poly=1`。音ごとに `PolyVoice` がエンベロープとフィルターを
//! 持つ）。音量のエンベロープの 1 段（`amp_step`）と、人の弾き方のばらつき（`%humanize`）もここに置く。
//!
//! `VaSynth` のうち、ポリフォニックの音を作る・始める・並べるメソッド（`poly_raw`・`poly_start`・
//! `poly_notes`）もこのファイルの `impl` に置く。

use super::*;

/// 1 トラックで同時に鳴らせる音の数（和音 `'c e g'4`）。
/// 和音の 2 音目からは [`ChordSlot`] の発振器で鳴らし、エンベロープ・フィルター・LFO は
/// トラックで 1 つを共有する（パラフォニック）。
pub(super) const POLYPHONY: usize = 8;

/// ポリフォニック（`%poly=1`）で 1 トラックが同時に持てる音の数。和音 1 回の音数
/// （[`POLYPHONY`]）より多いのは、ダンパーペダル（`%pedal`）で離した音が鳴り続けるため。
/// 1 音ごとに発振器・フィルター・エンベロープを持つので、増やした分だけ計算とメモリが線形に増える。
pub(super) const POLY_VOICES: usize = 16;

/// 和音で足した音・外した音の音量を動かす時間（秒）。つなぎ目でプチノイズを出さない。
pub(super) const CHORD_FADE_SECS: f32 = 0.002;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Idle,
    Attack,
    Decay,
    Release,
}

/// 和音の 2 音目から先の 1 音。発振器（スーパーソウ・2 つ目の発振器）だけを持つ。
#[derive(Clone, Copy)]
pub(super) struct ChordSlot {
    pub(super) key: u8,
    pub(super) freq: f32,
    pub(super) osc: OscCore,
    /// 今の音量（0〜1）と、向かう先（1 = 鳴らす、0 = 外す）。
    pub(super) gain: f32,
    pub(super) target: f32,
}

impl ChordSlot {
    pub(super) const OFF: ChordSlot = ChordSlot {
        key: 60,
        freq: 0.0,
        osc: OscCore::NEW,
        gain: 0.0,
        target: 0.0,
    };

    pub(super) fn is_active(&self) -> bool {
        self.gain > 0.0 || self.target > 0.0
    }
}

/// ポリフォニック（`poly` 1）の 1 音。
///
/// パラフォニック（[`ChordSlot`]）が発振器だけを持つのに対し、音ごとに音量のエンベロープ・
/// フィルターとそのエンベロープ・音程と FM のエンベロープ・弓のノイズを持つ。
/// ヴァイオリンの重音やオーケストラのディヴィジ（同じパートを音ごとに別の奏者が弾く）のように、
/// 和音の音が別々に始まり・膨らみ・消える音のための形。和音の一部を変えたとき、
/// 残る音は鳴り続け、外した音は `release` で消え、足した音だけが出だしから鳴る。
/// LFO・フォルマント・胴の共鳴・歪み・トラックのエフェクトはトラックで 1 つを共有する。
#[derive(Clone, Copy)]
pub(super) struct PolyVoice {
    pub(super) key: u8,
    /// 基本の周波数（トラックの音程のずれを含む。`humanize` のずれは含まない）。
    pub(super) freq: f32,
    /// 鍵を押している（`note_off`・次の音で離す）。
    pub(super) gate: bool,
    /// 鍵は離したが、ペダルが踏まれているので消えずに鳴らしている（ペダルを上げると離す）。
    pub(super) damped: bool,
    pub(super) stage: Stage,
    pub(super) level: f32,
    /// 鳴り始めてからの秒数（弓のざらつきに使う）と、フィルター・音程・FM のエンベロープ（音ごと）。
    pub(super) env: NoteEnv,
    pub(super) osc: OscCore,
    /// サブ発振器の位相と、ノイズの層（`noise`）の明るさのローパスの状態（音ごと）。
    pub(super) layer: LayerState,
    pub(super) filter: VoiceFilter,
    /// 次のサンプルでフィルターの係数をすぐ決める（鳴り始め）。
    pub(super) fresh: bool,
    pub(super) bow: BowNoise,
    /// 鳴り始めるまでの残りのサンプル数（`humanize` の遅れ）。
    pub(super) delay: u32,
    /// 音程のばらつき（セント、`humanize`）。
    pub(super) cents: f32,
    /// 鳴らし始めた順番（空きがないとき、古い音から使い回す）。
    pub(super) age: u32,
    /// 直前に出した音（音量を掛けた後、左右）。使い回すときのつなぎ目に使う。
    pub(super) last: [f32; 2],
    /// 多段エンベロープ（`mseg_*`）の状態（音ごと。ソースに選ばれているときだけ進める）。
    pub(super) mseg: Mseg,
}

impl PolyVoice {
    pub(super) fn new(seed: u32) -> Self {
        PolyVoice {
            key: 60,
            freq: 0.0,
            gate: false,
            damped: false,
            stage: Stage::Idle,
            level: 0.0,
            env: NoteEnv::NEW,
            osc: OscCore::NEW,
            layer: LayerState::NEW,
            filter: VoiceFilter::default(),
            fresh: true,
            bow: BowNoise::new(seed),
            delay: 0,
            cents: 0.0,
            age: 0,
            last: [0.0; 2],
            mseg: Mseg::NEW,
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.stage != Stage::Idle
    }

    /// 鍵を離す。`pedal`（ダンパーペダルを踏んでいる）なら消さずに保ち、ペダルを上げたとき
    /// [`PolyVoice::undamp`] で `release` に入る。踏んでいなければすぐ `release` で消えていく。
    pub(super) fn release(&mut self, pedal: bool) {
        self.gate = false;
        if self.stage == Stage::Idle {
            return;
        }
        if pedal {
            self.damped = true;
        } else {
            self.stage = Stage::Release;
        }
    }

    /// ペダルを上げる：ペダルで保っていた音を離す。
    pub(super) fn undamp(&mut self) {
        if self.damped {
            self.damped = false;
            if self.stage != Stage::Idle {
                self.stage = Stage::Release;
            }
        }
    }
}

/// 音量のエンベロープ（ドラム・録音以外）を 1 サンプル進める共通の計算。単音・パラフォニックの
/// トラック（`mono.rs` の `step_amp`）とポリフォニックの音（[`amp_step`]）が同じ式を使う。
///
/// `min_attack` はアタックの最短の時間（秒）。ほかの音が鳴っている所へ足す音がいきなり最大の
/// 大きさで始まるとプチノイズになるので、ポリフォニックは [`CHORD_FADE_SECS`]（パラフォニックの
/// 和音で音を足す時間と同じ）を渡す。単音は 0 で、`attack` 0 ならすぐ最大になる。
/// リリースが終わって `Idle` にしたときだけ `true` を返す（呼び出し側が和音の状態などを消す）。
#[inline(always)]
pub(super) fn amp_advance(
    stage: &mut Stage,
    level: &mut f32,
    params: &[u32; param::COUNT],
    vel: u8,
    sr: f32,
    min_attack: f32,
) -> bool {
    let dt_s = 1.0 / sr;
    match *stage {
        Stage::Attack => {
            let a = (params[param::ATTACK as usize] as f32 * 0.01).max(min_attack);
            if a <= 0.0 {
                *level = 1.0;
            } else {
                *level += dt_s / a;
            }
            if *level >= 1.0 {
                *level = 1.0;
                *stage = Stage::Decay;
            }
        }
        Stage::Decay => {
            let target = sustain_target(params, vel);
            let k = env_coef(params, param::DECAY, vel, sr);
            *level += (target - *level) * k;
        }
        Stage::Release => {
            let k = env_coef(params, param::RELEASE, vel, sr);
            *level -= *level * k;
            if *level < 1e-4 {
                *stage = Stage::Idle;
                *level = 0.0;
                return true;
            }
        }
        Stage::Idle => {}
    }
    false
}

/// ポリフォニックの音の音量のエンベロープを 1 サンプル進める（[`amp_advance`]。アタックは
/// `attack` 0 でも [`CHORD_FADE_SECS`] だけかける）。
pub(super) fn amp_step(
    stage: &mut Stage,
    level: &mut f32,
    params: &[u32; param::COUNT],
    vel: u8,
    sr: f32,
) {
    amp_advance(stage, level, params, vel, sr, CHORD_FADE_SECS);
}

/// `humanize` 100 のときの、和音の音ごとの鳴り始めの遅れの最大（秒）と、音程のばらつきの最大（セント）。
pub(super) const HUMANIZE_DELAY_SECS: f32 = 0.025;

pub(super) const HUMANIZE_CENTS: f32 = 8.0;

/// ポリフォニックで音を重ねたときに大きさをそろえる係数を、なめらかに動かす時定数（秒）。
pub(super) const POLY_NORM_SECS: f32 = 0.005;

impl VaSynth {
    /// ポリフォニック（`poly` 1）のトラックの 1 サンプル。音ごとに発振器 → 弓のノイズ →
    /// フィルター → 音量のエンベロープを通して足し、重ねた数で大きさをそろえてから、
    /// 共有の音作り（[`VaSynth::shape`]）・サブオシレーター・音量を掛ける。
    pub(super) fn poly_raw(c: &mut Channel, md: Mods, sr: f32, k: &Smoothing) -> [f32; 2] {
        let dt_s = 1.0 / sr;
        c.env.t += dt_s;
        let lfo_k = lfo_pitch_k(&md);
        let penv_amt = c.param(param::PENV) - 48.0;
        let penv_k = dsp::coef(c.param(param::PDECAY) * 0.01 / 4.0, sr);
        let fenv_rates = EnvRates::filter(&c.params, sr);
        let fm_amount = c.param(param::FM_ENV);
        let fm_k = dsp::coef(c.param(param::FM_DECAY) * 0.01 / 4.0, sr);
        let (bow, scratch) = bow_amounts(c);
        let osc2 = c.params[param::OSC2 as usize];
        let noise_on = c.params[usize::from(param::NOISE_AMT)] > 0 || md.has(LFO_NOISE);
        let sub = c.param(param::SUB) / 100.0;
        let has_sub = sub > 0.0 && has_sub_tone(c.tone);
        let update = c.counter % FILTER_UPDATE == 0;
        c.counter = c.counter.wrapping_add(1);
        // 多段エンベロープがスロットのソースに選ばれているときだけ、音ごとに進めて足す
        let mseg_on = Mods::slots_used(&c.params) && Mods::source_used(&c.params, src::MSEG);

        let (mut l, mut r, mut sub_sum) = (0.0f32, 0.0f32, 0.0f32);
        let (mut total, mut loudest) = (0.0f32, 0.0f32);
        let mut active = false;
        for v in &mut c.poly {
            if !v.is_active() {
                continue;
            }
            active = true;
            if v.delay > 0 {
                // humanize の遅れの間は、まだ鳴らさない
                v.delay -= 1;
                continue;
            }
            v.env.t += dt_s;
            amp_step(&mut v.stage, &mut v.level, &c.params, c.vel, sr);
            // 鍵を離す（ペダルで保っている間は押している扱い。音量のエンベロープと同じ）と余韻へ
            v.env.fenv.step(&fenv_rates, v.stage != Stage::Release);
            let mut vmd = md;
            let mut mseg_vol = 1.0;
            let mut pitch_k = lfo_k;
            if mseg_on {
                v.mseg.step(&c.params, sr);
                mseg_vol = vmd.apply_source(&c.params, src::MSEG, v.mseg.value);
                pitch_k = lfo_pitch_k(&vmd);
            }
            if v.cents != 0.0 {
                pitch_k *= m::exp2(v.cents / 1200.0);
            }
            if penv_amt != 0.0 {
                pitch_k *= m::exp2(penv_amt * v.env.penv / 12.0);
                v.env.penv -= v.env.penv * penv_k;
            }
            let dt = (v.freq * pitch_k / sr).min(0.49);
            if matches!(c.tone, tone::FMX | tone::ADD) {
                // 声ごとの減衰（出だしで足す量）は、その声の鳴らしてからの秒数で決める
                vmd.t = v.env.t;
            }
            if c.tone == tone::FM && fm_amount > 0.0 {
                vmd.fm_env = fm_amount / 10.0 * v.env.fm_env;
                v.env.fm_env -= v.env.fm_env * fm_k;
            }
            let base = if c.tone == tone::NOISE {
                let n = c.noise.next() * 0.6;
                (n, n)
            } else {
                melodic(
                    c.tone,
                    &c.params,
                    &mut v.osc.phases,
                    &mut v.osc.fmx,
                    dt,
                    &vmd,
                    &c.wave,
                )
            };
            let (mut vl, mut vr) =
                add_osc2(c.tone, &c.params, &mut v.osc.osc2, dt, &vmd, osc2, base);
            if noise_on {
                let n = layer_noise(&c.params, &mut c.layer_noise, &mut v.layer.noise_lp, &vmd);
                vl += n;
                vr += n;
            }
            if bow > 0.0 || scratch > 0.0 {
                let n = v.bow.next(bow, scratch, v.env.t, sr);
                vl += n;
                vr += n;
            }
            // フィルターには、多段エンベロープを足したこの音のコピーを渡す（使わなければ全体の `md`）
            let fmd = if mseg_on { &vmd } else { &md };
            if update || v.fresh {
                let note = NoteClock {
                    freq: v.freq,
                    age: v.env.t,
                };
                v.filter
                    .update(&c.params, v.env.fenv.value, c.vel, note, fmd, sr);
                v.fresh = false;
            }
            (vl, vr) = v.filter.process(&c.params, fmd, vl, vr);
            let vk = v.level * mseg_vol;
            v.last = [vl * vk, vr * vk];
            l += v.last[0];
            r += v.last[1];
            if has_sub {
                sub_sum += m::sin(v.layer.sub_phase * core::f32::consts::TAU) * v.level;
                dsp::advance(&mut v.layer.sub_phase, (dt * 0.5).min(0.49));
            }
            total += v.level;
            loudest = loudest.max(v.level);
        }
        c.poly_active = active;

        // 重ねた音の数（いちばん大きい音を 1 とした音量の和）の平方根で割る。単音では割らない。
        // 和音の全部の音が一緒に消えていく間は数が変わらないので、余韻で大きくならない
        let n = if loudest > 0.0 { total / loudest } else { 1.0 };
        // `poly_norm` 100 で √n 分の 1（和音は 3dB ずつ大きくなる）、0 で割らない（音が足し算になる）
        let target = 1.0 / m::powf(n.max(1.0), 0.5 * c.param_hi(param::POLY_NORM) / 100.0);
        c.poly_norm += (target - c.poly_norm) * dsp::coef(POLY_NORM_SECS, sr);
        l *= c.poly_norm;
        r *= c.poly_norm;
        sub_sum *= c.poly_norm;
        if c.poly_declick != [0.0, 0.0] {
            for (o, d) in [&mut l, &mut r].into_iter().zip(c.poly_declick.iter_mut()) {
                *o += *d;
                *d -= *d * k.declick;
                if d.abs() < 1e-6 {
                    *d = 0.0;
                }
            }
        }

        (l, r) = Self::shape(c, &md, l, r, sr);
        if has_sub {
            l += sub_sum * sub;
            r += sub_sum * sub;
        }
        let g = final_gain(vel_gain(c.vel), c, &md);
        [l * g, r * g]
    }

    /// ポリフォニックで、`key` の音を鳴らし始める。空いている音を使い、なければ離した音のうち
    /// いちばん小さいもの、それもなければいちばん古い音を使い回す（途切れる分はなめらかにつなぐ）。
    /// `delay` は鳴り始めるまでのサンプル数、`cents` は音程のばらつき（どちらも `humanize`）。
    pub(super) fn poly_start(c: &mut Channel, key: u8, delay: u32, cents: f32) {
        let i = c
            .poly
            .iter()
            .position(|v| !v.is_active())
            .or_else(|| {
                c.poly
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !v.gate)
                    .min_by(|a, b| a.1.level.total_cmp(&b.1.level))
                    .map(|(i, _)| i)
            })
            .or_else(|| {
                c.poly
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.age)
                    .map(|(i, _)| i)
            })
            .unwrap_or(0);
        let tone = c.tone;
        let cents_q8 = c.cents_q8;
        c.poly_age = c.poly_age.wrapping_add(1);
        let age = c.poly_age;
        let c_fattack = c.param_hi(param::FATTACK);
        let v = &mut c.poly[i];
        if v.is_active() {
            c.poly_declick[0] += v.last[0];
            c.poly_declick[1] += v.last[1];
        }
        v.key = key;
        v.freq = key_freq(key, cents_q8);
        v.gate = true;
        v.damped = false;
        v.stage = Stage::Attack;
        v.level = 0.0;
        v.env.start(c_fattack);
        v.osc.start(tone);
        // 音ごとに底打ち音のばらつきと打鍵のノイズの目を変える（同じ音を続けても毎回同じ波形にならない）
        v.osc.fmx.add.seed(age);
        v.layer.start();
        v.filter.clear();
        v.fresh = true;
        v.delay = delay;
        v.cents = cents;
        v.age = age;
        v.last = [0.0; 2];
        v.mseg.start();
        c.poly_active = true;
    }

    /// `humanize` の音程のばらつき（セント）を 1 つ引く。
    pub(super) fn humanize_cents(c: &mut Channel) -> f32 {
        let h = c.param(param::HUMANIZE) / 100.0;
        if h > 0.0 {
            c.humanize.next() * h * HUMANIZE_CENTS
        } else {
            0.0
        }
    }

    /// ポリフォニックで和音（単音は 1 音の和音）を鳴らす。`legato` なら、もう鳴っている音は
    /// そのまま鳴らし続け（エンベロープを始め直さない）、外した音は離し、足した音だけを鳴らし始める。
    /// そうでなければ、鳴っている音を全部離してから全部の音を鳴らし始める。和音の 2 音目から先は
    /// `humanize` に応じて少し遅れて鳴る（1 音目は遅らせないので、拍の頭はそろう）。
    pub(super) fn poly_notes(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        let sr = self.sample_rate;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        if !legato {
            c.rrev_onset = true;
            c.mod_rand = c.mod_noise.next();
            if c.params[usize::from(param::STEP_KEY)] > 0 {
                c.step_mod.restart();
            }
        }
        if c.stage != Stage::Idle {
            // 単音の形で鳴っていた音からの切り替え：途切れるところをなめらかにする
            c.declick_pending = true;
            c.stage = Stage::Idle;
            c.level = 0.0;
            c.gate = false;
            c.clear_chord();
        }
        let keys = &keys[..keys.len().min(POLYPHONY)];
        let pedal = c.pedal;
        c.key = keys[0];
        c.vel = vel;
        if legato && c.gate {
            for v in &mut c.poly {
                if v.gate && !keys.contains(&v.key) {
                    v.release(pedal);
                }
            }
            for &key in keys {
                if !c.poly.iter().any(|v| v.gate && v.key == key) {
                    let cents = Self::humanize_cents(c);
                    Self::poly_start(c, key, 0, cents);
                }
            }
            return;
        }
        for v in &mut c.poly {
            v.release(pedal);
        }
        c.gate = true;
        for (lp, lfo) in LFOS.iter().zip([&mut c.lfo, &mut c.lfo2]) {
            if c.params[lp.key as usize] > 0 {
                lfo.restart(c.params[lp.wave as usize]);
            }
        }
        let h = c.param(param::HUMANIZE) / 100.0;
        for (i, &key) in keys.iter().enumerate() {
            let delay = if i > 0 && h > 0.0 {
                let x = c.humanize.next() * 0.5 + 0.5;
                (x * h * HUMANIZE_DELAY_SECS * sr) as u32
            } else {
                0
            };
            let cents = Self::humanize_cents(c);
            Self::poly_start(c, key, delay, cents);
        }
        c.env.t = 0.0;
    }
}
