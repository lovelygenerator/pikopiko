//! フィルター：トラックの音色のフィルター（`VoiceFilter`。種類・傾き・前段のハイパス）、強弱で開きを
//! 変える量（`vel_cutoff_offset`）、`cutoff` の目盛りから周波数への換算（`cutoff_hz`）、
//! フォルマント（母音の 3 つの山、`formant_hz`）。
//!
//! 係数は [`FILTER_UPDATE`] サンプルおきに求め直す（毎サンプルの `tan` を省く）。

use super::*;

/// 母音（`vowel` の 0・100・200・300・400 = あ・い・う・え・お）の、第 1〜第 3 フォルマントの周波数(Hz)。
/// 間の値は隣り合う母音の間を直線で補う。
pub(super) const VOWELS: [[f32; 3]; 5] = [
    [800.0, 1200.0, 2800.0],
    [300.0, 2300.0, 3000.0],
    [350.0, 1300.0, 2400.0],
    [450.0, 1950.0, 2700.0],
    [450.0, 850.0, 2600.0],
];

/// 第 1〜第 3 フォルマントの音量と、帯域の幅（状態変数フィルターの k。小さいほど狭い）。
pub(super) const FORMANT_GAIN: [f32; 3] = [1.0, 0.5, 0.25];

pub(super) const FORMANT_K: [f32; 3] = [0.14, 0.1, 0.08];

/// フォルマントを通した音を、通す前とおおよそ同じ大きさにする倍率。
pub(super) const FORMANT_MAKEUP: f32 = 4.5;

/// `vowel`（0〜400、LFO を足した値）と `formant_shift` から、3 つのフォルマントの周波数(Hz)。
pub(super) fn formant_hz(vowel: f32, shift: f32) -> [f32; 3] {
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
pub(super) const FTYPE_LOWPASS: u32 = 0;

pub(super) const FTYPE_HIGHPASS: u32 = 1;

pub(super) const FTYPE_BANDPASS: u32 = 2;

pub(super) const FTYPE_NOTCH: u32 = 3;

pub(super) const SQRT_2: f32 = core::f32::consts::SQRT_2;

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
pub(super) fn vel_cutoff_offset(params: &[u32; param::COUNT], vel: u8) -> f32 {
    let amount = params[param::VEL_CUTOFF as usize] as f32;
    let expr = params[param::EXPR as usize].min(100);
    let mut offset = mute_amount(params, vel) * MUTE_CUTOFF;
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
pub(super) fn mute_amount(params: &[u32; param::COUNT], vel: u8) -> f32 {
    let mute = params[param::MUTE as usize].min(100) as f32 / 100.0;
    if mute <= 0.0 {
        return 0.0;
    }
    let open = params[param::MUTE_VEL as usize].min(100) as f32 / 100.0 * vel.min(15) as f32 / 15.0;
    mute * (1.0 - open)
}

/// ミュートが `1` のときにフィルターを閉じる量（`cutoff` の目盛り。48 ≒ 3.8 オクターブ）。
pub(super) const MUTE_CUTOFF: f32 = 48.0;

/// ミュートが `1` のときに、減衰・消える時間を縮める割合（時間に `1 - 0.8 × ミュート` を掛ける）。
pub(super) const MUTE_SHORTEN: f32 = 0.8;

/// 表情（`expr`）が 0 のときにフィルターを閉じる量（`cutoff` の目盛り。32 ≒ 2.5 オクターブ）。
/// `vel_cutoff=100` で `v8` にしたとき（28）と同じくらいにした。
pub(super) const EXPR_CUTOFF: f32 = 32.0;

/// `cutoff`・`hpf` の値(0〜127)から周波数(Hz)。0 = 20Hz、127 = 約20kHz で、指数的に変わる。
pub(crate) fn cutoff_hz(v: f32) -> f32 {
    20.0 * m::exp2(v * 10.0 / 127.0)
}

/// フィルターの出力から、`ftype` の種類のものを選ぶ。
pub(super) fn pick(o: dsp::SvfOut, ftype: u32) -> f32 {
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
pub(super) struct Ladder {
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
pub(super) struct VoiceFilter {
    pub(super) filt: [Svf; 2],
    /// 24dB/oct のときの 2 段目(左右)。
    pub(super) filt2: [Svf; 2],
    /// フィルターの前の、低音を削るハイパス(左右)。
    pub(super) hpf: [Svf; 2],
    /// 強弱で閉じている（`vel_cutoff` が 0 でなく、`v` が 15 より小さい）。開ききったフィルターを
    /// 通さずに済ませる判定に使う（`v15` の音を `vel_cutoff` を足す前と同じにするため）。
    pub(super) vel_closed: bool,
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
}

/// 鳴っている音の高さと、鳴らし始めてからの秒数（ハーモニクス・フィードバックが使う）。
#[derive(Clone, Copy)]
pub(super) struct NoteClock {
    pub(super) freq: f32,
    pub(super) age: f32,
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
    pub(super) fn update(
        &mut self,
        params: &[u32; param::COUNT],
        fenv: f32,
        vel: u8,
        note: NoteClock,
        md: &Mods,
        sr: f32,
    ) {
        let p = |i: u8| params[i as usize] as f32;
        let mut cut = (p(param::CUTOFF) + p(param::FENV) * fenv).min(127.0);
        let offset = vel_cutoff_offset(params, vel);
        self.vel_closed = offset > 0.0;
        cut = (cut - offset).max(0.0);
        if md.has(LFO_CUTOFF) {
            cut = (cut + md.sum[LFO_CUTOFF] * 64.0).clamp(0.0, 127.0);
        }
        let hz = cutoff_hz(cut);
        let mut res = p(param::RES);
        if md.has(LFO_RES) {
            res = (res + md.sum[LFO_RES] * 50.0).clamp(0.0, 100.0);
        }
        let k = 2.0 - 1.9 * res / 100.0;
        self.filt[0].set(hz, k, sr);
        self.filt[1].set(hz, k, sr);
        if params[usize::from(param::FMODE)] > 0 {
            self.lad_g = (1.0 - m::exp(-core::f32::consts::TAU * hz.min(sr * 0.45) / sr)).min(0.95);
            self.lad_k = res / 100.0 * 3.8;
        }
        self.drive = params[usize::from(param::FDRIVE)] as f32 / 100.0;
        if params[usize::from(param::F2)] > 0 {
            let cut2 = (cut + params[usize::from(param::F2_CUT)] as f32 - 64.0).clamp(0.0, 127.0);
            let hz2 = cutoff_hz(cut2);
            self.filt_b[0].set(hz2, k, sr);
            self.filt_b[1].set(hz2, k, sr);
        }
        if params[param::FSLOPE as usize] > 0 {
            // 2段目は共振させない(Q ≒ 0.7)。共振は1段目だけにかける
            self.filt2[0].set(hz, SQRT_2, sr);
            self.filt2[1].set(hz, SQRT_2, sr);
        }
        let NoteClock { freq, age } = note;
        let harm = params[param::NHARM as usize];
        self.harm_on = harm > 0;
        if self.harm_on {
            let hz = freq * (harm.min(3) + 1) as f32;
            self.harm[0].set(hz, HARM_K, sr);
            self.harm[1].set(hz, HARM_K, sr);
            self.harm_mix = p(param::NHARM_MIX).min(100.0) / 100.0;
        }
        self.fbk_gain = 0.0;
        let fbk = p(param::FBK);
        if fbk > 0.0 {
            // 伸ばした音が `fbk_time` を過ぎると、2 倍の倍音がゆっくり育つ（2 乗で立ち上げる）
            let time = (p(param::FBK_TIME) * 0.001).max(0.05);
            let a = ((age - time) / time).clamp(0.0, 1.0);
            self.fbk_gain = fbk / 100.0 * a * a * FBK_BOOST;
            if a > 0.0 {
                self.fbk[0].set(freq * 2.0, FBK_K, sr);
                self.fbk[1].set(freq * 2.0, FBK_K, sr);
            }
        }
        let hpf = p(param::HPF);
        if hpf > 0.0 {
            let hz = cutoff_hz(hpf);
            self.hpf[0].set(hz, SQRT_2, sr);
            self.hpf[1].set(hz, SQRT_2, sr);
        }
    }

    /// 1 サンプル(左右)を通す。フィルターが開ききっていて動いてもいなければ、通さずに返す。
    pub(super) fn process(
        &mut self,
        params: &[u32; param::COUNT],
        md: &Mods,
        l: f32,
        r: f32,
    ) -> (f32, f32) {
        let p = |i: u8| params[i as usize] as f32;
        let ftype = params[param::FTYPE as usize];
        let two_stage = params[param::FSLOPE as usize] > 0;
        let ladder = params[usize::from(param::FMODE)] > 0;
        let dual = params[usize::from(param::F2)];
        let (mut l, mut r) = (l, r);
        if p(param::HPF) > 0.0 {
            l = self.hpf[0].process(l).hp;
            r = self.hpf[1].process(r).hp;
        }
        // 入力の歪み：フィルターの前で丸める（音量は大きく変えない）
        if self.drive > 0.0 {
            let gain = 1.0 + self.drive * 6.0;
            let norm = 1.0 / gain.sqrt();
            l = soft(l * gain) * norm;
            r = soft(r * gain) * norm;
        }
        if ftype != FTYPE_LOWPASS
            || p(param::CUTOFF) < 127.0
            || p(param::FENV) > 0.0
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
                let t2 = params[usize::from(param::F2_TYPE)];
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

    pub(super) fn clear(&mut self) {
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
    }
}
