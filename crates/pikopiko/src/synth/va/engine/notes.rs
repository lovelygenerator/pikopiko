//! 音を鳴らし始める・止める処理（`VaSynth` の音ごとの入口）。
//!
//! 何のためにあるか：本体（`Synth::note_on`・`chord_on`・`note_off`）と層（`layer.rs`）から呼ばれ、
//! 音色の分類（`ToneClass`）ごとに鳴らし始め方を変える：ドラム・ティンパニの叩き始め、物理モデルの励振
//! （`physical.rs`）、つないだ音のグライド、パラフォニックの和音・ポリフォニックの音の割り当て。
//! `engine/mod.rs` が 1,000 行を超えたので、音源の顔（作る・音色集・パラメータの読み書き）と
//! `Synth` の実装（`synth_impl.rs`）から分けた。中身は分ける前と同じ。
//!
//! 約束：ここでは確保しない（`render()` の中から呼ばれる。`tests/realtime.rs`）。乱数を引く順番は音に
//! 効くので変えない（`tests/va/determinism.rs` のハッシュが見張る）。

use super::*;

impl VaSynth {
    /// 層の下ごしらえ（`layer_keys`）の後に、音を鳴らす。`chord` は本体が和音として渡したか
    /// （[`Synth::chord_on`]）で、本体の呼び方のまま鳴らす（単音の `note_on` と 1 音の和音では、
    /// つないだ音の扱いが違うため）。
    pub(super) fn play_keys(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool, chord: bool) {
        if chord {
            self.play_chord(ch, keys, vel, legato);
        } else if let Some(&k) = keys.first() {
            self.note_on_inner(ch, k, vel);
        }
    }

    /// つないだ音で鍵が `old` から `key` に変わったとき、`glide` があれば前の高さから滑らせ始める。
    /// 移り目で弓を緩める深さ（`glide_dip`）があれば、それも始める。
    fn start_legato_glide(c: &mut Channel, old: u8, key: u8, sr: f32) {
        if old == key {
            return;
        }
        let ms = c.param(param::GLIDE);
        if ms > 0.0 {
            let jump = (old as f32 - key as f32) * 100.0;
            c.legato_glide.start(jump, ms, sr);
        }
        let dip = c.param(param::GLIDE_DIP);
        if dip > 0.0 {
            c.legato_glide.start_dip(dip, sr);
        }
    }

    /// チョーク（`%choke`）：トラック `ch` のドラムを叩くとき、同じ番号のほかのトラックで鳴っているドラムを止め始める
    /// （約 10ms で 0 へ。止め方は `mono.rs` の `step_amp`）。番号が 0・ドラムでない音色（ティンパニを含む）では何もしない。
    ///
    /// 何のためにあるか：オープンハットとクローズハットを別のトラックに書いたとき、ドラムマシンと同じように
    /// クローズでオープンの響きを切れるようにする。同じトラックでの鳴らし直しは、ここではなく鳴らし直しの
    /// なめらかな消し方（2ms）で前の音を止める。
    fn choke_others(&mut self, ch: usize) {
        let Some(c) = self.channels.get(ch) else {
            return;
        };
        let group = c.raw(param::CHOKE);
        if group == 0 || c.class() != ToneClass::Drum {
            return;
        }
        for (i, o) in self.channels.iter_mut().enumerate() {
            if i != ch
                && o.stage != Stage::Idle
                && o.class() == ToneClass::Drum
                && o.raw(param::CHOKE) == group
            {
                o.drum.choked = true;
            }
        }
    }

    /// 1 音を鳴らす（[`Synth::note_on`] の本体。層の下ごしらえの後）。
    pub(super) fn note_on_inner(&mut self, ch: usize, key: u8, vel: u8) {
        let secs = self.frames as f64 / self.sample_rate as f64;
        let sr = self.sample_rate;
        self.choke_others(ch);

        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        c.phase_secs = secs;
        if !c.gate {
            // 新しい音の頭（つないだ音は含めない）。逆再生リバーブが読む
            c.rrev_onset = true;
        }
        if !c.gate || c.is_drum() {
            // 新しい音は、本体が直前に渡した音程のずれの高さから始める（前の音から滑らせない）。
            // つないだ音（&）は、つないでいる途中の値のまま続ける
            let target = c.pitch_glide.target;
            c.snap_pitch(target);
        }
        if c.poly_mode() {
            // つないだ音（&）は鳴っている音の高さだけを変える（単音と同じ）。アンサンブルでは
            // 奏者全員が同じ音を吹いているので、鳴っている音を全部その高さにする
            if c.gate && c.poly.active {
                let old = c.key;
                c.key = key;
                c.vel = vel;
                c.freq = key_freq(key, c.cents_q8);
                let cents = c.cents_q8;
                let mut first = true;
                let pedal = c.poly.pedal;
                let ensemble =
                    ensemble::players(ParamView::of::<ensemble::Ensemble>(&c.params)).is_some();
                for v in &mut c.poly.voices {
                    if v.gate {
                        if first || ensemble {
                            v.key = key;
                            v.freq = key_freq(key, cents);
                            first = false;
                        } else {
                            v.release(pedal);
                        }
                    }
                }
                if !first {
                    Self::start_legato_glide(c, old, key, sr);
                    return;
                }
            }
            c.legato_glide = LegatoGlide::default();
            self.poly_notes(ch, &[key], vel, false);
            return;
        }
        if c.poly.active {
            // ポリフォニックの音からの切り替え：鳴っていた音を止め、途切れるところをなめらかにする
            c.joint.splice = Splice::FromZero;
            for v in &mut c.poly.voices {
                v.stage = Stage::Idle;
                v.level = 0.0;
                v.gate = false;
            }
            c.poly.active = false;
            c.poly.joint = Joint::default();
            // 形が変わったので、つないだ音でも新しい音として鳴らす
            c.gate = false;
        }
        // 和音の後の単音：和音で足していた音はなめらかに外す
        if c.chord_active {
            for s in &mut c.chord {
                s.target = 0.0;
            }
        }
        let old = c.key;
        c.key = key;
        c.vel = vel;
        c.update_freq();
        if c.gate && !c.is_drum() {
            // つないだ音(&)は高さだけ変える（`glide` があれば前の高さから滑らせる）
            Self::start_legato_glide(c, old, key, sr);
            return;
        }
        c.legato_glide = LegatoGlide::default();
        c.gate = true;
        c.poly.held = false;
        let struck = c.is_drum() || matches!(c.class(), ToneClass::Timpani | ToneClass::String);
        if c.stage != Stage::Idle && !struck {
            // 鳴っている音に続けて弾く：音量・変調のエンベロープと、弾いた強さ・高さで決まる変調が一度に変わる
            // （ドラムとティンパニは下で決める。物理モデルの弦は、鳴っている振動に弾いた分を重ねるので途切れず、
            // つなぐ分を足すとはじいた瞬間の山と重なって大きくなりすぎる）
            c.joint.continue_note();
        }
        c.stage = Stage::Attack;
        for (lp, lfo) in LFOS.iter().zip([&mut c.lfo, &mut c.lfo2]) {
            if c.params[lp.key as usize] > 0 {
                lfo.restart(c.params[lp.wave as usize]);
            }
        }
        let class = c.class();
        if class == ToneClass::Timpani {
            // ティンパニは鳴っている膜を叩き足す（共振器を残すので途切れず、なめらかにする必要もない）。
            // 違う高さに移ったときだけ、前の太鼓の響きを止めて新しく鳴らす
            if c.drum.timp_key != key {
                if c.stage != Stage::Idle {
                    c.joint.splice = Splice::FromZero;
                }
                c.drum.timp.clear();
                c.drum.timp_key = key;
            }
            Self::drum_start(c);
            c.sample = None;
            let (vel, force, var) = (
                c.drum.vel,
                vel_gain(c.vel, c.raw(param::VEL_AMP)),
                c.drum.var,
            );
            c.drum
                .timp
                .strike(ParamView::of::<Timpani>(&c.params), vel, force, var);
        } else if c.is_drum() {
            // 前の音が鳴っていれば、途切れるところをなめらかにする
            if c.stage != Stage::Idle {
                c.joint.splice = Splice::FromZero;
            }
            c.osc.phases = [0.0; MAX_VOICES];
            strike_phases(c.tone, &mut c.osc.phases);
            c.drum.filt.clear();
            c.drum.filt2.clear();
            c.drum.filt3.clear();
            Self::drum_start(c);
            // 録音に差し替えた音色なら、頭から鳴らす（`Arc` を複製するだけで確保はしない）
            c.sample = drum_slot(c.tone).and_then(|i| self.drum_samples[i].clone());
            if let Some(s) = &c.sample {
                let pitch = s.root_key.map_or(1.0, |root| {
                    m::exp2((key as f32 - root as f32 + c.cents_q8 as f32 / 25600.0) / 12.0) as f64
                });
                c.sample_pos = 0.0;
                c.sample_step = s.rate as f64 / self.sample_rate as f64 * pitch;
            }
            if matches!(c.tone, tone::KICK | tone::KICK808) {
                self.mixer.trigger_duck();
            }
        } else if c.level < 1e-3 {
            c.sample = None;
            // 無音からの発音では位相をそろえ、毎回同じ音にする（スーパーソウは `phase_mode` で変えられる）
            c.phase_seq = c.phase_seq.wrapping_add(1);
            let ctx = PhaseCtx {
                mode: c.raw(param::PHASE_MODE),
                params: &c.params,
                freq: key_freq(key, c.cents_q8),
                secs: c.phase_secs,
                seed: c.phase_seed,
                seq: c.phase_seq,
            };
            c.osc.start(c.tone, &ctx);
            c.layer.start();
            c.filter.clear();
            for f in c.formant.iter_mut().flatten() {
                f.clear();
            }
            c.body.clear();
        }
        if class.is_physical() {
            // 物理モデル：無音からなら遅延線を空にして鳴らし始め、鳴っている弦・管なら今の振動に重ねる
            // （弦は弾き直し、管は息を続ける）
            let e = Excite {
                freq: c.freq,
                vel: c.vel,
                fresh: c.level < 1e-3,
                seed: c.phase_seed,
            };
            c.phys.excite(class, MONO_SLOT, &e, &c.params, sr);
        }
        if class == ToneClass::Sampler {
            // 登録した録音を、音を鳴らすたびに頭（`smp_start`）から鳴らす。高さは鳴らしている間に追従させる
            // （`Arc` を複製するだけで確保はしない）
            load_sampler(&self.samples, c);
            if let Some(s) = &c.sample {
                c.sample_pos = s.data.len() as f64 * c.raw(param::SMP_START) as f64 / 100.0;
            }
        } else if !c.is_drum() {
            c.sample = None;
        }
        c.env.start(c.param(param::FATTACK));
        for (n, e) in c.menv.iter_mut().enumerate() {
            e.start(c.params[usize::from(MENV_PARAMS[n][0])] as f32);
        }
        c.mseg.start();
        if c.raw(param::STEP_KEY) > 0 {
            c.step_mod.restart();
        }
        c.counter = 0;
        c.mod_rand = c.mod_noise.next();
    }

    /// ドラム・ティンパニの叩き始め（共通の部分）：音量のエンベロープを減衰から始め、叩いた強さと
    /// 叩くたびのばらつき（`humanize` が 0 なら毎回同じ。シード固定の乱数）を決める。
    fn drum_start(c: &mut Channel) {
        c.level = 1.0;
        c.stage = Stage::Decay;
        c.env.t = 0.0;
        c.drum.choked = false;
        let humanize = c.param(param::HUMANIZE);
        c.drum.strike(c.vel, humanize, &mut c.humanize);
    }

    /// 和音。1 音目はトラックの発振器で `note_on` と同じに鳴らし、2 音目から先を
    /// 和音用の発振器で重ねる。`legato` なら（前の音を離していないので）エンベロープを始め直さず、
    /// 続く音は位相を戻さずに高さだけ変え、足した音・外した音は短い時間で音量を動かす。
    /// [`Synth::chord_on`] の本体で、層の下ごしらえ（`layer_keys`）の後に呼ぶ。
    pub(super) fn play_chord(&mut self, ch: usize, keys: &[u8], vel: u8, legato: bool) {
        let sr = self.sample_rate;
        let Some(c) = self.channels.get(ch) else {
            return;
        };
        if c.poly_mode() && !keys.is_empty() {
            self.poly_notes(ch, keys, vel, legato);
            return;
        }
        if c.is_drum() || keys.len() < 2 {
            // ドラムは音の高さで和音にしない（1 音目だけ鳴らす）
            if legato {
                self.note_off_now(ch);
            }
            if let Some(&k) = keys.first() {
                self.note_on_inner(ch, k, vel);
            }
            return;
        }
        // 無音から鳴らすなら、重ねる音もすぐに鳴らす（エンベロープが 0 から上がるので、つなぎ目はない）
        let from_silence = !legato && c.level < 1e-3;
        self.note_on_inner(ch, keys[0], vel);
        let Some(c) = self.channels.get_mut(ch) else {
            return;
        };
        let n = keys.len().min(POLYPHONY);
        let cents = c.cents_q8;
        let class = c.class();
        for (i, s) in c.chord.iter_mut().enumerate() {
            let Some(&key) = keys.get(i + 1).filter(|_| i + 1 < n) else {
                s.target = 0.0;
                continue;
            };
            let started = !s.is_active();
            if !s.is_active() {
                *s = ChordSlot::OFF;
                c.phase_seq = c.phase_seq.wrapping_add(1);
                let ctx = PhaseCtx {
                    // ほかの項目を書き換えている途中なので、`c.raw` ではなく配列の項目から直に読む
                    mode: c.params[usize::from(param::PHASE_MODE)],
                    params: &c.params,
                    freq: key_freq(key, cents),
                    secs: c.phase_secs,
                    seed: c.phase_seed,
                    seq: c.phase_seq,
                };
                s.osc.start(c.tone, &ctx);
                s.gain = if from_silence { 1.0 } else { 0.0 };
            }
            s.key = key;
            s.freq = key_freq(key, cents);
            s.target = 1.0;
            // サンプラー：つながない和音で続けた音も、単音の 1 音目と同じく録音を頭から鳴らし直す
            if class == ToneClass::Sampler && !legato {
                s.osc.smp_pos = -1.0;
            }
            // 物理モデル：新しく足した音は鳴らし始める。弦は、つながない和音で続けた音も弾き直す
            // （つないだ和音で鳴り続けている音は弾き直さない）。管は続けた音では息を続ける
            let restrike = class == ToneClass::String && !legato;
            if class.is_physical() && (started || restrike) {
                let e = Excite {
                    freq: s.freq,
                    vel: c.vel,
                    fresh: started,
                    seed: c.phase_seed,
                };
                c.phys.excite(class, chord_slot(i), &e, &c.params, sr);
            }
        }
        c.chord_active = c.chord.iter().any(|s| s.is_active());
    }

    /// 音を離す（[`Synth::note_off`] の本体。層の遅れを待った後）。
    pub(super) fn note_off_now(&mut self, ch: usize) {
        if let Some(c) = self.channels.get_mut(ch) {
            c.gate = false;
            if !c.is_drum() && c.stage != Stage::Idle {
                if c.poly.pedal && !c.poly.active {
                    // ダンパーペダルを踏んでいる：離した音を消さずに保ち、ペダルを上げたときに消す
                    c.poly.held = true;
                } else {
                    c.stage = Stage::Release;
                }
            }
            if c.poly.active {
                let pedal = c.poly.pedal;
                for v in &mut c.poly.voices {
                    v.release(pedal);
                }
            }
        }
    }
}
