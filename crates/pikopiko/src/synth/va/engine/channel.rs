//! トラック 1 つ分の状態（`Channel`）：パラメータ、発振器の位相、エンベロープ、フィルター、和音の音、
//! 音程のつなぎ、ドラムの録音の再生位置など。
//!
//! 音を作る処理は `voice.rs`（単音・ドラム）と `poly.rs`（和音）にあり、ここは状態とその小さな
//! 操作（音程の目標の設定、和音の片付けなど）だけを持つ。

use super::*;

#[derive(Clone)]
pub(super) struct Channel {
    /// 使っている奏法の印（[`extra`]）。パラメータを書くたびに [`Channel::refresh_extras`] で決め直し、
    /// 使わない奏法の計算をサンプルごとに通らないようにする（使わない曲を遅くしないため）。
    pub(super) extras: u8,
    /// 今の音色の分類（`tone_class(tone)` の写し）。サンプルごとに何度も引くので、音色を変えたとき
    /// （[`Channel::set_tone`]）にだけ決める。
    tone_class: ToneClass,
    /// `@wave` で書いた波形（`@13`・`%wt=8` で鳴らす。`Synth::set_wave`）。
    pub(super) wave: UserWave,
    /// `#wavetable` で取り込んだ表（`%wt=9`・`%wt_slot`）。音源で 1 つ作り、どのチャンネルも同じものを指す。
    pub(super) imported: Option<std::sync::Arc<wtimport::Slots>>,
    /// 物理モデル（弦 `@17`・管 `@18`・リード `@26`）の状態（`physical.rs`）。曲の中でその音色を選ぶトラックにだけ、
    /// 音源を作るときに確保する（確保していないトラックで選ぶと無音）。
    pub(super) phys: Physical,
    pub(super) tone: u8,
    pub(super) key: u8,
    pub(super) vel: u8,
    /// 今の音程のずれ（セント × 256）。[`Synth::set_pitch`] の値へ `pitch_glide` でつないでいく途中の値。
    pub(super) cents_q8: i32,
    /// 音程のずれを小さな変化のときになめらかにつなぐ状態（[`PITCH_GLIDE_MAX_Q8`]）。
    pub(super) pitch_glide: PitchGlide,
    /// つないだ音で高さが変わるときの滑らせ方（`glide`）と、このサンプルの倍率（`voice_raw` が決める）。
    pub(super) legato_glide: LegatoGlide,
    pub(super) glide_k: f32,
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
    /// トラックの音の出口のつなぎ目（プチノイズ対策）。
    pub(super) joint: Joint,
    /// 単音・パラフォニックの和音のフィルター。
    pub(super) filter: VoiceFilter,
    /// フォルマントのフィルター(左右 × 3 つ)。
    pub(super) formant: [[Svf; 3]; 2],
    /// フォルマントの係数を決めたか(使い始めにすぐ決める)。
    pub(super) formant_ready: bool,
    /// ドラム（`@5`〜`@11`・`@21`〜`@25`）とティンパニ（`@19`）の状態（`drums.rs`）。
    pub(super) drum: DrumState,
    /// 金管の奏法の状態（`brass.rs`）。
    pub(super) brass: BrassPlay,
    /// 弓で弾く弦楽器の状態（`violin.rs`・`strings.rs`）。
    pub(super) bow: BowPlay,
    /// ポリフォニック（`%poly=1`・アンサンブル）の音とその管理（`poly.rs`）。単音・パラフォニックでは使わない。
    pub(super) poly: PolyState,
    pub(super) counter: u32,
    /// スーパーソウの発音ごとの位相（`phase_mode`）：トラックのシード・何音目か・発音の時点の曲の経過秒。
    pub(super) phase_seed: u32,
    pub(super) phase_seq: u32,
    pub(super) phase_secs: f64,
    /// スーパーソウ・ウェーブテーブルのユニゾンの声ごとの表（`uni_curve`・`uni_blend` 込み。求め直しを避ける）。
    pub(super) uni: UniCache,
    /// パラメータの値（トラック単位のものだけを使う。番号はそのまま `param` の番号）。
    pub(super) params: [u32; param::COUNT],
    /// 毎サンプル使う係数の覚え書き（パラメータが変わったときだけ求め直す）。トラックの状態を
    /// 大きくしないよう、中身はヒープに置く（作るときだけ確保する）。
    pub(super) memo: Box<CoefMemo>,
    /// 和音の 2 音目から先（`POLYPHONY - 1` 音）。単音だけの曲では使わない。
    pub(super) chord: [ChordSlot; POLYPHONY - 1],
    /// `chord` に鳴っている（音量が動いている）音がある。
    pub(super) chord_active: bool,
    /// 胴の共鳴（`body`）。
    pub(super) body: BodyFilter,
    /// 1 音ずつの歪みを真空管風（`drive_type` = 2）にしたときに、直流を切るフィルター（左右）。
    pub(super) drive_dc: [drive::DcBlock; 2],
    /// 表情（`expr`）の音量の係数を、なめらかに動かした今の値（1 = 変えない）。
    /// `%expr=値,音長` は値を段で送ってくるので、そのまま掛けると段ごとに音量が跳ねる
    /// （ジッパーノイズ）。鳴っていない間に変えたときは、すぐにその値にする（[`Channel::set_expr`]）。
    pub(super) expr_gain: f32,
    /// 音の頭（ノートオン）があった。逆再生リバーブ（[`crate::synth::va::rrev`]）が次のフレームで読んで下ろす。
    pub(super) rrev_onset: bool,
    /// `humanize` のばらつきを決める乱数（シード固定で毎回同じ）。
    pub(super) humanize: Noise,
    /// モジュレーションのソース「乱数」（`mod*_src` = 7）の乱数と、今の音の値（-1〜1）。
    /// 音を鳴らすたびに取り直す。`humanize` とは別の列なので、使わない曲の音は変わらない。
    pub(super) mod_noise: Noise,
    pub(super) mod_rand: f32,
    /// 層（`@layer2`・`@layer3`）と親のつながり（`layer.rs`）。層を使わない曲では読まない。
    pub(super) link: LayerLink,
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
            extras: 0,
            tone_class: tone_class(tone::SUPERSAW),
            wave: UserWave::new(),
            imported: None,
            phys: Physical::default(),
            tone: tone::SUPERSAW,
            key: 60,
            vel: 0,
            cents_q8: 0,
            pitch_glide: PitchGlide::default(),
            legato_glide: LegatoGlide::default(),
            glide_k: 1.0,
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
            joint: Joint::default(),
            filter: VoiceFilter::default(),
            formant: [[Svf::default(); 3]; 2],
            formant_ready: false,
            drum: DrumState::new(),
            brass: BrassPlay::new(),
            bow: BowPlay::new(seed),
            poly: PolyState::new(seed),
            counter: 0,
            phase_seed: seed ^ 0x5048_4153,
            phase_seq: 0,
            phase_secs: 0.0,
            uni: UniCache::new(),
            params: [0; param::COUNT],
            memo: Box::new(CoefMemo::NEW),
            chord: [ChordSlot::OFF; POLYPHONY - 1],
            chord_active: false,
            body: BodyFilter::default(),
            drive_dc: [drive::DcBlock::default(); 2],
            humanize: Noise::new(seed ^ 0x4855_4D41),
            mod_noise: Noise::new(seed ^ 0x4D4F_4452),
            mod_rand: 0.0,
            link: LayerLink::new(
                Noise::new(seed ^ 0x4855_4D41),
                Noise::new(seed ^ 0x4D4F_4452),
            ),
            sample: None,
            sample_pos: 0.0,
            sample_step: 0.0,
            sample_root_hz: 261.6,
        };
        for (i, v) in c.params.iter_mut().enumerate() {
            *v = PARAMS[i].default;
        }
        c.refresh_extras();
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

    /// 休んでいるか：音が止まっていて、次のイベントまで 0 の音が続き、時間で進む状態が LFO と音程の変化からの
    /// 数えだけ（[`VaSynth::rest`] が進めるもの）。
    ///
    /// 何のためにあるか：休んでいるトラックの計算を省く（`block.rs`）。時間で進む部品を [`Channel`] に足したら、
    /// 止まっている条件をここに足すか、`VaSynth::rest` で進める。迷うものは `false` に倒す（遅くなるだけで音は同じ）：
    /// 奏法を使うトラック（弓の揺らぎ・共鳴弦が鳴り残る）と、変調のスロットを使うトラック（ステップ変調・
    /// 汎用のエンベロープが進む）は休ませない。
    pub(super) fn is_resting(&self) -> bool {
        self.stage == Stage::Idle
            && !self.poly.active
            && self.joint.is_still()
            && self.pitch_glide.len == 0
            && self.legato_glide.is_still()
            && self.extras == 0
            && self.expr_gain == expr_gain_target(self.param(param::EXPR).min(100.0))
            && !Mods::slots_used(ParamView::of::<ModMatrix>(&self.params))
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
        let silent =
            !self.gate && self.level < 1e-3 && !self.poly.voices.iter().any(|v| v.is_active());
        if silent {
            self.expr_gain = expr_gain_target(value as f32);
        }
    }

    /// ポリフォニックの道で鳴らすか（`%poly=1` か、アンサンブル `ens` が 2 人以上。ドラムは除く）。
    pub(super) fn poly_mode(&self) -> bool {
        (self.raw(param::POLY) > 0 || self.raw(param::ENS) > 1) && !self.is_drum()
    }

    /// 今の音色の分類（[`ToneClass`]）。
    pub(super) fn class(&self) -> ToneClass {
        self.tone_class
    }

    /// 音色を変える（分類の写しも一緒に変える。`tone` に直接書かない）。
    pub(super) fn set_tone(&mut self, tone: u8) {
        self.tone = tone;
        self.tone_class = tone_class(tone);
    }

    /// ドラムとして鳴らすか（ティンパニを含む。[`ToneClass::is_drum`]）。
    pub(super) fn is_drum(&self) -> bool {
        self.class().is_drum()
    }

    pub(super) fn update_freq(&mut self) {
        self.freq = key_freq(self.key, self.cents_q8);
        if self.poly.active {
            // 音程のずれ（`@detune`・`@vib`・音程のつなぎ）は押している音にだけ掛ける。離した音
            // （余韻・ペダルで保っている音）は離したときの高さのまま消える（次の音の効果で高さが変わらない）
            for v in &mut self.poly.voices {
                if v.gate && v.is_active() {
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

    /// ダンパーペダルを踏む・上げる（`%pedal`）。上げたとき、ペダルで保っていた音を離す
    /// （ポリフォニックの音も、単音・パラフォニックの音も。一般的なシンセと同じく、どの鳴らし方でも効く）。
    pub(super) fn set_pedal(&mut self, on: bool) {
        if self.poly.pedal && !on {
            for v in &mut self.poly.voices {
                v.undamp();
            }
            if self.poly.held {
                self.poly.held = false;
                if !self.gate && self.stage != Stage::Idle {
                    self.stage = Stage::Release;
                }
            }
        }
        self.poly.pedal = on;
    }

    /// パラメータ `i`（`param::…`。1 ページ目の `u8` も 2 ページ目の `u16` もそのまま渡せる）の値を
    /// `f32` にしたもの。目盛りの換算（`/ 100.0` など）は使う側で行う。
    ///
    /// 1 ページ目と 2 ページ目で別の関数（`param`・`param_hi`）に分けていたのは番号の型の違いだけ
    /// だったので、どちらも受け取る形にまとめた。
    pub(super) fn param(&self, i: impl Into<usize>) -> f32 {
        self.raw(i) as f32
    }

    /// パラメータ `i`（`param::…`。1 ページ目の `u8` も 2 ページ目の `u16` もそのまま渡せる）の生の値
    /// （`%名前=値` で書いた整数）。0 かどうか・範囲の比べ方など、目盛りに直す前の値を見るときに使う。
    /// 目盛りに直して使うときは [`Self::param`]。
    pub(super) fn raw(&self, i: impl Into<usize>) -> u32 {
        ParamView::of::<TrackFlow>(&self.params).raw(i)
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
        if self.poly.active {
            self.poly
                .voices
                .iter()
                .filter(|v| v.gate && v.delay == 0 && v.stage != Stage::Idle)
                .fold(0, |m, v| m | bit(v.key))
        } else if self.gate {
            bit(self.key)
        } else {
            0
        }
    }

    /// 使っている奏法の印（[`Self::extras`]）を、今のパラメータから決め直す。値は音に関係せず、
    /// 印のない奏法の計算を飛ばすためだけに使う（印が立っていれば今までと同じ計算をする）。
    pub(super) fn refresh_extras(&mut self) {
        self.extras = art_extras(&self.params);
        self.brass.params = BrassParams::read(ParamView::of::<BrassParams>(&self.params));
    }
}

/// 単音・ポリフォニックの流れ・鳴らし始め・止め方などが、トラックの値を `Channel::param`・`raw` で直に読むパラメータ。
/// 部品の口（`ParamView`）を通さない読み方はここに宣言する（開発のビルドでは、宣言していない番号を読むとパニックする）。
/// 借用の都合で配列から直に読むもの（`phase_mode`）も含める。
pub(super) struct TrackFlow;

impl ReadsParams for TrackFlow {
    const USES: &'static [usize] = &[
        id8(param::DECAY),
        id8(param::RELEASE),
        id8(param::PAN),
        id8(param::GAIN),
        id16(param::VEL_AMP),
        id16(param::TONE_LEN),
        id8(param::DUCK),
        id8(param::REV),
        id8(param::DLY),
        id8(param::DRIVE),
        id8(param::SUB),
        id8(param::COMB),
        id8(param::OSC2),
        id8(param::CHO),
        id8(param::FLANGER),
        id8(param::PENV),
        id8(param::PDECAY),
        id8(param::FM_ENV),
        id8(param::FM_DECAY),
        id8(param::FORMANT),
        id8(param::VOWEL),
        id8(param::FORMANT_SHIFT),
        id8(param::BODY),
        id8(param::BODY_SHIFT),
        id8(param::BOW),
        id8(param::SCRATCH),
        id8(param::POLY),
        id8(param::HUMANIZE),
        id16(param::HUM_TIME),
        id8(param::DRIVE_TYPE),
        id8(param::EXPR),
        id8(param::GRAIN),
        id8(param::HARM),
        id8(param::BUS),
        id16(param::TRIM),
        id16(param::FADER),
        id8(param::SMP),
        id8(param::SMP_LOOP),
        id8(param::SMP_START),
        id8(param::RREV),
        id8(param::RREV_LEN),
        id8(param::GR_SRC),
        id8(param::GR_VOICES),
        id16(param::POLY_NORM),
        id16(param::RESO),
        id16(param::FATTACK),
        id16(param::CHOKE),
        id16(param::NOISE_AMT),
        id16(param::STUT),
        id16(param::SMP_END),
        id16(param::STEP_KEY),
        id16(param::PHASE_MODE),
        id16(param::LAY_OF),
        id16(param::LAY_LEVEL),
        id16(param::LAY_PAN),
        id16(param::LAY_SEMI),
        id16(param::LAY_CENT),
        id16(param::LAY_KEY_LO),
        id16(param::LAY_KEY_HI),
        id16(param::LAY_VEL_LO),
        id16(param::LAY_VEL_HI),
        id16(param::LAY_FADE),
        id16(param::LAY_DELAY),
        id16(param::POLY_VOICES),
        id16(param::POLY_RESTRIKE),
        id16(param::BMUTE),
        id16(param::BMUTE_OPEN),
        id16(param::BMUTE_AMT),
        id16(param::FLUTTER),
        id16(param::FLUTTER_RATE),
        id16(param::GROWL),
        id16(param::ENS),
        id16(param::ENS_VIB),
        id16(param::BODY_TYPE),
        id16(param::GLIDE),
        id16(param::GLIDE_DIP),
        id16(param::BOW_POS),
        id16(param::BOW_DRIFT),
        id16(param::VBODY),
        id16(param::SYMP),
    ];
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
    const CHANNEL_MAX: usize = 32_256; // パラメータ 2 個（`tone_bright`・`tone_len`）と明るさの棚（`BrightShelf`）の分で 32 バイト増えた。 音のつなぎ目（`Joint`、トラックの出口とポリフォニックの和の 2 つ）の分で 56 バイト増えた。 リードの音色のパラメータ 7 個と状態（`Physical::reeds`、中身はヒープ）への参照の分で 40 バイト増えた。 毎サンプル使う係数の覚え書き（`CoefMemo`、中身はヒープ）への参照の分で 8 バイト増えた。 打つ時刻のばらつきのパラメータ 1 個（`hum_time`）の分で 8 バイト増えた（並びの詰め物を含む）。 録音のループ点（`DrumSample::loop_points`、サンプラーとドラムの録音の 2 つ）の分で 16 バイト増えた。 パラメータ 3 個（`comp_mix`・`trim`・`fader`）の分で 16 バイト増えた。 ドラムの 3 つ目のフィルター（`DrumState::filt3`）・チョークの状態（`choked`）とパラメータ 1 個（`choke`）の分で 24 バイト増えた。 フィルターの前の歪みの 2 倍のレートの上げ下げ（`VoiceFilter::over`、左右）の分で 496 バイト、LFO の位相・1 回だけの形（パラメータ 4 個と `Lfo::run` 2 つ）の分、コンプのパラメータ 3 個（`comp_ratio`・`comp_knee`・`comp_makeup`）の分で 16 バイト、パラメータ 2 個（`sat_os`・`fold_os`）の分で 8 バイト増えた。 LFO の行き先 3 つ（グラニュラー、`Mods::sum`）の分で 8 バイト増えた。 グラニュラーのパラメータ 2 個（`gr_fb`・`gr_quant`）の分で 8 バイト増えた。 エンベロープの段ごとの曲がり具合のパラメータ 12 個（`acurve` など）の分で 48 バイト増えた。 サンプラーの和音・ポリフォニックの音ごとの録音の位置（`OscCore::smp_pos`、8 バイト × 単音と和音の 8 音）の分で 64 バイト増えた。 ブラッシーのパラメータを 1 サンプルごとに読み直さず覚えておく分（`BrassPlay::params`）で 16 バイト増えた。 音色・奏法ごとの状態を構造体にまとめた（`DrumState`・`BrassPlay`・`BowPlay`・`PolyState`）ときの、それぞれの末尾の詰め物の分で 24 バイト増えた（項目は増やしていない）。 管の作りごとのパラメータ 2 個（`tube_air`・`tube_dark`）の分で 8 バイト増えた。ノイズで鳴らす管（`TubeBank`、中身はヒープ）への参照とパラメータ 6 個（`tube_*`）の分で 32 バイト増えた。 弓で弾く弦楽器の音作り（`BowedBody`、ヒープに置いた `Box` の参照）・つないだ音の滑りと弓を緩める状態・その倍率とパラメータ 6 個の分で 64 バイト増えた。 物理モデルの弦の質感のパラメータ 6 個（`str_exc` など・`body_type`）と、胴の係数を決めたときの種類の分で 32 バイト増えた（並びの詰め物を含む）。 アンサンブルのパラメータ 7 個（`ens_*`）の分で 24 バイト増えた。 金管の奏法（`brass.rs`）の状態・ヒープに置いたミュートのフィルターの参照・フラッターとパラメータ 13 個の分で 80 バイト増えた。 ティンパニ（`@19`）の共振器（ヒープに置いた `Box` の参照）・最後に叩いた鍵盤とパラメータ 4 個（`timp_*`）の分で 24 バイト増えた。 物理モデルの弦の遅延線（`StringBank`、中身はヒープ）への参照とパラメータ 4 個（`str_*`）の分で 24 バイト増えた。 取り込んだウェーブテーブルの表（`Arc` の参照）とパラメータ 1 個（`wt_slot`）の分で 16 バイト増えた。 層（`LayerLink`、親の乱数の状態・使い回した鍵盤・遅らせる音）とパラメータ 33 個（層・同時発音数・マクロ）の分で 176 バイト増えた。 ドリフトの格子点の表（`UniCache`）の分で 120 バイト増えた。 ユニゾンの声ごとの表（`UniCache`）の分で 184 バイト増えた。 スーパーソウの音作りのパラメータ 5 個と発音ごとの位相の状態（`phase_*`）の分で 32 バイト増えた。 `stut_dot`・`fshift_fb` のパラメータ 2 個の分で 16 バイト（ほかに `gate_hold`・`step_key`）増えた。`@wave` の波形（`UserWave`、中身はヒープ）の分で 24 バイト、パラメータ 3 個（スタッター）の分で 16 バイト増えた
    const CHORD_SLOT_MAX: usize = 3_488; // サンプラーの音ごとの録音の位置（`OscCore::smp_pos`）の分で 8 バイト増えた
    const POLY_VOICE_MAX: usize = 4_552; // 明るさの棚（`BrightShelf`）の分で 8 バイト増えた。 フィルターの前の歪みの 2 倍のレートの上げ下げ（`VoiceFilter::over`）の分で 496 バイト、音ごとの LFO の 1 回だけの形（`Lfo::run`）の分で 8 バイト、音ごとの LFO 2 本（`Lfo` と今の値）の分で 32 バイト、音ごとの汎用のエンベロープ 2 つ（`ModEnv`）の分で 16 バイト、サンプラーの音ごとの録音の位置（`OscCore::smp_pos`）の分で 8 バイト、アンサンブルの奏者の値（`Player`）の分で 24 バイト、金管の奏法の音ごとの状態（`BrassState`）の分で 8 バイト、音ごとの多段エンベロープ（`Mseg`）の分で 24 バイト増えた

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

/// [`Channel::extras`] の印。
pub(super) mod extra {
    /// 金管の奏法（ブラッシー・ミュート・フラッター・グロウル・フォール）のどれかを使う。
    pub const BRASS: u8 = 1;
    /// 弓の奏法（弓の揺らぎ・共鳴弦・弓のノイズ・こする音）のどれかを使う。
    pub const BOW: u8 = 2;
}

/// `fall` の既定（24 ＝ 音程を変えない）。
pub(super) const FALL_NONE: u32 = 24;
