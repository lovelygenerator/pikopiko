//! テープ風の揺れと飽和（`%tape`）。ゆっくりした音程の揺れ（ワウ）と細かい揺れ
//! （フラッター）、高域の丸め、柔らかい飽和を、トラックの合成後の音（左右）にまとめてかける。
//!
//! 発振器の音程を LFO で揺らす方法と違い、ドラムのサンプル・サンプラー `@14`・和音の合成後の音にも
//! 効く。揺れは短い遅延線の読み出し位置を動かして作る（遅れが変わる速さがそのまま音程のずれになる）。
//!
//! 守っている約束：
//! - `%tape` が 0 のあいだは何もせず、音を 1 サンプルも変えない（既存の曲の音は変わらない）。
//! - 遅延線はチェーンを作るときだけ確保し、`process` では確保しない。
//! - 揺れは `m`（`libm`）のサイン波と、シード固定のノイズ（`dsp::Noise`）を補間した値だけで作るので、
//!   どの環境でも同じ音になる。曲の頭（`clear`）でシードに戻る。
//! - `%tape` を 0 に戻したら素通しへ戻る。そのとき遅延線は空にする（次に使うとき前の音が出ないように）。
//!   0 に戻る瞬間は遅れ（最大 12ms ほど）が急になくなるので、小さな継ぎ目が出ることがある。
//!
//! 目盛り：`%tape` は全体の量（0〜100）。`%tape_wow`・`%tape_flutter`・`%tape_sat`・`%tape_tone` は、
//! その量に対する各部分の倍率（100 が標準、0 でその部分を切る、200 で 2 倍）。`%tape` だけ書けば、
//! 各部分が量に比例した標準の値になる。

use crate::mixer::dsp::{DelayLine, Noise, Oversample2x};
use crate::mixer::fx::{Effect, Params};
use crate::mixer::m;
use crate::mixer::param;

/// 遅延線の長さ（秒）。中心の遅れに揺れの幅を足した値より長くとる。
const LINE_SECS: f32 = 0.03;
/// 中心の遅れ（秒）。揺れで前後に動く。
const CENTER_SECS: f32 = 0.012;
/// ワウの最大の振れ幅（秒。`%tape`・`%tape_wow` がともに最大のとき）と、その速さ（Hz）。
const WOW_SECS: f32 = 0.006;
const WOW_HZ: f32 = 0.6;
/// フラッターの最大の振れ幅（秒）と、その速さ（Hz）。
const FLUTTER_SECS: f32 = 0.0003;
const FLUTTER_HZ: f32 = 9.0;
/// 飽和の強さの最大（`tanh` に入れる前の倍率に足す量）。
const SAT_MAX: f32 = 4.0;
/// 高域の丸めの、量 0 のときと量 100・標準のときのローパスの高さ（Hz）。
const TONE_OPEN_HZ: f32 = 18_000.0;
const TONE_CLOSED_HZ: f32 = 5_000.0;
const SEED: u32 = 0x7A9E_C0DE;

/// チェーンに入れるテープ風のエフェクト。
pub(crate) struct TapeFx {
    lines: [DelayLine; 2],
    /// ワウの位相（0〜1）。
    wow_phase: f32,
    /// フラッターの位相（0〜1）と、いまの値・次の値（位相が 1 周するたびにノイズから取り直して補間する）。
    flutter_phase: f32,
    flutter_from: f32,
    flutter_to: f32,
    noise: Noise,
    /// 高域の丸めのローパスの状態。
    lp: [f32; 2],
    on: bool,
    wow: f32,
    flutter: f32,
    sat_k: f32,
    lp_coef: f32,
    center: f32,
    /// 飽和を 2 倍のレートで計算するか（`tape_os`）と、その上げ下げ（左右）。
    os: bool,
    over: [Oversample2x; 2],
}

impl TapeFx {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let len = (LINE_SECS * sample_rate.max(1) as f32) as usize + 4;
        let mut noise = Noise::new(SEED);
        let first = noise.next();
        let second = noise.next();
        TapeFx {
            lines: [DelayLine::new(len), DelayLine::new(len)],
            wow_phase: 0.0,
            flutter_phase: 0.0,
            flutter_from: first,
            flutter_to: second,
            noise,
            lp: [0.0; 2],
            on: false,
            wow: 0.0,
            flutter: 0.0,
            sat_k: 1.0,
            lp_coef: 1.0,
            center: 0.0,
            os: false,
            over: [Oversample2x::NEW; 2],
        }
    }

    fn reset_state(&mut self) {
        for l in &mut self.lines {
            l.clear();
        }
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.noise = Noise::new(SEED);
        self.flutter_from = self.noise.next();
        self.flutter_to = self.noise.next();
        self.lp = [0.0; 2];
        self.over = [Oversample2x::NEW; 2];
    }
}

impl Effect for TapeFx {
    fn update(&mut self, p: &Params<'_>, sample_rate: f32) -> bool {
        let amount = p.get(param::TAPE) / 100.0;
        if amount <= 0.0 {
            if self.on {
                self.reset_state();
                self.on = false;
            }
            return false;
        }
        self.on = true;
        let scale = |id: u8| p.get(id) / 100.0;
        self.center = CENTER_SECS * sample_rate;
        self.wow = amount * scale(param::TAPE_WOW) * WOW_SECS * sample_rate;
        self.flutter = amount * scale(param::TAPE_FLUTTER) * FLUTTER_SECS * sample_rate;
        self.sat_k = 1.0 + amount * scale(param::TAPE_SAT) * SAT_MAX;
        let hz = (TONE_OPEN_HZ
            - (TONE_OPEN_HZ - TONE_CLOSED_HZ) * amount * scale(param::TAPE_TONE))
        .clamp(2_000.0, TONE_OPEN_HZ);
        self.lp_coef = 1.0 - m::exp(-core::f32::consts::TAU * hz / sample_rate);
        self.os = p.get_hi(param::TAPE_OS) > 0.0;
        true
    }

    fn process(&mut self, x: [f32; 2], sample_rate: f32) -> [f32; 2] {
        let tau = core::f32::consts::TAU;
        let wow = m::sin(self.wow_phase * tau);
        let flutter =
            self.flutter_from + (self.flutter_to - self.flutter_from) * self.flutter_phase;
        let delay = self.center + self.wow * wow + self.flutter * flutter;
        self.wow_phase += WOW_HZ / sample_rate;
        if self.wow_phase >= 1.0 {
            self.wow_phase -= self.wow_phase.floor();
        }
        self.flutter_phase += FLUTTER_HZ / sample_rate;
        if self.flutter_phase >= 1.0 {
            self.flutter_phase -= self.flutter_phase.floor();
            self.flutter_from = self.flutter_to;
            self.flutter_to = self.noise.next();
        }
        let k = self.sat_k;
        let norm = 1.0 / m::tanh(k);
        let mut out = [0.0; 2];
        for (side, line) in self.lines.iter_mut().enumerate() {
            line.push(x[side]);
            let d = line.tap_frac(delay);
            self.lp[side] += (d - self.lp[side]) * self.lp_coef;
            out[side] = if self.os {
                self.over[side].process(self.lp[side], |v| m::tanh(v * k) * norm)
            } else {
                m::tanh(self.lp[side] * k) * norm
            };
        }
        out
    }

    fn clear(&mut self) {
        self.reset_state();
        self.on = false;
    }
}

/// このエフェクトが読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
impl crate::mixer::param::ReadsParams for TapeFx {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(param::TAPE),
        crate::mixer::param::id8(param::TAPE_WOW),
        crate::mixer::param::id8(param::TAPE_FLUTTER),
        crate::mixer::param::id8(param::TAPE_SAT),
        crate::mixer::param::id8(param::TAPE_TONE),
        crate::mixer::param::id16(param::TAPE_OS),
    ];
}
