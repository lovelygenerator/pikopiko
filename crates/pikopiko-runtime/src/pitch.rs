//! 音程エフェクト（ビブラート、デチューン、アルペジオ、ポルタメント）の状態機械。
//!
//! 音量エンベロープの [`crate::envelope::EnvChannel`] と同じ作りで、`Player`（PC）と
//! `Sequencer`（ランタイム）の両方がこれで音源を駆動するので、サンプル単位で同じ音になる。
//!
//! - 1フレームは既定で 1/60 秒（曲が `#frame 50` なら 1/50 秒）。テンポによらない。
//! - 音程のずれは **セント × 256**（`cents_q8`）の整数で持つ。ビブラートの三角波も整数だけで
//!   計算するので、どの環境でも同じ値になる（浮動小数点の三角関数は使わない）。
//! - ずれが変わったときだけ [`Synth::set_pitch`] を呼ぶ。メモリ確保はしない。
//! - 音の高さを周波数にする共通の口も置く：`f64` の [`pitch_ratio`] と、整数だけの [`hz_q16`]・[`ratio_q32`]。
//!   チップの音源（マイコンでも鳴らす）は整数の口を使い、毎フレームの音程の変換で浮動小数点を使わない。

use crate::envelope::{Advance, FrameClock, Phase, StepCursor, FRAME_HZ};
use crate::Synth;

/// セントを `cents_q8` にするときの倍率。
pub const Q8: i32 = 256;
/// ビブラートの速さの単位：0.1Hz。
pub const VIB_SPEED_UNIT_HZ: u32 = 10;

/// ビブラートの形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vibrato {
    /// 音を鳴らしてからかかり始めるまでのフレーム数。
    pub delay: u8,
    /// 速さ（0.1Hz 単位）。
    pub speed: u8,
    /// 深さ（セント）。±深さ の範囲で揺れる。
    pub depth: u8,
}

/// デチューンの1段 `(セント, フレーム数)`：セントを、フレーム数（1 以上）だけ保つ。
/// 曲のデータ（`pikopiko::Song`）とバイナリが同じ形で持てるよう、組にしている。
pub type DetuneStep = (i16, u8);

/// デチューンの段の並び（借用）。メモリ上のペア列か、イベント列バイナリの詰めた形のどちらか。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetuneSteps<'a> {
    /// `(セント, フレーム数)` の列（`pikopiko::Song` が持つ形）。
    Pairs(&'a [DetuneStep]),
    /// バイナリの形：1段 3 バイト（セントが `i16` のリトルエンディアン、フレーム数）。
    Packed(&'a [u8]),
}

/// バイナリでのデチューン1段のバイト数。
pub const PACKED_STEP_LEN: usize = 3;

impl<'a> From<&'a [DetuneStep]> for DetuneSteps<'a> {
    fn from(s: &'a [DetuneStep]) -> Self {
        DetuneSteps::Pairs(s)
    }
}

impl DetuneSteps<'_> {
    /// 段数。
    pub fn len(&self) -> usize {
        match self {
            DetuneSteps::Pairs(s) => s.len(),
            DetuneSteps::Packed(b) => b.len() / PACKED_STEP_LEN,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `i` 番目の段。範囲外なら `(0, 1)`（パニックしない）。
    pub fn get(&self, i: usize) -> DetuneStep {
        match self {
            DetuneSteps::Pairs(s) => s.get(i).copied().unwrap_or((0, 1)),
            DetuneSteps::Packed(b) => match b.get(i * PACKED_STEP_LEN..(i + 1) * PACKED_STEP_LEN) {
                Some(&[lo, hi, frames]) => (i16::from_le_bytes([lo, hi]), frames),
                _ => (0, 1),
            },
        }
    }
}

/// 鳴っている音に使う音程エフェクトの形：ビブラート・デチューン・アルペジオ（どれも `None` なら使わない）。
///
/// [`PitchChannel`] の [`note_on`](PitchChannel::note_on)・[`note_off`](PitchChannel::note_off)・
/// [`tick`](PitchChannel::tick) に同じ組をまとめて渡すためのもの。呼ぶ側（`pikopiko::Player` と
/// `Sequencer`）は、選んでいる表の番号からこの組を作る。中身は小さな値と曲データの借用だけの
/// `Copy` で、毎サンプル作って渡しても、メモリ確保も大きな複製もない。
/// アルペジオは、段の値を半音 × 100 セントで持つ [`Detune`] として渡す。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PitchFx<'a> {
    pub vib: Option<Vibrato>,
    pub detune: Option<Detune<'a>>,
    pub arp: Option<Detune<'a>>,
}

/// デチューン（ピッチエンベロープ）1つ分の形（借用）。`@env` と同じく、
/// `loop_at` から持続部の終わりまでを音を離すまで繰り返し、`release_at` から後ろが余韻。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detune<'a> {
    pub steps: DetuneSteps<'a>,
    pub loop_at: Option<u16>,
    pub release_at: Option<u16>,
}

impl Detune<'_> {
    fn sustain_len(&self) -> usize {
        match self.release_at {
            Some(r) => (r as usize).min(self.steps.len()),
            None => self.steps.len(),
        }
    }

    /// 形として正しいか：持続部が1段以上、`*` は持続部の中、余韻は1段以上、各段は1フレーム以上。
    pub fn is_valid(&self) -> bool {
        let n = self.steps.len();
        if n == 0 || n > u16::MAX as usize || (0..n).any(|i| self.steps.get(i).1 == 0) {
            return false;
        }
        let sus = match self.release_at {
            Some(r) => {
                let r = r as usize;
                if r == 0 || r >= n {
                    return false;
                }
                r
            }
            None => n,
        };
        match self.loop_at {
            Some(l) => (l as usize) < sus,
            None => true,
        }
    }
}

/// 音程のずれ（`cents_q8`）から周波数の比 `2^(cents / 1200)` を求める。
///
/// `core` には `exp2` がないので、オクターブを整数で分け、残りをテイラー展開で計算する。
/// 四則演算だけなので、どの環境でも同じ値になる。
pub fn pitch_ratio(cents_q8: i32) -> f64 {
    if cents_q8 == 0 {
        return 1.0;
    }
    // 1オクターブ = 1200 セント = 1200 × 256 の単位
    const OCTAVE_Q8: i32 = 1200 * Q8;
    let oct = cents_q8.div_euclid(OCTAVE_Q8);
    let rem = cents_q8.rem_euclid(OCTAVE_Q8);
    // 2^(rem / OCTAVE) = e^(x ln2)、x は 0 以上 1 未満
    let y = rem as f64 / OCTAVE_Q8 as f64 * core::f64::consts::LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut k = 1;
    while k <= 16 {
        term = term * y / k as f64;
        sum += term;
        k += 1;
    }
    let mut r = sum;
    let mut o = oct;
    while o > 0 {
        r *= 2.0;
        o -= 1;
    }
    while o < 0 {
        r *= 0.5;
        o += 1;
    }
    r
}

/// 1 オクターブ（1200 セント）を `cents_q8` の単位で表した値。
const OCTAVE_Q8: i64 = 1200 * Q8 as i64;
/// 1 半音（100 セント）を `cents_q8` の単位で表した値。
const SEMITONE_Q8: i64 = 100 * Q8 as i64;

/// `2^(半音 / 12)` を Q2.30（`1 << 30` が 1.0）で表した表。添字は 0〜11 の半音。
/// 実行中に浮動小数点で作らないよう、値を書き込んである（倍精度で求めて四捨五入した値）。
const SEMITONE_RATIO_Q30: [u32; 12] = [
    1073741824, 1137589835, 1205234447, 1276901417, 1352829926, 1433273380, 1518500250, 1608794974,
    1704458901, 1805811301, 1913190429, 2026954652,
];

/// `2^(セント / 1200)` を Q2.30 で表した表。添字は 0〜99 のセント。
const CENT_RATIO_Q30: [u32; 100] = [
    1073741824, 1074362221, 1074982976, 1075604090, 1076225563, 1076847394, 1077469586, 1078092136,
    1078715047, 1079338317, 1079961947, 1080585938, 1081210289, 1081835001, 1082460074, 1083085508,
    1083711303, 1084337460, 1084963979, 1085590860, 1086218103, 1086845708, 1087473676, 1088102007,
    1088730701, 1089359758, 1089989179, 1090618963, 1091249112, 1091879624, 1092510500, 1093141742,
    1093773347, 1094405318, 1095037654, 1095670355, 1096303422, 1096936855, 1097570653, 1098204818,
    1098839349, 1099474247, 1100109512, 1100745144, 1101381143, 1102017509, 1102654243, 1103291345,
    1103928816, 1104566654, 1105204861, 1105843437, 1106482382, 1107121695, 1107761379, 1108401432,
    1109041854, 1109682647, 1110323810, 1110965344, 1111607248, 1112249523, 1112892169, 1113535186,
    1114178575, 1114822336, 1115466468, 1116110973, 1116755850, 1117401100, 1118046723, 1118692719,
    1119339088, 1119985830, 1120632946, 1121280436, 1121928300, 1122576538, 1123225151, 1123874139,
    1124523502, 1125173240, 1125823353, 1126473842, 1127124707, 1127775947, 1128427564, 1129079558,
    1129731928, 1130384676, 1131037800, 1131691302, 1132345181, 1132999438, 1133654074, 1134309087,
    1134964479, 1135620249, 1136276399, 1136932927,
];

/// セントの 1/256 を 1 次の式で比にする係数：`ln 2 / (1200 × 256)` を Q40 で表した値。
/// 1/256 セントの残り（0〜255）は比が 1.000577 未満なので、2 次の項を省いた誤差は 0.0003 セント未満。
const Q8_LN2_Q40: u64 = 2_480_870;

/// オクターブの中の位置 `rem`（0 以上 [`OCTAVE_Q8`] 未満の `cents_q8`）から `2^(rem / 1200 / 256)` を
/// Q2.30 で求める（1.0 以上 2.0 未満なので 31 ビットに収まる）。半音の表・セントの表・残りの 1 次の補正の積。
fn octave_frac_q30(rem: u32) -> u64 {
    let semi = (rem / SEMITONE_Q8 as u32) as usize;
    let r = rem % SEMITONE_Q8 as u32;
    let cent = (r / Q8 as u32) as usize;
    let f = u64::from(r % Q8 as u32);
    // 31 ビット × 31 ビットなので u64 に収まる
    let x =
        (u64::from(SEMITONE_RATIO_Q30[semi]) * u64::from(CENT_RATIO_Q30[cent]) + (1 << 29)) >> 30;
    // x（31 ビット）× f（8 ビット）× 係数（22 ビット）も u64 に収まる
    x + ((x * f * Q8_LN2_Q40 + (1 << 39)) >> 40)
}

/// `v × 2^shift` を求める（`shift` が負なら四捨五入して右へずらす）。`u64` に収まらなければ `u64::MAX`。
fn shift_round(v: u64, shift: i64) -> u64 {
    if shift >= 0 {
        if shift >= 64 || v.leading_zeros() < shift as u32 {
            u64::MAX
        } else {
            v << shift
        }
    } else if shift <= -64 {
        0
    } else {
        let s = (-shift) as u32;
        (v >> s) + ((v >> (s - 1)) & 1)
    }
}

/// 音程のずれ（`cents_q8`）から周波数の比 `2^(cents / 1200)` を Q32.32（`1 << 32` が 1.0）の整数で求める。
///
/// 何のためにあるか：[`pitch_ratio`] は `f64` で、FPU のないマイコンでは soft-float になって重い。チップの音源は
/// ビブラートなどで毎フレーム音程を変えるので、整数だけで求める。録音の再生速度（`pcm`）のように、周波数でなく
/// 比が要るところで使う。
///
/// 約束：整数の表と掛け算・シフトだけで計算し、どの環境でも同じ値になる。[`pitch_ratio`] との差は 0.001 セント程度。
/// 0 は `1 << 32`、+1200 セントは `2 << 32`（オクターブはちょうど 2 倍）。大きすぎる比は `u64::MAX`、小さすぎる比は 0 に収める。
pub fn ratio_q32(cents_q8: i32) -> u64 {
    let t = i64::from(cents_q8);
    let oct = t.div_euclid(OCTAVE_Q8);
    let rem = t.rem_euclid(OCTAVE_Q8) as u32;
    // Q2.30 → Q32.32 は 2 ビット左
    shift_round(octave_frac_q30(rem), oct + 2)
}

/// MIDI のノート番号 `key` を `cents_q8` だけずらした周波数を、Q16.16（1/65536 Hz の単位）の整数で求める。
///
/// 何のためにあるか：チップの音源が音の高さをレジスタの値（周期・分周値・F ナンバーなど）に直すときの、共通の
/// 入り口。[`crate::key_to_hz`] `×` [`pitch_ratio`] の `f64` の計算を置き換え、マイコンでも整数の掛け算と
/// シフトだけで済むようにする（ビブラート・デチューン・ポルタメントで毎フレーム呼ばれる）。
///
/// なぜこの形か：A4（ノート 69）= 440Hz を基準に、ノートとずれを「セント × 256」にまとめて、オクターブ（シフト）・
/// 半音（12 個の表）・セント（100 個の表）・1/256 セント（1 次の補正）に分ける。A の音はちょうど 440Hz の
/// 2 のべき乗倍になる。Q16.16 にしたのは、各音源の割り算（`クロック ÷ (分周 × 周波数)`）を `u64` で行えて、
/// 可聴域（20Hz 以上）で丸めの誤差が 0.001 セント程度に収まるため。
///
/// 約束：どの環境でも同じ値になる。[`crate::key_to_hz`] `×` [`pitch_ratio`] との差は、20Hz 以上で 0.01 セント未満。
/// 0 になるのは 1/131072 Hz 未満の音だけで、使う側は 0 を「音の高さがない」として扱う。
pub fn hz_q16(key: u8, cents_q8: i32) -> u64 {
    // 440Hz を Q16.16 で表した値
    const A4_Q16: u64 = 440 << 16;
    let t = (i64::from(key) - 69) * SEMITONE_Q8 + i64::from(cents_q8);
    let oct = t.div_euclid(OCTAVE_Q8);
    let rem = t.rem_euclid(OCTAVE_Q8) as u32;
    // 25 ビット × 31 ビットなので u64 に収まる。Q2.30 の分を戻してからオクターブだけずらす
    shift_round(A4_Q16 * octave_frac_q30(rem), oct - 30)
}

/// 周波数（Hz、`f64`）を Q16.16 の整数にする（四捨五入。0 以下と NaN は 0、大きすぎる値は `u64::MAX`）。
///
/// `f64` の周波数を受け取る公開の関数（例：`AySynth::tone_period_for`）が、中で [`hz_q16`] と同じ整数の式を
/// 使うためのつなぎ。チップの音源の内部の道（`set_pitch`・`note_on`）では使わない。
pub fn hz_to_q16(hz: f64) -> u64 {
    let x = hz * 65536.0;
    if x.is_nan() || x <= 0.0 {
        0
    } else if x >= u64::MAX as f64 {
        u64::MAX
    } else {
        (x + 0.5) as u64
    }
}

/// `クロック ÷ (div × 周波数)` を四捨五入して求める（チップの周期・分周値の共通の式）。`hz_q16` は Q16.16。
/// 周波数が 0 なら `u64::MAX`（使う側は自分の上限に収める）。
#[cfg(any(
    feature = "ay",
    feature = "sn76489",
    feature = "apu2a03",
    feature = "scc",
    feature = "dmg"
))]
pub(crate) fn clock_div(clock: u64, div: u64, hz_q16: u64) -> u64 {
    let den = div.saturating_mul(hz_q16);
    if den == 0 {
        return u64::MAX;
    }
    let num = clock << 16;
    (num + den / 2) / den
}

/// `lo ≤ クロック ÷ (div × 周波数) ≤ hi` か（丸める前の値で比べる。音域 `key_range` の判定に使う）。
#[cfg(any(
    feature = "ay",
    feature = "sn76489",
    feature = "apu2a03",
    feature = "scc",
    feature = "dmg"
))]
pub(crate) fn clock_div_fits(clock: u64, div: u64, hz_q16: u64, lo: u64, hi: u64) -> bool {
    let den = div.saturating_mul(hz_q16);
    let num = clock << 16;
    den > 0 && den.saturating_mul(lo) <= num && num <= den.saturating_mul(hi)
}

/// 音域（`Synth::key_range`）：音の高さ 0〜127 のうち `fits` が真になる一番下と一番上。下は 1 つも収まらなければ
/// 0、上は 127 にし、上が下より下になれば下にそろえる。チップの音源はレジスタの幅に収まるかを `fits` に渡す
/// （多くは [`clock_div_fits`]）。
#[cfg(any(
    feature = "ay",
    feature = "sn76489",
    feature = "apu2a03",
    feature = "scc",
    feature = "dmg",
    feature = "fm4"
))]
pub(crate) fn key_range_where(fits: impl Fn(u8) -> bool) -> (u8, u8) {
    let lo = (0..=127u8).find(|&k| fits(k)).unwrap_or(0);
    let hi = (0..=127u8).rev().find(|&k| fits(k)).unwrap_or(127);
    (lo, hi.max(lo))
}

/// 段の並び（デチューン・アルペジオ）の進み具合。`@env` と同じく、`*` から持続部の終わりまでを
/// 音を離すまで繰り返し、`/` から後ろが余韻（進め方は [`StepCursor`] を音量エンベロープと共有する）。
/// 余韻の最後の段では止まらず、その値を保つ（`Hold`。音そのものは音量エンベロープが止める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Steps {
    cur: StepCursor,
    /// 今の値（セント × 256）。
    value_q8: i32,
}

impl Steps {
    const OFF: Steps = Steps {
        cur: StepCursor::OFF,
        value_q8: 0,
    };

    /// 段 `pos` から、段階 `phase` で読み始める。
    fn load(&mut self, d: Detune<'_>, pos: u16, phase: Phase) {
        let s = d.steps.get(pos as usize);
        self.cur.load(phase, pos, s.1);
        self.value_q8 = s.0 as i32 * Q8;
    }

    /// 新しい音として頭から始める（なし・不正なら止める）。
    fn start(&mut self, d: Option<Detune<'_>>) {
        match d.filter(|d| d.is_valid()) {
            Some(d) => self.load(d, 0, Phase::Sustain),
            None => *self = Steps::OFF,
        }
    }

    /// 音を離す。余韻があれば余韻を始めて `true`。
    fn release(&mut self, d: Option<Detune<'_>>) -> bool {
        if let (Phase::Sustain | Phase::Hold, Some(d)) = (self.cur.phase, d) {
            if let (true, Some(r)) = (d.is_valid(), d.release_at) {
                self.load(d, r, Phase::Release);
                return true;
            }
        }
        false
    }

    /// 1フレーム進める。値が変わったら `true`。選択が外れた（`None`・不正）なら止める。
    fn advance(&mut self, d: Option<Detune<'_>>) -> bool {
        let Some(d) = d.filter(|d| d.is_valid()) else {
            if self.cur.phase != Phase::Off {
                self.cur.phase = Phase::Off;
            }
            return false;
        };
        let frames = |n: usize| d.steps.get(n).1;
        match self.cur.advance(
            d.sustain_len(),
            d.steps.len(),
            d.loop_at,
            Phase::Hold,
            frames,
        ) {
            Advance::Wait | Advance::Stop | Advance::End => false,
            Advance::To(next) => {
                let q = d.steps.get(next).0 as i32 * Q8;
                let changed = q != self.value_q8;
                self.value_q8 = q;
                changed
            }
        }
    }
}

/// 1チャンネル分の音程エフェクトの進み具合。
///
/// 音の頭で [`PitchChannel::note_on`]（音源の `note_on` より**前**に呼ぶ）、音を離すときに
/// [`PitchChannel::note_off`]、毎サンプル [`PitchChannel::tick`] を呼ぶ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchChannel {
    /// 最後に音源へ渡したずれ。
    sent: i32,
    // ビブラート
    vib_frames: u32,
    vib_phase: u16,
    /// デチューン
    detune: Steps,
    /// アルペジオ（半音 × 100 セントの段として、デチューンと同じ規則で進める）
    arp: Steps,
    // ポルタメント（音の頭から `glide_total` フレームかけて、0 から `glide_target_q8` まで直線で動く）
    glide_target_q8: i32,
    glide_total: u16,
    glide_pos: u16,
    glide_cur_q8: i32,
    /// `note_off` でずれが変わったので、次の `tick` で音源へ渡す。
    dirty: bool,
    /// フレームの速さ（50 か 60）と端数。`reset` では速さを変えない。
    clock: FrameClock,
}

impl Default for PitchChannel {
    fn default() -> Self {
        Self::NEW
    }
}

fn take_flag(d: &mut bool) -> bool {
    let v = *d;
    *d = false;
    v
}

/// ビブラートの位相の初期値。三角波が 0 から上がり始める位置。
const VIB_PHASE_START: u16 = 16384;

impl PitchChannel {
    /// ずれなしの状態。
    pub const NEW: PitchChannel = PitchChannel {
        sent: 0,
        vib_frames: 0,
        vib_phase: VIB_PHASE_START,
        detune: Steps::OFF,
        arp: Steps::OFF,
        glide_target_q8: 0,
        glide_total: 0,
        glide_pos: 0,
        glide_cur_q8: 0,
        dirty: false,
        clock: FrameClock::new(FRAME_HZ as u8),
    };

    /// フレームの速さ（1 秒あたりのフレーム数）を指定した、ずれなしの状態。
    /// [`FRAME_RATES`](crate::envelope::FRAME_RATES) の外の値は既定の [`FRAME_HZ`] にする。
    pub const fn with_frame_hz(frame_hz: u8) -> Self {
        PitchChannel {
            clock: FrameClock::new(frame_hz),
            ..Self::NEW
        }
    }

    /// フレームの速さ（1 秒あたりのフレーム数）。
    pub fn frame_hz(&self) -> u8 {
        self.clock.hz()
    }

    /// ずれなしの状態に戻す（音源の `reset` と一緒に呼ぶ）。フレームの速さは変えない。
    pub fn reset(&mut self) {
        *self = Self::with_frame_hz(self.clock.hz());
    }

    /// 動いている（`tick` で何かが起こりうる）か。
    pub fn is_running(&self) -> bool {
        self.detune.cur.phase != Phase::Off
            || self.arp.cur.phase != Phase::Off
            || self.glide_pos < self.glide_total
    }

    /// ポルタメントを始める。音の頭（[`PitchChannel::note_on`] の直後）に呼ぶ。
    /// 音程を `cents` セントだけ、`frames` フレーム（既定で 1/60 秒）かけて直線で動かし、そのあとは保つ。
    /// `frames` が 0 なら、すぐに `cents` にする。
    pub fn glide<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        cents: i16,
        frames: u16,
        vib: Option<Vibrato>,
    ) {
        self.glide_target_q8 = cents as i32 * Q8;
        self.glide_total = frames;
        self.glide_pos = 0;
        self.glide_cur_q8 = if frames == 0 { self.glide_target_q8 } else { 0 };
        self.apply(synth, ch, vib);
    }

    /// 音を鳴らす前に呼ぶ。`retrigger` が真なら新しい音として、ビブラートの遅れとデチューン・
    /// アルペジオを頭から始める。偽（レガート）なら進み具合をそのままにする。
    /// 音程のずれが変わるなら、先に音源へ [`Synth::set_pitch`] で渡す。
    pub fn note_on<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        retrigger: bool,
        fx: PitchFx<'_>,
    ) {
        if retrigger {
            self.glide_target_q8 = 0;
            self.glide_total = 0;
            self.glide_pos = 0;
            self.glide_cur_q8 = 0;
            self.vib_frames = 0;
            self.vib_phase = VIB_PHASE_START;
            self.clock.restart();
            self.detune.start(fx.detune);
            self.arp.start(fx.arp);
        }
        self.apply(synth, ch, fx.vib);
    }

    /// 音を離す。デチューン・アルペジオに余韻があれば余韻を始める（ビブラートは使わない）。
    pub fn note_off(&mut self, fx: PitchFx<'_>) {
        let a = self.detune.release(fx.detune);
        let b = self.arp.release(fx.arp);
        if a || b {
            self.dirty = true;
            self.clock.restart();
        }
    }

    /// 1サンプル進める。`sounding` は音が鳴っている（または余韻中）か。鳴っていなければ
    /// ビブラートは進めない。ずれが変わったら音源へ渡す。
    pub fn tick<C: Synth + ?Sized>(
        &mut self,
        synth: &mut C,
        ch: usize,
        sounding: bool,
        fx: PitchFx<'_>,
        sample_rate: u32,
    ) {
        let PitchFx { vib, detune, arp } = fx;
        let vib_active = sounding && vib.is_some_and(|v| v.depth > 0 && v.speed > 0);
        if !self.is_running() && !vib_active {
            return;
        }
        let sr = sample_rate.max(1);
        self.clock.add_sample();
        let mut moved = take_flag(&mut self.dirty);
        while self.clock.frame(sr) {
            moved |= self.advance_glide();
            moved |= self.detune.advance(detune);
            moved |= self.arp.advance(arp);
            if sounding {
                if let Some(v) = vib {
                    self.advance_vibrato(v);
                    moved = true;
                }
            }
        }
        if moved {
            self.apply(synth, ch, vib);
        }
    }

    /// ポルタメントを1フレーム進める。ずれが変わったら `true`。
    fn advance_glide(&mut self) -> bool {
        if self.glide_pos >= self.glide_total {
            return false;
        }
        self.glide_pos += 1;
        let q =
            (self.glide_target_q8 as i64 * self.glide_pos as i64 / self.glide_total as i64) as i32;
        let changed = q != self.glide_cur_q8;
        self.glide_cur_q8 = q;
        changed
    }

    fn advance_vibrato(&mut self, v: Vibrato) {
        if self.vib_frames < v.delay as u32 {
            self.vib_frames += 1;
            return;
        }
        // 1フレームで進める位相 = 速さ(0.1Hz) / 10 / フレームの速さ 周 × 65536
        let per = VIB_SPEED_UNIT_HZ * self.clock.hz() as u32;
        let step = (v.speed as u32 * 65536 + per / 2) / per;
        self.vib_phase = self.vib_phase.wrapping_add(step as u16);
    }

    /// 現在のずれ（セント × 256）。
    fn offset(&self, vib: Option<Vibrato>) -> i32 {
        let mut q = self.detune.value_q8 + self.arp.value_q8 + self.glide_cur_q8;
        if let Some(v) = vib {
            if self.vib_frames >= v.delay as u32 && v.depth > 0 && v.speed > 0 {
                // 三角波：位相 16384 で 0、32768 で +ピーク、49152 で 0、65536（= 0）で -ピーク
                let x = self.vib_phase as i32;
                let tri = if x < 32768 { x - 16384 } else { 49152 - x }; // -16384〜16384
                                                                         // 深さ(セント) × tri/16384 × 256 = 深さ × tri / 64
                q += v.depth as i32 * tri / 64;
            }
        }
        q
    }

    fn apply<C: Synth + ?Sized>(&mut self, synth: &mut C, ch: usize, vib: Option<Vibrato>) {
        let q = self.offset(vib);
        if q != self.sent {
            self.sent = q;
            synth.set_pitch(ch, q);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 音程エフェクトの組（ビブラート, デチューン, アルペジオ）。
    fn fx<'a>(
        vib: Option<Vibrato>,
        detune: Option<Detune<'a>>,
        arp: Option<Detune<'a>>,
    ) -> PitchFx<'a> {
        PitchFx { vib, detune, arp }
    }

    struct Log {
        pitches: [i32; 64],
        n: usize,
    }

    impl Log {
        fn new() -> Self {
            Log {
                pitches: [0; 64],
                n: 0,
            }
        }
    }

    impl Synth for Log {
        fn channels(&self) -> usize {
            1
        }
        fn reset(&mut self) {}
        fn set_tone(&mut self, _: usize, _: u8) {}
        fn set_param(&mut self, _: usize, _: u8, _: u32) {}
        fn note_on(&mut self, _: usize, _: u8, _: u8) {}
        fn note_off(&mut self, _: usize) {}
        fn set_volume(&mut self, _: usize, _: u8) {}
        fn set_pitch(&mut self, _: usize, cents_q8: i32) {
            if self.n < self.pitches.len() {
                self.pitches[self.n] = cents_q8;
            }
            self.n += 1;
        }
        fn next(&mut self, _: u32) -> [f32; 2] {
            [0.0; 2]
        }
    }

    /// 0.01 セントの比の幅（`2^(0.01 / 1200) − 1`）。
    const CENT_0_01: f64 = 5.776e-6;

    #[test]
    fn hz_q16_matches_the_float_formula() {
        // 全ノート × ±4800 セントの範囲で、f64 の式（今までの計算）と 0.01 セント未満で一致する（20Hz 以上）
        let mut worst = 0.0f64;
        for key in 0..=127u8 {
            let mut c = -4800 * Q8;
            while c <= 4800 * Q8 {
                let want = crate::key_to_hz(key) * pitch_ratio(c);
                if (20.0..200_000.0).contains(&want) {
                    let got = hz_q16(key, c) as f64 / 65536.0;
                    let e = (got / want - 1.0).abs();
                    worst = worst.max(e);
                }
                c += 977; // 素数の刻みで、半音・セント・1/256 セントの位置をまんべんなく通る
            }
        }
        assert!(worst < CENT_0_01, "最大の差 {worst}");
    }

    #[test]
    fn hz_q16_is_exact_on_a_and_monotonic() {
        assert_eq!(hz_q16(69, 0), 440 << 16);
        assert_eq!(hz_q16(81, 0), 880 << 16);
        assert_eq!(hz_q16(57, 0), 220 << 16);
        assert_eq!(hz_q16(69, 1200 * Q8), 880 << 16);
        assert_eq!(hz_q16(69, -2400 * Q8), 110 << 16);
        let mut prev = 0;
        for key in 0..=127u8 {
            for c in [0, 1, 255, 256, 2560, 25_599] {
                let h = hz_q16(key, c);
                assert!(h >= prev, "ノート {key} ずれ {c}");
                prev = h;
            }
        }
        // 極端なずれでも溢れずに収まる
        assert_eq!(hz_q16(127, i32::MAX), u64::MAX);
        assert_eq!(hz_q16(0, i32::MIN), 0);
    }

    #[test]
    fn ratio_q32_matches_pitch_ratio() {
        assert_eq!(ratio_q32(0), 1 << 32);
        assert_eq!(ratio_q32(1200 * Q8), 2 << 32);
        assert_eq!(ratio_q32(-1200 * Q8), 1 << 31);
        let mut c = -12_700 * Q8;
        while c <= 12_700 * Q8 {
            let want = pitch_ratio(c);
            let got = ratio_q32(c) as f64 / 4_294_967_296.0;
            assert!(
                (got / want - 1.0).abs() < CENT_0_01,
                "ずれ {c}: {got} と {want}"
            );
            c += 7919;
        }
    }

    #[test]
    fn hz_to_q16_rounds() {
        assert_eq!(hz_to_q16(440.0), 440 << 16);
        assert_eq!(hz_to_q16(0.0), 0);
        assert_eq!(hz_to_q16(-1.0), 0);
        assert_eq!(hz_to_q16(f64::NAN), 0);
        assert_eq!(hz_to_q16(1.0e30), u64::MAX);
    }

    #[test]
    fn ratio_matches_equal_temperament() {
        assert_eq!(pitch_ratio(0), 1.0);
        assert_eq!(pitch_ratio(1200 * Q8), 2.0);
        assert_eq!(pitch_ratio(-1200 * Q8), 0.5);
        assert_eq!(pitch_ratio(2400 * Q8), 4.0);
        // 半音 = 100 セント
        let semitone = pitch_ratio(100 * Q8);
        assert!((semitone - 1.059_463_094_359_295_3).abs() < 1e-12);
        assert!((pitch_ratio(-100 * Q8) - 1.0 / semitone).abs() < 1e-12);
        // 1セント未満の端数
        assert!((pitch_ratio(1) - 2f64.powf(1.0 / (1200.0 * 256.0))).abs() < 1e-14);
    }

    #[test]
    fn vibrato_waits_for_delay_then_swings_by_depth() {
        let v = Vibrato {
            delay: 3,
            speed: 100, // 10Hz → 1周 6フレーム
            depth: 40,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(Some(v), None, None));
        assert_eq!(synth.n, 0);
        // サンプルレート 60 なら 1サンプル = 1フレーム
        let mut seen = [0i32; 32];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(Some(v), None, None), 60);
            *s = pc.sent;
        }
        // 遅れの間（3フレーム）は 0
        assert_eq!(&seen[..2], [0, 0]);
        let max = seen.iter().copied().max().unwrap();
        let min = seen.iter().copied().min().unwrap();
        // ±深さ（セント × 256）の範囲に収まり、ほぼ届く
        // 1周期が6フレームなので、標本化された山は深さまでは届かない（約 2/3 以上）
        assert!((20 * Q8..=40 * Q8).contains(&max), "{max}");
        assert!((-40 * Q8..=-20 * Q8).contains(&min), "{min}");
        // 周期はほぼ 6 フレーム：正の最大が 6 フレームおきに現れる
        let mut peaks = [0usize; 16];
        let mut n = 0;
        for i in 1..seen.len() - 1 {
            if seen[i] > seen[i - 1] && seen[i] >= seen[i + 1] {
                peaks[n] = i;
                n += 1;
            }
        }
        assert!(n >= 3);
        for w in peaks[..n].windows(2) {
            assert_eq!(w[1] - w[0], 6);
        }
    }

    #[test]
    fn vibrato_keeps_its_speed_in_hz_at_50_frames() {
        let v = Vibrato {
            delay: 0,
            speed: 100, // 10Hz → 50 フレームなら 1周 5フレーム
            depth: 40,
        };
        let mut pc = PitchChannel::with_frame_hz(50);
        assert_eq!(pc.frame_hz(), 50);
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(Some(v), None, None));
        let mut seen = [0i32; 31];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(Some(v), None, None), 50);
            *s = pc.sent;
        }
        let mut peaks = [0usize; 16];
        let mut n = 0;
        for i in 1..seen.len() - 1 {
            if seen[i] > seen[i - 1] && seen[i] >= seen[i + 1] {
                peaks[n] = i;
                n += 1;
            }
        }
        assert!(n >= 3);
        for w in peaks[..n].windows(2) {
            assert_eq!(w[1] - w[0], 5);
        }
        // reset でフレームの速さは変わらない。範囲外の値は既定の 60
        pc.reset();
        assert_eq!(pc.frame_hz(), 50);
        assert_eq!(PitchChannel::with_frame_hz(55).frame_hz(), 60);
    }

    #[test]
    fn vibrato_does_not_run_while_silent() {
        let v = Vibrato {
            delay: 0,
            speed: 50,
            depth: 50,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        for _ in 0..100 {
            pc.tick(&mut synth, 0, false, fx(Some(v), None, None), 60);
        }
        assert_eq!(synth.n, 0);
    }

    #[test]
    fn detune_steps_loop_and_release() {
        let steps = [(0, 2), (-20, 1), (20, 1), (-50, 2)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: Some(1),
            release_at: Some(3),
        };
        assert!(d.is_valid());
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        let mut seen = [0i32; 8];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
            *s = pc.sent / Q8;
        }
        // 0 を2フレーム、その後 -20 と 20 を繰り返す
        assert_eq!(seen, [0, -20, 20, -20, 20, -20, 20, -20]);
        pc.note_off(fx(None, Some(d), None));
        let mut after = [0i32; 4];
        for s in after.iter_mut() {
            pc.tick(&mut synth, 0, false, fx(None, Some(d), None), 60);
            *s = pc.sent / Q8;
        }
        // 余韻の値 -50 に変わり、そのまま止まる
        assert_eq!(after, [-50, -50, -50, -50]);
    }

    #[test]
    fn retrigger_restarts_but_legato_does_not() {
        let steps = [(10, 1), (30, 1)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: None,
            release_at: None,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 10 * Q8);
        pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
        assert_eq!(pc.sent, 30 * Q8);
        pc.note_on(&mut synth, 0, false, fx(None, Some(d), None));
        assert_eq!(pc.sent, 30 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 10 * Q8);
    }

    #[test]
    fn invalid_detune_is_ignored() {
        let d = Detune {
            steps: (&[][..]).into(),
            loop_at: None,
            release_at: None,
        };
        assert!(!d.is_valid());
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert!(!pc.is_running());
        assert_eq!(synth.n, 0);
    }

    #[test]
    fn glide_moves_in_a_straight_line_and_holds() {
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        pc.glide(&mut synth, 0, 400, 4, None);
        assert!(pc.is_running());
        let mut seen = [0i32; 6];
        for s in seen.iter_mut() {
            pc.tick(&mut synth, 0, true, fx(None, None, None), 60);
            *s = pc.sent / Q8;
        }
        // 4 フレームで 400 セント：100 ずつ、そのあとは保つ
        assert_eq!(seen, [100, 200, 300, 400, 400, 400]);
        assert!(!pc.is_running());
    }

    #[test]
    fn glide_goes_down_and_zero_frames_jumps() {
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        pc.glide(&mut synth, 0, -200, 2, None);
        pc.tick(&mut synth, 0, true, fx(None, None, None), 60);
        assert_eq!(pc.sent, -100 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, None, None));
        assert_eq!(pc.sent, 0);
        pc.glide(&mut synth, 0, 300, 0, None);
        assert_eq!(pc.sent, 300 * Q8);
    }

    #[test]
    fn glide_adds_to_detune_and_resets_on_retrigger() {
        let steps = [(50, 1)];
        let d = Detune {
            steps: (&steps[..]).into(),
            loop_at: None,
            release_at: None,
        };
        let mut pc = PitchChannel::NEW;
        let mut synth = Log::new();
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        pc.glide(&mut synth, 0, 100, 1, None);
        pc.tick(&mut synth, 0, true, fx(None, Some(d), None), 60);
        assert_eq!(pc.sent, 150 * Q8);
        // レガートでは保つ。新しい音ではポルタメントの分が消える
        pc.note_on(&mut synth, 0, false, fx(None, Some(d), None));
        assert_eq!(pc.sent, 150 * Q8);
        pc.note_on(&mut synth, 0, true, fx(None, Some(d), None));
        assert_eq!(pc.sent, 50 * Q8);
    }
}
