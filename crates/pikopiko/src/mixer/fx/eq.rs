//! 4 バンドの EQ（`%eq_*`・`%eq2_*`〜`%eq4_*`）。バンドごとに種類（山型・シェルフ・ローパス・
//! ハイパス・ノッチ）を選び、トラックの歪み（`tdrive`）の前か後かに振り分ける。
//!
//! 合成の部品 [`Biquad`]（RBJ の双 2 次。種類で係数の式を変える）と、チェーンに入れるエフェクト
//! [`EqFx`] を置く。`EqFx` はチェーンの 2 か所に置く：歪みの前（[`EqFx::pre`]、`eqN_pre` = 1 の
//! バンドだけ）と、歪みの後（[`EqFx::post`]、`eqN_pre` = 0 のバンドだけ）。前用・後用に別の EQ を
//! 作らず、4 バンドを自由に振り分けられるようにするため。
//!
//! ## なぜこの形か
//!
//! ギターのアンプのキャビネット（高音を急に削る・低音の箱鳴り・2〜3kHz の張り）、歪ませる前の
//! 整え（低音を削り中域を上げる）、ミックスの整え、ワウ（1 バンド目の周波数を LFO で動かす）を、
//! 専用の機能を足さずに同じ部品で作れるようにした。キャビネットの手本はプリセット（`guitar_cab`）
//! で示す。
//!
//! ## 守っている約束
//!
//! - 1 バンド目の周波数・量・Q は、1 バンドだった頃と同じ `eq_freq`・`eq_gain`・`eq_q`。種類が 0
//!   （なし）でも `eq_gain` が 24（0dB）以外なら山型として働き、今までの曲の音を 1 サンプルも
//!   変えない（山型の係数の式も今までと同じ）。
//! - 使っていないバンドは計算しない。一度使ったバンドは、量を 0dB に戻しても通し続ける
//!   （フィルターの状態を急に切って音がとぎれないように）。
//! - 三角関数・指数関数は `m`（`libm`）だけで計算する（どの機種でも同じ音）。

use crate::mixer::dsp::cutoff_hz;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;
use core::f32::consts::PI;

/// EQ のバンドの種類（`eqN_type` の値）。
pub mod kind {
    /// なし（1 バンド目だけは、`eq_gain` が 24 以外なら山型として働く）。
    pub const NONE: u32 = 0;
    /// 山型（ピーキング）。中心の周波数のあたりを持ち上げる・削る。
    pub const PEAK: u32 = 1;
    /// 低音シェルフ。周波数より下をまとめて持ち上げる・削る。
    pub const LOW_SHELF: u32 = 2;
    /// 高音シェルフ。周波数より上をまとめて持ち上げる・削る。
    pub const HIGH_SHELF: u32 = 3;
    /// ローパス（周波数より上を削る。12dB/oct。`eqN_gain` は使わない）。
    pub const LOW_PASS: u32 = 4;
    /// ハイパス（周波数より下を削る。12dB/oct。`eqN_gain` は使わない）。
    pub const HIGH_PASS: u32 = 5;
    /// ノッチ（周波数のあたりだけを深く削る。`eqN_gain` は使わない）。
    pub const NOTCH: u32 = 6;
}

/// 双 2 次フィルター（1 バンド、ステレオ）。RBJ の式で、種類ごとに係数を求める。
/// 係数はパラメータが変わったときだけ計算し直す。
#[derive(Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    /// 状態（左右 × 2、転置直接形 II）。
    z: [[f32; 2]; 2],
    /// 係数を求めたときの (種類, 周波数, 利得 dB, Q)。
    key: (u32, f32, f32, f32),
}

impl Biquad {
    pub const fn new() -> Self {
        Biquad {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z: [[0.0; 2]; 2],
            key: (kind::PEAK, 0.0, 0.0, 0.0),
        }
    }

    fn set(&mut self, kind: u32, hz: f32, gain_db: f32, q: f32, sample_rate: f32) {
        let key = (kind, hz, gain_db, q);
        if key == self.key {
            return;
        }
        self.key = key;
        let a = m::powf(10.0, gain_db / 40.0);
        let w = 2.0 * PI * hz.clamp(10.0, sample_rate * 0.45) / sample_rate;
        let alpha = m::sin(w) / (2.0 * q.max(0.1));
        let cos = m::cos(w);
        let (b0, b1, b2, a0, a1, a2) = match kind {
            kind::LOW_SHELF => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) - (a - 1.0) * cos + s),
                    2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                    a * ((a + 1.0) - (a - 1.0) * cos - s),
                    (a + 1.0) + (a - 1.0) * cos + s,
                    -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                    (a + 1.0) + (a - 1.0) * cos - s,
                )
            }
            kind::HIGH_SHELF => {
                let s = 2.0 * a.sqrt() * alpha;
                (
                    a * ((a + 1.0) + (a - 1.0) * cos + s),
                    -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                    a * ((a + 1.0) + (a - 1.0) * cos - s),
                    (a + 1.0) - (a - 1.0) * cos + s,
                    2.0 * ((a - 1.0) - (a + 1.0) * cos),
                    (a + 1.0) - (a - 1.0) * cos - s,
                )
            }
            kind::LOW_PASS => (
                (1.0 - cos) / 2.0,
                1.0 - cos,
                (1.0 - cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            kind::HIGH_PASS => (
                (1.0 + cos) / 2.0,
                -(1.0 + cos),
                (1.0 + cos) / 2.0,
                1.0 + alpha,
                -2.0 * cos,
                1.0 - alpha,
            ),
            kind::NOTCH => (1.0, -2.0 * cos, 1.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha),
            _ => {
                // 山型。1 バンドだった頃と同じ式・同じ計算の順にする（音を変えないため）
                let a0 = 1.0 + alpha / a;
                self.b0 = (1.0 + alpha * a) / a0;
                self.b1 = -2.0 * cos / a0;
                self.b2 = (1.0 - alpha * a) / a0;
                self.a1 = -2.0 * cos / a0;
                self.a2 = (1.0 - alpha / a) / a0;
                return;
            }
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    /// 1 サンプル（左右）を通す。`kind` は [`kind`] の値（0 は山型として扱う）、`gain_db` は
    /// 持ち上げる量（負なら削る）、`q` は幅の狭さ（大きいほど狭い）。
    pub fn process(
        &mut self,
        x: [f32; 2],
        kind: u32,
        hz: f32,
        gain_db: f32,
        q: f32,
        sample_rate: f32,
    ) -> [f32; 2] {
        self.set(kind, hz, gain_db, q, sample_rate);
        let mut out = [0.0; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let z = &mut self.z[side];
            let y = self.b0 * x[side] + z[0];
            z[0] = self.b1 * x[side] - self.a1 * y + z[1];
            z[1] = self.b2 * x[side] - self.a2 * y;
            *o = y;
        }
        out
    }

    pub fn clear(&mut self) {
        *self = Self::new();
    }
}

/// 1 つのバンドのパラメータの番号。
struct BandParams {
    kind: u8,
    freq: u8,
    gain: u8,
    q: u8,
    pre: u8,
}

/// 4 つのバンドのパラメータの番号。1 バンド目の周波数・量・Q は 1 バンドだった頃の名前のまま。
const BANDS: [BandParams; 4] = [
    BandParams {
        kind: param::EQ_TYPE,
        freq: param::EQ_FREQ,
        gain: param::EQ_GAIN,
        q: param::EQ_Q,
        pre: param::EQ_PRE,
    },
    BandParams {
        kind: param::EQ2_TYPE,
        freq: param::EQ2_FREQ,
        gain: param::EQ2_GAIN,
        q: param::EQ2_Q,
        pre: param::EQ2_PRE,
    },
    BandParams {
        kind: param::EQ3_TYPE,
        freq: param::EQ3_FREQ,
        gain: param::EQ3_GAIN,
        q: param::EQ3_Q,
        pre: param::EQ3_PRE,
    },
    BandParams {
        kind: param::EQ4_TYPE,
        freq: param::EQ4_FREQ,
        gain: param::EQ4_GAIN,
        q: param::EQ4_Q,
        pre: param::EQ4_PRE,
    },
];

/// 1 つのバンドの状態。
#[derive(Clone, Copy)]
struct Band {
    dsp: Biquad,
    /// 一度でも使ったか（使う前は計算を省く）。
    on: bool,
    /// このサンプルでこの段（前・後）が通すか。
    active: bool,
    kind: u32,
    hz: f32,
    gain_db: f32,
    q: f32,
}

impl Band {
    const fn new() -> Self {
        Band {
            dsp: Biquad::new(),
            on: false,
            active: false,
            kind: kind::PEAK,
            hz: 0.0,
            gain_db: 0.0,
            q: 0.0,
        }
    }
}

/// チェーンに入れる 4 バンドの EQ のうち、歪みの前（`pre`）か後のどちらかを受け持つ 1 段。
///
/// 量は 24 を 0dB とした値（0〜48 → -24〜+24dB）、周波数は `cutoff` と同じ目盛り（0〜127 →
/// 20Hz〜約 20kHz）、Q は値 / 10。1 バンド目の周波数には、LFO の行き先「EQ の周波数」の揺れ
/// （[`Params::eq_freq_mod`]、`cutoff` と同じ目盛り）を足す（ワウ）。
pub(crate) struct EqFx {
    bands: [Band; 4],
    /// 歪みの前を受け持つか（`eqN_pre` = 1 のバンドだけを通す）。
    pre: bool,
}

impl EqFx {
    /// 歪みの後（`eqN_pre` = 0 のバンド）を受け持つ段。1 バンドだった頃の EQ と同じ場所に置く。
    pub(crate) const fn post() -> Self {
        EqFx {
            bands: [Band::new(); 4],
            pre: false,
        }
    }

    /// 歪みの前（`eqN_pre` = 1 のバンド）を受け持つ段。
    pub(crate) const fn pre() -> Self {
        EqFx {
            bands: [Band::new(); 4],
            pre: true,
        }
    }
}

impl Effect for EqFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        let mut any = false;
        for (i, (band, bp)) in self.bands.iter_mut().zip(&BANDS).enumerate() {
            band.active = false;
            if (p.raw(bp.pre) == 1) != self.pre {
                continue;
            }
            let kind = p.raw(bp.kind);
            band.gain_db = p.get(bp.gain) - 24.0;
            // 1 バンド目は、種類が「なし」でも量が 0dB 以外なら山型（1 バンドだった頃の書き方）
            let wanted = kind != kind::NONE || (i == 0 && band.gain_db != 0.0);
            band.on |= wanted;
            if !band.on {
                continue;
            }
            band.active = true;
            any = true;
            band.kind = if kind == kind::NONE { kind::PEAK } else { kind };
            let mut freq = p.get(bp.freq);
            if i == 0 && p.eq_freq_mod != 0.0 {
                freq = (freq + p.eq_freq_mod).clamp(0.0, 127.0);
            }
            band.hz = cutoff_hz(freq);
            band.q = p.get(bp.q) / 10.0;
        }
        any
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        let mut y = x;
        for band in self.bands.iter_mut().filter(|b| b.active) {
            y = band
                .dsp
                .process(y, band.kind, band.hz, band.gain_db, band.q, sample_rate);
        }
        y
    }

    fn clear(&mut self) {
        // 処理に使う値は、次に使うときに update が求め直す
        for band in &mut self.bands {
            band.dsp.clear();
            band.on = false;
            band.active = false;
        }
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for EqFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::EQ_FREQ),
        crate::mixer::param::id8(param::EQ_GAIN),
        crate::mixer::param::id8(param::EQ_Q),
        crate::mixer::param::id8(param::EQ_TYPE),
        crate::mixer::param::id8(param::EQ_PRE),
        crate::mixer::param::id8(param::EQ2_TYPE),
        crate::mixer::param::id8(param::EQ2_FREQ),
        crate::mixer::param::id8(param::EQ2_GAIN),
        crate::mixer::param::id8(param::EQ2_Q),
        crate::mixer::param::id8(param::EQ2_PRE),
        crate::mixer::param::id8(param::EQ3_TYPE),
        crate::mixer::param::id8(param::EQ3_FREQ),
        crate::mixer::param::id8(param::EQ3_GAIN),
        crate::mixer::param::id8(param::EQ3_Q),
        crate::mixer::param::id8(param::EQ3_PRE),
        crate::mixer::param::id8(param::EQ4_TYPE),
        crate::mixer::param::id8(param::EQ4_FREQ),
        crate::mixer::param::id8(param::EQ4_GAIN),
        crate::mixer::param::id8(param::EQ4_Q),
        crate::mixer::param::id8(param::EQ4_PRE),
    ];
}

// `va` の曲で確かめるテスト（ミキサーは `va` 以外の音源でも組み込むので、`va` の機能があるときだけ）
#[cfg(all(test, feature = "va"))]
mod tests {
    use super::*;
    use crate::synth::va::VA;

    const SR: f32 = 48_000.0;

    /// `hz` のサイン波を通したときの利得（dB）。立ち上がりを捨てて実効値で比べる。
    fn gain_db(kind: u32, fc: f32, gain: f32, q: f32, hz: f32) -> f32 {
        let mut f = Biquad::new();
        let (mut sin, mut sout) = (0.0f64, 0.0f64);
        for i in 0..48_000 {
            let x = m::sin(2.0 * PI * hz * i as f32 / SR) * 0.5;
            let y = f.process([x, x], kind, fc, gain, q, SR)[0];
            if i >= 24_000 {
                sin += (x * x) as f64;
                sout += (y * y) as f64;
            }
        }
        (10.0 * (sout / sin).log10()) as f32
    }

    fn near(v: f32, want: f32, tol: f32) -> bool {
        (v - want).abs() <= tol
    }

    #[test]
    fn each_kind_has_the_expected_response() {
        // 山型：中心で持ち上げ、離れると元のまま
        let g = gain_db(kind::PEAK, 1000.0, 12.0, 1.0, 1000.0);
        assert!(near(g, 12.0, 0.5), "peak center {g}");
        let g = gain_db(kind::PEAK, 1000.0, 12.0, 1.0, 100.0);
        assert!(near(g, 0.0, 1.0), "peak far {g}");
        // 低音シェルフ：下を持ち上げ、上は元のまま
        let g = gain_db(kind::LOW_SHELF, 500.0, 9.0, 0.7, 50.0);
        assert!(near(g, 9.0, 0.7), "low shelf low {g}");
        let g = gain_db(kind::LOW_SHELF, 500.0, 9.0, 0.7, 8000.0);
        assert!(near(g, 0.0, 0.7), "low shelf high {g}");
        // 高音シェルフ：上を削り、下は元のまま
        let g = gain_db(kind::HIGH_SHELF, 2000.0, -9.0, 0.7, 15000.0);
        assert!(near(g, -9.0, 0.7), "high shelf high {g}");
        let g = gain_db(kind::HIGH_SHELF, 2000.0, -9.0, 0.7, 100.0);
        assert!(near(g, 0.0, 0.7), "high shelf low {g}");
        // ローパス：下は通し、2 オクターブ上は 12dB/oct で約 -24dB
        let g = gain_db(kind::LOW_PASS, 1000.0, 0.0, 0.707, 200.0);
        assert!(near(g, 0.0, 0.7), "lp pass {g}");
        let g = gain_db(kind::LOW_PASS, 1000.0, 0.0, 0.707, 4000.0);
        assert!(g < -20.0, "lp stop {g}");
        // ハイパス：上は通し、2 オクターブ下は約 -24dB
        let g = gain_db(kind::HIGH_PASS, 1000.0, 0.0, 0.707, 5000.0);
        assert!(near(g, 0.0, 0.7), "hp pass {g}");
        let g = gain_db(kind::HIGH_PASS, 1000.0, 0.0, 0.707, 250.0);
        assert!(g < -20.0, "hp stop {g}");
        // ノッチ：中心だけを深く削る
        let g = gain_db(kind::NOTCH, 1000.0, 0.0, 2.0, 1000.0);
        assert!(g < -30.0, "notch center {g}");
        let g = gain_db(kind::NOTCH, 1000.0, 0.0, 2.0, 4000.0);
        assert!(near(g, 0.0, 0.7), "notch far {g}");
    }

    fn defaults() -> Vec<u32> {
        VA.params.iter().map(|p| p.default).collect()
    }

    fn run(fx: &mut EqFx, d: &[u32]) -> Vec<[f32; 2]> {
        let p = Params::new(d);
        (0..512)
            .map(|i| {
                let x = ((i % 29) as f32 / 14.0 - 1.0) * 0.5;
                if fx.update(&p, SR) {
                    fx.process([x, -x], SR)
                } else {
                    [x, -x]
                }
            })
            .collect()
    }

    #[test]
    fn first_band_without_a_kind_is_a_peak() {
        // 1 バンドだった頃の書き方（種類なし・量だけ）は、種類 1（山型）と同じ音
        let mut d = defaults();
        d[param::EQ_GAIN as usize] = 36;
        let old = run(&mut EqFx::post(), &d);
        d[param::EQ_TYPE as usize] = kind::PEAK;
        assert_eq!(run(&mut EqFx::post(), &d), old);
    }

    #[test]
    fn bands_go_to_the_stage_they_ask_for() {
        let d = defaults();
        let dry = run(&mut EqFx::post(), &d);
        let mut d2 = d.clone();
        d2[param::EQ3_TYPE as usize] = kind::LOW_PASS;
        d2[param::EQ3_FREQ as usize] = 40;
        // 歪みの後のバンドは後の段だけが通す
        assert_ne!(run(&mut EqFx::post(), &d2), dry);
        assert_eq!(run(&mut EqFx::pre(), &d2), dry);
        // 前に振り分けると逆になる
        d2[param::EQ3_PRE as usize] = 1;
        assert_eq!(run(&mut EqFx::post(), &d2), dry);
        assert_ne!(run(&mut EqFx::pre(), &d2), dry);
    }
}
