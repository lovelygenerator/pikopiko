//! ティンパニ `@19`：膜の振動のモードを 2 次の共振器で鳴らす（モーダル合成）。
//!
//! なぜこの形か：ティンパニは音程のはっきりした打楽器で、ロール（細かく叩き続ける）で鳴りが
//! 途切れないことが大事。今のドラムのように叩くたびに発振器を頭から始めると、細かく叩いたとき
//! 「連打」に聞こえる。共振器なら、叩き足しは鳴っている膜にエネルギーを足すだけなので、鳴りが
//! 続き、位相の跳び（プチノイズ）も出ない。
//!
//! モデル：
//! - 主な音（基音として聞こえる (1,1) モード）に対して、約 1.50・1.98・2.44・2.94・3.45・3.94 倍の
//!   モード（空気に押された膜の (2,1)〜(7,1)）。ほぼ倍音列に乗るので音程が聞こえる。
//! - 真ん中が動く (0,1) モード（主な音の約 0.62 倍）は打った瞬間の低い「ドン」で、すぐ消える（`timp_thump`）。
//! - 撥の硬さ（`timp_mallet`）と強さ（`v`）で、高いモードの割合が増える（硬く強いほど明るい）。
//! - 打つ位置（`timp_pos`、縁からの距離）：真ん中に近いほど (0,1) が大きく、高いモードが減って音程感が薄れる。
//! - 余韻は `decay`（主な音の -60dB までの時間）。高いモードほど早く消える。`timp_damp` で手で止める。
//! - 強く叩いた直後だけ、膜の張りで主な音がわずかに高くなって戻る（最大で約 12 セント）。音程の降下はしない。
//!
//! 守っている約束：
//! - 強さ `v` は打つ力（共振器に入れる量）にだけ使い、出力の音量には掛けない（[`Timpani::output_gain`]）。
//!   ロールの途中で `v` が変わっても、鳴っている余韻の音量は跳ばない。
//! - 係数は [`COEF_EVERY`] サンプルごとに求め直す（三角関数・指数関数は `m` だけ。機種で同じ音）。
//!   メモリは確保しない（`Channel` の中の固定の配列）。

use super::*;

/// モードの数（(0,1) の「ドン」を含む）。
pub(in crate::synth::va::engine) const MODES: usize = 8;

/// 主な音に対するモードの周波数の比。先頭が (0,1)、2 つ目が主な音 (1,1)。
const RATIOS: [f32; MODES] = [0.62, 1.0, 1.50, 1.98, 2.44, 2.94, 3.45, 3.94];

/// 縁の近くを中くらいの撥で叩いたときの、主な音から上のモードの音量の基準。
const BASE_AMP: [f32; MODES - 1] = [1.0, 0.72, 0.52, 0.36, 0.25, 0.17, 0.12];

/// 主な音に対する、モードごとの余韻の長さの割合（高いモードほど早く消える）。
const DECAY_RATIO: [f32; MODES - 1] = [1.0, 0.75, 0.55, 0.42, 0.33, 0.27, 0.22];

/// (0,1) の「ドン」の余韻（-60dB までの秒数）。
const THUMP_T60: f32 = 0.09;

/// 係数を求め直す間隔（サンプル）。音程の小さな揺れ（張りの戻り・ポルタメント）を追うには十分細かい。
const COEF_EVERY: u32 = 16;

/// 出力をそろえる係数（1 打の最大が他のドラムの式と同じくらいになるように）。
const OUT: f32 = 0.9;

/// ティンパニの共振器の状態（[`Channel`] が持つ）。
#[derive(Debug, Clone, Copy)]
pub(in crate::synth::va::engine) struct Timpani {
    /// 共振器の直前の 2 サンプル。
    y1: [f32; MODES],
    y2: [f32; MODES],
    /// 共振器の係数（`y = a1 * y1 - a2 * y2 + x`）。
    a1: [f32; MODES],
    a2: [f32; MODES],
    /// 共振器の角周波数の正弦（入れた力がそのまま正弦の振幅になるよう、力に掛ける）。
    sw: [f32; MODES],
    /// 次の 1 サンプルで共振器に入れる力（叩いた瞬間に置き、1 サンプルで使い切る）。
    kick: [f32; MODES],
    /// 撥が当たる音（短いノイズ）の残り。
    click: f32,
    /// 張りで高くなった分（比、0 なら元の高さ）。叩くたびに置き、時間で戻る。
    bump: f32,
    /// 係数を求め直すまでのサンプル数。
    until_coef: u32,
    /// 共振器のおおよその大きさ（無音になったかの判定）。
    energy: f32,
}

impl Default for Timpani {
    fn default() -> Self {
        Timpani {
            y1: [0.0; MODES],
            y2: [0.0; MODES],
            a1: [0.0; MODES],
            a2: [0.0; MODES],
            sw: [0.0; MODES],
            kick: [0.0; MODES],
            click: 0.0,
            bump: 0.0,
            until_coef: 0,
            energy: 0.0,
        }
    }
}

/// 0〜100 のパラメータを 0〜1 に。
fn unit(pv: ParamView<'_>, id: u16) -> f32 {
    (pv.raw(id) as f32).clamp(0.0, 100.0) / 100.0
}

/// ティンパニが読むパラメータ（ばちの硬さ・叩く位置・底打ち・止め方、余韻の長さ `decay`）。
impl ReadsParams for Timpani {
    const USES: &'static [usize] = &[
        id8(param::DECAY),
        id16(param::TIMP_MALLET),
        id16(param::TIMP_POS),
        id16(param::TIMP_THUMP),
        id16(param::TIMP_DAMP),
    ];
}

impl Timpani {
    /// 鳴っていない状態に戻す（音色を変えた・違う高さの太鼓に移ったとき）。
    pub(in crate::synth::va::engine) fn clear(&mut self) {
        *self = Timpani::default();
    }

    /// 叩く。`vel` は強さ（0〜1。明るさと張りに効く）、`force` は打つ力（`v` の音量の曲線。
    /// ほかの音色の `v` と同じ聞こえ方の差になる）、`var` は叩くたびのばらつき（`humanize`）。
    /// 鳴っている共振器はそのまま残し、力を足すだけ（ロールで途切れない）。
    pub(in crate::synth::va::engine) fn strike(
        &mut self,
        pv: ParamView<'_>,
        vel: f32,
        force: f32,
        var: [f32; 3],
    ) {
        let mallet = unit(pv, param::TIMP_MALLET);
        let center = unit(pv, param::TIMP_POS);
        let thump = unit(pv, param::TIMP_THUMP);
        let force = force * (1.0 + 0.08 * var[0]);
        // 硬く強いほど高いモードが残る（比が 1 上がるごとに減る量）
        let soft = (1.6 - 1.1 * mallet - 0.5 * vel).max(0.05);
        // 真ん中に近いほど高いモードが減る
        let edge = 1.0 - 0.7 * center;
        self.kick[0] += force * thump * (0.35 + 0.9 * center) * 1.4;
        let mut tilt = 1.0;
        for k in 1..MODES {
            let shape = m::exp(-(RATIOS[k] - 1.0) * soft);
            self.kick[k] += force * BASE_AMP[k - 1] * shape * tilt;
            tilt *= edge;
        }
        self.click = (0.05 + 0.25 * mallet) * force;
        self.bump = 0.007 * vel * (1.0 + 0.2 * var[1]);
        // 次のサンプルで係数を求め直す（張りの分が入るように）
        self.until_coef = 0;
    }

    /// 係数を求め直す。`freq` は主な音（Hz）、`t60` は主な音の余韻の秒数。
    fn update_coef(&mut self, freq: f32, t60: f32, sr: f32) {
        let nyq = sr * 0.45;
        let f = freq * (1.0 + self.bump);
        for k in 0..MODES {
            let hz = f * RATIOS[k];
            if hz >= nyq || hz <= 1.0 {
                // 高すぎるモードは鳴らさない（折り返しを出さない）
                self.a1[k] = 0.0;
                self.a2[k] = 0.0;
                self.sw[k] = 0.0;
                continue;
            }
            let secs = if k == 0 {
                THUMP_T60.min(t60)
            } else {
                t60 * DECAY_RATIO[k - 1]
            };
            // -60dB（1/1000）まで secs 秒：1 サンプルあたりの減り r
            let r = m::exp(-6.907_755 / (secs.max(0.005) * sr));
            let w = core::f32::consts::TAU * hz / sr;
            self.a1[k] = 2.0 * r * m::cos(w);
            self.a2[k] = r * r;
            self.sw[k] = m::sin(w);
        }
    }

    /// 1 サンプル。`freq` は主な音（LFO・音程の変化を掛けた高さ、Hz）、`noise` は撥の音のノイズ。
    pub(in crate::synth::va::engine) fn tick(
        &mut self,
        pv: ParamView<'_>,
        freq: f32,
        noise: f32,
        sr: f32,
    ) -> f32 {
        if self.until_coef == 0 {
            let decay = pv.raw(param::DECAY) as f32;
            let damp = unit(pv, param::TIMP_DAMP);
            let t60 = (0.3 + 0.02 * decay) * (1.0 - 0.95 * damp);
            self.update_coef(freq, t60, sr);
            // 張りは約 80ms で戻る
            self.bump *= m::exp(-(COEF_EVERY as f32) / (0.08 * sr));
            self.until_coef = COEF_EVERY;
        }
        self.until_coef -= 1;
        let mut sum = 0.0;
        let mut energy = 0.0;
        for k in 0..MODES {
            // 力は、正弦の振幅がおよそ力の大きさになるよう sin(w) を掛けて入れる。鳴っているモードには
            // 今の動きの向きにそろえて入れる（ぶらんこを揺れに合わせて押すのと同じ）。向きを考えずに
            // 足すと、叩くたびに打ち消し合ったり強め合ったりして、ロールの音量が波打つ
            let x = if self.kick[k] != 0.0 {
                let dir = if self.y1[k] - self.y2[k] < 0.0 {
                    -1.0
                } else {
                    1.0
                };
                let v = self.kick[k] * self.sw[k] * dir;
                self.kick[k] = 0.0;
                v
            } else {
                0.0
            };
            let y = self.a1[k] * self.y1[k] - self.a2[k] * self.y2[k] + x;
            self.y2[k] = self.y1[k];
            self.y1[k] = y;
            sum += y;
            energy += y.abs();
        }
        let click = if self.click > 1e-5 {
            let c = noise * self.click;
            // 約 3ms で消える
            self.click *= m::exp(-1.0 / (0.003 * sr));
            c
        } else {
            0.0
        };
        self.energy = energy;
        m::tanh((sum + click) * OUT)
    }

    /// 鳴り終わったか（共振器がほぼ 0 で、叩く力も残っていない）。
    pub(in crate::synth::va::engine) fn quiet(&self) -> bool {
        self.energy < 1e-5 && self.kick.iter().all(|k| *k == 0.0) && self.click <= 1e-5
    }

    /// 出力に掛ける強さの係数。強さは打つ力に入れてあるので、出力は `v15` と同じに固定する。
    pub(in crate::synth::va::engine) fn output_gain() -> f32 {
        vel_gain(15)
    }
}
