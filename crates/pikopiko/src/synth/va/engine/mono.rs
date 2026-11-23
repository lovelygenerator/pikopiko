//! 単音（とパラフォニック）の音作りの部品：変調の準備、音量のエンベロープ、録音の再生、和音の 2 音目から先。
//! `voice.rs` の `voice_raw` が順に呼ぶ。計算の順は 1 つの関数に書いていたときと同じで、音は変わらない
//! （`tests/va_determinism.rs` が見張る）。
//!
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。

use super::*;

impl VaSynth {
    /// LFO とモジュレーションのスロットを 1 サンプル進め、この 1 サンプルの変調 [`Mods`] を作って
    /// `c.mods` にも置く。LFO は鳴っていなくても回し続ける。
    #[inline(always)]
    pub(super) fn run_mods(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> Mods {
        // LFO は鳴っていなくても回し続ける(lfo_key が 0 なら、曲の頭からの拍に合う)
        let need1 = Self::lfo_needed(&c.params, 0);
        let need2 = Self::lfo_needed(&c.params, 1);
        c.lfo_value = Self::run_lfo(
            &mut c.lfo,
            c.lfo_value,
            &c.params,
            &LFOS[0],
            sr,
            bpm,
            k,
            need1,
        );
        c.lfo2_value = Self::run_lfo(
            &mut c.lfo2,
            c.lfo2_value,
            &c.params,
            &LFOS[1],
            sr,
            bpm,
            k,
            need2,
        );
        let mut md = Mods::new(&c.params, [c.lfo_value, c.lfo2_value], c.env.t);
        md.sr = sr;
        md.vel = if c.vel == 0 {
            1.0
        } else {
            (c.vel as f32 / 15.0).min(1.0)
        };
        if Mods::slots_used(&c.params) {
            // モジュレーションのスロット（`mod1_*`〜`mod4_*`）。使っていなければ計算しない
            if !c.poly_active {
                // 汎用のエンベロープは、スロットのソースに選ばれているものだけ進める
                // （ポリフォニックでは音ごとに持たないので使わない）
                for n in 0..2 {
                    if Mods::menv_used(&c.params, n) {
                        let rates = EnvRates::general(&c.params, n, sr);
                        c.menv[n].step(&rates, c.gate);
                    }
                }
            }
            if Mods::source_used(&c.params, src::STEP) {
                c.step_mod.step(&c.params, sr, bpm);
            }
            if !c.poly_active && Mods::source_used(&c.params, src::MSEG) {
                c.mseg.step(&c.params, sr);
            }
            let values = Self::mod_sources(c, md.vel);
            md.apply_slots(&c.params, &values);
        }
        c.mods = md;
        md
    }

    /// 音量のエンベロープ（アタック・ディケイ・リリース）を 1 サンプル進める。
    /// 計算はポリフォニックの音と共通（`poly.rs` の [`amp_advance`]）で、ここは録音・ドラムの
    /// 場合だけ受け持つ。リリースが終わったら `Idle` にして、和音の状態も消す。
    #[inline(always)]
    pub(super) fn step_amp(c: &mut Channel, sr: f32) {
        match c.stage {
            Stage::Decay if c.sample.is_some() && c.is_drum() => {
                // 録音のドラムはエンベロープを使わず、最後まで鳴らす（終わりは `sample_osc` が Idle にする）
                c.level = 1.0;
            }
            Stage::Decay if c.is_drum() => {
                // ドラムは音量が 0 へ向かって落ちる（持続はない）
                let k = env_coef(&c.params, param::DECAY, c.vel, sr);
                c.level -= c.level * k;
                if c.level < 1e-4 {
                    c.stage = Stage::Idle;
                }
            }
            _ => {
                if amp_advance(&mut c.stage, &mut c.level, &c.params, c.vel, sr, 0.0) {
                    c.clear_chord();
                }
            }
        }
    }

    /// 録音（サンプラー・ドラムの差し替え）を 1 サンプル再生する。音の高さに追従し、
    /// ループなら頭へ戻る。最後まで読んだら `Idle`。
    #[inline(always)]
    pub(super) fn sample_osc(c: &mut Channel, freq: f32, sr: f32) -> (f32, f32) {
        let sampler = c.tone == tone::SAMPLER;
        if sampler {
            // 音程のずれ・ビブラートにも追従する（元の高さとの比で、再生の速さを決める）
            if let Some(s) = &c.sample {
                c.sample_step = s.rate as f64 / sr as f64 * (freq / c.sample_root_hz) as f64;
            }
        }
        let looped = sampler && c.params[param::SMP_LOOP as usize] > 0;
        let v = match &c.sample {
            Some(s) => {
                let len = s.data.len() as f64;
                // 区間（`smp_end` が 100 未満のとき `smp_start`〜`smp_end`）。100 なら今までどおり全体
                let cut = sampler && c.params[param::SMP_END as usize] < 100;
                let (from, end) = if cut {
                    (
                        len * c.params[param::SMP_START as usize] as f64 / 100.0,
                        len * c.params[param::SMP_END as usize] as f64 / 100.0,
                    )
                } else {
                    (0.0, len)
                };
                if looped && c.sample_pos >= end && end > from {
                    c.sample_pos -= end - from;
                }
                let i = c.sample_pos as usize;
                let frac = (c.sample_pos - i as f64) as f32;
                let a = s.data.get(i).copied().unwrap_or(0.0);
                let b = if looped && i + 1 >= end as usize {
                    s.data.get(from as usize).copied().unwrap_or(0.0)
                } else {
                    s.data.get(i + 1).copied().unwrap_or(0.0)
                };
                if c.sample_pos >= end {
                    c.stage = Stage::Idle;
                    c.level = 0.0;
                }
                let mut v = a + (b - a) * frac;
                if cut && !looped {
                    // 区間の終わりで急に切らない（1ms でゼロへ）
                    let fade = (s.rate as f64 * 0.001).max(1.0);
                    v *= ((end - c.sample_pos) / fade).clamp(0.0, 1.0) as f32;
                }
                v
            }
            None => 0.0,
        };
        c.sample_pos += c.sample_step;
        (v, v)
    }

    /// 和音の 2 音目から先を足す。発振器だけを足し、エンベロープ・フィルターは共有する。
    /// 足した音・外した音は `CHORD_FADE_SECS` かけて音量を動かし、音の数の平方根で割る。
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn add_chord(
        c: &mut Channel,
        md: &Mods,
        pitch_k: f32,
        osc2: u32,
        dt_s: f32,
        sr: f32,
        mut l: f32,
        mut r: f32,
    ) -> (f32, f32) {
        let step = dt_s / CHORD_FADE_SECS;
        let mut total = 1.0;
        let mut active = false;
        for s in &mut c.chord {
            if !s.is_active() {
                continue;
            }
            // 足した音・外した音は CHORD_FADE_SECS かけて音量を動かす
            if s.gain < s.target {
                s.gain = (s.gain + step).min(s.target);
            } else if s.gain > s.target {
                s.gain = (s.gain - step).max(s.target);
            }
            let dti = (s.freq * pitch_k / sr).min(0.49);
            let base = if c.tone == tone::NOISE {
                (0.0, 0.0)
            } else {
                melodic(
                    c.tone,
                    &c.params,
                    &mut s.osc.phases,
                    &mut s.osc.fmx,
                    dti,
                    md,
                    &c.wave,
                )
            };
            let (sl, sr2) = add_osc2(c.tone, &c.params, &mut s.osc.osc2, dti, md, osc2, base);
            l += sl * s.gain;
            r += sr2 * s.gain;
            total += s.gain;
            active |= s.is_active();
        }
        // 音を重ねても大きくなりすぎないよう、音の数の平方根で割る（単音では割らない）
        if total > 1.0 {
            let n = 1.0 / total.sqrt();
            l *= n;
            r *= n;
        }
        c.chord_active = active;
        (l, r)
    }
}
