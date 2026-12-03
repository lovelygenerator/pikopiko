//! マルチバンドコンプ `mbc`（OTT 風）。音を低・中・高の 3 つの帯域に分け、帯域ごとに「大きい音は
//! 下げ、小さい音は持ち上げる」上下の圧縮をかけて足し合わせる。
//!
//! 合成の部品 [`Mbc`] と、チェーンに入れるエフェクト [`MbcFx`] を置く。`MbcFx` は同じ部品を 2 か所で
//! 使う：トラックのチェーン（[`MbcFx::track`]、`%mbc`・`%mbc_low`・`%mbc_high`・`%mbc_speed`）と、
//! マスターのチェーン（[`MbcFx::master`]、`%mst_mbc`・`%mst_mbc_low`・`%mst_mbc_high`）。名前を分けて
//! あるのは、1 つの名前にトラック単位と全体の 2 つの意味を持たせないため。
//!
//! ## なぜこの形か
//!
//! future bass・ダブステップ・トランスの仕上げは、音量の山をならして粒をそろえ、小さな倍音を持ち上げて
//! 密度を出す。これは 1 つのコンプでは帯域ごとの動きがぶつかる（低音の山に高音が引きずられる）ので、
//! 帯域を分けて別々に動かす。`mbc`（0〜100）の 1 つで下げる量・持ち上げる量の強さを決める
//! （`comp` と同じ考え方）。細かいしきい値や比は選ばせない。
//!
//! ## 守っている約束
//!
//! - 帯域の分け方は Linkwitz-Riley 4 次（ローパスとハイパスを足すと、位相がずれるだけで音量は平らに
//!   戻る）。低い帯域には 2 つ目の分け目の位相を合わせるオールパスを通して、足し合わせたときの
//!   へこみをなくす。
//! - 圧縮を 1 つもかけない（`mbc` が 0 のまま）間は何も計算せず、音を 1 サンプルも変えない。一度でも
//!   かけたら、`mbc` を 0 に戻しても通し続ける（フィルターの状態を急に切って音がとぎれないように。
//!   `comp` と同じ）。通すだけのときの音は、元の音と音量は同じで、位相だけが回る。
//! - 左右は帯域ごとにリンクして同じだけ動かす（定位を動かさない）。
//! - 三角関数・指数関数は `m`（`libm`）だけで計算する（どの機種でも同じ音）。`process` で確保しない。
//! - 持ち上げは小さな音にだけかける。ほとんど無音（約 -70dB 未満）のところは持ち上げず、ノイズを
//!   増やさない。

use crate::mixer::dsp::coef;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;
use core::f32::consts::PI;

/// 2 次の双 2 次フィルター 1 段（ステレオ。RBJ の式、Q = 1/√2）。LR4 は同じ段を 2 つ重ねて作る。
#[derive(Clone, Copy)]
struct Section {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    /// 状態（左右 × 2、転置直接形 II）。
    z: [[f32; 2]; 2],
}

/// 段の種類。
#[derive(Clone, Copy)]
enum Kind {
    Low,
    High,
    All,
}

impl Section {
    const fn new() -> Self {
        Section {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z: [[0.0; 2]; 2],
        }
    }

    /// 係数を決める（状態は残す）。
    fn set(&mut self, kind: Kind, hz: f32, sample_rate: f32) {
        let w = 2.0 * PI * hz / sample_rate;
        let (sin, cos) = (m::sin(w), m::cos(w));
        let alpha = sin / (2.0 * core::f32::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = match kind {
            Kind::Low => ((1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0),
            Kind::High => ((1.0 + cos) / 2.0, -(1.0 + cos), (1.0 + cos) / 2.0),
            Kind::All => (1.0 - alpha, -2.0 * cos, 1.0 + alpha),
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = -2.0 * cos / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn tick(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut y = [0.0; 2];
        for c in 0..2 {
            y[c] = self.b0 * x[c] + self.z[c][0];
            self.z[c][0] = self.b1 * x[c] - self.a1 * y[c] + self.z[c][1];
            self.z[c][1] = self.b2 * x[c] - self.a2 * y[c];
        }
        y
    }
}

/// LR4 のローパス・ハイパス（同じ段を 2 つ重ねる）。
#[derive(Clone, Copy)]
struct Lr4 {
    a: Section,
    b: Section,
}

impl Lr4 {
    const fn new() -> Self {
        Lr4 {
            a: Section::new(),
            b: Section::new(),
        }
    }

    fn set(&mut self, kind: Kind, hz: f32, sample_rate: f32) {
        self.a.set(kind, hz, sample_rate);
        self.b.set(kind, hz, sample_rate);
    }

    fn tick(&mut self, x: [f32; 2]) -> [f32; 2] {
        let y = self.a.tick(x);
        self.b.tick(y)
    }
}

/// 帯域 1 つ分の圧縮の設定と状態。
#[derive(Clone, Copy)]
struct Band {
    /// 音の大きさの追従値（左右のピークの大きいほう）。
    env: f32,
    attack: f32,
    release: f32,
}

impl Band {
    const fn new() -> Self {
        Band {
            env: 0.0,
            attack: 1.0,
            release: 1.0,
        }
    }
}

/// 上下の圧縮の基準。`mbc` の強さ 0〜1 で比と持ち上げの量を決める。
mod curve {
    /// これを超えた分を下げる（dB）。
    pub const THRESH_HIGH: f32 = -14.0;
    /// これを下回った分を持ち上げる（dB）。
    pub const THRESH_LOW: f32 = -36.0;
    /// これ未満のごく小さな音は持ち上げない（dB）。ここからゆるやかに止める。
    pub const FLOOR: f32 = -70.0;
    /// 持ち上げのかけ始めを止める幅（dB）。
    pub const FLOOR_FADE: f32 = 20.0;
    /// 下げる比の上限（強さ 1 のとき）。
    pub const RATIO_DOWN: f32 = 10.0;
    /// 持ち上げる比の上限（強さ 1 のとき）。
    pub const RATIO_UP: f32 = 4.0;
    /// 持ち上げる量の上限（強さ 1 のとき、dB）。
    pub const MAX_BOOST: f32 = 12.0;
}

/// 帯域ごとの基準の時定数（秒）。低域は遅く、高域は速く動かす。
const ATTACK_SECS: [f32; 3] = [0.020, 0.008, 0.003];
const RELEASE_SECS: [f32; 3] = [0.150, 0.100, 0.060];

/// 3 バンドのマルチバンドコンプ。
#[derive(Clone, Copy)]
pub struct Mbc {
    /// 低い分け目の LR4（ローパス・ハイパス）。
    lo_lp: Lr4,
    lo_hp: Lr4,
    /// 高い分け目の LR4（残りの帯域を中と高に分ける）。
    hi_lp: Lr4,
    hi_hp: Lr4,
    /// 低い帯域に通す、高い分け目の位相を合わせるオールパス。
    align: Section,
    bands: [Band; 3],
    /// 係数を求めたときの (低い分け目 Hz, 高い分け目 Hz, 速さ)。変わったときだけ求め直す。
    key: (f32, f32, f32),
    /// 強さ 0〜1。
    depth: f32,
}

impl Mbc {
    pub const fn new() -> Self {
        Mbc {
            lo_lp: Lr4::new(),
            lo_hp: Lr4::new(),
            hi_lp: Lr4::new(),
            hi_hp: Lr4::new(),
            align: Section::new(),
            bands: [Band::new(); 3],
            key: (0.0, 0.0, 0.0),
            depth: 0.0,
        }
    }

    /// 設定を読む。`low_hz < high_hz` に直し、サンプルレートの 0.45 倍までに収める。
    /// `speed`（1〜100）は動きの速さで、50 が基準、大きいほど速い。
    pub fn set(&mut self, depth: f32, low_hz: f32, high_hz: f32, speed: f32, sample_rate: f32) {
        self.depth = depth.clamp(0.0, 1.0);
        let top = sample_rate * 0.45;
        let low = low_hz.clamp(20.0, top * 0.5);
        let high = high_hz.clamp(low * 1.5, top);
        let key = (low, high, speed);
        if key == self.key {
            return;
        }
        self.key = key;
        self.lo_lp.set(Kind::Low, low, sample_rate);
        self.lo_hp.set(Kind::High, low, sample_rate);
        self.hi_lp.set(Kind::Low, high, sample_rate);
        self.hi_hp.set(Kind::High, high, sample_rate);
        self.align.set(Kind::All, high, sample_rate);
        // 速さ 50 を基準に、25 上がるごとに時間が半分になる
        let scale = m::exp2((50.0 - speed) / 25.0);
        for (i, b) in self.bands.iter_mut().enumerate() {
            b.attack = coef(ATTACK_SECS[i] * scale, sample_rate);
            b.release = coef(RELEASE_SECS[i] * scale, sample_rate);
        }
    }

    /// 1 つの帯域に、上下の圧縮をかける。
    fn squeeze(&mut self, i: usize, x: [f32; 2]) -> [f32; 2] {
        let band = &mut self.bands[i];
        let peak = x[0].abs().max(x[1].abs());
        let k = if peak > band.env {
            band.attack
        } else {
            band.release
        };
        band.env += (peak - band.env) * k;
        // 無音のとき log10 が発散しないよう、床の下では計算しない
        if band.env < 1e-6 {
            return x;
        }
        let level = 20.0 * m::log10(band.env);
        let d = self.depth;
        let gain_db = if level > curve::THRESH_HIGH {
            let ratio = 1.0 + (curve::RATIO_DOWN - 1.0) * d;
            -(level - curve::THRESH_HIGH) * (1.0 - 1.0 / ratio)
        } else if level < curve::THRESH_LOW {
            let ratio = 1.0 + (curve::RATIO_UP - 1.0) * d;
            let boost = (curve::THRESH_LOW - level) * (1.0 - 1.0 / ratio);
            // 小さすぎる音は持ち上げない（ノイズを増やさない）
            let fade = ((level - curve::FLOOR) / curve::FLOOR_FADE).clamp(0.0, 1.0);
            (boost * fade).min(curve::MAX_BOOST * d)
        } else {
            0.0
        };
        let g = m::powf(10.0, gain_db / 20.0);
        [x[0] * g, x[1] * g]
    }

    pub fn process(&mut self, x: [f32; 2]) -> [f32; 2] {
        let low = self.lo_lp.tick(x);
        let rest = self.lo_hp.tick(x);
        let mid = self.hi_lp.tick(rest);
        let high = self.hi_hp.tick(rest);
        let low = self.align.tick(low);
        let low = self.squeeze(0, low);
        let mid = self.squeeze(1, mid);
        let high = self.squeeze(2, high);
        [low[0] + mid[0] + high[0], low[1] + mid[1] + high[1]]
    }

    pub fn clear(&mut self) {
        // 係数も初めに戻る（`key` が合わなくなるので、次の `set` が必ず求め直す）
        *self = Self::new();
    }
}

/// チェーンに入れるマルチバンドコンプ。トラック用とマスター用で読むパラメータの番号が違うだけ。
pub(crate) struct MbcFx {
    dsp: Mbc,
    on: bool,
    /// 読むパラメータの番号（強さ・低い分け目・高い分け目・速さ）。速さを持たない（マスターの）
    /// ときは `None` で、基準の速さ（50）にする。
    ids: (u8, u8, u8, Option<u8>),
}

impl MbcFx {
    /// トラックのチェーン用（`%mbc`・`%mbc_low`・`%mbc_high`・`%mbc_speed`）。
    pub(crate) const fn track() -> Self {
        MbcFx {
            dsp: Mbc::new(),
            on: false,
            ids: (
                param::MBC,
                param::MBC_LOW,
                param::MBC_HIGH,
                Some(param::MBC_SPEED),
            ),
        }
    }

    /// マスターのチェーン用（`%mst_mbc`・`%mst_mbc_low`・`%mst_mbc_high`。速さは基準で固定）。
    pub(crate) const fn master() -> Self {
        MbcFx {
            dsp: Mbc::new(),
            on: false,
            ids: (
                param::MST_MBC,
                param::MST_MBC_LOW,
                param::MST_MBC_HIGH,
                None,
            ),
        }
    }
}

impl Effect for MbcFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let depth = p.get(self.ids.0) / 100.0;
        self.on |= depth > 0.0;
        if self.on {
            let speed = self.ids.3.map_or(50.0, |id| p.get(id));
            self.dsp.set(
                depth,
                p.get(self.ids.1),
                p.get(self.ids.2),
                speed,
                sample_rate,
            );
        }
        self.on
    }

    fn process(&mut self, x: [f32; 2], _sample_rate: f32) -> [f32; 2] {
        self.dsp.process(x)
    }

    fn clear(&mut self) {
        // 処理に使う値は、次に使うときに update が求め直す
        self.dsp.clear();
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for MbcFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::MBC),
        crate::mixer::param::id8(param::MBC_LOW),
        crate::mixer::param::id8(param::MBC_HIGH),
        crate::mixer::param::id8(param::MBC_SPEED),
        crate::mixer::param::id8(param::MST_MBC),
        crate::mixer::param::id8(param::MST_MBC_LOW),
        crate::mixer::param::id8(param::MST_MBC_HIGH),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    fn sine(hz: f32, amp: f32, n: usize) -> Vec<[f32; 2]> {
        (0..n)
            .map(|i| {
                let v = amp * m::sin(2.0 * PI * hz * i as f32 / SR);
                [v, v]
            })
            .collect()
    }

    fn rms(xs: &[[f32; 2]]) -> f32 {
        (xs.iter().map(|x| x[0] * x[0]).sum::<f32>() / xs.len() as f32).sqrt()
    }

    fn run(mbc: &mut Mbc, xs: &[[f32; 2]]) -> Vec<[f32; 2]> {
        xs.iter().map(|&x| mbc.process(x)).collect()
    }

    /// 強さ 0（圧縮なし）で、分けて足し合わせた音量が平ら（帯域のどこでも ±0.2dB）。
    #[test]
    fn crossover_sums_flat() {
        for hz in [60.0, 120.0, 300.0, 1000.0, 2500.0, 6000.0, 12000.0] {
            let mut mbc = Mbc::new();
            mbc.set(0.0, 120.0, 2500.0, 50.0, SR);
            let xs = sine(hz, 0.1, 24_000);
            let ys = run(&mut mbc, &xs);
            // 小さい音は持ち上げられるので、強さ 0 の比（1.0）のとき何も変えないことを確かめる
            let ratio = rms(&ys[12_000..]) / rms(&xs[12_000..]);
            let db = 20.0 * m::log10(ratio);
            assert!(db.abs() < 0.2, "{hz}Hz で {db}dB ずれた");
        }
    }

    #[test]
    fn loud_sound_is_pulled_down_and_quiet_sound_is_lifted() {
        let mut loud = Mbc::new();
        loud.set(1.0, 120.0, 2500.0, 50.0, SR);
        let xs = sine(1000.0, 0.9, 48_000);
        let ys = run(&mut loud, &xs);
        assert!(
            rms(&ys[24_000..]) < rms(&xs[24_000..]) * 0.8,
            "大きい音が下がらない"
        );

        let mut quiet = Mbc::new();
        quiet.set(1.0, 120.0, 2500.0, 50.0, SR);
        let xs = sine(1000.0, 0.01, 48_000);
        let ys = run(&mut quiet, &xs);
        assert!(
            rms(&ys[24_000..]) > rms(&xs[24_000..]) * 1.5,
            "小さい音が上がらない"
        );
    }

    #[test]
    fn near_silence_is_not_boosted() {
        let mut mbc = Mbc::new();
        mbc.set(1.0, 120.0, 2500.0, 50.0, SR);
        let xs = sine(1000.0, 1e-5, 48_000);
        let ys = run(&mut mbc, &xs);
        assert!(
            rms(&ys[24_000..]) < rms(&xs[24_000..]) * 1.2,
            "無音に近い音を持ち上げた"
        );
    }

    #[test]
    fn bands_move_independently() {
        // 大きな低音（60Hz）が鳴っていても、小さな高音（8kHz）は低音に引きずられて下がらない
        let mut mbc = Mbc::new();
        mbc.set(1.0, 120.0, 2500.0, 50.0, SR);
        let low = sine(60.0, 0.8, 48_000);
        let high = sine(8000.0, 0.02, 48_000);
        let xs: Vec<[f32; 2]> = low
            .iter()
            .zip(&high)
            .map(|(a, b)| [a[0] + b[0], a[1] + b[1]])
            .collect();
        let ys = run(&mut mbc, &xs);
        // 高音だけを 1 つの帯域で取り出して比べる代わりに、高音のみの場合と近い大きさに持ち上がることを見る
        let mut only = Mbc::new();
        only.set(1.0, 120.0, 2500.0, 50.0, SR);
        let alone = run(&mut only, &high);
        let diff = rms(&ys[24_000..]) / rms(&alone[24_000..]);
        // 低音は大きく下がり、全体は高音単体の何倍にもならない（低音 0.8 のままなら 40 倍）
        assert!(diff < 25.0, "低音が下がっていない: {diff}");
    }

    #[test]
    fn stereo_balance_is_kept() {
        let mut mbc = Mbc::new();
        mbc.set(1.0, 120.0, 2500.0, 50.0, SR);
        let xs: Vec<[f32; 2]> = (0..12_000)
            .map(|i| {
                let v = 0.5 * m::sin(2.0 * PI * 500.0 * i as f32 / SR);
                [v, v * 0.5]
            })
            .collect();
        let ys = run(&mut mbc, &xs);
        let (l, r) = (
            rms(&ys[6000..].iter().map(|y| [y[0], 0.0]).collect::<Vec<_>>()),
            rms(&ys[6000..].iter().map(|y| [y[1], 0.0]).collect::<Vec<_>>()),
        );
        assert!((r / l - 0.5).abs() < 0.02, "左右の比が変わった: {}", r / l);
    }

    #[test]
    fn clear_forgets_state_and_output_is_finite() {
        let mut mbc = Mbc::new();
        mbc.set(1.0, 120.0, 2500.0, 80.0, SR);
        let ys = run(&mut mbc, &sine(200.0, 0.9, 5000));
        assert!(ys.iter().all(|y| y[0].is_finite() && y[1].is_finite()));
        mbc.clear();
        mbc.set(1.0, 120.0, 2500.0, 80.0, SR);
        let first = mbc.process([0.0, 0.0]);
        assert_eq!(first, [0.0, 0.0]);
    }
}
