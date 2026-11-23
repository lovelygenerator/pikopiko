//! 発振器：スーパーソウ（最大 15 本の鋸歯状波を少しずつずらして重ねる）、メロディの音色ごとの波形
//! （鋸歯状波・パルス・FM など、`melodic`）、2 つ目の発振器（`layer`）、音の始まりの位相。
//!
//! どれも 1 サンプル分の値を返す純粋な計算で、状態（位相）は呼ぶ側（`Channel`・`PolyVoice`）が持つ。

use super::*;

/// スーパーソウの7音の音程のずれ(detune を 1 としたときの比率)。
pub(super) const SUPERSAW_SPREAD: [f32; 7] = [-1.0, -0.62, -0.31, 0.0, 0.29, 0.6, 0.97];

/// スーパーソウの7音の左右の位置(-1 = 左、1 = 右)。
pub(super) const SUPERSAW_PAN: [f32; 7] = [-1.0, 0.66, -0.33, 0.0, 0.33, -0.66, 1.0];

/// スーパーソウの7音の音量(中心を少し大きく)。
pub(super) const SUPERSAW_MIX: [f32; 7] = [0.7, 0.75, 0.85, 1.0, 0.85, 0.75, 0.7];

/// スーパーソウの各音の最初の位相(毎回同じにして、決定的な音にする)。最初の7つは7音のとき。
pub(super) const SUPERSAW_PHASE: [f32; MAX_VOICES] = [
    0.0, 0.13, 0.71, 0.37, 0.53, 0.89, 0.27, 0.61, 0.07, 0.45, 0.83, 0.19, 0.95, 0.33, 0.77,
];

/// スーパーソウで重ねられる最大の数。
pub(super) const MAX_VOICES: usize = 15;

/// スーパーソウの `i` 番目の音の(音程のずれの比率、左右の位置、音量)。
/// 7音のときは調整済みの表を使い、それ以外は数から作る(中心ほど大きく、左右に交互に広げる)。
pub(super) fn supersaw_voice(n: usize, i: usize) -> (f32, f32, f32) {
    if n == 7 {
        return (SUPERSAW_SPREAD[i], SUPERSAW_PAN[i], SUPERSAW_MIX[i]);
    }
    if n == 1 {
        return (0.0, 0.0, 1.0);
    }
    let x = -1.0 + 2.0 * i as f32 / (n - 1) as f32;
    let pan = if i % 2 == 0 { x } else { -x };
    (x, pan, 1.0 - 0.3 * x.abs())
}

/// 音の高さを持つ音色（のこぎり波・矩形波・サイン波・スーパーソウ）の 1 サンプル(左右)。
/// `phases` を進める。単音でも和音の各音でも同じ計算をする。
pub(super) fn melodic(
    tone: u8,
    params: &[u32; param::COUNT],
    phases: &mut [f32; MAX_VOICES],
    fmx_state: &mut FmxState,
    dt: f32,
    md: &Mods,
    wave: &UserWave,
) -> (f32, f32) {
    let p = |i: u8| params[i as usize] as f32;
    match tone {
        tone::FMX => fmx(params, fmx_state, dt, md),
        tone::ADD => additive(params, &mut fmx_state.add, dt, md),
        tone::SAW => {
            let v = dsp::saw(phases[3], dt);
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        tone::SQUARE => {
            let mut duty = p(param::PW) / 100.0;
            if md.has(LFO_PW) {
                duty = (duty + md.sum[LFO_PW] * 0.45).clamp(0.05, 0.95);
            }
            let v = dsp::pulse(phases[3], dt, duty) * 0.8;
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        tone::SINE => {
            let v = m::sin(phases[3] * core::f32::consts::TAU);
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        tone::FM => {
            // 2 オペレーター：サイン波（変調）でサイン波（キャリア）の位相を動かす。
            // 1 声目は phases[3] がキャリア、phases[1] が変調の位相、phases[2] が変調の前の出力（帰還）。
            // `fm_uni` が 2 以上のときは、2〜4 声目が FM_SLOTS の空きを 3 つずつ使う
            let ratio = p(param::FM_RATIO) / 100.0;
            let mut index = p(param::FM_INDEX) / 10.0 + md.fm_env;
            if md.has(LFO_FM) {
                index += md.sum[LFO_FM] * 5.0;
            }
            let index = index.max(0.0);
            let fb = p(param::FM_FB) / 100.0 * FM_FB_MAX;
            let tau = core::f32::consts::TAU;
            let n = (params[param::FM_UNI as usize] as usize).clamp(1, FM_MAX_UNISON);
            let detune_cents = p(param::FM_DET) * 0.6;
            let drift = p(param::FM_DRIFT) / 100.0 * FM_DRIFT_CENTS;
            let width = p(param::WIDTH) / 100.0;
            let (mut l, mut r) = (0.0, 0.0);
            for i in 0..n {
                let (car, mo, fbk) = if i == 0 {
                    (3, 1, 2)
                } else {
                    let s = (i - 1) * 3;
                    (FM_SLOTS[s], FM_SLOTS[s + 1], FM_SLOTS[s + 2])
                };
                let (spread, pan, mix) = supersaw_voice(n, i);
                let mut cents = spread * detune_cents;
                if drift > 0.0 {
                    cents += drift * fm_drift(i, md.t);
                }
                let dti = if cents == 0.0 {
                    dt
                } else {
                    dt * m::exp2(cents / 1200.0)
                };
                let modv = m::sin(phases[mo] * tau + fb * phases[fbk]);
                // 帰還は前の 2 つの出力の平均で戻す（大きい帰還でも暴れにくい）
                phases[fbk] = (phases[fbk] + modv) * 0.5;
                dsp::advance(&mut phases[mo], (dti * ratio).min(0.49));
                let v = m::sin(phases[car] * tau + index * modv) * mix;
                dsp::advance(&mut phases[car], dti);
                let pan = pan * width;
                l += v * (1.0 - pan).min(1.0);
                r += v * (1.0 + pan).min(1.0);
            }
            if n == 1 {
                (l, r)
            } else {
                let norm = 1.0 / (n as f32).sqrt();
                (l * norm, r * norm)
            }
        }
        tone::WAVETABLE => {
            let tables = wavetable::tables();
            // 8 = `@wave` で書いた波形（列は 1 枚なので `wt_pos` は効かない）
            let table = (params[param::WT as usize] as usize).min(WT_TABLES);
            let mut pos = p(param::WT_POS) / 100.0;
            if md.has(LFO_WT_POS) {
                // 深さ 100% で ±50%
                pos = (pos + md.sum[LFO_WT_POS] * 0.5).clamp(0.0, 1.0);
            }
            let pos = pos * (WT_COLS - 1) as f32;
            let warp_amount = p(param::WT_WARP) / 100.0;
            let detune_cents = p(param::DETUNE) * 0.6;
            let width = p(param::WIDTH) / 100.0;
            let n = (params[param::VOICES as usize] as usize).clamp(1, MAX_VOICES);
            let (mut l, mut r) = (0.0, 0.0);
            for (i, phase) in phases.iter_mut().enumerate().take(n) {
                let (spread, pan, mix) = supersaw_voice(n, i);
                let ratio = m::exp2(spread * detune_cents / 1200.0);
                let dti = (dt * ratio).min(0.49);
                let mip = Wavetables::mip_for(dti);
                let ph = warp(*phase, warp_amount);
                let v = if table == WT_TABLES {
                    wave.read(mip, ph)
                } else {
                    tables.read(table, pos, mip, ph)
                } * mix;
                dsp::advance(phase, dti);
                let pan = pan * width;
                l += v * (1.0 - pan).min(1.0);
                r += v * (1.0 + pan).min(1.0);
            }
            // スーパーソウと同じ音量のそろえ方（数が変わっても音量がそろう）
            let norm = if n == 7 {
                0.3
            } else {
                0.3 * (7.0 / n as f32).sqrt()
            };
            (l * norm, r * norm)
        }
        _ => {
            let detune_cents = p(param::DETUNE) * 0.6;
            let width = p(param::WIDTH) / 100.0;
            let n = (params[param::VOICES as usize] as usize).clamp(1, MAX_VOICES);
            let (mut l, mut r) = (0.0, 0.0);
            for (i, phase) in phases.iter_mut().enumerate().take(n) {
                let (spread, pan, mix) = supersaw_voice(n, i);
                let ratio = m::exp2(spread * detune_cents / 1200.0);
                let dti = (dt * ratio).min(0.49);
                let v = dsp::saw(*phase, dti) * mix;
                dsp::advance(phase, dti);
                let pan = pan * width;
                l += v * (1.0 - pan).min(1.0);
                r += v * (1.0 + pan).min(1.0);
            }
            // 数が変わっても音量がそろうように(7音のときは 0.3)
            let norm = if n == 7 {
                0.3
            } else {
                0.3 * (7.0 / n as f32).sqrt()
            };
            (l * norm, r * norm)
        }
    }
}

/// 2 つ目の発振器の声の最大数（`osc2_voices`）。
pub(super) const OSC2_MAX_VOICES: usize = 7;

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
pub(super) struct Osc2 {
    pub(super) phase: [f32; OSC2_MAX_VOICES],
    pub(super) master: f32,
    pub(super) held: [f32; OSC2_MAX_VOICES],
}

impl Osc2 {
    pub(super) const NEW: Osc2 = Osc2 {
        phase: OSC2_START,
        master: 0.0,
        held: [0.0; OSC2_MAX_VOICES],
    };

    /// 無音からの発音で、毎回同じ音になるよう頭へ戻す。
    pub(super) fn reset(&mut self) {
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

/// 2つ目の発振器(層)の 1 サンプル（左右）。`osc2` の位相を進める。
///
/// `carrier` は 1 つ目の発振器の同じサンプルの値（左右の平均）で、リングモジュレーション `ring` が掛ける相手。
/// `ring` が 0、`osc2_voices` が 1、`sync` が 0 なら、以前の 1 つの発振器の計算と同じ値（左右は同じ）を返す。
pub(super) fn layer(
    tone: u8,
    params: &[u32; param::COUNT],
    osc2: &mut Osc2,
    dt: f32,
    md: &Mods,
    carrier: f32,
) -> (f32, f32) {
    let p = |i: u8| params[i as usize] as f32;
    let q = |i: u16| params[usize::from(i)] as f32;
    let oct = p(param::OSC2_OCT) - 2.0;
    let mut fine = (p(param::OSC2_FINE) - 50.0) / 1200.0;
    if md.has(LFO_OSC2_PITCH) {
        // 深さ 100% で ±100 セント
        fine += md.sum[LFO_OSC2_PITCH] * 100.0 / 1200.0;
    }
    let sync_on = params[usize::from(param::SYNC)] > 0;
    let pitch = if sync_on {
        // 同期したときの高さの上げ幅（半音）。LFO は深さ 100% で ±24 半音
        let mut semis = q(param::SYNC_PITCH);
        if md.has(LFO_SYNC_PITCH) {
            semis = (semis + md.sum[LFO_SYNC_PITCH] * 24.0).clamp(0.0, 72.0);
        }
        oct + fine + semis / 12.0
    } else {
        oct + fine
    };
    let dt2 = (dt * m::exp2(pitch)).min(0.49);
    let kind = params[param::OSC2 as usize];
    let duty = p(param::PW) / 100.0;
    let n = (params[usize::from(param::OSC2_VOICES)] as usize).clamp(1, OSC2_MAX_VOICES);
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
        let detune_cents = q(param::OSC2_DET) * 0.6;
        let width = p(param::WIDTH) / 100.0;
        (l, r) = (0.0, 0.0);
        let mut power = 0.0f32;
        for i in 0..n {
            let (spread, pan, mix) = osc2_voice(n, i);
            let dti = if n == 1 {
                dt2
            } else {
                (dt2 * m::exp2(spread * detune_cents / 1200.0)).min(0.49)
            };
            let mut ph = osc2.phase[i];
            let mut step = 0.0;
            if let Some(t) = wrapped {
                // 基準が 1 周した瞬間の位相（`t` はその瞬間からこのサンプルまでの経過）と、位相を頭へ戻す段差
                let mut at = ph - dti * t;
                if at < 0.0 {
                    at += 1.0;
                }
                step = osc2_naive(kind, 0.0, duty) - osc2_naive(kind, at, duty);
                ph = t * dti;
            }
            let x = osc2_wave(kind, ph, dti, duty);
            osc2.phase[i] = ph;
            dsp::advance(&mut osc2.phase[i], dti);
            // ハードシンクのときは 1 サンプル遅らせて出し、段差を前後のサンプルで PolyBLEP の形にならす
            let v = if sync_on {
                let prev = osc2.held[i];
                match wrapped {
                    Some(t) => {
                        osc2.held[i] = x + step * 0.5 * (t + t - t * t - 1.0);
                        prev + step * 0.5 * (t * t)
                    }
                    None => {
                        osc2.held[i] = x;
                        prev
                    }
                }
            } else {
                x
            };
            let v = v * mix;
            let pan = pan * width;
            let (gl, gr) = ((1.0 - pan).min(1.0), (1.0 + pan).min(1.0));
            l += v * gl;
            r += v * gr;
            power += mix * mix * (gl * gl + gr * gr);
        }
        if n > 1 {
            // 声の数や `width` が変わっても音量がそろうように、左右の合計のパワーが声が 1 つ（左右とも同じ値）の
            // ときと同じになるよう割る（声どうしはそろっていないものとして足したパワー）
            let norm = (2.0 / power).sqrt();
            l *= norm;
            r *= norm;
        }
    }

    let ring = q(param::RING) / 100.0;
    if ring > 0.0 {
        // 1 つ目の発振器との積（リングモジュレーション）に置き換える割合。スーパーソウは振幅が小さいので持ち上げる
        let k = if tone == tone::SUPERSAW { 2.0 } else { 1.0 };
        let g = 1.0 - ring + ring * carrier * k;
        l *= g;
        r *= g;
    }
    let scale = |v: f32| {
        if md.has(LFO_OSC2_MIX) {
            // 深さ 100% で ±50%
            v * (p(param::OSC2_MIX) / 100.0 + md.sum[LFO_OSC2_MIX] * 0.5).clamp(0.0, 1.0)
        } else {
            v * p(param::OSC2_MIX) / 100.0
        }
    };
    let (l, r) = (scale(l), scale(r));
    // スーパーソウ(左右に広い)と音量をそろえる
    if tone == tone::SUPERSAW {
        (l * 0.6, r * 0.6)
    } else {
        (l, r)
    }
}

/// ノイズの層（`noise`・`noise_tone`）の 1 サンプル。`lp` は明るさを下げる 1 次のローパスの状態。
///
/// 量が 0（LFO・スロットの行き先 16 も向いていない）なら乱数を進めず 0 を返す（使わない曲の音を変えない）。
/// `noise_tone` が 100 ならホワイトノイズで、下げるほど暗くなる。
pub(super) fn layer_noise(
    params: &[u32; param::COUNT],
    noise: &mut Noise,
    lp: &mut f32,
    md: &Mods,
) -> f32 {
    let mut amt = params[usize::from(param::NOISE_AMT)] as f32 / 100.0;
    if md.has(LFO_NOISE) {
        // 深さ 100% で ±50%
        amt += md.sum[LFO_NOISE] * 0.5;
    }
    let amt = amt.clamp(0.0, 1.0);
    if amt <= 0.0 {
        return 0.0;
    }
    let x = noise.next();
    let tone = params[usize::from(param::NOISE_TONE)] as f32 / 100.0;
    let y = if tone >= 1.0 {
        x
    } else {
        *lp += (x - *lp) * (0.02 + 0.98 * tone * tone);
        *lp
    };
    y * amt
}

/// FM のユニゾンの最大の声数。
pub(super) const FM_MAX_UNISON: usize = 4;

/// FM の 2〜4 声目が使う `phases` の場所（声ごとにキャリア・変調・帰還の 3 つ）。1 声目は 3・1・2 を使うので重ならない。
const FM_SLOTS: [usize; 9] = [0, 4, 5, 6, 7, 8, 9, 10, 11];

/// FM のドリフト（`fm_drift` 100）の深さ（セント）。
pub(super) const FM_DRIFT_CENTS: f32 = 12.0;

/// FM の `i` 声目のドリフト（-1〜1）：声ごとに別の遅い周期の 2 つのサイン波を、鳴らしてからの秒数 `t` だけで決める
/// （状態を持たないので、どの機種でも同じ音になる）。
pub(super) fn fm_drift(i: usize, t: f32) -> f32 {
    const RATE_A: [f32; FM_MAX_UNISON] = [0.13, 0.21, 0.17, 0.29];
    const RATE_B: [f32; FM_MAX_UNISON] = [0.31, 0.08, 0.23, 0.11];
    let tau = core::f32::consts::TAU;
    let a = m::sin(tau * RATE_A[i] * t + i as f32 * 1.7);
    let b = m::sin(tau * RATE_B[i] * t + i as f32 * 0.9 + 2.0);
    (a + 0.5 * b) / 1.5
}

/// FM の帰還（`fm_fb` 100）のときの量（ラジアン）。大きくすると鋸歯状波のような倍音が増え、さらに上ではノイズになる。
pub(super) const FM_FB_MAX: f32 = 3.0;

/// 無音から鳴らすときの発振器の位相。FM は出だしのプチノイズを出さないよう、キャリアと変調を 0 から始める
/// （ほかの音色は以前と同じ。スーパーソウは決まった位相で毎回同じ音にする）。
pub(super) fn start_phases(tone: u8) -> [f32; MAX_VOICES] {
    if tone == tone::FM {
        [0.0; MAX_VOICES]
    } else {
        SUPERSAW_PHASE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> [u32; param::COUNT] {
        let mut p = [0u32; param::COUNT];
        for (v, info) in p.iter_mut().zip(PARAMS.iter()) {
            *v = info.default;
        }
        p
    }

    fn run(params: &[u32; param::COUNT], dt: f32, n: usize, carrier: f32) -> Vec<(f32, f32)> {
        let mut st = Osc2::NEW;
        (0..n)
            .map(|_| layer(tone::SAW, params, &mut st, dt, &Mods::NONE, carrier))
            .collect()
    }

    fn base() -> [u32; param::COUNT] {
        let mut p = defaults();
        p[param::OSC2 as usize] = 1; // 鋸歯状波
        p[param::OSC2_MIX as usize] = 100;
        p
    }

    /// 既定値（1 声・シンクなし・リングなし）は、以前の 1 つの発振器の計算（鋸歯状波を `osc2_mix` で掛ける）と
    /// ビット単位で同じ値を左右同じに返す。
    #[test]
    fn defaults_are_the_old_single_oscillator() {
        let p = base();
        let dt = 0.013f32;
        let mut phase = 0.0f32;
        let dt2 = (dt * m::exp2(0.0)).min(0.49);
        for (i, (l, r)) in run(&p, dt, 500, 0.7).into_iter().enumerate() {
            let old = dsp::saw(phase, dt2) * 100.0 / 100.0;
            dsp::advance(&mut phase, dt2);
            assert_eq!(l.to_bits(), old.to_bits(), "{i}");
            assert_eq!(r.to_bits(), old.to_bits(), "{i}");
        }
    }

    /// リング 100%：1 つ目の発振器の値が 0 なら 0、1 なら（スーパーソウ以外は）掛けないときと同じ。
    #[test]
    fn ring_multiplies_by_the_carrier() {
        let mut p = base();
        let plain = run(&p, 0.02, 200, 1.0);
        p[usize::from(param::RING)] = 100;
        let silent = run(&p, 0.02, 200, 0.0);
        let unity = run(&p, 0.02, 200, 1.0);
        let half = run(&p, 0.02, 200, 0.5);
        for i in 0..200 {
            assert_eq!(silent[i], (0.0, 0.0));
            assert_eq!(unity[i], plain[i]);
            assert!((half[i].0 - plain[i].0 * 0.5).abs() < 1e-6);
        }
    }

    /// ユニゾンは声の数が変わっても音量（RMS）がそろい、`width` が 0 なら左右は同じ。
    #[test]
    fn unison_keeps_the_level_and_width_controls_stereo() {
        let rms = |v: &[(f32, f32)]| {
            let s: f32 = v.iter().map(|(l, r)| (l * l + r * r) * 0.5).sum();
            (s / v.len() as f32).sqrt()
        };
        let mut p = base();
        let one = rms(&run(&p, 0.01, 20_000, 0.0));
        for n in [2u32, 3, 5, 7] {
            p[usize::from(param::OSC2_VOICES)] = n;
            let r = rms(&run(&p, 0.01, 20_000, 0.0));
            assert!((r / one - 1.0).abs() < 0.25, "{n}: {r} / {one}");
        }
        p[usize::from(param::OSC2_VOICES)] = 5;
        p[param::WIDTH as usize] = 0;
        assert!(run(&p, 0.01, 2_000, 0.0).iter().all(|(l, r)| l == r));
        // width 100：どの声の数でも左右の音量が釣り合う（偏らない）
        p[param::WIDTH as usize] = 100;
        for n in 2..=7u32 {
            p[usize::from(param::OSC2_VOICES)] = n;
            let out = run(&p, 0.01, 20_000, 0.0);
            assert!(out.iter().any(|(l, r)| l != r), "{n}");
            let (l, r): (f32, f32) = out
                .iter()
                .fold((0.0, 0.0), |a, (l, r)| (a.0 + l * l, a.1 + r * r));
            assert!((l / r - 1.0).abs() < 0.3, "{n}: {l} / {r}");
        }
    }

    /// ハードシンク：音は有限で収まり、位相を戻す段差が PolyBLEP でならされている
    /// （隣り合うサンプルの差が、ならさない段差の大きさ（約 1.8）より十分小さい）。
    /// 2 つ目の発振器の周期は、基準（1 つ目の発振器）の周期にそろう。
    #[test]
    fn hard_sync_smooths_steps_and_locks_to_the_master_period() {
        let mut p = base();
        p[usize::from(param::SYNC)] = 1;
        p[usize::from(param::SYNC_PITCH)] = 11; // 基準より約 1.89 倍：位相が 0.9 付近で戻され、段差が大きい
                                                // 基準の周期がちょうど 50 サンプルになる高さ
        let out = run(&p, 0.02, 5_000, 0.0);
        assert!(out
            .iter()
            .all(|(l, r)| l.is_finite() && l.abs() < 2.0 && l == r));
        let max_jump = out
            .windows(2)
            .map(|w| (w[1].0 - w[0].0).abs())
            .fold(0.0f32, f32::max);
        assert!(max_jump < 1.5, "{max_jump}");
        // 50 サンプルごとに同じ波形になる（最初の周期は 1 サンプル遅れの立ち上がりを含むので 3 周期目以降）
        for i in 200..400 {
            assert!((out[i].0 - out[i + 50].0).abs() < 1e-3, "{i}");
        }
    }

    /// ノイズの層：量が 0 なら乱数を進めず 0。100 ならホワイトノイズ、`noise_tone` を下げると暗い（隣との差が小さい）。
    #[test]
    fn noise_layer_amount_and_tone() {
        let mut p = defaults();
        let mut noise = Noise::new(1);
        let mut lp = 0.0;
        assert_eq!(layer_noise(&p, &mut noise, &mut lp, &Mods::NONE), 0.0);
        assert_eq!(noise.next(), Noise::new(1).next(), "乱数は進まない");
        let mut rough = |tone: u32| {
            p[usize::from(param::NOISE_AMT)] = 100;
            p[usize::from(param::NOISE_TONE)] = tone;
            let (mut noise, mut lp) = (Noise::new(7), 0.0);
            let v: Vec<f32> = (0..20_000)
                .map(|_| layer_noise(&p, &mut noise, &mut lp, &Mods::NONE))
                .collect();
            let d: f32 = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
            let a: f32 = v.iter().map(|x| x.abs()).sum();
            d / a
        };
        let (a, b, c) = (rough(100), rough(50), rough(10));
        assert!(a > b * 1.5 && b > c * 1.5, "{a} {b} {c}");
    }
}
