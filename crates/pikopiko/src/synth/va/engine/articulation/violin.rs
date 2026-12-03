//! 弓で弾く弦楽器の音作り（ヴァイオリン・ヴィオラ・チェロ）：弓の位置で抜ける倍音（`bow_pos`）、
//! 弓の圧のゆっくりした揺らぎ（`bow_drift`）、細かい胴の共鳴（`vbody`）、共鳴弦（`symp`）。
//!
//! # なぜあるか
//!
//! 鋸歯状波に広い帯域の胴の共鳴（`body`）を足しただけの弦は、倍音がなめらかに並びすぎていて、
//! 基音ばかりが強いオルガンのような音になる。本物のヴァイオリンの録音を測ると、2〜3 倍音が基音と
//! ほぼ同じ強さで、約 2〜3.5kHz（駒の山）にも山があり、そこから上は急に弱くなる。倍音ごとの強さは
//! でこぼこで、ビブラートで高さが揺れると、倍音が胴の鋭い共鳴の山を出入りして強弱も一緒に揺れる
//! （引き締まったまま揺れて聞こえる）。ここの部品はその仕組みを 1 つずつ真似る。どれもノイズは足さない。
//!
//! - 弓の位置（`bow_pos`）：弓が弦を擦る点は駒から弦の長さの 1/8〜1/12 くらいで、その位置の整数倍の
//!   倍音は弦が動けず弱くなる。音の高さに合わせた遅延の櫛（`x − a·x(t − β·周期)`）で真似る。
//! - 弓の圧の揺らぎ（`bow_drift`）：人の腕は一定に弾けないので、音量・明るさ・音程が数 Hz で不規則に
//!   少しだけ揺れる。なめらかな乱数で動かす（音程は発振器に、音量と明るさはここで掛ける）。
//! - 細かい胴の共鳴（`vbody`）：胴の低い共鳴（約 275〜540Hz）と、650Hz〜7kHz に散らばる鋭い共鳴を
//!   32 個のバンドパスで並べる。録音と並べて測った山と谷（倍音の並びの補正）をピーキングの EQ で足す。
//!   胴の共鳴が届かない 220Hz より下は削る（G 線の基音は実際に弱い）。
//! - 共鳴弦（`symp`）：弾いていない開放弦（ヴァイオリンなら G・D・A・E）が、合う倍音で鳴り出して
//!   響きが重なる。弦 1 本を減衰の遅い遅延線（中にローパス）で作る。
//!
//! # 約束
//!
//! - どれも既定値（0）では計算を省き、今までの音を 1 サンプルも変えない。
//! - 遅延線は音源を作るときにヒープに置き（[`BowedBody`] を `Box` で持つ）、鳴らすときは確保しない。
//!   遅延線より長い遅延が要るとき（高いサンプリング周波数で低い弦）は、遅延の長さを半分（1 オクターブ上の
//!   共鳴）にして収める。
//! - 単音向け。和音では、櫛は最後に弾いた音の高さに合わせる。
//! - トラックで 1 つ持ち、`shape`（フィルターの後、歪みの前）でかける。

use super::*;

/// 弓の位置の櫛の遅延線の長さ（サンプル）。β 25%・最低 30Hz・96kHz でも収まる。
const COMB_LEN: usize = 1024;

/// 共鳴弦の遅延線の長さ（サンプル）。
const SYMP_LEN: usize = 1024;

/// 弓の位置の櫛の深さ（1 で倍音が消え切る。本物は消え切らない）。
pub(in crate::synth::va::engine) const BOW_POS_DEPTH: f32 = 0.6;

/// 胴の共鳴：周波数(Hz、ヴァイオリンの大きさ)・鋭さ(Q)・大きさ。低い 4 つは空気と板の共鳴、
/// 残りは 650Hz〜7kHz に散らばる板の細かい共鳴（2〜3.5kHz の駒の山を強く、700〜1300Hz を弱く）。
const MODES: [(f32, f32, f32); 32] = [
    (275.0, 18.0, 0.800),
    (405.0, 22.0, 0.500),
    (460.0, 30.0, 0.900),
    (540.0, 30.0, 0.900),
    (660.0, 91.0, 0.244),
    (742.0, 75.0, 0.112),
    (797.0, 72.0, 0.076),
    (812.0, 72.0, 0.127),
    (893.0, 60.0, 0.103),
    (1041.0, 69.0, 0.137),
    (1022.0, 113.0, 0.095),
    (1227.0, 111.0, 0.113),
    (1333.0, 105.0, 0.246),
    (1395.0, 92.0, 0.164),
    (1489.0, 112.0, 0.226),
    (1617.0, 96.0, 0.204),
    (1756.0, 83.0, 0.159),
    (1957.0, 69.0, 0.198),
    (2146.0, 83.0, 1.181),
    (2351.0, 95.0, 1.286),
    (2700.0, 98.0, 1.043),
    (2869.0, 69.0, 1.090),
    (3062.0, 74.0, 0.936),
    (3484.0, 66.0, 0.912),
    (3458.0, 73.0, 1.279),
    (3741.0, 78.0, 0.251),
    (4301.0, 100.0, 0.281),
    (4375.0, 111.0, 0.170),
    (4760.0, 114.0, 0.194),
    (5491.0, 69.0, 0.157),
    (5944.0, 116.0, 0.119),
    (6834.0, 71.0, 0.155),
];

/// 胴の共鳴を通さずに残す元の音の割合。
const VBODY_DRY: f32 = 0.2;

/// 倍音の並びの補正（ピーキングの EQ）：中心(Hz)・幅（k、小さいほど鋭い）・大きさ(dB)。
/// 本物のヴァイオリンの録音（E4・G4 を伸ばした所）と並べて測った倍音ごとの差を、なめらかな曲線に
/// 収まるよう（隣どうしの差を抑えて）合わせた。最後の 1 つは高域のシェルフ（中心から上を下げる）。
pub(in crate::synth::va::engine) const VBODY_EQ: [(f32, f32, f32); EQ_BANDS] = [
    (650.0, 0.7, -4.3),
    (1000.0, 0.7, 3.4),
    (1500.0, 0.7, 1.2),
    (2200.0, 0.7, 3.3),
    (3000.0, 0.7, 2.6),
    (4200.0, 0.7, -2.4),
    (6500.0, 1.0, -7.4),
];

/// 倍音の並びの補正の帯の数。
const EQ_BANDS: usize = 7;

/// 胴の共鳴を通した後の大きさの戻し（`vbody` 100 で元の音とおおよそ同じ大きさ）。
pub(in crate::synth::va::engine) const VBODY_MAKEUP: f32 = 4.3;

/// 胴の低域を削るハイパスの境目（Hz、ヴァイオリンの大きさ）。
const VBODY_HP_HZ: f32 = 220.0;

/// 共鳴弦の高さ（Hz、ヴァイオリンの開放弦 G3・D4・A4・E5）と左右の位置。
const SYMP_HZ: [f32; 4] = [196.0, 293.66, 440.0, 659.26];
const SYMP_PAN: [f32; 4] = [-0.2, -0.07, 0.07, 0.2];

/// 共鳴弦の響きが -60dB まで減る時間（秒、低い倍音）と、ループの中のローパスの境目(Hz)。
/// 弦ごとに 1 周の減衰を、この時間になるよう決める（高い弦ほど 1 秒に回る数が多いので、1 周の減衰は小さい）。
pub(in crate::synth::va::engine) const SYMP_T60: f32 = 2.5;
const SYMP_LP_HZ: f32 = 5300.0;

/// 共鳴弦へ送る量と、`symp` 100 のときの戻りの大きさ。
pub(in crate::synth::va::engine) const SYMP_SEND: f32 = 0.03;
pub(in crate::synth::va::engine) const SYMP_GAIN: f32 = 0.2;

/// 弓の圧の揺らぎの速さ(Hz：音量・明るさ・音程)と、`bow_drift` 100 のときの深さ。
const DRIFT_HZ: [f32; 3] = [3.0, 2.0, 1.2];
const DRIFT_DB: f32 = 1.6;
const DRIFT_CUTOFF: f32 = 0.1;
const DRIFT_CENTS: f32 = 8.0;

/// なめらかな乱数（決まった間隔で乱数の点を取り、間を S 字でつなぐ）。-1〜1 くらい。
#[derive(Clone, Copy)]
struct SmoothRand {
    a: f32,
    b: f32,
    pos: f32,
}

impl SmoothRand {
    const NEW: SmoothRand = SmoothRand {
        a: 0.0,
        b: 0.0,
        pos: 1.0,
    };

    fn step(&mut self, hz: f32, sr: f32, rng: &mut Noise) -> f32 {
        if self.pos >= 1.0 {
            self.pos -= 1.0;
            self.a = self.b;
            self.b = rng.next();
        }
        let x = self.pos;
        self.pos += hz / sr;
        let s = x * x * (3.0 - 2.0 * x);
        self.a + (self.b - self.a) * s
    }
}

/// 弓の圧の揺らぎの今の値。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Drift {
    /// 音量の倍率・カットオフの動き（LFO と同じ単位）・音程の倍率。
    pub(in crate::synth::va::engine) gain: f32,
    pub(in crate::synth::va::engine) cutoff: f32,
    pub(in crate::synth::va::engine) pitch_k: f32,
}

/// 弓で弾く弦楽器の音作りの状態（トラックごと、ヒープに置く）。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct BowedBody {
    comb: [[f32; COMB_LEN]; 2],
    comb_pos: usize,
    drift: [SmoothRand; 3],
    rng: Noise,
    modes: [[Svf; 32]; 2],
    eq: [[Svf; EQ_BANDS]; 2],
    hp: [Svf; 2],
    /// 係数を決めたときの `body_shift` とサンプリング周波数（`None` はまだ決めていない）。
    body_key: Option<(u32, u32)>,
    symp: [[f32; SYMP_LEN]; 4],
    symp_pos: usize,
    symp_lp: [f32; 4],
    /// 共鳴弦の遅延（サンプル、小数）と、ローパスの係数。
    symp_len: [f32; 4],
    symp_fb: [f32; 4],
    symp_a: f32,
    symp_key: Option<(u32, u32)>,
}

impl Default for BowedBody {
    fn default() -> Self {
        BowedBody {
            comb: [[0.0; COMB_LEN]; 2],
            comb_pos: 0,
            drift: [SmoothRand::NEW; 3],
            rng: Noise::new(0xB0_D1F7),
            modes: [[Svf::default(); 32]; 2],
            eq: [[Svf::default(); EQ_BANDS]; 2],
            hp: [Svf::default(); 2],
            body_key: None,
            symp: [[0.0; SYMP_LEN]; 4],
            symp_pos: 0,
            symp_lp: [0.0; 4],
            symp_len: [0.0; 4],
            symp_fb: [0.0; 4],
            symp_a: 0.5,
            symp_key: None,
        }
    }
}

/// `body_shift`（24 = ヴァイオリン）を周波数の倍率にする。
fn shift_ratio(shift: u32) -> f32 {
    m::exp2((shift as f32 - 24.0) / 12.0)
}

/// `body_shift` から、共鳴弦の調弦（ヴァイオリンからの半音）。ヴィオラ（約 19）は 5 度下、
/// チェロ（約 7）はさらに 1 オクターブ下、コントラバス（0 付近）は 2 オクターブ下（実際は 4 度ずつの
/// 調弦だが、共鳴の重なり方は近い）。
fn symp_semis(shift: u32) -> f32 {
    match shift {
        22.. => 0.0,
        13..=21 => -7.0,
        4..=12 => -19.0,
        _ => -24.0,
    }
}

impl BowedBody {
    /// 弓の圧の揺らぎを 1 サンプル進める（`amt` は 0〜1）。
    pub(in crate::synth::va::engine) fn drift(&mut self, amt: f32, sr: f32) -> Drift {
        let mut v = [0.0; 3];
        for ((s, &hz), o) in self.drift.iter_mut().zip(&DRIFT_HZ).zip(&mut v) {
            *o = s.step(hz, sr, &mut self.rng);
        }
        Drift {
            gain: m::exp2(v[0] * DRIFT_DB * amt / 6.02),
            cutoff: v[1] * DRIFT_CUTOFF * amt,
            pitch_k: m::exp2(v[2] * DRIFT_CENTS * amt / 1200.0),
        }
    }

    /// 弓の位置の櫛。`beta` は弦の長さに対する弓の位置（0〜0.25）、`freq` は今の音の高さ(Hz)。
    pub(in crate::synth::va::engine) fn comb(
        &mut self,
        l: f32,
        r: f32,
        beta: f32,
        freq: f32,
        sr: f32,
    ) -> (f32, f32) {
        let d = (beta * sr / freq.max(20.0)).clamp(1.0, (COMB_LEN - 2) as f32);
        let p = self.comb_pos;
        self.comb[0][p] = l;
        self.comb[1][p] = r;
        let back = p as f32 - d + COMB_LEN as f32;
        let i = back as usize;
        let fr = back - i as f32;
        let (i0, i1) = (i % COMB_LEN, (i + 1) % COMB_LEN);
        let read = |b: &[f32; COMB_LEN]| b[i0] * (1.0 - fr) + b[i1] * fr;
        let (dl, dr) = (read(&self.comb[0]), read(&self.comb[1]));
        self.comb_pos = (p + 1) % COMB_LEN;
        (l - BOW_POS_DEPTH * dl, r - BOW_POS_DEPTH * dr)
    }

    /// 細かい胴の共鳴（`amt` は 0〜1）。
    pub(in crate::synth::va::engine) fn body(
        &mut self,
        l: f32,
        r: f32,
        amt: f32,
        shift: u32,
        sr: f32,
    ) -> (f32, f32) {
        let key = (shift, sr as u32);
        if self.body_key != Some(key) {
            let k = shift_ratio(shift);
            let top = sr * 0.45;
            for side in 0..2 {
                for (f, &(hz, q, _)) in self.modes[side].iter_mut().zip(&MODES) {
                    f.set((hz * k).min(top), 1.0 / q, sr);
                }
                for (f, &(hz, w, _)) in self.eq[side].iter_mut().zip(&VBODY_EQ) {
                    f.set((hz * k).min(top), w, sr);
                }
                self.hp[side].set(VBODY_HP_HZ * k, core::f32::consts::SQRT_2, sr);
            }
            self.body_key = Some(key);
        }
        let mut out = [l, r];
        for (side, x) in out.iter_mut().enumerate() {
            let h = self.hp[side].process(*x).hp;
            let mut y = h * VBODY_DRY;
            for (f, &(_, q, g)) in self.modes[side].iter_mut().zip(&MODES) {
                // バンドパスの出力に k（= 1/Q）を掛けると、中心の周波数で大きさ 1 になる
                y += f.process(h).bp * (g / q);
            }
            let last = VBODY_EQ.len() - 1;
            for (i, (f, &(_, w, db))) in self.eq[side].iter_mut().zip(&VBODY_EQ).enumerate() {
                let o = f.process(y);
                let gain = m::exp2(db / 6.02) - 1.0;
                y += if i == last {
                    o.hp * gain
                } else {
                    o.bp * w * gain
                };
            }
            *x = *x * (1.0 - amt) + y * VBODY_MAKEUP * amt;
        }
        (out[0], out[1])
    }

    /// 共鳴弦がまだ鳴っているか（音を離して無音になったトラックでも、響きが消えるまで回す）。
    pub(in crate::synth::va::engine) fn symp_rings(&self) -> bool {
        self.symp_lp.iter().any(|v| v.abs() > 1e-7)
    }

    /// 共鳴弦（`amt` は 0〜1）。入力を左右の平均で受け、響きを左右に少し散らして足す。
    pub(in crate::synth::va::engine) fn symp(
        &mut self,
        l: f32,
        r: f32,
        amt: f32,
        shift: u32,
        sr: f32,
    ) -> (f32, f32) {
        let key = (shift, sr as u32);
        if self.symp_key != Some(key) {
            let a = 1.0 - m::exp(-core::f32::consts::TAU * SYMP_LP_HZ / sr);
            // 1 次のローパスの遅れ（低い周波数で (1 − a) / a サンプル）を引いて、弦の高さを合わせる
            let lag = (1.0 - a) / a;
            let semis = symp_semis(shift);
            for ((len, fb), &hz) in self
                .symp_len
                .iter_mut()
                .zip(&mut self.symp_fb)
                .zip(&SYMP_HZ)
            {
                let mut d = sr / (hz * m::exp2(semis / 12.0)) - lag;
                while d > (SYMP_LEN - 2) as f32 {
                    d *= 0.5;
                }
                *len = d.max(2.0);
                // 1 周（len + lag サンプル）で、SYMP_T60 秒に -60dB の割合だけ減らす
                *fb = m::powf(10.0, -3.0 * (*len + lag) / (sr * SYMP_T60));
            }
            self.symp_a = a;
            self.symp_key = Some(key);
        }
        let x = (l + r) * 0.5 * SYMP_SEND;
        let p = self.symp_pos;
        let (mut ol, mut or) = (0.0, 0.0);
        for (i, &pan) in SYMP_PAN.iter().enumerate() {
            let back = p as f32 - self.symp_len[i] + SYMP_LEN as f32;
            let j = back as usize;
            let fr = back - j as f32;
            let buf = &self.symp[i];
            let d = buf[j % SYMP_LEN] * (1.0 - fr) + buf[(j + 1) % SYMP_LEN] * fr;
            self.symp_lp[i] += self.symp_a * (d - self.symp_lp[i]);
            let v = x + self.symp_fb[i] * self.symp_lp[i];
            self.symp[i][p] = v;
            ol += v * (1.0 - pan);
            or += v * (1.0 + pan);
        }
        self.symp_pos = (p + 1) % SYMP_LEN;
        let g = SYMP_GAIN * amt;
        (l + ol * g, r + or * g)
    }
}

/// 弓で弾く弦楽器のトラックの状態（単音・パラフォニックの和音。ポリフォニックは弓のノイズを音ごとに持つ）。
///
/// 何のためにあるか：弓の音作りだけが使う状態を `Channel` の中で 1 つにまとめる。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct BowPlay {
    /// 胴・櫛・共鳴弦（[`BowedBody`]）。遅延線を持つのでヒープに置く。
    pub(in crate::synth::va::engine) body: Box<BowedBody>,
    /// 弓のノイズ（`bow`・`scratch`、`strings.rs`）。
    pub(in crate::synth::va::engine) noise: BowNoise,
    /// 移り目で弓を緩める量（0〜1）。`voice_raw` が決め、`shape` が掛ける。
    pub(in crate::synth::va::engine) dip_w: f32,
    /// 弓の圧の揺らぎの音量の倍率。`voice_raw` が決め、`shape` が掛ける。
    pub(in crate::synth::va::engine) drift_gain: f32,
}

impl BowPlay {
    /// `seed` はトラックの種（弓のノイズの乱数の列を決める）。
    pub(in crate::synth::va::engine) fn new(seed: u32) -> Self {
        BowPlay {
            body: Box::default(),
            noise: BowNoise::new(seed ^ 0xB0B0_5EED),
            dip_w: 0.0,
            drift_gain: 1.0,
        }
    }
}

/// 弓で弾く奏法（弓の圧の揺らぎ・共鳴弦・弓のノイズ・こする音）。胴・櫛・共鳴弦の音作りは `shape` が
/// パラメータで決める（奏法の印とは別）。
pub(in crate::synth::va::engine) struct Bow;

/// 弓の奏法を使っているかを決めるパラメータ。
pub(in crate::synth::va::engine) struct BowUse {
    on: bool,
}

impl ReadsParams for BowUse {
    const USES: &'static [usize] = &[
        id16(param::BOW_DRIFT),
        id16(param::SYMP),
        id8(param::BOW),
        id8(param::SCRATCH),
    ];
}

impl PartParams for BowUse {
    fn read(p: ParamView<'_>) -> Self {
        BowUse {
            on: p.raw(param::BOW_DRIFT) > 0
                || p.raw(param::SYMP) > 0
                || p.raw(param::BOW) > 0
                || p.raw(param::SCRATCH) > 0,
        }
    }
}

/// 弓の、1 サンプルに 1 回読む値。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct BowFrame {
    /// 印が立っているか。
    on: bool,
    /// 弓のノイズ・こする音の量（表情 `expr` を掛けたもの。印が立っていなければ 0）。
    noise: (f32, f32),
}

impl Articulation for Bow {
    const BIT: u8 = extra::BOW;
    type Use = BowUse;
    fn in_use(u: &BowUse) -> bool {
        u.on
    }

    type Voice = BowNoise;
    fn of_voice<'v>(v: &'v mut VoiceParts<'_>) -> &'v mut BowNoise {
        v.bow
    }

    type Frame = BowFrame;
    #[inline(always)]
    fn frame(c: &Channel, on: bool) -> BowFrame {
        BowFrame {
            on,
            noise: if on { bow_amounts(c) } else { (0.0, 0.0) },
        }
    }

    /// 弓の圧の揺らぎ（`bow_drift`）：音程は発振器に、明るさはカットオフに、音量は `shape` で。
    #[inline(always)]
    fn pre_mods(c: &mut Channel, f: &BowFrame, md: &mut Mods, sr: f32) {
        let drift = if f.on {
            c.param(param::BOW_DRIFT) / 100.0
        } else {
            0.0
        };
        if drift > 0.0 {
            let d = c.bow.body.drift(drift, sr);
            c.glide_k *= d.pitch_k;
            md.on |= 1 << LFO_CUTOFF;
            md.sum[LFO_CUTOFF] += d.cutoff;
            c.bow.drift_gain = d.gain;
        }
    }

    /// 弓のノイズ（発振器の音に足し、フィルターと音量のエンベロープを通す）。
    #[inline(always)]
    fn add(v: &mut BowNoise, f: &BowFrame, t: f32, sr: f32) -> Option<f32> {
        let (bow, scratch) = f.noise;
        (bow > 0.0 || scratch > 0.0).then(|| v.next(bow, scratch, t, sr))
    }
}
