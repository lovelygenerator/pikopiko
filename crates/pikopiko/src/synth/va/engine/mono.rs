//! 単音（とパラフォニック）の音作りの部品：変調の準備、音量のエンベロープ、録音の再生、和音の 2 音目から先。
//! `voice.rs` の `voice_raw` が順に呼ぶ。計算の順は 1 つの関数に書いていたときと同じで、音は変わらない
//! （`tests/va/determinism.rs` が見張る）。
//!
//! オーディオスレッドから毎サンプル呼ばれるので、メモリを確保しない（`tests/realtime.rs`）。

use super::*;

/// チョーク（`%choke`）で止めるときの減衰の時定数（秒）。5 倍の約 13ms で -43dB まで下がり、ハイハットのチョークらしく
/// すぐ止まる。一瞬で 0 にしないのは、段差がプチノイズになるため。
const CHOKE_SECS: f32 = 0.0025;

impl VaSynth {
    /// LFO とモジュレーションのスロットを 1 サンプル進め、この 1 サンプルの変調 [`Mods`] を作って
    /// `c.mods` にも置く。LFO は鳴っていなくても回し続ける。
    #[inline(always)]
    pub(super) fn run_mods(c: &mut Channel, sr: f32, bpm: f32, k: &Smoothing) -> Mods {
        // LFO は鳴っていなくても回し続ける(lfo_key が 0 なら、曲の頭からの拍に合う)
        let need1 = Self::lfo_needed(ParamView::of::<ModMatrix>(&c.params), 0);
        let need2 = Self::lfo_needed(ParamView::of::<ModMatrix>(&c.params), 1);
        c.lfo_value = Self::run_lfo(
            &mut c.lfo,
            c.lfo_value,
            ParamView::of::<ModMatrix>(&c.params),
            &LFOS[0],
            sr,
            bpm,
            k,
            need1,
        );
        c.lfo2_value = Self::run_lfo(
            &mut c.lfo2,
            c.lfo2_value,
            ParamView::of::<ModMatrix>(&c.params),
            &LFOS[1],
            sr,
            bpm,
            k,
            need2,
        );
        // ポリフォニックでは、音ごとに始める LFO（`lfo_key` 1）は音ごとに持って `poly_raw` で足す
        let skip = if c.poly.active {
            Mods::per_voice_lfos(ParamView::of::<ModMatrix>(&c.params))
        } else {
            0
        };
        let mut md = Mods::new_except(
            ParamView::of::<ModMatrix>(&c.params),
            [c.lfo_value, c.lfo2_value],
            c.env.t,
            skip,
        );
        md.sr = sr;
        md.vel = if c.vel == 0 {
            1.0
        } else {
            (c.vel as f32 / 15.0).min(1.0)
        };
        if Mods::slots_used(ParamView::of::<ModMatrix>(&c.params)) {
            // モジュレーションのスロット（`mod1_*`〜`mod4_*`）。使っていなければ計算しない
            if !c.poly.active {
                // 汎用のエンベロープは、スロットのソースに選ばれているものだけ進める
                // （ポリフォニックでは音ごとに持ち、`poly_raw` で進める）
                for n in 0..2 {
                    if Mods::menv_used(ParamView::of::<ModMatrix>(&c.params), n) {
                        let rates =
                            c.memo.menv[n].general(ParamView::of::<GeneralEnv>(&c.params), n, sr);
                        c.menv[n].step(&rates, c.gate);
                    }
                }
            }
            if Mods::source_used(ParamView::of::<ModMatrix>(&c.params), src::STEP) {
                c.step_mod
                    .step(ParamView::of::<SeqMods>(&c.params), sr, bpm);
            }
            if !c.poly.active && Mods::source_used(ParamView::of::<ModMatrix>(&c.params), src::MSEG)
            {
                c.mseg.step(ParamView::of::<SeqMods>(&c.params), sr);
            }
            let values = Self::mod_sources(c, md.vel);
            md.apply_slots(ParamView::of::<ModMatrix>(&c.params), &values);
        }
        if Mods::macros_used(ParamView::of::<ModMatrix>(&c.params)) {
            // マクロのつまみ（`macro1`〜`macro3`）。0 のあいだは計算しない
            md.apply_macros(ParamView::of::<ModMatrix>(&c.params));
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
                // 録音のドラムはエンベロープを使わず、最後まで鳴らす（終わりは `sample_osc` が Idle にする）。
                // チョークで止めるときだけ、合成のドラムと同じ速さで 0 へ向かう
                if c.drum.choked {
                    c.level -= c.level * c.memo.choke.get(CHOKE_SECS, sr);
                    if c.level < 1e-4 {
                        c.stage = Stage::Idle;
                    }
                } else {
                    c.level = 1.0;
                }
            }
            Stage::Decay if c.class() == ToneClass::Timpani => {
                // ティンパニは共振器が自分で減衰する。音量のエンベロープは掛けず、鳴り終わったら止める
                c.level = 1.0;
                if c.env.t > 0.05 && c.drum.timp.quiet() {
                    c.stage = Stage::Idle;
                    c.drum.timp_key = u8::MAX;
                }
            }
            Stage::Decay if c.is_drum() => {
                // ドラムは音量が 0 へ向かって落ちる（持続はない）
                let k = env_coef(
                    ParamView::of::<AmpEnv>(&c.params),
                    param::DECAY,
                    c.vel,
                    false,
                    sr,
                    &mut c.memo.amp.decay,
                );
                // チョーク（`%choke`）で止めるときは、`decay` より速ければ約 10ms で 0 へ向かう
                let k = if c.drum.choked {
                    k.max(c.memo.choke.get(CHOKE_SECS, sr))
                } else {
                    k
                };
                c.level -= c.level * k;
                if c.level < 1e-4 {
                    c.stage = Stage::Idle;
                }
            }
            _ => {
                let string = c.class() == ToneClass::String;
                // 鳴っている音に続けて弾くと、途中の大きさから立ち上がる。すぐ最大にすると段差になるので、
                // 短い時間で上げる。無音からなら、アタックの鋭さを残すためすぐ最大にする
                let min_attack = if c.level < 1e-3 { 0.0 } else { CHORD_FADE_SECS };
                if amp_advance(
                    &mut c.stage,
                    &mut c.level,
                    ParamView::of::<AmpEnv>(&c.params),
                    c.vel,
                    string,
                    sr,
                    min_attack,
                    &mut c.memo.amp,
                ) {
                    c.clear_chord();
                }
            }
        }
    }

    /// 単音の 1 音目の録音（サンプラー・ドラムの差し替え）を 1 サンプル再生する。音の高さに追従し、
    /// ループなら頭へ戻る。最後まで読んだら `Idle`。和音の 2 音目から先とポリフォニックの音は、
    /// 同じ読み方（`read_sample`）を音ごとの位置で `TrackCtx::source` が行う。
    #[inline(always)]
    pub(super) fn sample_osc(c: &mut Channel, freq: f32, sr: f32) -> (f32, f32) {
        let sampler = c.class() == ToneClass::Sampler;
        if sampler {
            // 音程のずれ・ビブラートにも追従する（元の高さとの比で、再生の速さを決める）
            if let Some(s) = &c.sample {
                c.sample_step = s.rate as f64 / sr as f64 * (freq / c.sample_root_hz) as f64;
            }
        }
        let v = match &c.sample {
            Some(s) => {
                let range = SampleRange {
                    looped: sampler && c.raw(param::SMP_LOOP) > 0,
                    cut: sampler && c.raw(param::SMP_END) < 100,
                    start: c.raw(param::SMP_START),
                    end: c.raw(param::SMP_END),
                    loops: sampler,
                };
                let (v, ended) = read_sample(s, &range, &mut c.sample_pos);
                if ended {
                    c.stage = Stage::Idle;
                    c.level = 0.0;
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
    // 毎サンプル呼ぶ内側の関数で、呼ぶ側が求めた値（音程の倍率・2 つ目の発振器・時間の刻み・左右の途中の値）を
    // そのまま受け取る。1 つの構造体に包むと呼ぶたびに組み立てるだけなので、引数のまま渡す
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
        let gate = c.gate;
        let class = c.class();
        let mut src = track_ctx!(c, class, sr);
        for (i, s) in c.chord.iter_mut().enumerate() {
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
            // 外した音（`target` 0）は、弦はダンパーで止め、管は息を止める
            let n = NoteSrc {
                osc: &mut s.osc,
                slot: chord_slot(i),
                freq: s.freq * pitch_k,
                dt: dti,
                on: gate && s.target > 0.0,
            };
            let base = src.source(n, md, NoiseMode::Silent);
            let (sl, sr2) = add_osc2(
                src.tone,
                ParamView::of::<Osc2Layer>(src.params),
                &mut s.osc.osc2,
                dti,
                md,
                osc2,
                base,
            );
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
