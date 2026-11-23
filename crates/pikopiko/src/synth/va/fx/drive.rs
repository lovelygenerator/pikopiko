//! 歪み：歪みの種類の式（[`shape`]、1 音ずつの `%drive` とトラック単位の `%tdrive` で共有）と、
//! トラックのチェーンの先頭に置くトラック単位の歪み [`DriveFx`]（`%tdrive`・`%tdrive_type`・
//! `%tdrive_os`）。
//!
//! ## なぜトラック単位の歪みを足したか
//!
//! 1 音ずつの `drive` も和音の音を足したあとにかかるが、場所は音量（エンベロープ・`v`・`gain`）の
//! 前なので、弱く弾いても強く弾いても同じだけ歪む。`tdrive` はトラックの音（音量のあと）を歪ませる
//! ので、本物のアンプのように、強く弾くほど・大きい音ほど深く歪み、減衰していく音はきれいに戻る。
//! また、歪みの前に EQ のバンド（`eqN_pre`）を置けるのも、2 倍のレートで計算して折り返しを減らせる
//! （`tdrive_os`）のも `tdrive` だけ。`drive` も残す（音量によらず同じ質感で歪ませたいときに使う）。
//!
//! ## 守っている約束
//!
//! - 既定（`tdrive` = 0、`drive_type` = 0）では何もせず、今までの音を 1 サンプルも変えない。
//!   柔らかい歪み（種類 0）は今までの `drive` と同じ式。
//! - 歪ませても音量が上がりすぎないよう、量に応じて少し戻す（今までの `drive` と同じ戻し方）。
//! - 真空管風（種類 2）は上下が非対称で直流が出るので、後ろで直流を切る（[`DcBlock`]）。
//! - `tanh` は `m`（`libm`）で計算する（どの機種でも同じ音）。確保しない。

use crate::synth::va::engine::param;
use crate::synth::va::fx::{Effect, Params};
use crate::synth::va::m;
use core::f32::consts::PI;

/// 歪みの種類（`drive_type`・`tdrive_type` の値）。
pub mod kind {
    /// 柔らかい（`tanh`。今までの `drive`）。
    pub const SOFT: u32 = 0;
    /// 硬い（ハードクリップ。角ばった歪み）。
    pub const HARD: u32 = 1;
    /// 真空管風（上下が非対称。偶数次の倍音が出て、温かく太い）。
    pub const TUBE: u32 = 2;
    /// ファズ（強く持ち上げて硬く切る。ざらついた四角い音）。
    pub const FUZZ: u32 = 3;
}

/// 真空管風の歪みで、片側だけ早く飽和させるためのずらし。
const TUBE_BIAS: f32 = 0.35;
/// ファズで持ち上げる倍率（`drive` の量に掛ける）。
const FUZZ_BOOST: f32 = 4.0;
/// 直流を切るハイパスの周波数（Hz）。聞こえる低音を削らない低さ。
const DC_HZ: f32 = 10.0;

/// 2 倍のレートへの上げ下げに使う半帯域のローパス（31 タップ、カイザー窓 β = 8）。
/// 2 倍のレートで 0.2（元のレートの約 0.4 = 48kHz なら 19kHz）まで -0.4dB 以内で通し、
/// 0.3（元のレートの 0.6）より上を -27dB 以下に削る。左右対称で、遅れは元のレートで約 15 サンプル。
const HALFBAND: [f32; HALFBAND_LEN] = [
    -4.962_988e-5,
    0.0,
    6.422_54e-4,
    0.0,
    -2.734_441e-3,
    0.0,
    8.020_324e-3,
    0.0,
    -1.922_764e-2,
    0.0,
    4.153_67e-2,
    0.0,
    -9.122_481e-2,
    0.0,
    3.130_455e-1,
    4.999_834e-1,
    3.130_455e-1,
    0.0,
    -9.122_481e-2,
    0.0,
    4.153_67e-2,
    0.0,
    -1.922_764e-2,
    0.0,
    8.020_324e-3,
    0.0,
    -2.734_441e-3,
    0.0,
    6.422_54e-4,
    0.0,
    -4.962_988e-5,
];
const HALFBAND_LEN: usize = 31;

/// 履歴（新しい値が先頭）に `x` を入れ、半帯域のローパスを通した値を返す。
fn halfband(hist: &mut [f32; HALFBAND_LEN], x: f32) -> f32 {
    hist.copy_within(0..HALFBAND_LEN - 1, 1);
    hist[0] = x;
    hist.iter().zip(&HALFBAND).map(|(h, c)| h * c).sum()
}

/// 歪みの入れ物の強さ。`drive`・`tdrive` の量（0〜100）から、`tanh` に入れる前の倍率を求める。
pub(crate) fn gain(amount: f32) -> f32 {
    1.0 + amount / 10.0
}

/// 歪ませたあとに掛ける戻しの倍率（歪ませても音量が上がりすぎないように）。
pub(crate) fn makeup(amount: f32) -> f32 {
    1.0 / (1.0 + amount / 60.0)
}

/// 1 つの値を歪ませる。`k` は [`gain`] の倍率。出力は -1〜1 に収まる（真空管風は直流を含む）。
pub(crate) fn shape(kind: u32, x: f32, k: f32) -> f32 {
    match kind {
        kind::HARD => (x * k).clamp(-1.0, 1.0),
        kind::TUBE => m::tanh(x * k + TUBE_BIAS) - m::tanh(TUBE_BIAS),
        kind::FUZZ => (x * k * FUZZ_BOOST).clamp(-1.0, 1.0),
        _ => m::tanh(x * k),
    }
}

/// 直流を切る 1 次のハイパス（`y = x - x₁ + R·y₁`）。真空管風の歪みのあとに置く。
#[derive(Clone, Copy, Default)]
pub(crate) struct DcBlock {
    x1: f32,
    y1: f32,
}

impl DcBlock {
    /// 1 サンプル通す。`r` は [`DcBlock::coef`] の値。
    pub(crate) fn process(&mut self, x: f32, r: f32) -> f32 {
        let y = x - self.x1 + r * self.y1;
        self.x1 = x;
        self.y1 = y;
        y
    }

    /// サンプルレートから係数 R を求める。
    pub(crate) fn coef(sample_rate: f32) -> f32 {
        1.0 - 2.0 * PI * DC_HZ / sample_rate
    }
}

/// チェーンの先頭に置くトラック単位の歪み（`tdrive`）。
///
/// `tdrive` が 0 の間は素通し（計算しない）。直流を切るフィルターの状態は、0 に戻しても保つ。
pub(crate) struct DriveFx {
    kind: u32,
    k: f32,
    back: f32,
    dc: [DcBlock; 2],
    /// 2 倍のレートで計算するか（`tdrive_os`）。
    os: bool,
    /// 上げる側・下げる側の半帯域のローパスの履歴（左右）。
    up: [[f32; HALFBAND_LEN]; 2],
    down: [[f32; HALFBAND_LEN]; 2],
}

impl DriveFx {
    pub(crate) const fn new() -> Self {
        DriveFx {
            kind: kind::SOFT,
            k: 1.0,
            back: 1.0,
            dc: [DcBlock { x1: 0.0, y1: 0.0 }; 2],
            os: false,
            up: [[0.0; HALFBAND_LEN]; 2],
            down: [[0.0; HALFBAND_LEN]; 2],
        }
    }

    /// 1 つの値を歪ませて戻す。
    fn shape_one(&self, x: f32) -> f32 {
        shape(self.kind, x, self.k) * self.back
    }

    /// 2 倍のレートで歪ませる（`tdrive_os`）。間に 0 を挟んで 2 倍にし（大きさを保つため 2 倍する）、
    /// 半帯域のローパスで補い、2 つとも歪ませ、半帯域のローパスで削ってから 1 つおきに取る。
    /// 歪みで生まれた高い倍音のうち、元のレートの半分より上にあるものが折り返さずに削られる。
    fn oversampled(&mut self, x: f32, side: usize) -> f32 {
        let u0 = halfband(&mut self.up[side], x * 2.0);
        let u1 = halfband(&mut self.up[side], 0.0);
        let s0 = self.shape_one(u0);
        let s1 = self.shape_one(u1);
        halfband(&mut self.down[side], s0);
        halfband(&mut self.down[side], s1)
    }
}

impl Effect for DriveFx {
    fn update(&mut self, p: &Params<'_>, _sample_rate: f32) -> bool {
        let amount = if p.drive_mod != 0.0 {
            (p.get(param::TDRIVE) + p.drive_mod).clamp(0.0, 100.0)
        } else {
            p.get(param::TDRIVE)
        };
        if amount > 0.0 {
            self.kind = p.raw(param::TDRIVE_TYPE);
            self.k = gain(amount);
            self.back = makeup(amount);
            self.os = p.raw(param::TDRIVE_OS) == 1;
        }
        amount > 0.0
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        let r = DcBlock::coef(sample_rate);
        let mut out = [0.0; 2];
        for (side, o) in out.iter_mut().enumerate() {
            let y = if self.os {
                self.oversampled(x[side], side)
            } else {
                self.shape_one(x[side])
            };
            // 真空管風は非対称なので直流が出る。元のレートで切る
            *o = if self.kind == kind::TUBE {
                self.dc[side].process(y, r)
            } else {
                y
            };
        }
        out
    }

    fn clear(&mut self) {
        *self = Self::new();
    }
}
