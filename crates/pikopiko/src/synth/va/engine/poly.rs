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

/// ポリフォニック（`%poly=1`）で 1 トラックが持つ音の枠の数（`%poly_voices` の上限）。和音 1 回の音数
/// （[`POLYPHONY`]）より多いのは、ダンパーペダル（`%pedal`）で離した音や余韻の長い音が鳴り続けるためと、
/// アンサンブル（`ens`）が 1 つの鍵に奏者の人数分の音を使うため（5 人の 4 和音に、前の和音の余韻を重ねられる数）。
/// 枠はトラックを作るときに上限の数だけ確保し、使うのは `%poly_voices`（既定 16）個まで
/// （[`poly_voices`]）。鳴っていない枠は計算しない。
pub(super) const POLY_VOICES: usize = 32;

/// `%poly_voices` で選んだ、使い回しの対象にする音の枠の数（8〜[`POLY_VOICES`]）。
pub(super) fn poly_voices(c: &Channel) -> usize {
    (c.raw(param::POLY_VOICES) as usize).clamp(POLYPHONY, POLY_VOICES)
}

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
    /// 次の音を弾いた後も残っている音の、自分の強さ。`None` の間はトラックの今の音量（`v`・`@env`）に従う。
    /// 強く弾いた余韻（ペダルで保った音も）が、次の弱い音の音量と明るさに引きずられて急に切れないようにする。
    pub(super) own_vel: Option<u8>,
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
    /// 多段エンベロープ（`mseg_*`）の状態（音ごと。ソースに選ばれているときだけ進める）。
    pub(super) mseg: Mseg,
    /// 汎用のエンベロープ 1・2（`menv1_*`・`menv2_*`）の状態（音ごと。ソースに選ばれているときだけ進める）。
    pub(super) menv: [ModEnv; 2],
    /// 音ごとの LFO 1・2 と今の値（ポリフォニックで `lfo_key` が 1 の LFO だけ使う。音を鳴らすときに
    /// 頭から始め、ほかの音の揺れを跳ばさない）。
    pub(super) lfo: [Lfo; 2],
    pub(super) lfo_value: [f32; 2],
    /// 金管の奏法の、この音の吹く強さの追従と離してからの秒数（`brass.rs`）。
    pub(super) brass: BrassState,
    /// アンサンブルの奏者としての値（`ensemble.rs`。`ens` 1 なら主席の既定値）。
    pub(super) ens: Player,
}

impl PolyVoice {
    pub(super) fn new(seed: u32) -> Self {
        PolyVoice {
            key: 60,
            freq: 0.0,
            gate: false,
            damped: false,
            own_vel: None,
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
            mseg: Mseg::NEW,
            menv: [ModEnv::IDLE; 2],
            lfo: [Lfo::new(0x5EED_1F0A), Lfo::new(0x1F0A_2EED)],
            lfo_value: [0.0; 2],
            brass: BrassState::NEW,
            ens: Player::SOLO,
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
/// 和音で音を足す時間と同じ）を渡す。単音は、無音からなら 0（`attack` 0 ならすぐ最大になる）、
/// 鳴っている音に続けて弾いたときは同じ時間。
/// リリースが終わって `Idle` にしたときだけ `true` を返す（呼び出し側が和音の状態などを消す）。
/// `coefs` は減衰・余韻の係数の覚え書き（トラックで共有。値は毎回求めるのと同じ）。
///
/// 段の曲がり具合（`acurve`・`dcurve`・`rcurve`）が既定（50）なら今までの式（立ち上がりは直線、減衰と
/// 余韻は指数）をそのまま使い、それ以外のときだけ [`Curve`] で進める（既存の曲の音を変えないため）。
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(super) fn amp_advance(
    stage: &mut Stage,
    level: &mut f32,
    pv: ParamView<'_>,
    vel: u8,
    string: bool,
    sr: f32,
    min_attack: f32,
    coefs: &mut AmpCoefs,
) -> bool {
    let dt_s = 1.0 / sr;
    match *stage {
        Stage::Attack => {
            let a = (pv.raw(param::ATTACK) as f32 * 0.01).max(min_attack);
            let curve = pv.raw(param::ACURVE);
            if a <= 0.0 {
                *level = 1.0;
            } else if curve == CURVE_DEFAULT {
                *level += dt_s / a;
            } else {
                // 曲がり具合のある立ち上がり（`shape/curve.rs`）。1 に着いたら下の判定で減衰へ
                Curve::attack(curve, a, sr).rise(level);
            }
            if *level >= 1.0 {
                *level = 1.0;
                *stage = Stage::Decay;
            }
        }
        Stage::Decay => {
            let target = sustain_target(pv, vel, string);
            let curve = pv.raw(param::DCURVE);
            if curve == CURVE_DEFAULT {
                let k = env_coef(pv, param::DECAY, vel, string, sr, &mut coefs.decay);
                *level += (target - *level) * k;
            } else {
                let secs = env_secs(pv, param::DECAY, vel, string);
                Curve::fall(curve, secs, sr).descend(level, 1.0, target);
            }
        }
        Stage::Release => {
            let curve = pv.raw(param::RCURVE);
            if curve == CURVE_DEFAULT {
                let k = env_coef(pv, param::RELEASE, vel, string, sr, &mut coefs.release);
                *level -= *level * k;
            } else {
                let secs = env_secs(pv, param::RELEASE, vel, string);
                Curve::fall(curve, secs, sr).descend(level, 1.0, 0.0);
            }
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
/// `attack` 0 でも [`CHORD_FADE_SECS`] だけかける）。音ごと・毎サンプル呼ぶので、呼び出し元に
/// 展開させる（展開されないと関数呼び出しの分だけ重くなる）。
#[inline(always)]
pub(super) fn amp_step(
    stage: &mut Stage,
    level: &mut f32,
    pv: ParamView<'_>,
    vel: u8,
    string: bool,
    sr: f32,
    coefs: &mut AmpCoefs,
) {
    amp_advance(stage, level, pv, vel, string, sr, CHORD_FADE_SECS, coefs);
}

/// `humanize` 100 のときの、和音の音ごとの鳴り始めの遅れの最大（秒）と、音程のばらつきの最大（セント）。
pub(super) const HUMANIZE_DELAY_SECS: f32 = 0.025;

pub(super) const HUMANIZE_CENTS: f32 = 8.0;

/// `hum_time` 100 のときの、続けて打つ音の鳴り始めの遅れの最大（秒）。人がロールで叩くときの打つ時刻の
/// ばらつき（数 ms）に合わせた。基音の 1 周期（例えば G3 で約 5ms）より大きければ、続けて打った音どうしの
/// 重なり方が毎回変わり、決まった倍音だけが打ち消し合うことがなくなる。
pub(super) const HUM_TIME_SECS: f32 = 0.010;

/// ポリフォニックで音を重ねたときに大きさをそろえる係数を、なめらかに動かす時定数（秒）。
pub(super) const POLY_NORM_SECS: f32 = 0.005;

/// [`VaSynth::poly_raw`] の 1 サンプルで、トラックの全部の音が共有する値（パラメータ・係数・
/// どの変調を音ごとに進めるか）。[`VaSynth::poly_frame`] が音のループの前に 1 回作る。
struct PolyFrame {
    dt_s: f32,
    lfo_k: f32,
    penv_amt: f32,
    penv_k: f32,
    fenv_rates: EnvRates,
    fm_amount: f32,
    fm_k: f32,
    osc2: u32,
    noise_on: bool,
    sub: f32,
    has_sub: bool,
    update: bool,
    slots: bool,
    mseg_on: bool,
    amp_src: bool,
    fenv_src: bool,
    menv_rates: [Option<EnvRates>; 2],
    voice_lfos: u8,
    per_voice: bool,
    art_mods: bool,
    breath: f32,
    ens_on: bool,
    ens_vib: f32,
    glide_k: f32,
    class: ToneClass,
    is_string: bool,
    /// 弱い音の柔らかさを音の元で作るか（FM・加算合成）。
    soft_source: bool,
}

/// [`VaSynth::poly_raw`] の音のループで足した、鳴っている音の和。
struct PolySum {
    l: f32,
    r: f32,
    sub: f32,
    /// 押している音（ペダルで保っている音を含む）だけの音量の和と最大（余韻の音は数えない）
    total: f32,
    loudest: f32,
}

impl VaSynth {
    /// ポリフォニック（`poly` 1）のトラックの 1 サンプル。音ごとに発振器 → 弓のノイズ →
    /// フィルター → 音量のエンベロープを通して足し、重ねた数で大きさをそろえてから、
    /// 共有の音作り（[`VaSynth::shape`]）・サブオシレーター・音量を掛ける。
    ///
    /// 流れは 3 段：トラックで共有する値（[`VaSynth::poly_frame`]）→ 音ごとの音（このループ）→
    /// 重ねた数で大きさをそろえる（[`VaSynth::poly_normalize`]）。
    pub(super) fn poly_raw(
        c: &mut Channel,
        md: Mods,
        af: &ArtFrames,
        sr: f32,
        bpm: f32,
        k: &Smoothing,
    ) -> [f32; 2] {
        let PolyFrame {
            dt_s,
            lfo_k,
            penv_amt,
            penv_k,
            fenv_rates,
            fm_amount,
            fm_k,
            osc2,
            noise_on,
            sub,
            has_sub,
            update,
            slots,
            mseg_on,
            amp_src,
            fenv_src,
            menv_rates,
            voice_lfos,
            per_voice,
            art_mods,
            breath,
            ens_on,
            ens_vib,
            glide_k,
            class,
            is_string,
            soft_source,
        } = Self::poly_frame(c, &md, af, sr);
        // 音ごとの音量のエンベロープ・変調のスロットが読むパラメータ（トラックで共有）
        let amp_pv = ParamView::of::<AmpEnv>(&c.params);
        let mm = ParamView::of::<ModMatrix>(&c.params);

        let (mut l, mut r, mut sub_sum) = (0.0f32, 0.0f32, 0.0f32);
        // 押している音（ペダルで保っている音を含む）だけの音量の和と最大（余韻の音は数えない）
        let (mut total, mut loudest) = (0.0f32, 0.0f32);
        let mut active = false;
        let vel_amp = c.raw(param::VEL_AMP);
        for (i, v) in c.poly.voices.iter_mut().enumerate() {
            if !v.is_active() {
                continue;
            }
            active = true;
            let vel = v.own_vel.unwrap_or(c.vel);
            if v.delay > 0 {
                // humanize の遅れの間は、まだ鳴らさない
                v.delay -= 1;
                continue;
            }
            v.env.t += dt_s;
            amp_step(
                &mut v.stage,
                &mut v.level,
                amp_pv,
                vel,
                is_string,
                sr,
                &mut c.memo.amp,
            );
            // 鍵を離す（ペダルで保っている間は押している扱い。音量のエンベロープと同じ）と余韻へ
            v.env.fenv.step(&fenv_rates, v.stage != Stage::Release);
            let mut vmd = md;
            if v.own_vel.is_some() {
                vmd.vel = f32::from(vel.min(15)) / 15.0;
            }
            let mut mseg_vol = 1.0;
            let mut pitch_k = lfo_k;
            if per_voice {
                let held = v.stage != Stage::Release;
                if mseg_on {
                    v.mseg.step(ParamView::of::<SeqMods>(&c.params), sr);
                    mseg_vol *= vmd.apply_source(mm, src::MSEG, v.mseg.value);
                }
                if amp_src {
                    mseg_vol *= vmd.apply_source(mm, src::AMP_ENV, v.level);
                }
                if fenv_src {
                    mseg_vol *= vmd.apply_source(mm, src::FILTER_ENV, v.env.fenv.value);
                }
                for (n, rates) in menv_rates.iter().enumerate() {
                    if let Some(rates) = rates {
                        v.menv[n].step(rates, held);
                        mseg_vol *= vmd.apply_source(mm, src::MENV1 + n, v.menv[n].value);
                    }
                }
                for (n, lp) in LFOS.iter().enumerate() {
                    if voice_lfos & (1 << n) != 0 {
                        v.lfo_value[n] = VaSynth::run_lfo(
                            &mut v.lfo[n],
                            v.lfo_value[n],
                            mm,
                            lp,
                            sr,
                            bpm,
                            k,
                            true,
                        );
                        vmd.add_lfo(mm, n, v.lfo_value[n], v.env.t);
                        if slots {
                            mseg_vol *= vmd.apply_source(mm, src::LFO1 + n, v.lfo_value[n]);
                        }
                    }
                }
                pitch_k = lfo_pitch_k(&vmd);
            }
            if ens_on {
                // 奏者ごとのビブラートの深さの違いと、ゆっくりした揺れ（トラックの LFO の音程の揺れを置き換える）
                let src = if per_voice { &vmd } else { &md };
                let lfo_cents = if src.has(LFO_PITCH) {
                    src.sum[LFO_PITCH] * 200.0
                } else {
                    0.0
                };
                pitch_k = v.ens.pitch_k(lfo_cents, ens_vib, sr);
                if v.ens.tone != 0.0 {
                    vmd.on |= 1 << LFO_CUTOFF;
                    vmd.sum[LFO_CUTOFF] += v.ens.tone;
                }
            }
            // つないだ音の滑り（`glide`）は、押している音（高さを移した音）にだけ掛ける。離した音の余韻は
            // 離したときの高さのまま消える
            if v.gate {
                pitch_k *= glide_k;
            }
            if v.cents != 0.0 {
                pitch_k *= m::exp2(v.cents / 1200.0);
            }
            if penv_amt != 0.0 {
                pitch_k *= m::exp2(penv_amt * v.env.penv / 12.0);
                v.env.penv -= v.env.penv * penv_k;
            }
            // 奏法：離した後の音程と音量（フォール・ドゥイットなど。音ごと）
            let released = v.stage == Stage::Release;
            let (fall_k, fall_gain) = art_release(&mut voice_parts!(poly v), af, released, sr);
            pitch_k *= fall_k;
            let dt = (v.freq * pitch_k / sr).min(0.49);
            if tone_def(c.tone).osc.per_voice_time() {
                // 声ごとの減衰（出だしで足す量）は、その声の鳴らしてからの秒数で決める
                vmd.t = v.env.t;
            }
            if tone_def(c.tone).osc.uses_fm_pair() && fm_amount > 0.0 {
                vmd.fm_env = fm_amount / 10.0 * v.env.fm_env;
                v.env.fm_env -= v.env.fm_env * fm_k;
            }
            // 源（`pipeline.rs`）。離した音（ペダルで保っている間は押している扱い）は、弦はダンパーで止め、
            // 管は息を止める
            let n = NoteSrc {
                osc: &mut v.osc,
                slot: poly_slot(i),
                freq: v.freq * pitch_k,
                dt,
                on: v.stage != Stage::Release,
            };
            let mut tc = track_ctx!(c, class, sr);
            let base = tc.source(n, &vmd, NoiseMode::Play);
            // 層（2 つ目の発振器 → ノイズの層）→ 奏法（源に足す音 → フィルターの前）
            let t = v.env.t;
            let level = v.level;
            let mut parts = voice_parts!(poly v);
            let x = tc.layers(&mut parts, base, dt, &vmd, osc2, noise_on);
            let x = tc.articulate(&mut parts, af, true, t, || level * breath, x, &mut vmd);
            // フィルターには、多段エンベロープ・奏法（ブラッシーなど）を足したこの音のコピーを渡す（使わなければ全体の `md`）
            let fmd = if per_voice || art_mods || ens_on {
                &vmd
            } else {
                &md
            };
            let note = NoteClock {
                freq: v.freq,
                age: v.env.t,
                string: is_string,
                soft_source,
                drum: false,
            };
            let (update_v, fenv) = (update || v.fresh, v.env.fenv.value);
            v.fresh = false;
            let (vl, vr) = tc.filter(&mut voice_parts!(poly v), update_v, fenv, vel, note, fmd, x);
            // トラックの音量は和にまとめて掛けるので、自分の強さとの比を先に掛けておく
            let own = v.own_vel.map_or(1.0, |own| vel_ratio(own, c.vel, vel_amp));
            let vk = v.level * mseg_vol * fall_gain * own;
            l += vl * vk * v.ens.gain[0];
            r += vr * vk * v.ens.gain[1];
            if has_sub {
                sub_sum += m::sin(v.layer.sub_phase * core::f32::consts::TAU) * v.level * own;
                dsp::advance(&mut v.layer.sub_phase, (dt * 0.5).min(0.49));
            }
            if v.stage != Stage::Release {
                total += v.level;
                loudest = loudest.max(v.level);
            }
        }
        c.poly.active = active;
        let [mut l, mut r, sub_sum] = Self::poly_normalize(
            c,
            PolySum {
                l,
                r,
                sub: sub_sum,
                total,
                loudest,
            },
            ens_on,
            sr,
        );

        let mut sum = [l, r];
        c.poly.joint.apply(&mut sum, k.declick);
        [l, r] = sum;

        (l, r) = Self::shape(c, &md, l, r, sr);
        (l, r) = art_post_shape(c, af, (l, r), sr);
        if has_sub {
            l += sub_sum * sub;
            r += sub_sum * sub;
        }
        let g = final_gain(vel_gain(c.vel, vel_amp), c, &md);
        [l * g, r * g]
    }

    /// [`VaSynth::poly_raw`] の 1 段目：トラックの全部の音が共有する値を作る。トラックの時刻と
    /// フィルターを更新する間隔の数えも進める。
    #[inline(always)]
    fn poly_frame(c: &mut Channel, md: &Mods, af: &ArtFrames, sr: f32) -> PolyFrame {
        let dt_s = 1.0 / sr;
        c.env.t += dt_s;
        let lfo_k = lfo_pitch_k(md);
        let penv_amt = c.param(param::PENV) - 48.0;
        let penv_k = c.memo.penv.get(c.param(param::PDECAY) * 0.01 / 4.0, sr);
        let fenv_rates = c
            .memo
            .fenv
            .filter(ParamView::of::<FilterEnv>(&c.params), sr);
        let fm_amount = c.param(param::FM_ENV);
        let fm_k = c.memo.fm.get(c.param(param::FM_DECAY) * 0.01 / 4.0, sr);
        let osc2 = c.raw(param::OSC2);
        let noise_on = c.raw(param::NOISE_AMT) > 0 || md.has(LFO_NOISE);
        let sub = c.param(param::SUB) / 100.0;
        let has_sub = sub > 0.0 && has_sub_tone(c.tone);
        let update = c.counter % FILTER_UPDATE == 0;
        c.counter = c.counter.wrapping_add(1);
        // 音ごとに持つソース（音量・フィルター・汎用のエンベロープ、多段エンベロープ）が、スロットの
        // ソースに選ばれているときだけ、音ごとに進めて足す（単音の形でトラックに 1 つずつ持つものと同じ）
        let mm = ParamView::of::<ModMatrix>(&c.params);
        let slots = Mods::slots_used(mm);
        let mseg_on = slots && Mods::source_used(mm, src::MSEG);
        let amp_src = slots && Mods::source_used(mm, src::AMP_ENV);
        let fenv_src = slots && Mods::source_used(mm, src::FILTER_ENV);
        let menv_on = [
            slots && Mods::menv_used(mm, 0),
            slots && Mods::menv_used(mm, 1),
        ];
        let menv_rates = [0, 1].map(|n| {
            menv_on[n]
                .then(|| c.memo.menv[n].general(ParamView::of::<GeneralEnv>(&c.params), n, sr))
        });
        // 音ごとに始める LFO（`lfo_key` 1）は音ごとに持つ
        let voice_lfos = Mods::per_voice_lfos(mm);
        let per_voice =
            mseg_on || amp_src || fenv_src || menv_on[0] || menv_on[1] || voice_lfos != 0;
        // 奏法のフィルターの前のフック（ブラッシーなど）が変調を足すか。吹く強さは音ごとの音量のエンベロープで決める
        let art_mods = art_touches_mods(af);
        let breath = (c.vel.min(15) as f32 / 15.0) * c.param(param::EXPR).min(100.0) / 100.0;
        // アンサンブル（`ensemble.rs`）：奏者ごとのビブラート・明るさ・位置
        let ens_on = ensemble::players(ParamView::of::<ensemble::Ensemble>(&c.params)).is_some();
        let ens_vib = c.param(param::ENS_VIB) / 100.0;
        // つないだ音の移り目の滑り（`glide`）。奏者全員に同じに掛ける
        let glide_k = c.glide_k;
        // 物理モデルは音ごとに遅延線の枠を使う（`physical.rs`）
        let class = c.class();
        let is_string = class == ToneClass::String;
        let soft_source = tone_def(c.tone).osc.softens_at_source();
        PolyFrame {
            dt_s,
            lfo_k,
            penv_amt,
            penv_k,
            fenv_rates,
            fm_amount,
            fm_k,
            osc2,
            noise_on,
            sub,
            has_sub,
            update,
            slots,
            mseg_on,
            amp_src,
            fenv_src,
            menv_rates,
            voice_lfos,
            per_voice,
            art_mods,
            breath,
            ens_on,
            ens_vib,
            glide_k,
            class,
            is_string,
            soft_source,
        }
    }

    /// [`VaSynth::poly_raw`] の 3 段目：音を足した和を、押している音の数で大きさをそろえる。
    /// `[左, 右, サブオシレーター]` を返す。
    #[inline(always)]
    fn poly_normalize(c: &mut Channel, sum: PolySum, ens_on: bool, sr: f32) -> [f32; 3] {
        let PolySum {
            mut l,
            mut r,
            sub: mut sub_sum,
            total,
            loudest,
        } = sum;
        // 押している音の数（いちばん大きい音を 1 とした音量の和）の平方根で割る。単音では割らない。
        // 離した音の余韻は数えない（一般的なシンセと同じく、前の音の余韻で次の音が小さくならない）。
        // 押している音がない間（和音の全部の音が一緒に消えていく間）は数を変えないので、余韻で大きくならない
        let held = loudest > 0.0;
        let mut n = if held { total / loudest } else { 1.0 };
        if ens_on {
            // アンサンブルでは、まだ出だしを待っている奏者も数に入れる（主席だけが先に大きく
            // 鳴らないよう、人数がそろう前から人数分で割る）
            let gated = c
                .poly
                .voices
                .iter()
                .filter(|v| v.gate && v.is_active())
                .count() as f32;
            n = n.max(gated);
        }
        // `poly_norm` 100 で √n 分の 1（和音は 3dB ずつ大きくなる）、0 で割らない（音が足し算になる）
        if held || n > 1.0 {
            let target = c.memo.norm_target.get(
                n.max(1.0),
                0.5 * c.param(param::POLY_NORM) / 100.0,
                |n, e| 1.0 / m::powf(n, e),
            );
            c.poly.norm += (target - c.poly.norm) * c.memo.norm.get(POLY_NORM_SECS, sr);
        }
        l *= c.poly.norm;
        r *= c.poly.norm;
        sub_sum *= c.poly.norm;
        [l, r, sub_sum]
    }

    /// ポリフォニックで、`key` の音を鳴らし始める。空いている音を使い、なければ離した音のうち
    /// いちばん小さいもの、それもなければいちばん古い音を使い回す（途切れる分は `Splice::Continue` がなめらかにつなぐ）。
    /// `delay` は鳴り始めるまでのサンプル数、`cents` は音程のばらつき（どちらも `humanize`）。
    ///
    /// `restrike` が真で `poly_restrike` が 1 なら、まだ鳴っている同じ鍵盤の音（いちばん新しいもの）を
    /// 空いている音より先に使い回す（同じ弦をもう一度打つ）。アンサンブルの 2 人目から先は同じ鍵盤を
    /// 別の奏者が打つので、`ens_start` は偽を渡す。
    pub(super) fn poly_start(
        c: &mut Channel,
        key: u8,
        delay: u32,
        cents: f32,
        sr: f32,
        restrike: bool,
    ) -> usize {
        // 層では、親が使い回して止めた鍵盤の音を先に使い回す（親と層で同じ音を止め、ボディだけが
        // 残るような食い違いを防ぐ。層を使わない曲では `follow_n` は 0）
        let n = poly_voices(c);
        let followed = if c.link.follow_n > 0 && !c.poly.voices[..n].iter().any(|v| !v.is_active())
        {
            let poly = &c.poly.voices[..n];
            c.link
                .take_follow(|k| poly.iter().any(|v| v.is_active() && v.key == k))
                .and_then(|k| {
                    c.poly.voices[..n]
                        .iter()
                        .position(|v| v.is_active() && v.key == k)
                })
        } else {
            None
        };
        let same = if restrike && c.raw(param::POLY_RESTRIKE) > 0 {
            c.poly.voices[..n]
                .iter()
                .enumerate()
                .filter(|(_, v)| v.is_active() && v.key == key)
                .max_by_key(|(_, v)| v.age)
                .map(|(i, _)| i)
        } else {
            None
        };
        let i = followed
            .or(same)
            .or_else(|| c.poly.voices[..n].iter().position(|v| !v.is_active()))
            .or_else(|| {
                c.poly.voices[..n]
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| !v.gate)
                    .min_by(|a, b| a.1.level.total_cmp(&b.1.level))
                    .map(|(i, _)| i)
            })
            .or_else(|| {
                c.poly.voices[..n]
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, v)| v.age)
                    .map(|(i, _)| i)
            })
            .unwrap_or(0);
        if c.poly.voices[i].is_active() {
            // 鳴っている音を使い回す：層がそろえられるように、止めた鍵盤を覚える
            let k = c.poly.voices[i].key;
            c.link.record_steal(k);
        }
        let tone = c.tone;
        let cents_q8 = c.cents_q8;
        let was_active = c.poly.voices[i].is_active();
        // 物理モデルの弦を打ち直すときは、鳴っている振動も音量もそのまま続け、新しく打った分を重ねる
        // （音量を 0 から立ち上げ直したり、フィルターを空にしたりすると、打つたびに音がへこむ）
        let restruck = same == Some(i) && tone_class(c.tone).is_physical();
        c.poly.age = c.poly.age.wrapping_add(1);
        let age = c.poly.age;
        let c_fattack = c.param(param::FATTACK);
        let v = &mut c.poly.voices[i];
        v.key = key;
        v.freq = key_freq(key, cents_q8);
        v.gate = true;
        v.damped = false;
        v.own_vel = None;
        v.stage = Stage::Attack;
        if !restruck {
            v.level = 0.0;
        }
        v.env.start(c_fattack);
        c.phase_seq = c.phase_seq.wrapping_add(1);
        let ctx = PhaseCtx {
            // ほかの項目を書き換えている途中なので、`c.raw` ではなく配列の項目から直に読む
            mode: c.params[usize::from(param::PHASE_MODE)],
            params: &c.params,
            freq: v.freq,
            secs: c.phase_secs,
            seed: c.phase_seed,
            seq: c.phase_seq,
        };
        v.osc.start(tone, &ctx);
        // 音ごとに底打ち音のばらつきと打鍵のノイズの目を変える（同じ音を続けても毎回同じ波形にならない）
        v.osc.fmx.add.seed(age);
        v.layer.start();
        if !restruck {
            v.filter.clear();
        }
        v.fresh = true;
        v.delay = delay;
        v.cents = cents;
        v.age = age;
        v.mseg.start();
        for (n, e) in v.menv.iter_mut().enumerate() {
            e.start(c.params[usize::from(MENV_PARAMS[n][0])] as f32);
        }
        for (lp, (lfo, val)) in LFOS.iter().zip(v.lfo.iter_mut().zip(&mut v.lfo_value)) {
            if c.params[lp.key as usize] > 0 {
                lfo.restart(c.params[lp.wave as usize]);
                *val = 0.0;
            }
        }
        v.ens = Player::SOLO;
        let freq = v.freq;
        c.poly.active = true;
        let class = tone_class(tone);
        if class.is_physical() {
            // 物理モデルを鳴らし始める（使い回した音は、今の振動に重ねる）
            let e = Excite {
                freq,
                vel: c.vel,
                fresh: !was_active,
                seed: c.phase_seed,
            };
            c.phys.excite(class, poly_slot(i), &e, &c.params, sr);
        }
        i
    }

    /// 1 つの鍵を、アンサンブルの奏者全員で鳴らし始める（`ens` 1 なら 1 人＝今までと同じ）。
    /// `delay`・`cents` は主席（1 人目）の遅れと音程のずれ（`humanize`）。2 人目から先は
    /// `ens_time`・`ens_pitch`・`ens_jitter` で奏者ごとにずらす。
    ///
    /// `keys` は一緒に鳴らす和音の音の数。人数 × 音の数が音の枠（`poly_voices`）を超えるときは、どの鍵にも
    /// 同じ人数が残るよう 1 つの鍵の人数を減らす（減らさないと、後の鍵が先の鍵の奏者を全部使い回し、
    /// 和音の低い音が鳴らなくなる）。
    pub(super) fn ens_start(
        c: &mut Channel,
        key: u8,
        keys: usize,
        delay: u32,
        cents: f32,
        sr: f32,
    ) {
        let Some(n) = ensemble::players(ParamView::of::<ensemble::Ensemble>(&c.params)) else {
            Self::poly_start(c, key, delay, cents, sr, true);
            return;
        };
        let n = n.min(poly_voices(c) / keys.max(1)).max(1);
        let seed = c.phase_seed;
        for p in 0..n {
            let (rt, rc) = (c.humanize.next(), c.humanize.next());
            let (d, ct) = ensemble::onset(
                ParamView::of::<ensemble::Ensemble>(&c.params),
                seed,
                p,
                rt,
                rc,
                sr,
            );
            let i = Self::poly_start(c, key, delay + d, cents + ct, sr, false);
            c.poly.voices[i].ens =
                Player::new(ParamView::of::<ensemble::Ensemble>(&c.params), seed, p, n);
            c.poly.voices[i].osc.rotate(ensemble::phase_offset(seed, p));
        }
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
    /// `humanize` に応じて少し遅れて鳴る（1 音目は遅らせないので、拍の頭はそろう）。`hum_time` は
    /// 和音全体を少し遅らせる（続けて打つ音の打つ時刻をばらす）。
    pub(super) fn poly_notes(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        let sr = self.sample_rate;
        let secs = self.frames as f64 / sr as f64;
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        c.phase_secs = secs;
        if c.class() == ToneClass::Sampler {
            // 音ごとに `smp` のスロットの録音を読む（音ごとの位置は鳴らし始めるときに頭へ戻る）
            load_sampler(&self.samples, c);
        }
        if !legato {
            c.rrev_onset = true;
            c.mod_rand = c.mod_noise.next();
            if c.raw(param::STEP_KEY) > 0 {
                c.step_mod.restart();
            }
        }
        if c.stage != Stage::Idle {
            // 単音の形で鳴っていた音からの切り替え：途切れるところをなめらかにする
            c.joint.splice = Splice::FromZero;
            c.stage = Stage::Idle;
            c.level = 0.0;
            c.gate = false;
            c.clear_chord();
        }
        if c.poly.active {
            // 余韻の上に次の音を鳴らす：弾いた強さ・高さで決まるトラックの音量と、使い回す音がここで変わる
            c.joint.continue_note();
            c.poly.joint.continue_note();
        }
        let keys = &keys[..keys.len().min(POLYPHONY)];
        let pedal = c.poly.pedal;
        c.key = keys[0];
        let before = core::mem::replace(&mut c.vel, vel);
        // 残る音（離した音と、ペダルで保っている音）は弾いたときの強さのままにする。和の大きさの単位が
        // トラックの音量の比だけ変わるので、つなぎ目の見積もりも合わせる
        for v in &mut c.poly.voices {
            if v.is_active() && !(legato && v.gate && keys.contains(&v.key)) {
                v.own_vel.get_or_insert(before);
            }
        }
        c.poly
            .joint
            .rescale(vel_ratio(before, vel, c.raw(param::VEL_AMP)));
        // トラックの音の高さ（グラニュラー・ハーモナイザー・コムなど、鳴らしている音の高さを読むエフェクト用）
        c.freq = key_freq(c.key, c.cents_q8);
        if legato && c.gate {
            for v in &mut c.poly.voices {
                if v.gate && !keys.contains(&v.key) {
                    v.release(pedal);
                }
            }
            for &key in keys {
                if !c.poly.voices.iter().any(|v| v.gate && v.key == key) {
                    let cents = Self::humanize_cents(c);
                    Self::ens_start(c, key, keys.len(), 0, cents, sr);
                }
            }
            return;
        }
        let silent = !c.poly.voices.iter().any(|v| v.is_active());
        for v in &mut c.poly.voices {
            v.release(pedal);
        }
        c.gate = true;
        // 音ごとに始める LFO（`lfo_key` 1）は、音ごとに持つ（`poly_start`）。トラックの LFO は
        // 鳴っているほかの音の揺れを跳ばさないよう、頭に戻さない
        let h = c.param(param::HUMANIZE) / 100.0;
        // 打つ時刻のばらつき（`hum_time`）：和音全体を同じだけ遅らせる。0 のときは乱数を引かない
        // （`humanize` の乱数の並びを変えず、今までと同じ音にする）
        let ht = c.param(param::HUM_TIME) / 100.0;
        let base = if ht > 0.0 {
            let x = c.humanize.next() * 0.5 + 0.5;
            (x * ht * HUM_TIME_SECS * sr) as u32
        } else {
            0
        };
        for (i, &key) in keys.iter().enumerate() {
            let delay = base
                + if i > 0 && h > 0.0 {
                    let x = c.humanize.next() * 0.5 + 0.5;
                    (x * h * HUMANIZE_DELAY_SECS * sr) as u32
                } else {
                    0
                };
            let cents = Self::humanize_cents(c);
            Self::ens_start(c, key, keys.len(), delay, cents, sr);
        }
        if silent && ensemble::players(ParamView::of::<ensemble::Ensemble>(&c.params)).is_some() {
            // 無音からのアンサンブル：音量の割り算を最初から人数分にする（ならしを待つと、
            // 主席だけが鳴る出だしが大きくなる）。鳴っている音がないので段差は出ない
            let n = c.poly.voices.iter().filter(|v| v.gate).count().max(1) as f32;
            c.poly.norm = 1.0 / m::powf(n, 0.5 * c.param(param::POLY_NORM) / 100.0);
        }
        c.env.t = 0.0;
    }
}

/// ポリフォニック（`%poly=1`・アンサンブル `ens`）のトラックの状態。
///
/// 何のためにあるか：ポリフォニックの音と、その管理（鳴っているか・音量をそろえる係数・途切れた分・
/// 数え上げ・ペダル）を `Channel` の中で 1 つにまとめる。
#[derive(Clone)]
pub(super) struct PolyState {
    /// 音（[`POLY_VOICES`] 個）。ヒープに置く：全部で 140 KB ほどあり、トラックごとの `Channel` に直に
    /// 持つと、最適化しないビルドでは作るときの写しでスタックを大きく使い、主スレッドのスタックが 1 MB の
    /// Windows であふれやすい。確保するのは作るときだけで、音を作る途中では確保しない。
    pub(super) voices: Box<[PolyVoice]>,
    /// `voices` に鳴っている音がある（このトラックはポリフォニックで鳴らしている）。
    pub(super) active: bool,
    /// ダンパーペダルを踏んでいる（`%pedal`）。踏んでいる間、離した音は消えずに鳴り続ける。
    pub(super) pedal: bool,
    /// 単音・パラフォニックの音（トラックのエンベロープ）を、ペダルで保っている（離したがまだ消していない）。
    /// ペダルを上げたときに消す。ポリフォニックの音は音ごとに `PolyVoice::damped` で持つ。
    pub(super) held: bool,
    /// 重ねた音の大きさをそろえる係数（なめらかに動かす）。
    pub(super) norm: f32,
    /// 音を足した所のつなぎ目（音の枠を使い回して、鳴っていた音が途切れたとき）。
    pub(super) joint: Joint,
    /// 鳴らした音の数え上げ（[`PolyVoice::age`]）。
    pub(super) age: u32,
}

impl PolyState {
    /// `seed` はトラックの種（音ごとの乱数の列を決める）。
    pub(super) fn new(seed: u32) -> Self {
        PolyState {
            voices: (0..POLY_VOICES)
                .map(|i| {
                    PolyVoice::new(seed ^ 0xB0B0_5EED ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9))
                })
                .collect(),
            active: false,
            pedal: false,
            held: false,
            norm: 1.0,
            joint: Joint::default(),
            age: 0,
        }
    }
}
