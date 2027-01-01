//! 2 つ目の発振器（`osc2`：シンク・リング・ユニゾン）とノイズの層（`layer_noise`）。メインの発振器の音に足す層で、
//! 声の並べ方は `Osc2Voices`、1 声の波形は `Osc2Wave`（重ねるループは `unison.rs` の `stack`）。

use super::*;

/// 2 つ目の発振器（層）が読むパラメータ。
pub(in crate::synth::va::engine) struct Osc2Layer;

impl ReadsParams for Osc2Layer {
    const USES: &'static [usize] = &[
        id8(param::WIDTH),
        id8(param::PW),
        id8(param::OSC2),
        id8(param::OSC2_OCT),
        id8(param::OSC2_FINE),
        id8(param::OSC2_MIX),
        id16(param::SYNC),
        id16(param::SYNC_PITCH),
        id16(param::RING),
        id16(param::OSC2_VOICES),
        id16(param::OSC2_DET),
    ];
}

/// ノイズの層が読むパラメータ。
pub(in crate::synth::va::engine) struct NoiseLayer;

impl ReadsParams for NoiseLayer {
    const USES: &'static [usize] = &[id16(param::NOISE_AMT), id16(param::NOISE_TONE)];
}

/// 2 つ目の発振器の声の最大数（`osc2_voices`）。
pub(in crate::synth::va::engine) const OSC2_MAX_VOICES: usize = 7;

/// 2 つ目の発振器の声の最初の位相。1 声目は 0（今までと同じ）、2 声目からはスーパーソウと同じ決まった位相で
/// 始めて、重ねたときに頭がそろって鋭く鳴らないようにする（毎回同じ音になる）。
const OSC2_START: [f32; OSC2_MAX_VOICES] = [0.0, 0.13, 0.71, 0.37, 0.53, 0.89, 0.27];

/// 2 つ目の発振器の `i` 番目の声の（音程のずれの比率、左右の位置、音量）。
///
/// 音程のずれは -1〜1 に等間隔に並べ、左右の位置は両端から数えて 1 つおきに反転する
/// （`i` と `n-1-i` は同じ向きの符号なので、声の数が偶数でも奇数でも左右の合計が 0 になる）。
/// スーパーソウの [`supersaw_voice`] は声が 2 つのときに両方が左端に寄るので使わない。
/// 声が 1 つなら（0, 0, 1）。
fn osc2_voice(n: usize, i: usize) -> (f32, f32, f32) {
    if n == 1 {
        return (0.0, 0.0, 1.0);
    }
    let x = -1.0 + 2.0 * i as f32 / (n - 1) as f32;
    let sign = if i.min(n - 1 - i) % 2 == 0 { 1.0 } else { -1.0 };
    (x, x * sign, 1.0 - 0.3 * x.abs())
}

/// ハードシンクの基準にする位相を 1 サンプル進めるときの、基準が 1 周した後の経過（0〜1）。
/// 周回していなければ `None`。
fn sync_wrap(master: &mut f32, dt: f32) -> Option<f32> {
    *master += dt;
    if *master >= 1.0 {
        *master -= 1.0;
        Some(if dt > 0.0 {
            (*master / dt).min(1.0)
        } else {
            0.0
        })
    } else {
        None
    }
}

/// 2 つ目の発振器の状態（トラックの単音・和音の 1 音・ポリフォニックの 1 音ごとに 1 つ）。
///
/// - `phase`：声ごとの位相。声の数 `osc2_voices` が 1 のときは `phase[0]` だけを使い、今までの 1 つの位相と同じ。
/// - `master`：ハードシンクの基準の位相。1 つ目の発振器と同じ音符の高さ（デチューンなし）で進み、1 周するたびに
///   2 つ目の発振器の全部の声の位相を頭へ戻す。
/// - `held`：ハードシンクのときだけ使う。位相を戻す段差を PolyBLEP でならすため、声ごとに 1 サンプル遅らせて出す。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Osc2 {
    pub(in crate::synth::va::engine) phase: [f32; OSC2_MAX_VOICES],
    pub(in crate::synth::va::engine) master: f32,
    pub(in crate::synth::va::engine) held: [f32; OSC2_MAX_VOICES],
}

impl Osc2 {
    pub(in crate::synth::va::engine) const NEW: Osc2 = Osc2 {
        phase: OSC2_START,
        master: 0.0,
        held: [0.0; OSC2_MAX_VOICES],
    };

    /// 無音からの発音で、毎回同じ音になるよう頭へ戻す。
    pub(in crate::synth::va::engine) fn reset(&mut self) {
        *self = Self::NEW;
    }
}

/// 2 つ目の発振器の波形の 1 点（`dsp` の PolyBLEP つき）。
fn osc2_wave(kind: u32, phase: f32, dt: f32, duty: f32) -> f32 {
    match kind {
        1 => dsp::saw(phase, dt),
        2 => dsp::pulse(phase, dt, duty) * 0.8,
        _ => m::sin(phase * core::f32::consts::TAU),
    }
}

/// [`osc2_wave`] の、折り返しを丸める前の素直な波形。ハードシンクで位相を戻す段差の大きさを求めるのに使う。
fn osc2_naive(kind: u32, phase: f32, duty: f32) -> f32 {
    match kind {
        1 => 2.0 * phase - 1.0,
        2 => ((if phase < duty { 1.0 } else { -1.0 }) - (2.0 * duty - 1.0)) * 0.8,
        _ => m::sin(phase * core::f32::consts::TAU),
    }
}

/// 2 つ目の発振器の声の並べ方（`osc2_voices`・`osc2_det`・`width`）。
///
/// 表は [`osc2_voice`]（2 声でも左右に分かれる）、ドリフトはない。高さは 1 声なら基準のまま、2 声からは
/// `exp2` で求めて 0.49 で止める。音量の補正は、声の数や `width` が変わっても音量がそろうように、左右の合計の
/// パワーが声が 1 つ（左右とも同じ値）のときと同じになる値（声どうしはそろっていないものとして足したパワー）。
/// 補正は声を足す順と同じ順で求め、整理の前と同じ値にする。
struct Osc2Voices {
    n: usize,
    /// 左右の広がり（0〜1、`width`）。補正を求めるのに使う。
    width: f32,
}

impl Voicing for Osc2Voices {
    #[inline(always)]
    fn voice(&self, i: usize) -> VoiceShape {
        osc2_voice(self.n, i)
    }
    #[inline(always)]
    fn drift(&self, _i: usize) -> f32 {
        // ドリフトの量はいつも 0 なので呼ばれない
        0.0
    }
    #[inline(always)]
    fn step(&self, dt: f32, cents: f32) -> f32 {
        if self.n == 1 {
            dt
        } else {
            (dt * m::exp2(cents / 1200.0)).min(0.49)
        }
    }
    #[inline(always)]
    fn norm(&self, n: usize) -> f32 {
        if n <= 1 {
            return 1.0;
        }
        let mut power = 0.0f32;
        for i in 0..n {
            let (_, pan, mix) = osc2_voice(n, i);
            let pan = pan * self.width;
            let (gl, gr) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
            power += mix * mix * (gl * gl + gr * gr);
        }
        (2.0 / power).sqrt()
    }
}

/// 2 つ目の発振器の 1 声の波形（正弦波・鋸歯状波・矩形波、`osc2`）と、ハードシンク（`sync`）。
///
/// ハードシンクのときは、基準が 1 周したサンプルで全部の声の位相を頭へ戻し、その段差を PolyBLEP の形で
/// 前後のサンプルにならすため、声ごとに 1 サンプル遅らせて出す（`held`）。
struct Osc2Wave<'a> {
    phase: &'a mut [f32; OSC2_MAX_VOICES],
    held: &'a mut [f32; OSC2_MAX_VOICES],
    kind: u32,
    duty: f32,
    /// このサンプルで基準が 1 周したなら、その瞬間からこのサンプルまでの経過（0〜1）。
    wrapped: Option<f32>,
    sync_on: bool,
}

impl Wave for Osc2Wave<'_> {
    #[inline(always)]
    fn sample(&mut self, i: usize, s: VoiceStep) -> f32 {
        let dti = s.dt;
        let mut ph = self.phase[i];
        let mut step = 0.0;
        if let Some(t) = self.wrapped {
            // 基準が 1 周した瞬間の位相（`t` はその瞬間からこのサンプルまでの経過）と、位相を頭へ戻す段差
            let mut at = ph - dti * t;
            if at < 0.0 {
                at += 1.0;
            }
            step = osc2_naive(self.kind, 0.0, self.duty) - osc2_naive(self.kind, at, self.duty);
            ph = t * dti;
        }
        let x = osc2_wave(self.kind, ph, dti, self.duty);
        self.phase[i] = ph;
        dsp::advance(&mut self.phase[i], dti);
        if !self.sync_on {
            return x;
        }
        let prev = self.held[i];
        match self.wrapped {
            Some(t) => {
                self.held[i] = x + step * 0.5 * (t + t - t * t - 1.0);
                prev + step * 0.5 * (t * t)
            }
            None => {
                self.held[i] = x;
                prev
            }
        }
    }
}

/// 2つ目の発振器(層)の 1 サンプル（左右）。`osc2` の位相を進める。
///
/// `carrier` は 1 つ目の発振器の同じサンプルの値（左右の平均）で、リングモジュレーション `ring` が掛ける相手。
/// `ring` が 0、`osc2_voices` が 1、`sync` が 0 なら、以前の 1 つの発振器の計算と同じ値（左右は同じ）を返す。
pub(in crate::synth::va::engine) fn layer(
    tone: u8,
    pv: ParamView<'_>,
    osc2: &mut Osc2,
    dt: f32,
    md: &Mods,
    carrier: f32,
) -> (f32, f32) {
    let oct = pv.get(param::OSC2_OCT) - 2.0;
    let mut fine = (pv.get(param::OSC2_FINE) - 50.0) / 1200.0;
    if md.has(LFO_OSC2_PITCH) {
        // 深さ 100% で ±100 セント
        fine += md.sum[LFO_OSC2_PITCH] * 100.0 / 1200.0;
    }
    let sync_on = pv.raw(param::SYNC) > 0;
    let pitch = if sync_on {
        // 同期したときの高さの上げ幅（半音）。LFO は深さ 100% で ±24 半音
        let mut semis = pv.get(param::SYNC_PITCH);
        if md.has(LFO_SYNC_PITCH) {
            semis = (semis + md.sum[LFO_SYNC_PITCH] * 24.0).clamp(0.0, 72.0);
        }
        oct + fine + semis / 12.0
    } else {
        oct + fine
    };
    let dt2 = (dt * m::exp2(pitch)).min(0.49);
    let kind = pv.raw(param::OSC2);
    let duty = pv.get(param::PW) / 100.0;
    let n = (pv.raw(param::OSC2_VOICES) as usize).clamp(1, OSC2_MAX_VOICES);
    let wrapped = if sync_on {
        sync_wrap(&mut osc2.master, dt)
    } else {
        None
    };

    let (mut l, mut r);
    if n == 1 && !sync_on {
        // 以前と同じ計算（ビット単位で同じ値にする）
        let v = osc2_wave(kind, osc2.phase[0], dt2, duty);
        dsp::advance(&mut osc2.phase[0], dt2);
        (l, r) = (v, v);
    } else {
        // 声を重ねる（ハードシンクなら 1 声でもこちら）。重ねるループは旋律の音色と同じ `stack`
        let width = pv.get(param::WIDTH) / 100.0;
        let spread = Spread {
            n,
            detune_cents: pv.get(param::OSC2_DET) * 0.6,
            drift_cents: 0.0,
            width,
        };
        let mut w = Osc2Wave {
            phase: &mut osc2.phase,
            held: &mut osc2.held,
            kind,
            duty,
            wrapped,
            sync_on,
        };
        (l, r) = stack(&Osc2Voices { n, width }, &mut w, spread, dt2);
    }

    let ring = pv.get(param::RING) / 100.0;
    if ring > 0.0 {
        // 1 つ目の発振器との積（リングモジュレーション）に置き換える割合。スーパーソウは振幅が小さいので持ち上げる
        let k = if tone_def(tone).osc.is_wide() {
            2.0
        } else {
            1.0
        };
        let g = 1.0 - ring + ring * carrier * k;
        l *= g;
        r *= g;
    }
    let scale = |v: f32| {
        if md.has(LFO_OSC2_MIX) {
            // 深さ 100% で ±50%
            v * (pv.get(param::OSC2_MIX) / 100.0 + md.sum[LFO_OSC2_MIX] * 0.5).clamp(0.0, 1.0)
        } else {
            v * pv.get(param::OSC2_MIX) / 100.0
        }
    };
    let (l, r) = (scale(l), scale(r));
    // スーパーソウ(左右に広い)と音量をそろえる
    if tone_def(tone).osc.is_wide() {
        (l * 0.6, r * 0.6)
    } else {
        (l, r)
    }
}

/// ノイズの層（`noise`・`noise_tone`）の 1 サンプル。`lp` は明るさを下げる 1 次のローパスの状態。
///
/// 量が 0（LFO・スロットの行き先 16 も向いていない）なら乱数を進めず 0 を返す（使わない曲の音を変えない）。
/// `noise_tone` が 100 ならホワイトノイズで、下げるほど暗くなる。
pub(in crate::synth::va::engine) fn layer_noise(
    pv: ParamView<'_>,
    noise: &mut Noise,
    lp: &mut f32,
    md: &Mods,
) -> f32 {
    let mut amt = pv.raw(param::NOISE_AMT) as f32 / 100.0;
    if md.has(LFO_NOISE) {
        // 深さ 100% で ±50%
        amt += md.sum[LFO_NOISE] * 0.5;
    }
    let amt = amt.clamp(0.0, 1.0);
    if amt <= 0.0 {
        return 0.0;
    }
    let x = noise.next();
    let tone = pv.raw(param::NOISE_TONE) as f32 / 100.0;
    let y = if tone >= 1.0 {
        x
    } else {
        *lp += (x - *lp) * (0.02 + 0.98 * tone * tone);
        *lp
    };
    y * amt
}
