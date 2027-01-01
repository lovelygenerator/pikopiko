//! 音の流れの共通の段：1 つの音（単音・和音の 2 音目から先・ポリフォニックの 1 音）が通る段を、
//! 単音の流れ（`voice_raw`）とポリフォニックの流れ（`poly_raw`）が同じ関数で通す。
//!
//! 1 つの音の流れ（`→` の順に通る）：
//! 1. 源 [`TrackCtx::source`]：旋律の発振器・ノイズ・物理モデル・サンプラーの録音（ドラムと、単音の 1 音目の
//!    録音は単音の流れが別に鳴らす）
//! 2. 層 [`TrackCtx::layers`]：2 つ目の発振器 → ノイズの層
//! 3. （単音だけ：和音の 2 音目から先を足す）
//! 4. 奏法 [`TrackCtx::articulate`]：源に足す音（弓のノイズなど）→ フィルターの前の加工（ブラッシーなど）
//! 5. フィルター [`TrackCtx::filter`]
//!
//! その後の共有の音作り（`shape`）・奏法の後段・サブオシレーター・音量は、単音とポリフォニックで
//! 掛け方が違う（ポリフォニックは音を足してから 1 回掛ける）ので、それぞれの流れに残す。
//!
//! 何のためにあるか：同じ段を単音とポリフォニックが別々に書いていたので、段を変えたり足したりするたびに
//! 2 か所（和音を含めて 3 か所）を同じに直す必要があった。段の中身をここの 1 か所にする。
//!
//! なぜこの形か：トラックで共有の部品（パラメータ・ユニゾンの表・物理モデルの枠・波形の表・ノイズ）と、
//! 音ごとの部品（発振器・層・フィルター・奏法の状態）は、`Channel` と `PolyVoice` の別々の項目にある。
//! 共有の部品を借りた [`TrackCtx`] と、音ごとの部品を借りた [`VoiceParts`] を、項目ごとに借りるマクロ
//! （`track_ctx!`・`voice_parts!`）で作る（`Channel` 全体を借りると、音ごとの状態を同時に借りられない）。
//!
//! 守っている約束：振り分けと計算の順は整理の前と同じ（`tests/va/determinism.rs` と、音色集・`@0`〜`@19`・
//! デモ曲を書き出したハッシュで確かめた）。確保しない。
//!

use super::*;

/// ノイズの音色（`@4`）を鳴らすか。和音の 2 音目から先では鳴らさない（ノイズは 1 つで足りる）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NoiseMode {
    /// トラックのノイズを鳴らす（単音・ポリフォニック）。
    Play,
    /// 無音（和音の 2 音目から先）。
    Silent,
}

/// 1 つの音を作るときに使う、トラックで共有の部品。`Channel` の項目を別々に借りて作る（`track_ctx!`）。
pub(super) struct TrackCtx<'a> {
    pub(super) tone: u8,
    pub(super) class: ToneClass,
    pub(super) params: &'a [u32; param::COUNT],
    pub(super) uni: &'a mut UniCache,
    pub(super) phys: &'a mut Physical,
    pub(super) tables: TrackTables<'a>,
    pub(super) noise: &'a mut Noise,
    /// ノイズの層の乱数（トラックで 1 つ）。
    pub(super) layer_noise: &'a mut Noise,
    /// サンプラー（`@14`）の録音（鳴らし始めたときに `smp` のスロットから選んだもの。なければ無音）。
    pub(super) sample: Option<&'a DrumSample>,
    /// 録音の元の高さ（Hz）。音の高さとの比で読む速さを決める。
    pub(super) sample_root_hz: f32,
    pub(super) sr: f32,
}

/// サンプラーの和音・ポリフォニックの 1 音が読むパラメータ（読む区間）。
pub(super) struct SamplerVoice;

impl ReadsParams for SamplerVoice {
    const USES: &'static [usize] = &[
        id8(param::SMP_LOOP),
        id8(param::SMP_START),
        id16(param::SMP_END),
    ];
}

/// 1 つの音の部品（音ごとの状態）。単音はトラックの項目、ポリフォニックは音ごとの項目を借りる（`voice_parts!`）。
pub(super) struct VoiceParts<'a> {
    pub(super) osc: &'a mut OscCore,
    pub(super) layer: &'a mut LayerState,
    pub(super) filter: &'a mut VoiceFilter,
    /// 金管の奏法の状態（吹く強さ・離してからの秒数）。
    pub(super) brass: &'a mut BrassState,
    /// 弓のノイズの状態。
    pub(super) bow: &'a mut BowNoise,
}

/// 1 つの音の、源に渡す値。
pub(super) struct NoteSrc<'a> {
    /// 音ごとの発振器の状態。
    pub(super) osc: &'a mut OscCore,
    /// 物理モデルの枠（`MONO_SLOT`・`chord_slot(i)`・`poly_slot(i)`）。
    pub(super) slot: usize,
    /// 今の高さ（Hz、ビブラート・ベンドなどを含む）。物理モデルが使う。
    pub(super) freq: f32,
    /// 1 サンプルで進める位相（`freq / sr` を 0.49 で止めたもの）。発振器が使う。
    pub(super) dt: f32,
    /// 鍵を押しているか（離せば弦はダンパーで止め、管は息を止める）。
    pub(super) on: bool,
}

impl TrackCtx<'_> {
    /// 段 1：音の高さを持つ音色の源の 1 サンプル（左右）。
    ///
    /// 振り分け：ノイズ（`@4`）→ トラックのノイズか無音、物理モデル（`@17`・`@18`・`@26`）→ 遅延線・共振器の枠、
    /// サンプラー（`@14`）→ 音ごとの位置で録音を読む（録音がなければ無音）、それ以外 → 旋律の発振器
    /// （`melodic`）。ドラムと、単音の 1 音目の録音は単音の流れが別に鳴らす（`sample_osc`）。
    #[inline(always)]
    pub(super) fn source(&mut self, n: NoteSrc<'_>, md: &Mods, noise: NoiseMode) -> (f32, f32) {
        if self.class == ToneClass::Noise {
            match noise {
                NoiseMode::Play => {
                    let v = self.noise.next() * 0.6;
                    (v, v)
                }
                NoiseMode::Silent => (0.0, 0.0),
            }
        } else if self.class.is_physical() {
            let v = self
                .phys
                .sample(self.class, n.slot, n.freq, n.on, self.params, self.sr);
            (v, v)
        } else if self.class == ToneClass::Sampler {
            let v = match self.sample {
                Some(s) => {
                    let pv = ParamView::of::<SamplerVoice>(self.params);
                    let range = SampleRange {
                        looped: pv.raw(param::SMP_LOOP) > 0,
                        cut: pv.raw(param::SMP_END) < 100,
                        start: pv.raw(param::SMP_START),
                        end: pv.raw(param::SMP_END),
                        loops: true,
                    };
                    if n.osc.smp_pos < 0.0 {
                        n.osc.smp_pos = s.data.len() as f64 * range.start as f64 / 100.0;
                    }
                    // 単音の 1 音目と同じく、音程のずれ・ビブラートに追従する（元の高さとの比で読む速さを決める）
                    let step =
                        s.rate as f64 / self.sr as f64 * (n.freq / self.sample_root_hz) as f64;
                    let (v, _) = read_sample(s, &range, &mut n.osc.smp_pos);
                    n.osc.smp_pos += step;
                    v
                }
                None => 0.0,
            };
            (v, v)
        } else {
            melodic(
                self.tone,
                self.params,
                n.osc,
                self.uni,
                n.dt,
                md,
                self.tables,
            )
        }
    }

    /// 段 2：層（2 つ目の発振器 → ノイズの層）を `base` に足す。`osc2` は `%osc2`（0 なら足さない）、
    /// `noise_on` はノイズの層を使うか（`%noise` が 0 でないか、LFO が向いているか）。`dt` は源と同じ位相の進み。
    #[inline(always)]
    pub(super) fn layers(
        &mut self,
        v: &mut VoiceParts<'_>,
        base: (f32, f32),
        dt: f32,
        md: &Mods,
        osc2: u32,
        noise_on: bool,
    ) -> (f32, f32) {
        let (mut l, mut r) = add_osc2(
            self.tone,
            ParamView::of::<Osc2Layer>(self.params),
            &mut v.osc.osc2,
            dt,
            md,
            osc2,
            base,
        );
        if noise_on {
            let n = layer_noise(
                ParamView::of::<NoiseLayer>(self.params),
                self.layer_noise,
                &mut v.layer.noise_lp,
                md,
            );
            l += n;
            r += n;
        }
        (l, r)
    }

    /// 段 4：奏法（`articulation.rs`）。源に足す音（`add_sound` が真のときだけ。ドラムには足さない）を足し、
    /// フィルターの前の加工を掛ける（フィルターの変調を足す奏法があるときだけ。`target` は吹く強さを求める関数で、
    /// そのときだけ呼ぶ）。`md` はフィルターに渡す変調で、奏法が足す。`t` は鳴らしてからの秒数。
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(super) fn articulate(
        &mut self,
        v: &mut VoiceParts<'_>,
        af: &ArtFrames,
        add_sound: bool,
        t: f32,
        target: impl FnOnce() -> f32,
        x: (f32, f32),
        md: &mut Mods,
    ) -> (f32, f32) {
        let (mut l, mut r) = x;
        if add_sound {
            art_add(v, af, t, self.sr, &mut l, &mut r);
        }
        if art_touches_mods(af) {
            (l, r) = art_pre_filter(v, af, target(), (l, r), md, self.sr);
        }
        (l, r)
    }

    /// 段 5：フィルター。`update` なら係数を求め直してから（数サンプルおき・鳴らし始め）通す。
    /// `fenv` はフィルターのエンベロープの今の値、`vel` は強さ（0〜15）。
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub(super) fn filter(
        &mut self,
        v: &mut VoiceParts<'_>,
        update: bool,
        fenv: f32,
        vel: u8,
        note: NoteClock,
        md: &Mods,
        x: (f32, f32),
    ) -> (f32, f32) {
        let pv = ParamView::of::<VoiceFilter>(self.params);
        if update {
            v.filter.update(pv, fenv, vel, note, md, self.sr);
        }
        v.filter.process(pv, md, x.0, x.1)
    }
}

/// `Channel` の項目を別々に借りて [`TrackCtx`] を作る（音ごとの状態を同時に借りられるよう、マクロにする）。
/// `$class` は `c.class()`（`Channel` 全体を借りないよう、呼ぶ側で先に読んでおく）。
///
/// なぜマクロか：関数にすると `&mut Channel` 全体を借りてしまい、`c.poly.voices` などを同時に借りられない。
macro_rules! track_ctx {
    ($c:expr, $class:expr, $sr:expr) => {
        TrackCtx {
            tone: $c.tone,
            class: $class,
            params: &$c.params,
            uni: &mut $c.uni,
            phys: &mut $c.phys,
            tables: TrackTables {
                wave: &$c.wave,
                imported: $c.imported.as_deref(),
            },
            noise: &mut $c.noise,
            layer_noise: &mut $c.layer_noise,
            sample: $c.sample.as_ref(),
            sample_root_hz: $c.sample_root_hz,
            sr: $sr,
        }
    };
}
pub(super) use track_ctx;

/// 1 つの音の部品 [`VoiceParts`] を借りる。`voice_parts!(mono c)` は単音・パラフォニックのトラックの項目、
/// `voice_parts!(poly v)` はポリフォニックの 1 音の項目を借りる。
macro_rules! voice_parts {
    (mono $c:expr) => {
        VoiceParts {
            osc: &mut $c.osc,
            layer: &mut $c.layer,
            filter: &mut $c.filter,
            brass: &mut $c.brass.blow,
            bow: &mut $c.bow.noise,
        }
    };
    (poly $v:expr) => {
        VoiceParts {
            osc: &mut $v.osc,
            layer: &mut $v.layer,
            filter: &mut $v.filter,
            brass: &mut $v.brass,
            bow: &mut $v.bow,
        }
    };
}
pub(super) use voice_parts;

/// 録音を読む区間（`smp_loop`・`smp_start`・`smp_end`）。ドラムの差し替えは区間を使わない（全体を 1 回）。
#[derive(Clone, Copy)]
pub(super) struct SampleRange {
    /// 区間の終わりで頭へ戻るか（サンプラーで `smp_loop` が 1）。
    pub(super) looped: bool,
    /// 区間で切るか（サンプラーで `smp_end` が 100 未満）。切らなければ全体を読む。
    pub(super) cut: bool,
    /// 区間の頭（録音の長さの %）。
    pub(super) start: u32,
    /// 区間の終わり（録音の長さの %）。
    pub(super) end: u32,
    /// 録音のループ点（[`DrumSample::loop_points`]）を使うか（サンプラーだけ）。ループ点があれば
    /// `looped`・`cut`・`end` によらず、ループ点の間を繰り返す（`start` は鳴らし始める位置としてだけ効く）。
    pub(super) loops: bool,
}

/// 録音 `s` を位置 `pos`（フレーム、小数は線形で補う）で 1 サンプル読む。位置は進めない（呼ぶ側が進める）。
///
/// ループなら区間の終わりを過ぎた分だけ頭へ戻し、切るだけなら終わりの 1ms でゼロへ下げる。
/// 返す `bool` は、区間の終わりまで読んだか（単音の流れはここで音を止める）。
/// 単音の 1 音目・和音の 2 音目から先・ポリフォニックの 1 音が同じ計算で読む。
#[inline(always)]
pub(super) fn read_sample(s: &DrumSample, range: &SampleRange, pos: &mut f64) -> (f32, bool) {
    let len = s.data.len() as f64;
    // 録音にループ点があれば、その間を繰り返す（一般的なサンプラーと同じ。`smp_loop`・`smp_end` は使わない）
    let looped_points = if range.loops { s.loop_points } else { None };
    let range = &match looped_points {
        Some(_) => SampleRange {
            looped: true,
            cut: false,
            ..*range
        },
        None => *range,
    };
    // 区間（ループ点、`smp_end` が 100 未満のとき `smp_start`〜`smp_end`）。どれでもなければ全体
    let (from, end) = if let Some((a, b)) = looped_points {
        (f64::from(a), f64::from(b))
    } else if range.cut {
        (
            len * range.start as f64 / 100.0,
            len * range.end as f64 / 100.0,
        )
    } else {
        (0.0, len)
    };
    if range.looped && *pos >= end && end > from {
        *pos -= end - from;
    }
    let i = *pos as usize;
    let frac = (*pos - i as f64) as f32;
    let a = s.data.get(i).copied().unwrap_or(0.0);
    let b = if range.looped && i + 1 >= end as usize {
        s.data.get(from as usize).copied().unwrap_or(0.0)
    } else {
        s.data.get(i + 1).copied().unwrap_or(0.0)
    };
    let ended = *pos >= end;
    let mut v = a + (b - a) * frac;
    if range.cut && !range.looped {
        // 区間の終わりで急に切らない（1ms でゼロへ）
        let fade = (s.rate as f64 * 0.001).max(1.0);
        v *= ((end - *pos) / fade).clamp(0.0, 1.0) as f32;
    }
    (v, ended)
}

/// サンプラー（`@14`）のトラックに、`smp` のスロットの録音と元の高さを読み込む（`Arc` を複製するだけで確保はしない）。
///
/// 単音の 1 音目（`note_on_inner`）とポリフォニックの音（`poly_notes`）が鳴らし始めるときに呼ぶ。和音の 2 音目から先・
/// ポリフォニックの音は、ここで読み込んだ録音を音ごとの位置（`OscCore::smp_pos`）で読む。
pub(super) fn load_sampler(samples: &[Option<DrumSample>; SAMPLE_SLOTS], c: &mut Channel) {
    c.sample = samples[(c.raw(param::SMP) as usize).min(SAMPLE_SLOTS - 1)].clone();
    if let Some(s) = &c.sample {
        c.sample_root_hz = 440.0 * m::exp2((s.root_key.unwrap_or(60) as f32 - 69.0) / 12.0);
    }
}
