//! 1 トラックの音を 1 サンプル作る処理：`VaSynth::voice`（音量・LFO・つなぎを含む入口）、
//! `voice_raw`（発振器 → フィルター。変調の準備・音量のエンベロープ・録音の再生・和音の 2 音目から先は
//! `mono.rs`、ドラムの合成は `drums.rs` を呼ぶ）、`shape`（フォルマント → 胴の共鳴 →
//! 歪みの、単音とポリフォニックで共有する音作り）。
//!
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。

use super::*;

/// 鳴らし直しのときの、直前の音と新しい音のつなぎ方（[`Joint::splice`]）。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Splice {
    /// つながない（鳴らし直していない）。
    #[default]
    None,
    /// 直前の音をそのまま引き継ぐ。新しい音が 0 から始まるとき（ドラムの叩き直し・音色の切り替え）。
    /// 新しい音の出だしには触らないので、アタックの鋭さが残る。
    FromZero,
    /// 直前の音と新しい音の差だけを引き継ぐ。発振器が続いたまま、音量・変調・フィルターの値が一度に
    /// 変わるとき（メロディの音を続けて弾く、ポリフォニックで余韻の上に次の音を鳴らす、音の枠を使い回す）。
    /// 何が跳んでも出力は必ずつながり、跳ばなければ何も足さないのとほぼ同じ。
    Continue,
}

/// 音のつなぎ目：直前に出した音を覚えておき、鳴らし直しで値が跳ぶところを、短い時間（`DECLICK_SECS`）で消える
/// 差を足してつなぐ。
///
/// 何のためにあるか：同じしくみを 2 か所で使う。トラックの音の出口（[`Channel::joint`]）と、ポリフォニックの音を
/// 足した所（`PolyState::joint`）。後者が要るのは、すぐ後ろに胴の共鳴・フォルマント・歪みがあり、跳びを通してからでは
/// 響きになって残り、出口ではつなぎ切れないため。
///
/// 約束：確保しない。鳴らし直しがなく `rest` が 0 なら、音を 1 サンプルも変えない。
#[derive(Clone, Copy, Default)]
pub(super) struct Joint {
    /// 次のサンプルでのつなぎ方。
    pub(super) splice: Splice,
    /// 直前までに出した 3 つの音（新しい順、左右）。続きの傾きを見積もる。
    last: [[f32; 2]; 3],
    /// 足している差の残り（左右）。
    rest: [f32; 2],
    /// `rest` が追いかける値。差から始めて 0 に戻すので、`rest` は水平に出て滑らかに消える（すぐに戻し始めると、
    /// 低い音では傾きの折れが小さなクリックに聞こえる）。`Splice::FromZero` では 0 から始め、`rest` をすぐに戻す。
    lead: [f32; 2],
}

impl Joint {
    /// 鳴っている音に続けて弾くときのつなぎを頼む。もうほかのつなぎ方を頼んでいれば変えない。
    pub(super) fn continue_note(&mut self) {
        if self.splice == Splice::None {
            self.splice = Splice::Continue;
        }
    }

    /// これから入る音の大きさの単位が `k` 倍に変わるとき、覚えている値を合わせる。
    pub(super) fn rescale(&mut self, k: f32) {
        for x in self
            .last
            .iter_mut()
            .flatten()
            .chain(&mut self.rest)
            .chain(&mut self.lead)
        {
            *x *= k;
        }
    }

    /// つなぐものがない（休んでいるトラックの計算を省いてよい）。
    pub(super) fn is_still(&self) -> bool {
        self.splice == Splice::None && self.rest == [0.0; 2]
    }

    /// 1 サンプルの音 `out` をつなぐ。`k` は差を 0 に戻す係数。
    #[inline(always)]
    pub(super) fn apply(&mut self, out: &mut [f32; 2], k: f32) {
        match core::mem::take(&mut self.splice) {
            Splice::None => {}
            Splice::FromZero => (self.rest, self.lead) = (self.last[0], [0.0; 2]),
            Splice::Continue => {
                for (i, d) in self.rest.iter_mut().enumerate() {
                    let [a, b, c] = self.last.map(|x| x[i]);
                    // 続きの見積もり：傾きを延ばす。直前で傾きが急に変わった所（のこぎり波の角など）では
                    // 延ばすと大きく外れるので、直前の値を保つ
                    let slope = a - b;
                    let steady = slope.abs() <= 2.0 * (b - c).abs();
                    *d = if steady { a + slope } else { a } - out[i];
                }
                self.lead = self.rest;
            }
        }
        if self.rest != [0.0; 2] {
            for ((o, d), lead) in out.iter_mut().zip(&mut self.rest).zip(&mut self.lead) {
                *o += *d;
                *lead -= *lead * (2.0 * k);
                *d += (*lead - *d) * if *lead == 0.0 { k } else { 2.0 * k };
                if d.abs() < 1e-6 && lead.abs() < 1e-6 {
                    (*d, *lead) = (0.0, 0.0);
                }
            }
        }
        self.last = [*out, self.last[0], self.last[1]];
    }
}

impl VaSynth {
    /// 1チャンネルぶんの1サンプル(左右)。サイドチェインとパンをかける前の音。
    /// 鳴らし直しで波形が途切れる・跳ぶ(プチノイズになる)ところは、[`Joint`] でつなぎ目をなめらかにする。
    ///
    /// サンプルごと・トラックごとに呼ぶので、呼び出しの出入り（レジスタの退避・大きな構造体の受け渡し）を
    /// 省くために呼ぶ側へ展開する（`voice_raw` も同じ）。音色を足して本体が大きくなっても展開されるよう、
    /// `inline(always)` にしている。
    #[inline(always)]
    pub(super) fn voice(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> [f32; 2] {
        let mut out = Self::voice_raw(c, sr, bpm, k);
        c.joint.apply(&mut out, k.declick);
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
        // 弓で弾く弦楽器の音作り（`violin.rs`）：弓の位置 → 弓を緩める・圧の揺らぎ → 細かい胴 → 共鳴弦
        let bow_pos = c.param(param::BOW_POS) / 100.0;
        if bow_pos > 0.0 {
            // ポリフォニック（アンサンブル）では `c.freq` を更新しないので、最後に弾いた鍵から求める
            let freq = key_freq(c.key, c.cents_q8) * c.glide_k;
            (l, r) = c.bow.body.comb(l, r, bow_pos, freq, sr);
        }
        if c.bow.dip_w > 0.0 {
            let g = m::exp2(-c.bow.dip_w * c.legato_glide.dip_db / 6.02);
            l *= g;
            r *= g;
        }
        if c.bow.drift_gain != 1.0 {
            l *= c.bow.drift_gain;
            r *= c.bow.drift_gain;
        }
        let vbody = c.param(param::VBODY) / 100.0;
        let shift = c.raw(param::BODY_SHIFT);
        if vbody > 0.0 {
            (l, r) = c.bow.body.body(l, r, vbody, shift, sr);
        }
        let symp = c.param(param::SYMP) / 100.0;
        if symp > 0.0 {
            (l, r) = c.bow.body.symp(l, r, symp, shift, sr);
        }
        let body = c.param(param::BODY) / 100.0;
        if body > 0.0 {
            let shift = c.raw(param::BODY_SHIFT);
            let kind = c.raw(param::BODY_TYPE);
            (l, r) = c.body.process(l, r, body, shift, kind, sr);
        }
        let drive = c.param(param::DRIVE);
        if drive > 0.0 {
            let k = 1.0 + drive / 10.0;
            // 歪ませても音量が上がりすぎないよう、少し戻す
            let back = 1.0 / (1.0 + drive / 60.0);
            let kind = c.raw(param::DRIVE_TYPE);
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

    /// スロットのソースの今の値（添字は [`src`]）。音量・フィルター・汎用（`menv1_*`・`menv2_*`）の
    /// エンベロープと多段エンベロープは、単音・パラフォニックの形ではトラックに 1 つずつ持つ。
    /// ポリフォニックでは音ごとに持って `poly_raw` で音ごとに足すので、ここでは 0 にする。
    pub(super) fn mod_sources(c: &Channel, vel: f32) -> [f32; MOD_SRCS] {
        let mut v = [0.0; MOD_SRCS];
        v[src::LFO1] = c.lfo_value;
        v[src::LFO2] = c.lfo2_value;
        if c.poly.active {
            // 音ごとに始める LFO（`lfo_key` 1）は、スロットのソースとしても音ごとの値を `poly_raw` で足す
            let per_voice = Mods::per_voice_lfos(ParamView::of::<ModMatrix>(&c.params));
            for (n, id) in [src::LFO1, src::LFO2].into_iter().enumerate() {
                if per_voice & (1 << n) != 0 {
                    v[id] = 0.0;
                }
            }
        }
        if !c.poly.active {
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
    ///
    /// 金管・弓の奏法は `articulation.rs` のフックで掛け、使っている印（[`Channel::extras`]）があるときだけ
    /// 計算する。印がなければ計算しても音は変わらない（量が 0）ので、飛ばしても同じ音になる。
    #[inline(always)]
    pub(super) fn voice_raw(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> [f32; 2] {
        let mut md = Self::run_mods(c, sr, bpm, k);
        c.glide_k = c.legato_glide.step();
        // 移り目で弓を緩める（`glide_dip`）：音量は `shape` で下げ、明るさはカットオフを下げる
        c.bow.dip_w = c.legato_glide.step_dip();
        if c.bow.dip_w > 0.0 {
            md.on |= 1 << LFO_CUTOFF;
            md.sum[LFO_CUTOFF] -= c.bow.dip_w * c.legato_glide.dip_db * GLIDE_DIP_CUTOFF;
        }
        // 奏法（`articulation.rs`）：1 サンプルぶんの値を読み、変調の後のフック（弓の圧の揺らぎなど）を掛ける
        let af = art_frames(c);
        art_pre_mods(c, &af, &mut md, sr);
        if c.poly.active {
            return Self::poly_raw(c, md, &af, sr, bpm, k);
        }
        let bow_on = c.extras & extra::BOW != 0;
        if c.stage == Stage::Idle {
            // 共鳴弦（`symp`）は、弾いた音が消えた後も響きが消えるまで鳴らす
            let symp = if bow_on {
                c.param(param::SYMP) / 100.0
            } else {
                0.0
            };
            if symp > 0.0 && c.bow.body.symp_rings() {
                let shift = c.raw(param::BODY_SHIFT);
                let (l, r) = c.bow.body.symp(0.0, 0.0, symp, shift, sr);
                return [l, r];
            }
            return [0.0, 0.0];
        }
        let dt_s = 1.0 / sr;
        c.env.t += dt_s;

        Self::step_amp(c, sr);
        let gate = c.gate;
        c.env.fenv.step(
            &c.memo
                .fenv
                .filter(ParamView::of::<FilterEnv>(&c.params), sr),
            gate,
        );

        // 発振器の高さの倍率（LFO と音程のエンベロープ）。和音の音にも同じに掛ける
        let mut pitch_k = lfo_pitch_k(&md);
        let penv = c.param(param::PENV) - 48.0;
        if penv != 0.0 {
            pitch_k *= m::exp2(penv * c.env.penv / 12.0);
            c.env.penv -= c.env.penv * c.memo.penv.get(c.param(param::PDECAY) * 0.01 / 4.0, sr);
        }
        // 奏法：離した後の音程と音量（フォール・ドゥイットなど）
        let released = c.stage == Stage::Release;
        let (fall_k, fall_gain) = art_release(&mut voice_parts!(mono c), &af, released, sr);
        pitch_k *= fall_k * c.glide_k;
        let freq = c.freq * pitch_k;
        if tone_def(c.tone).osc.uses_fm_pair() {
            let amount = c.param(param::FM_ENV);
            if amount > 0.0 {
                md.fm_env = amount / 10.0 * c.env.fm_env;
                c.env.fm_env -=
                    c.env.fm_env * c.memo.fm.get(c.param(param::FM_DECAY) * 0.01 / 4.0, sr);
            }
        }
        let dt = (freq / sr).min(0.49);
        let class = c.class();
        let drum = class.is_drum();
        let (mut l, mut r): (f32, f32) = match class {
            _ if c.sample.is_some() => Self::sample_osc(c, freq, sr),
            // 旋律の発振器・ノイズ・物理モデル（`pipeline.rs`）。離すと弦はダンパーで止まり、管は息を止める
            ToneClass::Melodic
            | ToneClass::Noise
            | ToneClass::String
            | ToneClass::Tube
            | ToneClass::Reed => {
                let n = NoteSrc {
                    osc: &mut c.osc,
                    slot: MONO_SLOT,
                    freq,
                    dt,
                    on: c.gate,
                };
                track_ctx!(c, class, sr).source(n, &md, NoiseMode::Play)
            }
            // ドラム（合成）。1 つずつの式は `drum_raw`（`drums.rs`）。録音のないサンプラー・知らない番号は無音
            ToneClass::Drum | ToneClass::Timpani | ToneClass::Sampler | ToneClass::Other => {
                Self::drum_raw(c, freq, sr)
            }
        };

        // 層（`pipeline.rs`）：2 つ目の発振器 → ノイズの層。ドラムには重ねない（ノイズの層は和音の音ごとには重ねない）
        let osc2 = c.raw(param::OSC2);
        if !drum {
            let noise_on = c.raw(param::NOISE_AMT) > 0 || md.has(LFO_NOISE);
            let mut v = voice_parts!(mono c);
            (l, r) = track_ctx!(c, class, sr).layers(&mut v, (l, r), dt, &md, osc2, noise_on);
        }

        // 和音の 2 音目から先。発振器だけを足し、エンベロープ・フィルターは共有する
        if c.chord_active && !drum {
            (l, r) = Self::add_chord(c, &md, pitch_k, osc2, dt_s, sr, l, r);
        }

        // 奏法（`pipeline.rs`）：源に足す音（弓のノイズなど。ドラムには足さない）→ フィルターの前（ブラッシーなど）。
        // 吹く強さは音量のエンベロープ × v × expr
        let t = c.env.t;
        let (level, vel) = (c.level, c.vel);
        let expr = c.param(param::EXPR).min(100.0) / 100.0;
        let target = || level * (vel.min(15) as f32 / 15.0) * expr;
        let mut v = voice_parts!(mono c);
        let mut tc = track_ctx!(c, class, sr);
        (l, r) = tc.articulate(&mut v, &af, !drum, t, target, (l, r), &mut md);

        // フィルター（係数は数サンプルおきに求め直す）
        let update = c.counter % FILTER_UPDATE == 0;
        c.counter = c.counter.wrapping_add(1);
        let note = NoteClock {
            freq: c.freq,
            age: c.env.t,
            string: class == ToneClass::String,
            soft_source: tone_def(c.tone).osc.softens_at_source(),
            drum: class.is_drum(),
        };
        let fenv = c.env.fenv.value;
        let mut v = voice_parts!(mono c);
        (l, r) = track_ctx!(c, class, sr).filter(&mut v, update, fenv, vel, note, &md, (l, r));
        (l, r) = Self::shape(c, &md, l, r, sr);
        // 奏法：共有の音作りの後（金管のミュートなど）
        (l, r) = art_post_shape(c, &af, (l, r), sr);
        let sub = c.param(param::SUB);
        if sub > 0.0 && has_sub_tone(c.tone) {
            let v = m::sin(c.layer.sub_phase * core::f32::consts::TAU) * sub / 100.0;
            dsp::advance(&mut c.layer.sub_phase, (dt * 0.5).min(0.49));
            l += v;
            r += v;
        }

        // ティンパニは強さを打つ力に入れてあるので、出力には掛けない（ロールで余韻の音量が跳ばない）
        let vg = if class == ToneClass::Timpani {
            Timpani::output_gain()
        } else {
            vel_gain(c.vel, c.raw(param::VEL_AMP))
        };
        let g = final_gain(c.level * vg, c, &md) * fall_gain;
        [l * g, r * g]
    }
}
