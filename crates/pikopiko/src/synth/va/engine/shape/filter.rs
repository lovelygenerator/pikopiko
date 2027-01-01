//! フィルター：トラックの音色のフィルター（`VoiceFilter`。種類・傾き・前段のハイパス）、強弱で開きを
//! 変える量（`vel_cutoff_offset`）、`cutoff` の目盛りから周波数への換算（`cutoff_hz`）、
//! フォルマント（母音の 3 つの山、`formant_hz`）。
//!
//! 係数は [`FILTER_UPDATE`] サンプルおきに求め直す（毎サンプルの `tan` を省く）。

use super::*;
use crate::synth::va::dsp::Oversample2x;

/// 母音（`vowel` の 0・100・200・300・400 = あ・い・う・え・お）の、第 1〜第 3 フォルマントの周波数(Hz)。
/// 間の値は隣り合う母音の間を直線で補う。
pub(in crate::synth::va::engine) const VOWELS: [[f32; 3]; 5] = [
    [800.0, 1200.0, 2800.0],
    [300.0, 2300.0, 3000.0],
    [350.0, 1300.0, 2400.0],
    [450.0, 1950.0, 2700.0],
    [450.0, 850.0, 2600.0],
];

/// 第 1〜第 3 フォルマントの音量と、帯域の幅（状態変数フィルターの k。小さいほど狭い）。
pub(in crate::synth::va::engine) const FORMANT_GAIN: [f32; 3] = [1.0, 0.5, 0.25];

pub(in crate::synth::va::engine) const FORMANT_K: [f32; 3] = [0.14, 0.1, 0.08];

/// フォルマントを通した音を、通す前とおおよそ同じ大きさにする倍率。
pub(in crate::synth::va::engine) const FORMANT_MAKEUP: f32 = 4.5;

/// `vowel`（0〜400、LFO を足した値）と `formant_shift` から、3 つのフォルマントの周波数(Hz)。
pub(in crate::synth::va::engine) fn formant_hz(vowel: f32, shift: f32) -> [f32; 3] {
    let v = vowel.clamp(0.0, 400.0) / 100.0;
    let i = (v as usize).min(3);
    let t = v - i as f32;
    let k = m::exp2((shift - 12.0) / 12.0);
    let (a, b) = (VOWELS[i], VOWELS[i + 1]);
    [
        (a[0] + (b[0] - a[0]) * t) * k,
        (a[1] + (b[1] - a[1]) * t) * k,
        (a[2] + (b[2] - a[2]) * t) * k,
    ]
}

/// `ftype` の値。
pub(in crate::synth::va::engine) const FTYPE_LOWPASS: u32 = 0;

pub(in crate::synth::va::engine) const FTYPE_HIGHPASS: u32 = 1;

pub(in crate::synth::va::engine) const FTYPE_BANDPASS: u32 = 2;

pub(in crate::synth::va::engine) const FTYPE_NOTCH: u32 = 3;

pub(in crate::synth::va::engine) const SQRT_2: f32 = core::f32::consts::SQRT_2;

/// 強弱でフィルターを閉じる量（`cutoff` と同じ 0〜127 の目盛り）。
///
/// `v15` を基準（0）にして、1 段下がるごとに `vel_cutoff` × 4 / 100 だけ閉じる。
/// `vel_cutoff=100` なら `v12` で 12（約 1 オクターブ）、`v8` で 28（約 2.2 オクターブ）閉じる。
/// 基準を一番大きい `v15` にしたのは、`vel_cutoff` を足しても `v15` の音が足す前と 1 サンプルも
/// 変わらないようにするため（既存の音色に足して、強く鳴らす音の明るさを保ったまま弱い音だけをこもらせる）。
/// `v0` は無音なので、どれだけ閉じても聞こえ方は変わらない。
///
/// 表情（`expr`）が 100 より小さいときも、[`EXPR_CUTOFF`] × (100 − `expr`) / 100 だけ閉じる
/// （弓を軽く当てる・息を弱くすると倍音が減る）。`expr` 100（既定）では閉じない。
///
/// 物理モデルの弦（`string`）では、ミュートは弦の減衰で作るのでフィルターは閉じない。
pub(in crate::synth::va::engine) fn vel_cutoff_offset(
    pv: ParamView<'_>,
    vel: u8,
    string: bool,
) -> f32 {
    let amount = pv.raw(param::VEL_CUTOFF) as f32;
    let expr = pv.raw(param::EXPR).min(100);
    let mut offset = if string {
        0.0
    } else {
        mute_amount(pv, vel) * MUTE_CUTOFF
    };
    if amount > 0.0 {
        offset = (15 - vel.min(15)) as f32 * amount * 4.0 / 100.0;
    }
    if expr < 100 {
        offset += (100 - expr) as f32 * EXPR_CUTOFF / 100.0;
    }
    offset
}

/// ブリッジミュート（`mute`）の強さ（0〜1）。`mute_vel` が大きいほど、強く弾いた音（`v` が大きい音）は
/// ミュートが弱まる（刻みの中でアクセントの音だけを開ける）。`mute` 0（既定）では 0 を返す。
pub(in crate::synth::va::engine) fn mute_amount(pv: ParamView<'_>, vel: u8) -> f32 {
    let mute = pv.unit(param::MUTE);
    if mute <= 0.0 {
        return 0.0;
    }
    let open = pv.unit(param::MUTE_VEL) * vel.min(15) as f32 / 15.0;
    mute * (1.0 - open)
}

/// ミュートが `1` のときにフィルターを閉じる量（`cutoff` の目盛り。48 ≒ 3.8 オクターブ）。
pub(in crate::synth::va::engine) const MUTE_CUTOFF: f32 = 48.0;

/// ミュートが `1` のときに、減衰・消える時間を縮める割合（時間に `1 - 0.8 × ミュート` を掛ける）。
pub(in crate::synth::va::engine) const MUTE_SHORTEN: f32 = 0.8;

/// 表情（`expr`）が 0 のときにフィルターを閉じる量（`cutoff` の目盛り。32 ≒ 2.5 オクターブ）。
/// `vel_cutoff=100` で `v8` にしたとき（28）と同じくらいにした。
pub(in crate::synth::va::engine) const EXPR_CUTOFF: f32 = 32.0;

/// `cutoff`・`hpf` の値(0〜127)から周波数(Hz)。本体はミキサーの部品（EQ も同じ目盛りを使う）。
pub(crate) use crate::mixer::dsp::cutoff_hz;

/// フィルターの出力から、`ftype` の種類のものを選ぶ。
pub(in crate::synth::va::engine) fn pick(o: dsp::SvfOut, ftype: u32) -> f32 {
    match ftype {
        FTYPE_HIGHPASS => o.hp,
        FTYPE_BANDPASS => o.bp,
        FTYPE_NOTCH => o.lp + o.hp,
        _ => o.lp,
    }
}

/// 歪みの丸め（有理式の tanh もどき。四則演算だけで、どの環境でも同じ値）。
fn soft(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

/// ラダーフィルター（4 つの 1 次ローパスを直列にし、出力を入力へ戻す 24dB/oct。`fmode` 1）。
/// 戻す量（共振）を上げると自己発振に近づき、入力の丸め（[`soft`]）で大きさが収まる。
#[derive(Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct Ladder {
    y: [f32; 4],
}

impl Ladder {
    /// `g` は 1 次ローパスの係数（0〜1）、`k` は戻す量（0〜3.8）。
    fn process(&mut self, x: f32, g: f32, k: f32) -> f32 {
        let u = soft(x - k * self.y[3]);
        self.y[0] += g * (u - self.y[0]);
        self.y[1] += g * (self.y[0] - self.y[1]);
        self.y[2] += g * (self.y[1] - self.y[2]);
        self.y[3] += g * (self.y[2] - self.y[3]);
        // 共振で低域が痩せる分を持ち上げる
        self.y[3] * (1.0 + k * 0.7)
    }

    fn clear(&mut self) {
        self.y = [0.0; 4];
    }
}

/// 1 つの音のフィルター（前段のハイパス → メインのフィルター（12dB/oct、24dB/oct なら 2 段））。
///
/// 単音・パラフォニックの和音ではトラックに 1 つ、ポリフォニック（`poly` 1）では音ごとに 1 つ持つ。
/// どちらも同じ計算にするため、ここにまとめた（計算の順は分ける前と同じで、音は 1 サンプルも変わらない）。
/// 係数は [`VoiceFilter::update`] で数サンプル（[`FILTER_UPDATE`]）おきに決め、
/// [`VoiceFilter::process`] で毎サンプル通す。
#[derive(Clone, Copy, Default)]
pub(in crate::synth::va::engine) struct VoiceFilter {
    pub(in crate::synth::va::engine) filt: [Svf; 2],
    /// 24dB/oct のときの 2 段目(左右)。
    pub(in crate::synth::va::engine) filt2: [Svf; 2],
    /// フィルターの前の、低音を削るハイパス(左右)。
    pub(in crate::synth::va::engine) hpf: [Svf; 2],
    /// 強弱で閉じている（`vel_cutoff`・`vel_tone` が 0 でなく、`v` が 15 より小さい）。開ききったフィルターを
    /// 通さずに済ませる判定に使う（`v15` の音を `vel_cutoff` を足す前と同じにするため）。
    pub(in crate::synth::va::engine) vel_closed: bool,
    /// 音色全体の明るさ（`tone_bright`）。
    bright: BrightShelf,
    /// ハーモニクス用の帯域のフィルター（`harm`。左右）と、元の音との混ぜ具合。
    harm: [Svf; 2],
    harm_on: bool,
    harm_mix: f32,
    /// フィードバック用の細い帯域のフィルター（`fbk`。左右）と、足す量。
    fbk: [Svf; 2],
    fbk_gain: f32,
    /// ラダー（`fmode` 1。左右）と、その係数（`g`・戻す量 `k`）。
    ladder: [Ladder; 2],
    lad_g: f32,
    lad_k: f32,
    /// 2 つ目のフィルター（`f2`。左右）。
    filt_b: [Svf; 2],
    /// 入力の歪みの強さ（`fdrive`）。0 なら歪ませない。
    drive: f32,
    /// 入力の歪みを 2 倍のレートで計算するか（`fdrive_os`）と、その上げ下げ（左右）。
    drive_os: bool,
    over: [Oversample2x; 2],
}

/// フィルターが読むパラメータ（種類・傾き・前段のハイパス・ラダー・2 つ目のフィルター・ハーモニクス・
/// フィードバック・入力の歪み、強弱と表情とブリッジミュートで閉じる量）。
impl ReadsParams for VoiceFilter {
    const USES: &'static [usize] = &[
        id8(param::CUTOFF),
        id8(param::RES),
        id8(param::FENV),
        id8(param::FTYPE),
        id8(param::FSLOPE),
        id8(param::HPF),
        id8(param::VEL_CUTOFF),
        id16(param::VEL_TONE),
        id16(param::TONE_BRIGHT),
        id8(param::EXPR),
        id8(param::MUTE),
        id8(param::MUTE_VEL),
        id8(param::NHARM),
        id8(param::NHARM_MIX),
        id8(param::FBK),
        id8(param::FBK_TIME),
        id16(param::FMODE),
        id16(param::FDRIVE),
        id16(param::FDRIVE_OS),
        id16(param::F2),
        id16(param::F2_TYPE),
        id16(param::F2_CUT),
        id16(param::HPF_KEY),
    ];
}

/// `hpf_key` が基準にする音の高さ（C4、Hz）。`hpf` の値はこの高さの音を弾いたときの周波数になる。
const HPF_KEY_REF_HZ: f32 = 261.63;

/// 鳴っている音の高さと、鳴らし始めてからの秒数（ハーモニクス・フィードバックが使う）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct NoteClock {
    pub(in crate::synth::va::engine) freq: f32,
    pub(in crate::synth::va::engine) age: f32,
    /// 物理モデルの弦（`@17`）の音か。ミュート・ハーモニクス・フィードバックは弦の中で作るので、
    /// フィルターの近似（閉じる・帯域で残す・帯域を育てる）は掛けない。
    pub(in crate::synth::va::engine) string: bool,
    /// 弱い音の柔らかさを音の元で作るか（FM・加算合成。`vel_tone` でフィルターを閉じない）。
    pub(in crate::synth::va::engine) soft_source: bool,
    /// ドラムの音か（音符の高さを音に使わないので、明るさの境を決まった高さにする）。
    pub(in crate::synth::va::engine) drum: bool,
}

/// 音色全体の明るさ（`tone_bright`）：高い倍音だけを上げ下げする棚。
///
/// フィルターの開きや FM の深さを動かす形にしないのは、音色によって効きが違うため（開ききったフィルターはそれ以上
/// 開けず、FM は深くしても明るくなるとは限らない）。音の元がどう作られていても後から同じだけ変えれば、どの音色でも
/// 同じ意味になる。境は鳴らす高さに合わせるので、低い音でも高い音でも同じ倍音から上が変わる。
#[derive(Clone, Copy, Default)]
struct BrightShelf {
    /// 高い成分に掛ける倍率から 1 を引いた値（0 なら通さない）。
    lift: f32,
    /// 境の 1 次のローパスの係数と、その出力（左右）。
    k: f32,
    low: [f32; 2],
}

impl BrightShelf {
    /// `tone_bright` が 200（0）のとき、高い成分を何倍（何分の 1）にするか：2 の何乗か（2 = 12dB）。
    const OCTAVES: f32 = 2.0;
    /// 境：鳴らす高さの何倍か。基音は残し、2〜3 倍音から上を動かす。
    const HARMONIC: f32 = 2.5;
    /// ドラムの境（Hz）。胴の音は残し、皮・金物の高い音を動かす（ドラムは音符の高さを音に使わない）。
    const DRUM_HZ: f32 = 2000.0;

    fn update(&mut self, pv: ParamView<'_>, note: &NoteClock, sr: f32) {
        let amount = pv.raw(param::TONE_BRIGHT).min(200);
        if amount == 100 {
            self.lift = 0.0;
            return;
        }
        self.lift = m::exp2((amount as f32 / 100.0 - 1.0) * Self::OCTAVES) - 1.0;
        let hz = if note.drum {
            Self::DRUM_HZ
        } else {
            note.freq * Self::HARMONIC
        };
        self.k = 1.0 - m::exp(-core::f32::consts::TAU * hz.min(sr * 0.2) / sr);
    }

    #[inline(always)]
    fn process(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.lift == 0.0 {
            return (l, r);
        }
        self.low[0] += (l - self.low[0]) * self.k;
        self.low[1] += (r - self.low[1]) * self.k;
        (
            l + (l - self.low[0]) * self.lift,
            r + (r - self.low[1]) * self.lift,
        )
    }
}

/// ハーモニクスの帯域の鋭さ（`Svf` の `q_k`。小さいほど細い）と、通した音の補正（`q_k` を掛けて山を 1 にし、
/// 倍音が基音より弱い分を持ち上げる）。
const HARM_K: f32 = 0.5;
const HARM_GAIN: f32 = 2.0;
/// フィードバックの帯域の鋭さと、足す量の上限（`fbk` 100 で歪みの前に基音のおよそ 8 倍まで）。
const FBK_K: f32 = 0.1;
const FBK_BOOST: f32 = 8.0;

impl VoiceFilter {
    /// 係数を決める。`fenv` はフィルターのエンベロープの今の大きさ（新しい音で 1）、
    /// `vel` はトラックの今の音量（`v`、0〜15）。
    ///
    /// `vel_cutoff` が 0 でなければ、`v` が 15 より小さいほどフィルターを閉じる（[`vel_cutoff_offset`]）。
    /// 生の楽器（特に金管）は強く吹くほど倍音が増えて明るくなり、弱いとこもる。音量だけが変わる
    /// シンセの音が「平板・デジタルっぽい」と聞こえる大きな理由なので、`v` を音色にも効かせる。
    pub(in crate::synth::va::engine) fn update(
        &mut self,
        pv: ParamView<'_>,
        fenv: f32,
        vel: u8,
        note: NoteClock,
        md: &Mods,
        sr: f32,
    ) {
        let mut cut = (pv.get(param::CUTOFF) + pv.get(param::FENV) * fenv).min(127.0);
        let offset = vel_cutoff_offset(pv, vel, note.string);
        self.vel_closed = offset > 0.0;
        cut = (cut - offset).max(0.0);
        if !note.soft_source && (1..15).contains(&vel) {
            let soft = softness(pv.raw(param::VEL_TONE), vel as f32 / 15.0);
            if soft > 0.0 {
                self.vel_closed = true;
                cut = close_filter(cut, soft, note.freq);
            }
        }
        if md.has(LFO_CUTOFF) {
            cut = (cut + md.sum[LFO_CUTOFF] * 64.0).clamp(0.0, 127.0);
        }
        self.bright.update(pv, &note, sr);
        let hz = cutoff_hz(cut);
        let mut res = pv.get(param::RES);
        if md.has(LFO_RES) {
            res = (res + md.sum[LFO_RES] * 50.0).clamp(0.0, 100.0);
        }
        let k = 2.0 - 1.9 * res / 100.0;
        self.filt[0].set(hz, k, sr);
        self.filt[1].set(hz, k, sr);
        if pv.raw(param::FMODE) > 0 {
            self.lad_g = (1.0 - m::exp(-core::f32::consts::TAU * hz.min(sr * 0.45) / sr)).min(0.95);
            self.lad_k = res / 100.0 * 3.8;
        }
        self.drive = pv.raw(param::FDRIVE) as f32 / 100.0;
        self.drive_os = pv.raw(param::FDRIVE_OS) > 0;
        if pv.raw(param::F2) > 0 {
            let cut2 = (cut + pv.raw(param::F2_CUT) as f32 - 64.0).clamp(0.0, 127.0);
            let hz2 = cutoff_hz(cut2);
            self.filt_b[0].set(hz2, k, sr);
            self.filt_b[1].set(hz2, k, sr);
        }
        if pv.raw(param::FSLOPE) > 0 {
            // 2段目は共振させない(Q ≒ 0.7)。共振は1段目だけにかける
            self.filt2[0].set(hz, SQRT_2, sr);
            self.filt2[1].set(hz, SQRT_2, sr);
        }
        let NoteClock {
            freq, age, string, ..
        } = note;
        let harm = pv.raw(param::NHARM);
        self.harm_on = harm > 0 && !string;
        if self.harm_on {
            let hz = freq * (harm.min(3) + 1) as f32;
            self.harm[0].set(hz, HARM_K, sr);
            self.harm[1].set(hz, HARM_K, sr);
            self.harm_mix = pv.get(param::NHARM_MIX).min(100.0) / 100.0;
        }
        self.fbk_gain = 0.0;
        let fbk = pv.get(param::FBK);
        if fbk > 0.0 && !string {
            // 伸ばした音が `fbk_time` を過ぎると、2 倍の倍音がゆっくり育つ（2 乗で立ち上げる）
            let time = (pv.get(param::FBK_TIME) * 0.001).max(0.05);
            let a = ((age - time) / time).clamp(0.0, 1.0);
            self.fbk_gain = fbk / 100.0 * a * a * FBK_BOOST;
            if a > 0.0 {
                self.fbk[0].set(freq * 2.0, FBK_K, sr);
                self.fbk[1].set(freq * 2.0, FBK_K, sr);
            }
        }
        let hpf = pv.get(param::HPF);
        if hpf > 0.0 {
            let mut hz = cutoff_hz(hpf);
            let key = pv.raw(param::HPF_KEY);
            if key > 0 && freq > 0.0 {
                // 音の高さに追従させる：`hpf` の値は C4 を弾いたときの周波数。100 で音程に 1:1（1 オクターブ上で 2 倍）、
                // 0 で固定。基音より下の濁りだけを切り、高い音で効きすぎ・低い音で削りすぎるのを避ける
                hz = (hz * m::powf(freq / HPF_KEY_REF_HZ, key as f32 / 100.0)).min(sr * 0.45);
            }
            self.hpf[0].set(hz, SQRT_2, sr);
            self.hpf[1].set(hz, SQRT_2, sr);
        }
    }

    /// 1 サンプル(左右)を通す。フィルターが開ききっていて動いてもいなければ、通さずに返す。
    pub(in crate::synth::va::engine) fn process(
        &mut self,
        pv: ParamView<'_>,
        md: &Mods,
        l: f32,
        r: f32,
    ) -> (f32, f32) {
        let ftype = pv.raw(param::FTYPE);
        let two_stage = pv.raw(param::FSLOPE) > 0;
        let ladder = pv.raw(param::FMODE) > 0;
        let dual = pv.raw(param::F2);
        let (mut l, mut r) = (l, r);
        if pv.get(param::HPF) > 0.0 {
            l = self.hpf[0].process(l).hp;
            r = self.hpf[1].process(r).hp;
        }
        // 入力の歪み：フィルターの前で丸める（音量は大きく変えない）
        if self.drive > 0.0 {
            let gain = 1.0 + self.drive * 6.0;
            let norm = 1.0 / gain.sqrt();
            if self.drive_os {
                l = self.over[0].process(l, |v| soft(v * gain) * norm);
                r = self.over[1].process(r, |v| soft(v * gain) * norm);
            } else {
                l = soft(l * gain) * norm;
                r = soft(r * gain) * norm;
            }
        }
        if ftype != FTYPE_LOWPASS
            || pv.get(param::CUTOFF) < 127.0
            || pv.get(param::FENV) > 0.0
            || self.vel_closed
            || md.has(LFO_CUTOFF)
            || ladder
            || dual > 0
        {
            let (in_l, in_r) = (l, r);
            if ladder {
                l = self.ladder[0].process(l, self.lad_g, self.lad_k);
                r = self.ladder[1].process(r, self.lad_g, self.lad_k);
            } else {
                l = pick(self.filt[0].process(l), ftype);
                r = pick(self.filt[1].process(r), ftype);
                if two_stage {
                    l = pick(self.filt2[0].process(l), ftype);
                    r = pick(self.filt2[1].process(r), ftype);
                }
            }
            if dual > 0 {
                let t2 = pv.raw(param::F2_TYPE);
                if dual == 1 {
                    // 直列：1 つ目の出力を 2 つ目へ通す
                    l = pick(self.filt_b[0].process(l), t2);
                    r = pick(self.filt_b[1].process(r), t2);
                } else {
                    // 並列：同じ入力を 2 つ目へも通し、2 つの出力を半分ずつ混ぜる
                    l = 0.5 * (l + pick(self.filt_b[0].process(in_l), t2));
                    r = 0.5 * (r + pick(self.filt_b[1].process(in_r), t2));
                }
            }
        }
        (l, r) = self.bright.process(l, r);
        if self.harm_on {
            // 指定の倍音の周りだけを残し、元の音と混ぜる
            let (bl, br) = (
                self.harm[0].process(l).bp * HARM_K * HARM_GAIN,
                self.harm[1].process(r).bp * HARM_K * HARM_GAIN,
            );
            l = l * (1.0 - self.harm_mix) + bl * self.harm_mix;
            r = r * (1.0 - self.harm_mix) + br * self.harm_mix;
        }
        if self.fbk_gain > 0.0 {
            let (fl, fr) = (
                self.fbk[0].process(l).bp * FBK_K,
                self.fbk[1].process(r).bp * FBK_K,
            );
            l += fl * self.fbk_gain;
            r += fr * self.fbk_gain;
        }
        (l, r)
    }

    pub(in crate::synth::va::engine) fn clear(&mut self) {
        for f in self
            .filt
            .iter_mut()
            .chain(&mut self.filt2)
            .chain(&mut self.hpf)
            .chain(&mut self.harm)
            .chain(&mut self.fbk)
            .chain(&mut self.filt_b)
        {
            f.clear();
        }
        for l in &mut self.ladder {
            l.clear();
        }
        self.bright.low = [0.0; 2];
    }
}
