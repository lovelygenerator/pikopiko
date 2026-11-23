//! トラック 1 つ分の状態（`Channel`）：パラメータ、発振器の位相、エンベロープ、フィルター、和音の音、
//! 音程のつなぎ、ドラムの録音の再生位置など。
//!
//! 音を作る処理は `voice.rs`（単音・ドラム）と `poly.rs`（和音）にあり、ここは状態とその小さな
//! 操作（音程の目標の設定、和音の片付けなど）だけを持つ。

use super::*;

#[derive(Clone)]
pub(super) struct Channel {
    /// `@wave` で書いた波形（`@13`・`%wt=8` で鳴らす。`Synth::set_wave`）。
    pub(super) wave: UserWave,
    pub(super) tone: u8,
    pub(super) key: u8,
    pub(super) vel: u8,
    /// 今の音程のずれ（セント × 256）。[`Synth::set_pitch`] の値へ `pitch_glide` でつないでいく途中の値。
    pub(super) cents_q8: i32,
    /// 音程のずれを小さな変化のときになめらかにつなぐ状態（[`PITCH_GLIDE_MAX_Q8`]）。
    pub(super) pitch_glide: PitchGlide,
    /// 基本の周波数(音程のずれを含む)。
    pub(super) freq: f32,
    pub(super) gate: bool,
    pub(super) stage: Stage,
    pub(super) level: f32,
    /// 音を鳴らしてからの時間（ドラムの音作りにも使う）と、フィルター・音程・FM のエンベロープ。
    pub(super) env: NoteEnv,
    /// 汎用のエンベロープ 1・2（`menv1_*`・`menv2_*`）。スロットのソースに選ばれたときだけ進める。
    pub(super) menv: [ModEnv; 2],
    /// ステップ変調（トラックの時間で回る）と多段エンベロープ（音ごとに始め直す）。スロットのソースに選ばれたときだけ進める。
    pub(super) step_mod: StepMod,
    pub(super) mseg: Mseg,
    /// 発振器の位相と状態（スーパーソウ・FM・2 つ目の発振器）。ドラムは `osc.phases` を音作りの作業用に使う。
    pub(super) osc: OscCore,
    /// ノイズの層（`noise`）の乱数と、明るさを下げるローパスの状態。ほかの乱数とは別の列なので、
    /// 使わない曲の音は変わらない。ポリフォニックでは乱数を共有し、ローパスだけ音ごとに持つ。
    pub(super) layer_noise: Noise,
    /// サブ発振器の位相と、ノイズの層の明るさのローパスの状態。
    pub(super) layer: LayerState,
    pub(super) noise: Noise,
    pub(super) lfo: Lfo,
    /// この1サンプルの LFO の値(-1〜1)。
    pub(super) lfo_value: f32,
    /// 2 つ目の LFO とその値。
    pub(super) lfo2: Lfo,
    pub(super) lfo2_value: f32,
    /// この 1 サンプルの変調。パンは `next` で使う。
    pub(super) mods: Mods,
    /// 直前に出した音(左右)。プチノイズ対策で、鳴らし直しの直前の音を引き継ぐのに使う。
    pub(super) last: [f32; 2],
    /// 鳴らし直しで途切れた音の残り(左右)。短い時間で 0 に戻しながら、新しい音に足す。
    pub(super) declick: [f32; 2],
    /// 次のサンプルで `last` を `declick` に引き継ぐ(音が途切れる操作をした)。
    pub(super) declick_pending: bool,
    /// 単音・パラフォニックの和音のフィルター。
    pub(super) filter: VoiceFilter,
    /// フォルマントのフィルター(左右 × 3 つ)。
    pub(super) formant: [[Svf; 3]; 2],
    /// フォルマントの係数を決めたか(使い始めにすぐ決める)。
    pub(super) formant_ready: bool,
    pub(super) drum_filt: Svf,
    /// ドラムの 2 つ目のフィルター（スネアのノイズの帯域を絞る・キックのクリックなど）。
    pub(super) drum_filt2: Svf,
    /// ドラムを叩いた強さ（`v` を 0〜1 にしたもの）。音量だけでなく明るさ・クリック・降下の深さに効かせる。
    pub(super) drum_vel: f32,
    /// 叩くたびのばらつき（−1〜1 の乱数に `humanize` を掛けたもの。0 のときは常に 0 で毎回同じ音）。
    pub(super) drum_var: [f32; 3],
    pub(super) counter: u32,
    /// パラメータの値（トラック単位のものだけを使う。番号はそのまま `param` の番号）。
    pub(super) params: [u32; param::COUNT],
    /// 和音の 2 音目から先（`POLYPHONY - 1` 音）。単音だけの曲では使わない。
    pub(super) chord: [ChordSlot; POLYPHONY - 1],
    /// `chord` に鳴っている（音量が動いている）音がある。
    pub(super) chord_active: bool,
    /// 胴の共鳴（`body`）。
    pub(super) body: BodyFilter,
    /// 1 音ずつの歪みを真空管風（`drive_type` = 2）にしたときに、直流を切るフィルター（左右）。
    pub(super) drive_dc: [drive::DcBlock; 2],
    /// 弓のノイズ（単音・パラフォニックの和音。ポリフォニックは音ごとに持つ）。
    pub(super) bow: BowNoise,
    /// ポリフォニック（`poly` 1）の音（[`POLY_VOICES`] 個）。単音・パラフォニックでは使わない。
    /// ヒープに置く：全部で 60 KB ほどあり、トラックごとの `Channel` に直に持つと、最適化しない
    /// ビルドでは作るときの写しでスタックを大きく使い、主スレッドのスタックが 1 MB の Windows で
    /// あふれやすい。確保するのは作るときだけで、音を作る途中では確保しない。
    pub(super) poly: Box<[PolyVoice]>,
    /// `poly` に鳴っている音がある（このトラックはポリフォニックで鳴らしている）。
    pub(super) poly_active: bool,
    /// ダンパーペダルを踏んでいる（`%pedal`）。踏んでいる間、離した音は消えずに鳴り続ける。
    pub(super) pedal: bool,
    /// 表情（`expr`）の音量の係数を、なめらかに動かした今の値（1 = 変えない）。
    /// `%expr=値,音長` は値を段で送ってくるので、そのまま掛けると段ごとに音量が跳ねる
    /// （ジッパーノイズ）。鳴っていない間に変えたときは、すぐにその値にする（[`Channel::set_expr`]）。
    pub(super) expr_gain: f32,
    /// 音の頭（ノートオン）があった。逆再生リバーブ（[`crate::synth::va::rrev`]）が次のフレームで読んで下ろす。
    pub(super) rrev_onset: bool,
    /// 重ねた音の大きさをそろえる係数（なめらかに動かす）。
    pub(super) poly_norm: f32,
    /// 使い回した音の途切れた分（左右）。短い時間で 0 に戻しながら足す。
    pub(super) poly_declick: [f32; 2],
    /// 鳴らした音の数え上げ（[`PolyVoice::age`]）。
    pub(super) poly_age: u32,
    /// `humanize` のばらつきを決める乱数（シード固定で毎回同じ）。
    pub(super) humanize: Noise,
    /// モジュレーションのソース「乱数」（`mod*_src` = 7）の乱数と、今の音の値（-1〜1）。
    /// 音を鳴らすたびに取り直す。`humanize` とは別の列なので、使わない曲の音は変わらない。
    pub(super) mod_noise: Noise,
    pub(super) mod_rand: f32,
    /// 鳴らしている録音のドラム（[`VaSynth::set_drum_sample`]）。合成のドラムの代わりに鳴らす。
    pub(super) sample: Option<DrumSample>,
    /// 録音の中の位置（元のフレーム単位）と、1 サンプルで進める量。
    pub(super) sample_pos: f64,
    pub(super) sample_step: f64,
    /// サンプラー（`@14`）：録音の元の高さ（Hz）。
    pub(super) sample_root_hz: f32,
}

impl Channel {
    pub(super) fn new(seed: u32) -> Self {
        let mut c = Channel {
            wave: UserWave::new(),
            tone: tone::SUPERSAW,
            key: 60,
            vel: 0,
            cents_q8: 0,
            pitch_glide: PitchGlide::default(),
            expr_gain: 1.0,
            rrev_onset: false,
            freq: 0.0,
            gate: false,
            stage: Stage::Idle,
            level: 0.0,
            env: NoteEnv::NEW,
            menv: [ModEnv::IDLE; 2],
            step_mod: StepMod::NEW,
            mseg: Mseg::NEW,
            osc: OscCore::NEW,
            layer_noise: Noise::new(seed ^ 0x4E4F_4953),
            layer: LayerState::NEW,
            noise: Noise::new(seed),
            lfo: Lfo::new(seed ^ 0x5EED_1F0A),
            lfo_value: 0.0,
            lfo2: Lfo::new(seed ^ 0x1F0A_2EED),
            lfo2_value: 0.0,
            mods: Mods::NONE,
            last: [0.0; 2],
            declick: [0.0; 2],
            declick_pending: false,
            filter: VoiceFilter::default(),
            formant: [[Svf::default(); 3]; 2],
            formant_ready: false,
            drum_filt: Svf::default(),
            drum_filt2: Svf::default(),
            drum_vel: 1.0,
            drum_var: [0.0; 3],
            counter: 0,
            params: [0; param::COUNT],
            chord: [ChordSlot::OFF; POLYPHONY - 1],
            chord_active: false,
            body: BodyFilter::default(),
            drive_dc: [drive::DcBlock::default(); 2],
            bow: BowNoise::new(seed ^ 0xB0B0_5EED),
            poly: (0..POLY_VOICES)
                .map(|i| {
                    PolyVoice::new(seed ^ 0xB0B0_5EED ^ (i as u32 + 1).wrapping_mul(0x9E37_79B9))
                })
                .collect(),
            poly_active: false,
            pedal: false,
            poly_norm: 1.0,
            poly_declick: [0.0; 2],
            poly_age: 0,
            humanize: Noise::new(seed ^ 0x4855_4D41),
            mod_noise: Noise::new(seed ^ 0x4D4F_4452),
            mod_rand: 0.0,
            sample: None,
            sample_pos: 0.0,
            sample_step: 0.0,
            sample_root_hz: 261.6,
        };
        for (i, v) in c.params.iter_mut().enumerate() {
            *v = PARAMS[i].default;
        }
        c
    }

    /// 音程のずれの目標を受け取る（[`Synth::set_pitch`]）。小さな変化はつなぎ始め、
    /// 大きな跳び・鳴っていない間の変化はすぐに変える。
    pub(super) fn set_pitch_target(&mut self, target: i32, sr: f32) {
        let g = &mut self.pitch_glide;
        let since = g.since as f32 / sr;
        g.since = 0;
        let silent = !self.gate && self.level < 1e-3;
        let delta = target - self.cents_q8;
        if silent || delta == 0 || delta.abs() > PITCH_GLIDE_MAX_Q8 {
            self.snap_pitch(target);
            return;
        }
        let secs = if (PITCH_GLIDE_MIN_SECS..=PITCH_GLIDE_MAX_SECS).contains(&since) {
            since
        } else {
            PITCH_GLIDE_SECS
        };
        g.start = self.cents_q8;
        g.target = target;
        g.len = ((secs * sr) as u32).max(1);
        g.pos = 0;
    }

    /// 音程のずれを今すぐ目標の値にする（つないでいる途中なら打ち切る）。
    pub(super) fn snap_pitch(&mut self, target: i32) {
        let g = &mut self.pitch_glide;
        g.target = target;
        g.len = 0;
        g.pos = 0;
        if self.cents_q8 != target {
            self.cents_q8 = target;
            self.update_freq();
        }
    }

    /// 1 サンプル進める。つないでいる途中なら [`PITCH_GLIDE_UPDATE`] サンプルごとに周波数を求め直す。
    /// 整数で内分するので、どの環境でも同じ値になる。
    pub(super) fn advance_pitch(&mut self) {
        let g = &mut self.pitch_glide;
        g.since = g.since.saturating_add(1);
        if g.len == 0 {
            return;
        }
        g.pos += 1;
        if g.pos >= g.len {
            let target = g.target;
            g.len = 0;
            self.cents_q8 = target;
            self.update_freq();
        } else if g.pos % PITCH_GLIDE_UPDATE == 0 {
            let q = g.start as i64 + (g.target - g.start) as i64 * g.pos as i64 / g.len as i64;
            self.cents_q8 = q as i32;
            self.update_freq();
        }
    }

    /// 表情（`expr`、0〜100）を受け取る。鳴っていなければ音量の係数をすぐその値にし
    /// （次の音の頭からその大きさで鳴らす）、鳴っていればなめらかに近づける（[`expr_gain_target`]）。
    pub(super) fn set_expr(&mut self, value: u32) {
        let silent = !self.gate && self.level < 1e-3 && !self.poly.iter().any(|v| v.is_active());
        if silent {
            self.expr_gain = expr_gain_target(value as f32);
        }
    }

    pub(super) fn is_drum(&self) -> bool {
        matches!(
            self.tone,
            tone::KICK
                | tone::CLAP
                | tone::HAT
                | tone::SNARE
                | tone::TOM
                | tone::CYMBAL
                | tone::KICK808
        )
    }

    pub(super) fn update_freq(&mut self) {
        self.freq = key_freq(self.key, self.cents_q8);
        if self.poly_active {
            for v in &mut self.poly {
                if v.is_active() {
                    v.freq = key_freq(v.key, self.cents_q8);
                }
            }
        }
        if self.chord_active {
            for s in &mut self.chord {
                if s.is_active() {
                    s.freq = key_freq(s.key, self.cents_q8);
                }
            }
        }
    }

    /// 和音の音をすべて止める（余韻が終わったとき）。
    pub(super) fn clear_chord(&mut self) {
        if self.chord_active {
            self.chord = [ChordSlot::OFF; POLYPHONY - 1];
            self.chord_active = false;
        }
    }

    /// ダンパーペダルを踏む・上げる（`%pedal`）。上げたとき、ペダルで保っていた音を離す。
    pub(super) fn set_pedal(&mut self, on: bool) {
        if self.pedal && !on {
            for v in &mut self.poly {
                v.undamp();
            }
        }
        self.pedal = on;
    }

    pub(super) fn param(&self, i: u8) -> f32 {
        self.params[i as usize] as f32
    }

    /// 今、鍵を押さえている音（鳴り始める前・離した後のペダルで鳴らしているだけの音は含まない）の
    /// 弦（A0 = 鍵 21 から C8 = 鍵 108）のビット列。共鳴でダンパーが上がっている弦を決めるのに使う。
    pub(super) fn held_strings(&self) -> u128 {
        let bit = |key: u8| -> u128 {
            if (21..=108).contains(&key) {
                1u128 << (key - 21)
            } else {
                0
            }
        };
        if self.poly_active {
            self.poly
                .iter()
                .filter(|v| v.gate && v.delay == 0 && v.stage != Stage::Idle)
                .fold(0, |m, v| m | bit(v.key))
        } else if self.gate {
            bit(self.key)
        } else {
            0
        }
    }

    /// 2 ページ目（256 番以降）のパラメータの値。
    pub(super) fn param_hi(&self, i: u16) -> f32 {
        self.params[usize::from(i)] as f32
    }
}

/// 表情（`expr`、0〜100）の音量の係数。100 で 1（変えない）、50 で約 -12dB、0 で無音。
///
/// 2 乗にしたのは、耳に近い変わり方（弱いほうで細かく動かせる）にするためで、MIDI の
/// エクスプレッション（CC11）をつまみで動かしたときの感じに合わせた。
pub(super) fn expr_gain_target(expr: f32) -> f32 {
    let e = expr / 100.0;
    e * e
}

#[cfg(all(test, target_pointer_width = "64"))]
mod size_tests {
    //! 状態の大きさの見張り。
    //!
    //! 何のためにあるか：`Channel` はトラックごとに `Vec` に並べるが、作るときは一度スタックに置かれる。
    //! 最適化しないビルドでは写しが何重にもでき、主スレッドのスタックが 1 MB の Windows ではあふれやすい
    //! （ポリフォニックの音 `poly` をヒープに移したのはこのため）。発振器やエンベロープの状態を構造体に
    //! 切り出す・まとめるときに、気づかないうちに大きくならないよう、今の大きさを上限にしておく。
    //!
    //! 上限を超えたら：わざと大きくしたのなら、最適化しないビルド（`cargo run` の既定）で Windows の
    //! 主スレッドから `VaSynth::new` を呼んで動くことを確かめてから、値を上げる。小さくなったときは
    //! 値を下げて、上限を今の大きさに合わせ直す。
    use super::*;

    /// 各状態の大きさの上限（バイト、64 ビットの機種。32 ビットではポインターが小さいので測らない）。
    const CHANNEL_MAX: usize = 30_512; // `stut_dot`・`fshift_fb` のパラメータ 2 個の分で 16 バイト（ほかに `gate_hold`・`step_key`）増えた。`@wave` の波形（`UserWave`、中身はヒープ）の分で 24 バイト、パラメータ 3 個（スタッター）の分で 16 バイト増えた
    const CHORD_SLOT_MAX: usize = 3_480;
    const POLY_VOICE_MAX: usize = 3_952; // 音ごとの多段エンベロープ（`Mseg`）の分で 24 バイト増えた

    #[test]
    fn state_sizes_do_not_grow_silently() {
        let sizes = [
            ("Channel", core::mem::size_of::<Channel>(), CHANNEL_MAX),
            (
                "ChordSlot",
                core::mem::size_of::<ChordSlot>(),
                CHORD_SLOT_MAX,
            ),
            (
                "PolyVoice",
                core::mem::size_of::<PolyVoice>(),
                POLY_VOICE_MAX,
            ),
        ];
        for (name, size, max) in sizes {
            assert!(size <= max, "{name} が {size} バイトになった（上限 {max}）");
        }
    }
}
