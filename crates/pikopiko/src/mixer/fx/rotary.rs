//! ロータリー（回転スピーカー。`%rot`・`%rot_speed`・`%rot_horn`）。オルガンやエレピの
//! 「うねり」。高域を鳴らすホーンと低域を鳴らすドラムが別々の速さで回り、左右のマイクで拾った音が
//! 音量とドップラー（遅れの揺れ）で揺れる。
//!
//! しくみ：入力の左右の平均（モノ）を、約 800Hz のクロスオーバーで低域（ドラム）と高域（ホーン）に
//! 分ける。それぞれの回転の位相から、左右のマイクの音量（`1 + 深さ × cos`）と遅れ（短い遅延線の
//! 読み出し位置を `sin` で動かす）を決めて、ステレオにして混ぜる。左右のマイクは回転の位相を 1/4 周
//! ずらしてあるので、左右の揺れが逆の動きになる。
//!
//! 速さ：`%rot_speed` が 0 で遅い（コラール、ホーン 0.8Hz・ドラム 0.7Hz）、100 で速い（トレモロ、
//! ホーン 6.7Hz・ドラム 5.7Hz）。途中の値は間の速さ。値が変わっても実際の回転の速さは徐々に追いつく
//! （ホーンは約 0.5 秒、重いドラムは約 1.5 秒）ので、`%rot_speed=100,2000` のように時間をかけて
//! 動かさなくても、加速・減速が自然に聞こえる。
//!
//! `%rot_horn` は高域のホーンと低域のドラムの割合（0〜100、50 で半々、100 でホーンだけ）。
//! `%rot` は元の音との混ぜ具合（0〜100）。
//!
//! 約束：`%rot` が 0 のあいだは何もせず、音を 1 サンプルも変えない。遅延線は作るときだけ確保し、
//! 三角関数は `m`（`libm`）だけを使う。`clear` で回転の位相を 0 に戻す（決定性）。

use crate::mixer::dsp::DelayLine;
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// 低域と高域を分ける周波数（Hz）。
const CROSSOVER_HZ: f32 = 800.0;
/// 回転の速さ（Hz）：ホーンとドラムの、遅いとき・速いとき。
const HORN_SLOW: f32 = 0.8;
const HORN_FAST: f32 = 6.7;
const DRUM_SLOW: f32 = 0.7;
const DRUM_FAST: f32 = 5.7;
/// 回転の速さが目標に追いつく時定数（秒）。
const HORN_TAU: f32 = 0.5;
const DRUM_TAU: f32 = 1.5;
/// 音量の揺れの深さ（ホーンは指向性が強く、ドラムは弱い）。
const HORN_AM: f32 = 0.45;
const DRUM_AM: f32 = 0.2;
/// ドップラーの遅れの揺れの幅（秒）。
const HORN_DOPPLER: f32 = 0.0004;
const DRUM_DOPPLER: f32 = 0.0008;
/// 遅れの中心（秒）。揺れで前後に動く。
const CENTER_SECS: f32 = 0.0012;
const LINE_SECS: f32 = 0.004;

/// 1 つの回転体（ホーンかドラム）。
struct Rotor {
    line: DelayLine,
    phase: f32,
    speed: f32,
}

impl Rotor {
    fn new(len: usize, speed: f32) -> Self {
        Rotor {
            line: DelayLine::new(len),
            phase: 0.0,
            speed,
        }
    }

    /// 入力 `x`（モノ）を左右のマイクで拾った音にする。`target` は目標の速さ（Hz）、`slew` は追いつく係数、
    /// `am`・`doppler` は音量と遅れの揺れの深さ。
    fn process(
        &mut self,
        x: f32,
        target: f32,
        slew: f32,
        am: f32,
        doppler: f32,
        sample_rate: f32,
    ) -> [f32; 2] {
        self.speed += (target - self.speed) * slew;
        self.phase += self.speed / sample_rate;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        self.line.push(x);
        let tau = core::f32::consts::TAU;
        let mut out = [0.0; 2];
        for (side, o) in out.iter_mut().enumerate() {
            // 左右のマイクは回転の位相を 1/4 周ずらす
            let ph = (self.phase + 0.25 * side as f32) * tau;
            let delay = (CENTER_SECS + doppler * m::sin(ph)) * sample_rate;
            *o = self.line.tap_frac(delay) * (1.0 + am * m::cos(ph));
        }
        out
    }

    fn reset(&mut self, speed: f32) {
        self.line.clear();
        self.phase = 0.0;
        self.speed = speed;
    }
}

/// チェーンに入れるロータリー。
pub(crate) struct RotaryFx {
    horn: Rotor,
    drum: Rotor,
    /// クロスオーバーのローパスの状態（モノ）。
    lp: f32,
    lp_coef: f32,
    mix: f32,
    horn_share: f32,
    horn_target: f32,
    drum_target: f32,
    horn_slew: f32,
    drum_slew: f32,
    on: bool,
}

impl RotaryFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let len = (LINE_SECS * sample_rate.max(1) as f32) as usize + 4;
        RotaryFx {
            horn: Rotor::new(len, HORN_SLOW),
            drum: Rotor::new(len, DRUM_SLOW),
            lp: 0.0,
            lp_coef: 0.1,
            mix: 0.0,
            horn_share: 0.5,
            horn_target: HORN_SLOW,
            drum_target: DRUM_SLOW,
            horn_slew: 0.0,
            drum_slew: 0.0,
            on: false,
        }
    }
}

impl Effect for RotaryFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get(param::ROT) / 100.0;
        if amount <= 0.0 {
            if self.on {
                self.clear();
            }
            return false;
        }
        self.on = true;
        self.mix = amount;
        let speed = p.get(param::ROT_SPEED) / 100.0;
        self.horn_target = HORN_SLOW + (HORN_FAST - HORN_SLOW) * speed;
        self.drum_target = DRUM_SLOW + (DRUM_FAST - DRUM_SLOW) * speed;
        self.horn_share = p.get(param::ROT_HORN) / 100.0;
        self.horn_slew = 1.0 - m::exp(-1.0 / (HORN_TAU * sample_rate));
        self.drum_slew = 1.0 - m::exp(-1.0 / (DRUM_TAU * sample_rate));
        self.lp_coef = 1.0 - m::exp(-core::f32::consts::TAU * CROSSOVER_HZ / sample_rate);
        true
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        let mono = 0.5 * (x[0] + x[1]);
        self.lp += (mono - self.lp) * self.lp_coef;
        let low = self.lp;
        let high = mono - self.lp;
        let h = self.horn.process(
            high,
            self.horn_target,
            self.horn_slew,
            HORN_AM,
            HORN_DOPPLER,
            sample_rate,
        );
        let d = self.drum.process(
            low,
            self.drum_target,
            self.drum_slew,
            DRUM_AM,
            DRUM_DOPPLER,
            sample_rate,
        );
        // 高域と低域をそれぞれ半々を基準に混ぜる（`horn_share` が 0.5 なら素直に足した音）
        let (gh, gd) = (2.0 * self.horn_share, 2.0 * (1.0 - self.horn_share));
        let mut out = [0.0; 2];
        for side in 0..2 {
            let wet = h[side] * gh + d[side] * gd;
            out[side] = x[side] + (wet - x[side]) * self.mix;
        }
        out
    }

    fn clear(&mut self) {
        self.horn.reset(HORN_SLOW);
        self.drum.reset(DRUM_SLOW);
        self.lp = 0.0;
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for RotaryFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::ROT),
        crate::mixer::param::id8(param::ROT_SPEED),
        crate::mixer::param::id8(param::ROT_HORN),
    ];
}
