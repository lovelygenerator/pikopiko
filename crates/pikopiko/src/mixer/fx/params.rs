//! エフェクトが読むパラメータ（[`Params`]）と、`update` を飛ばしてよいかの鍵（[`ParamsKey`]）。
//!
//! 何のためにあるか：エフェクトはパラメータの番号（`engine::param`）から生の値を読み、目盛りの換算は
//! エフェクトのファイルの中だけで行う。ここはその値の並びと、トラックの LFO・テンポ・音の高さなどの
//! 「パラメータ以外の入力」をまとめて運ぶ口。チェーン（`chain.rs`）は [`Params::key`] が前と同じあいだ
//! `update` を飛ばす。

#[cfg(debug_assertions)]
use crate::mixer::param::{ReadsParams, MASK_WORDS};
use std::sync::Arc;

/// グラニュラーが粒を読む録音（読み取りだけ）。
///
/// 何のためにあるか：ミキサーは音源の録音の型（`va` の `DrumSample` など）を知らずに受け取る。音源が自分の録音から作って
/// [`Params::with_grain_src`] で渡す。`data` は同じ録音かどうかを `Arc` のポインタで見分ける（差し替えたら粒を止める）ので、
/// `Arc` のまま借りる。
#[derive(Clone, Copy)]
pub(crate) struct GrainSource<'a> {
    /// モノラルの音（-1〜1）。
    pub(crate) data: &'a Arc<[f32]>,
    /// 録音のサンプルレート（Hz）。
    pub(crate) rate: u32,
    /// 録音の基準の音（MIDI の番号。音の高さに合わせて読むときの基準。なければ `None`）。
    pub(crate) root_key: Option<u8>,
}

/// エフェクトが読むパラメータ（`%名前=値` の生の値の並び。添字は
/// [`engine::param`](crate::mixer::param) の番号）。トラックのチェーンにはトラックの値、
/// マスターのチェーンとセンドには音源全体の値を渡す。
///
/// パラメータのほかに、トラックの LFO がエフェクトへ向けた揺れ（今は EQ の 1 バンド目の周波数、
/// ワウ）も運ぶ。マスターのチェーンとセンドでは 0。
#[derive(Clone, Copy)]
pub(crate) struct Params<'a> {
    values: &'a [u32],
    /// 読んでよい番号のビットの表（[`Params::scoped`] で付ける。付けなければ調べない）。開発のビルドだけで持つ。
    #[cfg(debug_assertions)]
    mask: Option<&'static [u64; MASK_WORDS]>,
    /// EQ の 1 バンド目の周波数に足す揺れ（`cutoff` と同じ目盛り。LFO の行き先 8）。
    pub(crate) eq_freq_mod: f32,
    /// 歪み `tdrive` の量に足す揺れ（LFO の行き先 13、深さ 100 で ±50）。
    pub(crate) drive_mod: f32,
    /// グラニュラーへの揺れ（LFO の行き先 17〜19）：読む位置に足す値（`gr_pos` の目盛り）、
    /// 粒の長さに掛けるオクターブ（1 で 2 倍）、かかり具合に足す値（`grain` の目盛り）。
    pub(crate) grain_mod: [f32; 3],
    /// 曲の今のテンポ（BPM）。グラニュラーが粒を拍に合わせる（`gr_sync`）ときに読む。
    pub(crate) bpm: f32,
    /// トラックが鳴らしている音の高さ（Hz、和音なら 1 音目。鳴らしていなければ最後の音）。
    /// グラニュラーが粒を音の高さの速さで並べる（`gr_track`）ときに読む。
    pub(crate) note_hz: f32,
    /// グラニュラーが粒を読む録音（`gr_src` で選んだスロット。空なら `None`）。
    pub(crate) grain_src: Option<GrainSource<'a>>,
    /// 鳴っている和音の音の高さ（Hz、`gr_voices` が粒ごとに選ぶ）と、その数。
    pub(crate) chord_hz: [f32; 8],
    pub(crate) chord_n: usize,
    /// 値と録音の「世代」。エンジンが値・録音を書くたびに進める。付けた（`Some`）ときだけ、
    /// チェーンは世代と揺れ・テンポ・音の高さが前と同じあいだ `update` を飛ばす（[`ParamsKey`]）。
    /// 付けない（`None`）なら毎回 `update` を呼ぶ（値の配列を直接差し替えるテストなど）。
    gen: Option<u32>,
}

/// `update` の入力のうち、変わりうるものをまとめた鍵。同じ鍵なら `update` を呼び直しても
/// 何も変わない（冪等）ので、チェーンは前回の結果を使い回す。
///
/// 浮動小数点は `to_bits` で比べる（`NaN`・`-0.0` も別の値として区別し、取りこぼさない）。
/// 録音（`grain_src`）は世代で見分ける（差し替えは世代を進める）。
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ParamsKey {
    gen: u32,
    sample_rate: u32,
    mods: [u32; 7],
    chord_hz: [u32; 8],
    chord_n: usize,
}

impl ParamsKey {
    /// 世代 `gen`・サンプルレートのまま、エフェクトの量への揺れ（EQ の周波数・歪み・グラニュラー）がない入力か。
    /// テンポと音の高さは見ない（かかっているエフェクトの中身を決めるだけで、かけるかどうかは変えない）。
    pub(super) fn is_steady(&self, gen: u32, sample_rate: f32) -> bool {
        let [eq, drive, _bpm, _note, grain @ ..] = self.mods;
        self.gen == gen
            && self.sample_rate == sample_rate.to_bits()
            && [eq, drive] == [0; 2]
            && grain == [0; 3]
    }
}

impl<'a> Params<'a> {
    /// パラメータの値だけ（揺れなし）。
    pub(crate) const fn new(values: &'a [u32]) -> Self {
        Params {
            values,
            #[cfg(debug_assertions)]
            mask: None,
            eq_freq_mod: 0.0,
            drive_mod: 0.0,
            grain_mod: [0.0; 3],
            bpm: 120.0,
            note_hz: 0.0,
            grain_src: None,
            chord_hz: [0.0; 8],
            chord_n: 0,
            gen: None,
        }
    }

    /// グラニュラーが粒を読む録音（`gr_src`）を付ける。
    pub(crate) const fn with_grain_src(mut self, src: Option<GrainSource<'a>>) -> Self {
        self.grain_src = src;
        self
    }

    /// 鳴っている和音の音の高さを付ける（`gr_voices`）。
    pub(crate) const fn with_chord_hz(mut self, hz: [f32; 8], n: usize) -> Self {
        self.chord_hz = hz;
        self.chord_n = n;
        self
    }

    /// グラニュラーが読む、テンポと鳴らしている音の高さを付ける。
    pub(crate) const fn with_grain_ctx(mut self, bpm: f32, note_hz: f32) -> Self {
        self.bpm = bpm;
        self.note_hz = note_hz;
        self
    }

    /// EQ の 1 バンド目の周波数に足す揺れを付ける（ワウ）。
    pub(crate) const fn with_eq_freq_mod(mut self, v: f32) -> Self {
        self.eq_freq_mod = v;
        self
    }

    /// 歪みの量に足す揺れを付ける。
    pub(crate) const fn with_drive_mod(mut self, v: f32) -> Self {
        self.drive_mod = v;
        self
    }

    /// グラニュラーへの揺れを付ける（読む位置・粒の長さ・かかり具合）。
    pub(crate) const fn with_grain_mod(mut self, v: [f32; 3]) -> Self {
        self.grain_mod = v;
        self
    }

    /// 値・録音の世代を付ける。付けると、チェーンは入力が変わらないあいだ `update` を飛ばす。
    pub(crate) const fn with_gen(mut self, gen: u32) -> Self {
        self.gen = Some(gen);
        self
    }

    /// `update` を飛ばしてよいかの鍵。世代がなければ `None`（飛ばさない）。
    pub(super) fn key(&self, sample_rate: f32) -> Option<ParamsKey> {
        let gen = self.gen?;
        let mut chord_hz = [0u32; 8];
        for (o, v) in chord_hz.iter_mut().zip(self.chord_hz) {
            *o = v.to_bits();
        }
        Some(ParamsKey {
            gen,
            sample_rate: sample_rate.to_bits(),
            mods: [
                self.eq_freq_mod.to_bits(),
                self.drive_mod.to_bits(),
                self.bpm.to_bits(),
                self.note_hz.to_bits(),
                self.grain_mod[0].to_bits(),
                self.grain_mod[1].to_bits(),
                self.grain_mod[2].to_bits(),
            ],
            chord_hz,
            chord_n: self.chord_n,
        })
    }

    /// 部品 `T`（エフェクト・センド）が宣言した番号だけを読める写し（開発のビルドだけ。宣言していない番号を
    /// 読むとパニックする）。本番のビルドでは呼ばない（`fx_slots!` などが `cfg(debug_assertions)` で呼ぶ）。
    #[cfg(debug_assertions)]
    pub(crate) fn scoped<T: ReadsParams>(&self) -> Params<'a> {
        Params {
            mask: Some(const { &T::MASK }),
            ..*self
        }
    }

    /// 生の値（整数）。
    #[inline(always)]
    pub(crate) fn raw(&self, id: impl Into<usize>) -> u32 {
        let i = id.into();
        #[cfg(debug_assertions)]
        if let Some(m) = self.mask {
            assert!(
                m[i / 64] & (1 << (i % 64)) != 0,
                "エフェクトが宣言していないパラメータ `{}` を読んだ（エフェクトの `USES` に足す）",
                crate::mixer::param::name_of(i)
            );
        }
        self.values[i]
    }

    /// 浮動小数点にした値（目盛りの換算はエフェクトの側で行う）。
    pub(crate) fn get(&self, id: u8) -> f32 {
        self.raw(id) as f32
    }

    /// 2 ページ目（256 番以降）のパラメータの値。
    pub(crate) fn get_hi(&self, id: u16) -> f32 {
        self.raw(id) as f32
    }
}
