//! 周波数シフター（`%fshift`・`%fshift_mix`・`%fshift_fb`）。音の成分すべてを同じヘルツだけずらす。
//!
//! ## 何のためにあるか
//!
//! ピッチシフターは倍率で音程を変えるので、倍音の比（音色）は保たれる。周波数シフターは全部の成分を
//! 同じヘルツずらすので、倍音の比が崩れ、金属的で不協和な響き（ロボットの声、ベル、ライザー）になる。
//! 小さくずらすと、フェイザーに似たうなりが出る。
//!
//! ## しくみ
//!
//! 1 つの信号から、位相が 90° ずれた 2 つ（I と Q）を作り（ヒルベルト変換。奇数番目と偶数番目の
//! 係数をもつ 1 次のオールパスを 4 段ずつ重ねた近似）、I と Q に位相 φ の余弦・正弦を掛けて
//! `I cos φ + Q sin φ`（上へずらす。この近似では Q が I と逆向きに 90° ずれるので符号は +）を求める。φ は `shift` Hz で進める。下へずらすときは進める向きが逆。
//! 係数は Olli Niemitalo の設計（約 20Hz〜サンプルレートの 0.45 倍で位相差がほぼ 90°）。
//!
//! ## 形と単位
//!
//! - `fshift`：ずらす量（0〜200。100 は 0Hz。1 目盛り 4Hz で、0 が −400Hz、200 が +400Hz）。
//! - `fshift_mix`：ずらした音の割合（0〜100、既定 50。0 はずらさない）。元の音の代わりに、
//!   同じ遅れの I を混ぜるので、位相がずれて打ち消し合うことはない。
//! - `fshift_fb`：フィードバック（0〜95。既定 0）。ずらした音の 1 サンプル前を `fb / 100` 倍して入力へ戻す。
//!   戻るたびにもう一度ずれるので、音が `fshift` Hz ずつ階段のように上がる（下がる）渦になる（ライザー向け）。
//!   ずらす経路の利得はほぼ 1 なので、`fb` が 1 未満（上限 95%）なら発散しない。念のため戻す値も ±4 に収める。
//!
//! ## 守っている約束
//!
//! - `fshift_fb` が 0 のときは、フィードバックのない従来と 1 サンプルも違わない。
//! - `fshift` が 100 のあいだ、または `fshift_mix` が 0 のあいだは音を 1 サンプルも変えない。
//!   一度でも使ったら戻しても通す（状態を切らない）。
//! - 三角関数は `m`（`libm`）だけで求め、メモリを確保しない。

use crate::mixer::fx::{Effect, Params, Quiet, SilenceGate};
use crate::mixer::m;
use crate::mixer::param;

/// 1 目盛りあたりのヘルツ。
const HZ_PER_STEP: f32 = 4.0;

/// オールパスの係数 `a`（2 乗して使う）。I の経路と Q の経路。
const A_I: [f32; 4] = [0.692_387_8, 0.936_065_4, 0.988_229_5, 0.998_748_8];
const A_Q: [f32; 4] = [0.402_192_1, 0.856_171_1, 0.972_290_9, 0.995_288_5];

/// z⁻² のオールパス（`(a² − z⁻²) / (1 − a² z⁻²)`）。
#[derive(Clone, Copy, Default)]
struct Allpass2 {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Allpass2 {
    fn process(&mut self, x: f32, a2: f32) -> f32 {
        let y = a2 * (x + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// ヒルベルト変換の近似。`process` は (I, Q) を返す（位相が 90° ずれた組。向きは `FshiftFx` の符号で合わせる）。
#[derive(Clone, Copy, Default)]
pub(crate) struct Hilbert {
    i: [Allpass2; 4],
    q: [Allpass2; 4],
    /// I の経路を 1 サンプル遅らせる（2 つの経路の位相差を 90° にそろえる）。
    i_delay: f32,
}

impl Hilbert {
    pub(crate) fn process(&mut self, x: f32) -> (f32, f32) {
        let mut yi = x;
        for (s, a) in self.i.iter_mut().zip(A_I) {
            yi = s.process(yi, a * a);
        }
        let mut yq = x;
        for (s, a) in self.q.iter_mut().zip(A_Q) {
            yq = s.process(yq, a * a);
        }
        let i = self.i_delay;
        self.i_delay = yi;
        (i, yq)
    }
}

pub(crate) struct FshiftFx {
    hilbert: [Hilbert; 2],
    /// 位相（0〜1）。左右で共通（定位を動かさない）。
    phase: f32,
    /// 1 サンプルで進める位相（−0.5〜0.5）。
    step: f32,
    mix: f32,
    /// フィードバックの割合（0〜0.95）と、左右の前のサンプルのずらした音。
    fb: f32,
    fb_prev: [f32; 2],
    on: bool,
    silence: SilenceGate,
}

impl FshiftFx {
    pub(crate) fn new() -> Self {
        FshiftFx {
            hilbert: [Hilbert::default(); 2],
            phase: 0.0,
            step: 0.0,
            mix: 0.0,
            fb: 0.0,
            fb_prev: [0.0; 2],
            on: false,
            silence: SilenceGate::default(),
        }
    }
}

impl Effect for FshiftFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let shift = p.get_hi(param::FSHIFT);
        let mix = p.get_hi(param::FSHIFT_MIX) / 100.0;
        if (shift == 100.0 || mix <= 0.0) && !self.on {
            return false;
        }
        self.on = true;
        self.step = (shift - 100.0) * HZ_PER_STEP / sample_rate;
        self.mix = mix;
        self.fb = p.get_hi(param::FSHIFT_FB) / 100.0;
        true
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        match self.silence.tick(x, sample_rate) {
            Quiet::Skip => return x,
            Quiet::Flush => {
                // 位相は止めずに、フィルターの状態だけを 0 にする
                self.hilbert = [Hilbert::default(); 2];
                self.fb_prev = [0.0; 2];
                return x;
            }
            Quiet::Run => {}
        }
        let tau = core::f32::consts::TAU;
        let (s, c) = (m::sin(self.phase * tau), m::cos(self.phase * tau));
        self.phase += self.step;
        self.phase -= self.phase.floor();
        let mut out = x;
        for (ch, o) in out.iter_mut().enumerate() {
            let input = if self.fb > 0.0 {
                x[ch] + self.fb_prev[ch] * self.fb
            } else {
                x[ch]
            };
            let (i, q) = self.hilbert[ch].process(input);
            let shifted = i * c + q * s;
            if self.fb > 0.0 {
                self.fb_prev[ch] = shifted.clamp(-4.0, 4.0);
            }
            *o = i * (1.0 - self.mix) + shifted * self.mix;
        }
        out
    }

    fn clear(&mut self) {
        self.hilbert = [Hilbert::default(); 2];
        self.phase = 0.0;
        self.fb_prev = [0.0; 2];
        self.on = false;
        self.silence.reset();
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for FshiftFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id16(param::FSHIFT),
        crate::mixer::param::id16(param::FSHIFT_MIX),
        crate::mixer::param::id16(param::FSHIFT_FB),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    /// I と Q は、可聴域の中で振幅がそろい、位相が 90° ずれる（相関が小さい）。
    #[test]
    fn hilbert_outputs_are_in_quadrature() {
        let sr = 48_000.0;
        for hz in [200.0f32, 440.0, 1000.0, 4000.0, 10_000.0] {
            let mut h = Hilbert::default();
            let (mut ii, mut qq, mut iq) = (0.0f32, 0.0f32, 0.0f32);
            for n in 0..9600 {
                let x = m::sin(core::f32::consts::TAU * hz * n as f32 / sr);
                let (i, q) = h.process(x);
                if n > 2000 {
                    ii += i * i;
                    qq += q * q;
                    iq += i * q;
                }
            }
            assert!((ii / qq - 1.0).abs() < 0.05, "{hz}: {ii} {qq}");
            assert!(iq.abs() / ii < 0.05, "{hz}: {iq}");
        }
    }

    /// 440Hz のサインを +100Hz ずらすと 540Hz になる（元の周波数の成分が消える）。
    #[test]
    fn shifts_a_sine_by_the_given_hertz() {
        let sr = 48_000.0;
        let mut f = FshiftFx::new();
        let mut d = [0u32; crate::mixer::param::ID_SPACE];
        d[usize::from(param::FSHIFT)] = 125; // +100Hz
        d[usize::from(param::FSHIFT_MIX)] = 100;
        let p = Params::new(&d);
        assert!(f.update(&p, sr));
        let n_total = 9600;
        let out: Vec<f32> = (0..n_total)
            .map(|n| {
                let x = m::sin(core::f32::consts::TAU * 440.0 * n as f32 / sr);
                f.process([x, x], sr)[0]
            })
            .collect();
        // 540Hz と 440Hz の成分の大きさ（相関）
        let tone = |hz: f32| {
            let (mut s, mut c) = (0.0f32, 0.0f32);
            for (n, y) in out.iter().enumerate().skip(2000) {
                let ph = core::f32::consts::TAU * hz * n as f32 / sr;
                s += y * m::sin(ph);
                c += y * m::cos(ph);
            }
            (s * s + c * c).sqrt()
        };
        assert!(
            tone(540.0) > tone(440.0) * 20.0,
            "{} {}",
            tone(540.0),
            tone(440.0)
        );
    }

    /// フィードバックがあると、戻した音がもう一度ずれて、`2 × shift` の成分（+200Hz → 640Hz）が出る。
    #[test]
    fn feedback_adds_a_second_shifted_component() {
        let sr = 48_000.0;
        let run = |fb: u32| {
            let mut f = FshiftFx::new();
            let mut d = [0u32; crate::mixer::param::ID_SPACE];
            d[usize::from(param::FSHIFT)] = 125; // +100Hz
            d[usize::from(param::FSHIFT_MIX)] = 100;
            d[usize::from(param::FSHIFT_FB)] = fb;
            let p = Params::new(&d);
            assert!(f.update(&p, sr));
            let out: Vec<f32> = (0..9600)
                .map(|n| {
                    let x = m::sin(core::f32::consts::TAU * 440.0 * n as f32 / sr);
                    f.process([x, x], sr)[0]
                })
                .collect();
            let (mut s, mut c) = (0.0f32, 0.0f32);
            for (n, y) in out.iter().enumerate().skip(2000) {
                let ph = core::f32::consts::TAU * 640.0 * n as f32 / sr;
                s += y * m::sin(ph);
                c += y * m::cos(ph);
            }
            assert!(out.iter().all(|v| v.is_finite() && v.abs() < 4.0));
            (s * s + c * c).sqrt()
        };
        assert!(run(80) > run(0) * 10.0, "{} {}", run(80), run(0));
    }
}
