//! 1 トラックの音を 1 サンプル作る処理：`VaSynth::voice`（音量・LFO・つなぎを含む入口）、
//! `voice_raw`（発振器 → フィルター。変調の準備・音量のエンベロープ・録音の再生・和音の 2 音目から先は
//! `mono.rs`、ドラムの合成は `drums.rs` を呼ぶ）、`shape`（フォルマント → 胴の共鳴 →
//! 歪みの、単音とポリフォニックで共有する音作り）。
//!
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。

use super::*;

impl VaSynth {
    /// 1チャンネルぶんの1サンプル(左右)。サイドチェインとパンをかける前の音。
    /// 鳴らし直しで波形が途切れる(プチノイズになる)ところは、途切れる直前の音を
    /// 短い時間(`DECLICK_SECS`)で 0 に戻しながら足して、つなぎ目をなめらかにする。
    pub(super) fn voice(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> [f32; 2] {
        let mut out = Self::voice_raw(c, sr, bpm, k);
        if c.declick_pending {
            c.declick_pending = false;
            c.declick = c.last;
        }
        if c.declick != [0.0, 0.0] {
            for (o, d) in out.iter_mut().zip(c.declick.iter_mut()) {
                *o += *d;
                *d -= *d * k.declick;
                if d.abs() < 1e-6 {
                    *d = 0.0;
                }
            }
        }
        c.last = out;
        out
    }

    /// フィルターの後の、トラックで 1 つを共有する音作り：フォルマント（母音）→ 胴の共鳴 → 歪み。
    /// 単音・パラフォニックの和音とポリフォニック（音を全部足した後）の両方が通す。
    /// `c.counter` はこのサンプルの分を進めた後の値（フォルマントの係数を決める間隔に使う）。
    pub(super) fn shape(c: &mut Channel, md: &Mods, l: f32, r: f32, sr: f32) -> (f32, f32) {
        let (mut l, mut r) = (l, r);
        let formant = c.param(param::FORMANT) / 100.0;
        if formant > 0.0 {
            if !c.formant_ready || c.counter % FILTER_UPDATE == 1 {
                // 係数はメインのフィルターと同じ間隔で決める（使い始めはすぐ）
                let mut vowel = c.param(param::VOWEL);
                if md.has(LFO_VOWEL) {
                    vowel += md.sum[LFO_VOWEL] * 200.0;
                }
                let hz = formant_hz(vowel, c.param(param::FORMANT_SHIFT));
                for side in &mut c.formant {
                    for ((f, &hz), &k) in side.iter_mut().zip(&hz).zip(&FORMANT_K) {
                        f.set(hz, k, sr);
                    }
                }
                c.formant_ready = true;
            }
            for (x, side) in [&mut l, &mut r].into_iter().zip(&mut c.formant) {
                let mut y = 0.0;
                for ((f, &k), &g) in side.iter_mut().zip(&FORMANT_K).zip(&FORMANT_GAIN) {
                    // バンドパスの出力に k を掛けると、中心の周波数で大きさ 1 になる
                    y += f.process(*x).bp * k * g;
                }
                *x = *x * (1.0 - formant) + y * FORMANT_MAKEUP * formant;
            }
        }
        let body = c.param(param::BODY) / 100.0;
        if body > 0.0 {
            let shift = c.params[param::BODY_SHIFT as usize];
            (l, r) = c.body.process(l, r, body, shift, sr);
        }
        let drive = c.param(param::DRIVE);
        if drive > 0.0 {
            let k = 1.0 + drive / 10.0;
            // 歪ませても音量が上がりすぎないよう、少し戻す
            let back = 1.0 / (1.0 + drive / 60.0);
            let kind = c.params[param::DRIVE_TYPE as usize];
            if kind == drive::kind::SOFT {
                // 今までの式のまま（音を 1 サンプルも変えない）
                l = m::tanh(l * k) * back;
                r = m::tanh(r * k) * back;
            } else {
                l = drive::shape(kind, l, k) * back;
                r = drive::shape(kind, r, k) * back;
                if kind == drive::kind::TUBE {
                    // 非対称に歪ませると直流が出るので切る
                    let coef = drive::DcBlock::coef(sr);
                    l = c.drive_dc[0].process(l, coef);
                    r = c.drive_dc[1].process(r, coef);
                }
            }
        }
        (l, r)
    }

    /// スロットのソースの今の値（添字は [`src`]）。音量・フィルターのエンベロープは単音・和音の
    /// 形（`%poly=1` でないとき）だけで、ポリフォニックでは音ごとに持っているので 0 にする。
    /// 汎用のエンベロープ（`menv1_*`・`menv2_*`）もトラックで 1 つなので、ポリフォニックでは 0。
    pub(super) fn mod_sources(c: &Channel, vel: f32) -> [f32; MOD_SRCS] {
        let mut v = [0.0; MOD_SRCS];
        v[src::LFO1] = c.lfo_value;
        v[src::LFO2] = c.lfo2_value;
        if !c.poly_active {
            v[src::AMP_ENV] = c.level;
            v[src::FILTER_ENV] = c.env.fenv.value;
            v[src::MENV1] = c.menv[0].value;
            v[src::MENV2] = c.menv[1].value;
            v[src::MSEG] = c.mseg.value;
        }
        v[src::STEP] = c.step_mod.value;
        v[src::VELOCITY] = vel;
        v[src::KEY] = ((c.key as f32 - 60.0) / 60.0).clamp(-1.0, 1.0);
        v[src::RANDOM] = c.mod_rand;
        v[src::EXPR] = c.param(param::EXPR).min(100.0) / 100.0;
        v
    }

    /// 1チャンネルぶんの1サンプル(つなぎ目の処理をする前)。
    pub(super) fn voice_raw(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> [f32; 2] {
        let mut md = Self::run_mods(c, sr, bpm, k);
        if c.poly_active {
            return Self::poly_raw(c, md, sr, k);
        }
        if c.stage == Stage::Idle {
            return [0.0, 0.0];
        }
        let dt_s = 1.0 / sr;
        c.env.t += dt_s;

        Self::step_amp(c, sr);
        let gate = c.gate;
        c.env.fenv.step(&EnvRates::filter(&c.params, sr), gate);

        // 発振器の高さの倍率（LFO と音程のエンベロープ）。和音の音にも同じに掛ける
        let mut pitch_k = lfo_pitch_k(&md);
        let penv = c.param(param::PENV) - 48.0;
        if penv != 0.0 {
            pitch_k *= m::exp2(penv * c.env.penv / 12.0);
            c.env.penv -= c.env.penv * dsp::coef(c.param(param::PDECAY) * 0.01 / 4.0, sr);
        }
        let freq = c.freq * pitch_k;
        if c.tone == tone::FM {
            let amount = c.param(param::FM_ENV);
            if amount > 0.0 {
                md.fm_env = amount / 10.0 * c.env.fm_env;
                c.env.fm_env -= c.env.fm_env * dsp::coef(c.param(param::FM_DECAY) * 0.01 / 4.0, sr);
            }
        }
        let dt = (freq / sr).min(0.49);
        let (mut l, mut r): (f32, f32) = match c.tone {
            _ if c.sample.is_some() => Self::sample_osc(c, freq, sr),
            tone::SAW
            | tone::SQUARE
            | tone::SINE
            | tone::SUPERSAW
            | tone::FM
            | tone::FMX
            | tone::ADD
            | tone::WAVETABLE => melodic(
                c.tone,
                &c.params,
                &mut c.osc.phases,
                &mut c.osc.fmx,
                dt,
                &md,
                &c.wave,
            ),
            tone::NOISE => {
                let v = c.noise.next() * 0.6;
                (v, v)
            }
            // ドラム（合成）。1 つずつの式は `drum_raw`（`drums.rs`）
            _ => Self::drum_raw(c, freq, sr),
        };

        // 2つ目の発振器(層)。ドラム以外に重ねる
        let osc2 = c.params[param::OSC2 as usize];
        if osc2 > 0 && !c.is_drum() {
            let carrier = 0.5 * (l + r);
            let (vl, vr) = layer(c.tone, &c.params, &mut c.osc.osc2, dt, &md, carrier);
            l += vl;
            r += vr;
        }
        // ノイズの層。ドラム以外に重ねる（和音の音ごとには重ねない）
        if !c.is_drum() && (c.params[usize::from(param::NOISE_AMT)] > 0 || md.has(LFO_NOISE)) {
            let n = layer_noise(&c.params, &mut c.layer_noise, &mut c.layer.noise_lp, &md);
            l += n;
            r += n;
        }

        // 和音の 2 音目から先。発振器だけを足し、エンベロープ・フィルターは共有する
        if c.chord_active && !c.is_drum() {
            (l, r) = Self::add_chord(c, &md, pitch_k, osc2, dt_s, sr, l, r);
        }

        // 弓のノイズ（発振器の音に足し、フィルターと音量のエンベロープを通す）
        let (bow, scratch) = bow_amounts(c);
        if (bow > 0.0 || scratch > 0.0) && !c.is_drum() {
            let n = c.bow.next(bow, scratch, c.env.t, sr);
            l += n;
            r += n;
        }

        // フィルター(係数は数サンプルおきに更新する)
        if c.counter % FILTER_UPDATE == 0 {
            let note = NoteClock {
                freq: c.freq,
                age: c.env.t,
            };
            c.filter
                .update(&c.params, c.env.fenv.value, c.vel, note, &md, sr);
        }
        c.counter = c.counter.wrapping_add(1);
        (l, r) = c.filter.process(&c.params, &md, l, r);
        (l, r) = Self::shape(c, &md, l, r, sr);
        let sub = c.param(param::SUB);
        if sub > 0.0 && has_sub_tone(c.tone) {
            let v = m::sin(c.layer.sub_phase * core::f32::consts::TAU) * sub / 100.0;
            dsp::advance(&mut c.layer.sub_phase, (dt * 0.5).min(0.49));
            l += v;
            r += v;
        }

        let g = final_gain(c.level * vel_gain(c.vel), c, &md);
        [l * g, r * g]
    }
}
