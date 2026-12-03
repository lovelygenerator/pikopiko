//! 発振器：スーパーソウ（最大 15 本の鋸歯状波を少しずつずらして重ねる）、メロディの音色ごとの波形
//! （鋸歯状波・パルス・FM など、`melodic`）、2 つ目の発振器（`layer`）、音の始まりの位相。
//!
//! どれも 1 サンプル分の値を返す純粋な計算で、状態（位相）は呼ぶ側（`Channel`・`PolyVoice`）が持つ。

use super::*;

/// スーパーソウの7音の音程のずれ(detune を 1 としたときの比率)。
pub(in crate::synth::va::engine) const SUPERSAW_SPREAD: [f32; 7] =
    [-1.0, -0.62, -0.31, 0.0, 0.29, 0.6, 0.97];

/// スーパーソウの7音の左右の位置(-1 = 左、1 = 右)。
pub(in crate::synth::va::engine) const SUPERSAW_PAN: [f32; 7] =
    [-1.0, 0.66, -0.33, 0.0, 0.33, -0.66, 1.0];

/// スーパーソウの7音の音量(中心を少し大きく)。
pub(in crate::synth::va::engine) const SUPERSAW_MIX: [f32; 7] =
    [0.7, 0.75, 0.85, 1.0, 0.85, 0.75, 0.7];

/// スーパーソウの各音の最初の位相(毎回同じにして、決定的な音にする)。最初の7つは7音のとき。
pub(in crate::synth::va::engine) const SUPERSAW_PHASE: [f32; MAX_VOICES] = [
    0.0, 0.13, 0.71, 0.37, 0.53, 0.89, 0.27, 0.61, 0.07, 0.45, 0.83, 0.19, 0.95, 0.33, 0.77,
];

/// スーパーソウで重ねられる最大の数。
pub(in crate::synth::va::engine) const MAX_VOICES: usize = 15;

/// スーパーソウの `i` 番目の音の(音程のずれの比率、左右の位置、音量)。
/// 7音のときは調整済みの表を使い、それ以外は数から作る(中心ほど大きく、左右に交互に広げる)。
pub(in crate::synth::va::engine) fn supersaw_voice(n: usize, i: usize) -> (f32, f32, f32) {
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

/// `uni_curve`・`uni_blend` 込みの、スーパーソウの `i` 番目の音の（音程のずれの比率、左右の位置、音量）。
///
/// 50（既定）のときは [`supersaw_voice`] の値をそのまま返す（従来の音を変えない）。
/// - `curve`：ずれを `sign × |ずれ|^γ`（γ = 2^((curve−50)/25)）にする。端の最大のずれは変わらず、上げると
///   中央付近が狭く外側が広い配置になり、等間隔のずれの周期的なうなりが崩れる
/// - `blend`：音量に `1 + (blend−50)/50 × (1 − |ずれ|)` を掛ける。中央ほど効き、端の声は変わらない
///   （50 超で中央が大きく芯が立ち、50 未満で中央が小さく広がりだけが残る）
pub(in crate::synth::va::engine) fn unison_voice(
    n: usize,
    i: usize,
    curve: u32,
    blend: u32,
) -> (f32, f32, f32) {
    let (mut spread, pan, mut mix) = supersaw_voice(n, i);
    let near = 1.0 - spread.abs().min(1.0);
    if curve != 50 && spread != 0.0 {
        let gamma = m::exp2((curve as f32 - 50.0) / 25.0);
        spread = spread.signum() * m::powf(spread.abs().min(1.0), gamma);
    }
    if blend != 50 {
        mix *= (1.0 + (blend as f32 - 50.0) / 50.0 * near).max(0.0);
    }
    (spread, pan, mix)
}

/// `uni_blend` を変えたときの音量の補正（声は互いにほぼ無相関として、声の音量の 2 乗の和を保つ）。
/// 50（既定）なら 1 を返し、従来の音を変えない。上げても下げても全体の大きさはほぼそのままで、
/// 変わるのは中央の声と端の声の割合（音の芯と広がり）だけになる。
pub(in crate::synth::va::engine) fn blend_comp(n: usize, blend: u32) -> f32 {
    if blend == 50 {
        return 1.0;
    }
    let (mut before, mut after) = (0.0f32, 0.0f32);
    for i in 0..n {
        let (_, _, base) = supersaw_voice(n, i);
        let (_, _, mixed) = unison_voice(n, i, 50, blend);
        before += base * base;
        after += mixed * mixed;
    }
    if after <= 1e-6 {
        1.0
    } else {
        m::powf(before / after, 0.5)
    }
}

/// `unison_voice`・`blend_comp` の結果を、声の数・`uni_curve`・`uni_blend` が変わるまで持っておく表。
///
/// 値は時間によらずパラメータだけで決まるのに、サンプルごと・声ごとに `powf`・`exp2` を呼ぶと、
/// 15 声の和音で曲線を効かせたとき全体の速さが 2〜3 倍遅くなった。ここで 1 度だけ求めて使い回す。
/// 表の中身は `unison_voice`・`blend_comp` と同じ式の結果なので、音は変わらない（既定では 1 声ごとの値も補正も従来と同じ）。
#[derive(Clone)]
pub(in crate::synth::va::engine) struct UniCache {
    key: u32,
    pub(in crate::synth::va::engine) spread: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) pan: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) mix: [f32; MAX_VOICES],
    pub(in crate::synth::va::engine) comp: f32,
    /// ドリフト（`uni_drift`）の表：`DRIFT_STEP` 秒ごとの格子点の値。`drift_block` 番目と次の点
    drift_block: u32,
    drift0: [f32; MAX_VOICES],
    drift1: [f32; MAX_VOICES],
}

/// ドリフトを求める格子の間隔（秒）。ドリフトの周期は数秒（0.07〜0.33Hz）なので、10ms ごとの点を直線でつなげば
/// 誤差は 0.01% 未満で、声ごと・サンプルごとにサイン波を 2 つ計算せずに済む。
const DRIFT_STEP: f32 = 0.01;

impl UniCache {
    pub(in crate::synth::va::engine) const fn new() -> Self {
        Self {
            key: u32::MAX,
            spread: [0.0; MAX_VOICES],
            pan: [0.0; MAX_VOICES],
            mix: [0.0; MAX_VOICES],
            comp: 1.0,
            drift_block: u32::MAX,
            drift0: [0.0; MAX_VOICES],
            drift1: [0.0; MAX_VOICES],
        }
    }

    /// 鳴らしてからの秒数 `t` の位置の、格子点の間の割合（0〜1）を返す。格子点が変わったときだけ `fm_drift` を求め直す。
    pub(in crate::synth::va::engine) fn drift_prepare(&mut self, t: f32) -> f32 {
        let x = t.max(0.0) / DRIFT_STEP;
        let block = x as u32;
        if block != self.drift_block {
            if self.drift_block != u32::MAX && block == self.drift_block.wrapping_add(1) {
                self.drift0 = self.drift1;
            } else {
                for (i, v) in self.drift0.iter_mut().enumerate() {
                    *v = fm_drift(i, block as f32 * DRIFT_STEP);
                }
            }
            for (i, v) in self.drift1.iter_mut().enumerate() {
                *v = fm_drift(i, (block + 1) as f32 * DRIFT_STEP);
            }
            self.drift_block = block;
        }
        x - block as f32
    }

    /// `i` 声目のドリフト（-1〜1）。`drift_prepare` の割合 `frac` で格子点の間を直線でつなぐ。
    pub(in crate::synth::va::engine) fn drift(&self, i: usize, frac: f32) -> f32 {
        let (a, b) = (self.drift0[i], self.drift1[i]);
        a + (b - a) * frac
    }

    /// `n` 声・`curve`・`blend` の表を返す（前回と同じ組なら求め直さない。確保しない）。
    pub(in crate::synth::va::engine) fn get(&mut self, n: usize, curve: u32, blend: u32) -> &Self {
        let key = ((n as u32) << 16) | (curve.min(255) << 8) | blend.min(255);
        if self.key != key {
            for i in 0..n.min(MAX_VOICES) {
                let (spread, pan, mix) = unison_voice(n, i, curve, blend);
                self.spread[i] = spread;
                self.pan[i] = pan;
                self.mix[i] = mix;
            }
            self.comp = blend_comp(n, blend);
            self.key = key;
        }
        self
    }
}

/// 発音のたびに引き直す位相のばらつき（`phase_mode` 1）の、声ごとの最初の位相（0〜1）。
/// `seed`（トラックごと）と `seq`（何音目か）だけで決まるので、同じ曲は毎回同じ音になる。
pub(in crate::synth::va::engine) fn random_phases(seed: u32, seq: u32) -> [f32; MAX_VOICES] {
    let mut rng = Noise::new(seed ^ seq.wrapping_mul(0x85EB_CA6B).wrapping_add(0x27D4_EB2F));
    let mut out = [0.0; MAX_VOICES];
    for v in &mut out {
        *v = rng.next() * 0.5 + 0.5;
    }
    out
}

/// free-run（`phase_mode` 2）の、声ごとの最初の位相。鳴っていない間も同じ高さで回り続けていた発振器の位相
/// （曲の経過秒 × 音の高さ × 声のずれ）を、状態を持たずに求める。経過秒は 64 ビットの浮動小数点で掛けて、
/// 長い曲でも位相の細かさを保つ。
pub(in crate::synth::va::engine) fn free_run_phases(
    pv: ParamView<'_>,
    freq: f32,
    secs: f64,
) -> [f32; MAX_VOICES] {
    let n = (pv.raw(param::VOICES) as usize).clamp(1, MAX_VOICES);
    let detune_cents = pv.raw(param::DETUNE) as f32 * 0.6;
    let curve = pv.raw(param::UNI_CURVE);
    let mut out = SUPERSAW_PHASE;
    for (i, v) in out.iter_mut().enumerate().take(n) {
        let (spread, _, _) = unison_voice(n, i, curve, 50);
        let hz = freq as f64 * m::exp2(spread * detune_cents / 1200.0) as f64;
        let x = secs * hz;
        *v = (x - (x as u64) as f64) as f32;
    }
    out
}

/// トラックが持つ、ウェーブテーブル（`@13`）の表の元：`@wave` で書いた波形（`%wt=8`）と、
/// `#wavetable` で取り込んだ表（`%wt=9`、音源で 1 つを共有）。どちらもチャンネルの持ち物で、
/// 1 サンプルを作るときに読むだけ。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct TrackTables<'a> {
    pub(in crate::synth::va::engine) wave: &'a UserWave,
    pub(in crate::synth::va::engine) imported: Option<&'a wtimport::Slots>,
}

/// 矩形波（`@2`・`@20`）が読むパラメータ。
pub(in crate::synth::va::engine) struct PulseWidth;

impl ReadsParams for PulseWidth {
    const USES: &'static [usize] = &[id8(param::PW)];
}

/// 旋律の音色の 1 サンプル（左右）。`phases` を進める。単音でも和音の各音でも同じ計算をする。
///
/// 何を鳴らすかは音色の一覧（`catalog/ids.rs` の `tones!`）の発振器 [`Osc`] で決まる。`Osc::Stack` は
/// 「1 声の波形（`Wave`）× 重ね方（`Voicing`）」の組み合わせで、波形ごとの準備（幅・FM の深さ・表）をここで
/// 行い、重ね方は [`stack_with`] に任せる。新しい組み合わせはこの関数を直さずに一覧へ 1 行足すだけで鳴る。
pub(in crate::synth::va::engine) fn melodic(
    tone: u8,
    params: &[u32; param::COUNT],
    osc: &mut OscCore,
    uni: &mut UniCache,
    dt: f32,
    md: &Mods,
    tables_of_track: TrackTables,
) -> (f32, f32) {
    let OscCore {
        phases,
        fmx: fmx_state,
        ..
    } = osc;
    match tone_def(tone).osc {
        Osc::Fmx => fmx(ParamView::of::<Fmx>(params), fmx_state, dt, md),
        Osc::Add => additive(
            ParamView::of::<Additive>(params),
            &mut fmx_state.add,
            dt,
            md,
        ),
        Osc::Saw => {
            let v = dsp::saw(phases[3], dt);
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        Osc::Pulse => {
            let v = dsp::pulse(phases[3], dt, pulse_duty(params, md)) * 0.8;
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        Osc::Sine => {
            let v = m::sin(phases[3] * core::f32::consts::TAU);
            dsp::advance(&mut phases[3], dt);
            (v, v)
        }
        Osc::Stack(wave, voicing, _) => match wave {
            StackWave::Saw => stack_with(voicing, params, uni, md, &mut SawWave { phases }, dt),
            StackWave::Pulse => {
                let duty = pulse_duty(params, md);
                stack_with(
                    voicing,
                    params,
                    uni,
                    md,
                    &mut PulseWave { phases, duty },
                    dt,
                )
            }
            StackWave::FmPair => {
                let fp: FmPairParams = read_part(params);
                let mut index = fp.index + md.fm_env;
                if md.has(LFO_FM) {
                    index += md.sum[LFO_FM] * 5.0;
                }
                let mut w = FmPairWave {
                    phases,
                    ratio: fp.ratio,
                    index: index.max(0.0),
                    fb: fp.fb,
                };
                stack_with(voicing, params, uni, md, &mut w, dt)
            }
            StackWave::Table => {
                let TrackTables { wave, imported } = tables_of_track;
                let tables = wavetable::tables();
                let tp: TableParams = read_part(params);
                // 8 = `@wave` で書いた波形（列は 1 枚なので `wt_pos` は効かない）、9 = `#wavetable` で取り込んだ表
                let table = tp.table;
                let imported_table = if table == WT_TABLES + 1 {
                    match imported
                        .and_then(|s| s.get(tp.slot))
                        .and_then(|t| t.as_deref())
                    {
                        Some(t) => Some(t),
                        // 取り込めなかったスロット：音を出さない（診断は翻訳のときに出ている）
                        None => return (0.0, 0.0),
                    }
                } else {
                    None
                };
                let mut pos = tp.pos;
                if md.has(LFO_WT_POS) {
                    // 深さ 100% で ±50%
                    pos = (pos + md.sum[LFO_WT_POS] * 0.5).clamp(0.0, 1.0);
                }
                let pos = pos * (WT_COLS - 1) as f32;
                // 取り込んだ表の段の連続値は、基準の高さで 1 回だけ求める（声ごとにはずれを足す）
                // 列の位置も、声によらないので 1 回だけ
                let (x_base, at) = match imported_table {
                    Some(t) => (
                        wtimport::mip_x(dt),
                        Some(t.locate(pos / (WT_COLS - 1) as f32)),
                    ),
                    None => (0.0, None),
                };
                let mut w = TableWave {
                    phases,
                    warp_amount: tp.warp,
                    imported: imported_table.zip(at),
                    x_base,
                    table,
                    pos,
                    wave,
                    tables,
                };
                stack_with(voicing, params, uni, md, &mut w, dt)
            }
        },
        // 旋律の発振器を持たない音色（サンプラー・ドラムなど）がこの道を通ったとき（和音の流れなど）は、
        // 以前からスーパーソウと同じ音で鳴らしている。既存の曲の音を変えないよう、その扱いを保つ
        Osc::None => stack_with(
            StackVoicing::Cached,
            params,
            uni,
            md,
            &mut SawWave { phases },
            dt,
        ),
    }
}

/// 矩形波の幅（0〜1）。`pw` に LFO の行き先 `pw` を足す。
fn pulse_duty(params: &[u32; param::COUNT], md: &Mods) -> f32 {
    let mut duty = ParamView::of::<PulseWidth>(params).get(param::PW) / 100.0;
    if md.has(LFO_PW) {
        duty = (duty + md.sum[LFO_PW] * 0.45).clamp(0.05, 0.95);
    }
    duty
}

/// 1 声の波形 `w` を、重ね方 `voicing` に従って重ねる（左右）。
///
/// 重ね方ごとに読むパラメータが違う：`Cached` は `voices`・`detune`・`width`・`uni_*`（表に覚えておき、
/// 数が変わっても音量がそろう）、`Fixed` は `fm_uni`・`fm_det`・`fm_drift`・`width`（毎回求める）。
#[inline(always)]
fn stack_with<W: Wave>(
    voicing: StackVoicing,
    params: &[u32; param::COUNT],
    uni: &mut UniCache,
    md: &Mods,
    w: &mut W,
    dt: f32,
) -> (f32, f32) {
    match voicing {
        StackVoicing::Cached => {
            let (spread, frac, u) = cached_spread(params, uni, md);
            stack(&CachedVoices { cache: u, frac }, w, spread, dt)
        }
        StackVoicing::Fixed => {
            let u: FmUnisonParams = read_part(params);
            stack(
                &FixedVoices {
                    n: u.spread.n,
                    t: md.t,
                },
                w,
                u.spread,
                dt,
            )
        }
    }
}

/// スーパーソウ・ウェーブテーブルの重ね方の量と、`uni_curve`・`uni_blend` の表。
/// ドリフトを使うときだけ格子点を進める（使わない曲の状態を変えない）。
fn cached_spread<'a>(
    params: &[u32; param::COUNT],
    uni: &'a mut UniCache,
    md: &Mods,
) -> (Spread, f32, &'a UniCache) {
    let u: UnisonParams = read_part(params);
    let frac = if u.spread.drift_cents > 0.0 {
        uni.drift_prepare(md.t)
    } else {
        0.0
    };
    let cache = uni.get(u.spread.n, u.curve, u.blend);
    (u.spread, frac, cache)
}

/// 2 オペレーターの FM（`@12`）のパラメータ（`fm_ratio`・`fm_index`・`fm_fb`）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct FmPairParams {
    /// 変調の高さの比。
    ratio: f32,
    /// 変調の深さ（エンベロープ・LFO を足す前）。
    index: f32,
    /// 帰還の量。
    fb: f32,
}

impl ReadsParams for FmPairParams {
    const USES: &'static [usize] = &[
        id8(param::FM_RATIO),
        id8(param::FM_INDEX),
        id8(param::FM_FB),
    ];
}

impl PartParams for FmPairParams {
    #[inline(always)]
    fn read(p: ParamView<'_>) -> Self {
        FmPairParams {
            ratio: p.get(param::FM_RATIO) / 100.0,
            index: p.get(param::FM_INDEX) / 10.0,
            fb: p.get(param::FM_FB) / 100.0 * FM_FB_MAX,
        }
    }
}

/// ウェーブテーブル（`@13`）のパラメータ（`wt`・`wt_slot`・`wt_pos`・`wt_warp`）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct TableParams {
    /// 表の種類（0〜7 内蔵、8 `@wave`、9 取り込んだ表）。
    table: usize,
    /// 取り込んだ表のスロット。
    slot: usize,
    /// 表の中の位置（0〜1、LFO を足す前）。
    pos: f32,
    /// 位相のゆがみ（0〜1）。
    warp: f32,
}

impl ReadsParams for TableParams {
    const USES: &'static [usize] = &[
        id8(param::WT),
        id16(param::WT_SLOT),
        id8(param::WT_POS),
        id8(param::WT_WARP),
    ];
}

impl PartParams for TableParams {
    #[inline(always)]
    fn read(p: ParamView<'_>) -> Self {
        TableParams {
            table: (p.raw(param::WT) as usize).min(WT_TABLES + 1),
            slot: p.raw(param::WT_SLOT) as usize,
            pos: p.get(param::WT_POS) / 100.0,
            warp: p.get(param::WT_WARP) / 100.0,
        }
    }
}

/// 2 オペレーターの FM（`@12`）の 1 声：サイン波（変調）でサイン波（キャリア）の位相を動かす。
///
/// 1 声目は `phases[3]` がキャリア、`phases[1]` が変調の位相、`phases[2]` が変調の前の出力（帰還）。
/// `fm_uni` が 2 以上のときは、2〜4 声目が `FM_SLOTS` の空きを 3 つずつ使う（声ごとに 3 つの状態）。
struct FmPairWave<'a> {
    phases: &'a mut [f32; MAX_VOICES],
    /// 変調の高さの比。
    ratio: f32,
    /// 変調の深さ（エンベロープ・LFO 込み、0 以上）。
    index: f32,
    /// 帰還の量。
    fb: f32,
}

impl Wave for FmPairWave<'_> {
    #[inline(always)]
    fn sample(&mut self, i: usize, s: VoiceStep) -> f32 {
        let tau = core::f32::consts::TAU;
        let (car, mo, fbk) = if i == 0 {
            (3, 1, 2)
        } else {
            let k = (i - 1) * 3;
            (FM_SLOTS[k], FM_SLOTS[k + 1], FM_SLOTS[k + 2])
        };
        let ph = &mut *self.phases;
        let modv = m::sin(ph[mo] * tau + self.fb * ph[fbk]);
        // 帰還は前の 2 つの出力の平均で戻す（大きい帰還でも暴れにくい）
        ph[fbk] = (ph[fbk] + modv) * 0.5;
        dsp::advance(&mut ph[mo], (s.dt * self.ratio).min(0.49));
        let v = m::sin(ph[car] * tau + self.index * modv);
        dsp::advance(&mut ph[car], s.dt);
        v
    }
}

/// ウェーブテーブル（`@13`）の 1 声：位相のゆがみ（`wt_warp`）を掛けてから、内蔵の表・`@wave` の波形・
/// 取り込んだ表のどれかを読む。
struct TableWave<'a, 'b> {
    phases: &'a mut [f32; MAX_VOICES],
    warp_amount: f32,
    /// 取り込んだ表と、その中の列の位置（取り込んだ表を使わないなら `None`）。
    imported: Option<(&'b wtimport::ImportedTable, wtimport::Frames)>,
    /// 取り込んだ表の段の連続値（基準の高さ）。
    x_base: f32,
    table: usize,
    /// 内蔵の表の中の列の位置（列の番号の連続値）。
    pos: f32,
    wave: &'b UserWave,
    tables: &'b Wavetables,
}

impl Wave for TableWave<'_, '_> {
    #[inline(always)]
    fn sample(&mut self, i: usize, s: VoiceStep) -> f32 {
        let phase = &mut self.phases[i];
        let ph = warp(*phase, self.warp_amount);
        let v = if let Some((t, at)) = self.imported {
            // 取り込んだ表は高品質に読む（3 次補間・段の間の混ぜ）
            let blend = wtimport::mip_blend(self.x_base + s.cents / 1200.0, s.dt);
            t.read(at, blend, ph)
        } else {
            let mip = Wavetables::mip_for(s.dt);
            if self.table == WT_TABLES {
                self.wave.read(mip, ph)
            } else {
                self.tables.read(self.table, self.pos, mip, ph)
            }
        };
        dsp::advance(phase, s.dt);
        v
    }
}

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

/// FM のユニゾンの最大の声数。
pub(in crate::synth::va::engine) const FM_MAX_UNISON: usize = 4;

/// FM の 2〜4 声目が使う `phases` の場所（声ごとにキャリア・変調・帰還の 3 つ）。1 声目は 3・1・2 を使うので重ならない。
const FM_SLOTS: [usize; 9] = [0, 4, 5, 6, 7, 8, 9, 10, 11];

/// FM のドリフト（`fm_drift` 100）の深さ（セント）。
pub(in crate::synth::va::engine) const FM_DRIFT_CENTS: f32 = 12.0;

/// FM の `i` 声目のドリフト（-1〜1）：声ごとに別の遅い周期の 2 つのサイン波を、鳴らしてからの秒数 `t` だけで決める
/// （状態を持たないので、どの機種でも同じ音になる）。
///
/// 声は `MAX_VOICES`（15）まで引ける。先頭の 4 声は FM のドリフトの値のまま（FM の音を変えない）で、
/// 5 声目から先はスーパーソウの `uni_drift` が使う。
pub(in crate::synth::va::engine) fn fm_drift(i: usize, t: f32) -> f32 {
    const RATE_A: [f32; MAX_VOICES] = [
        0.13, 0.21, 0.17, 0.29, 0.11, 0.19, 0.27, 0.15, 0.23, 0.09, 0.25, 0.14, 0.31, 0.18, 0.22,
    ];
    const RATE_B: [f32; MAX_VOICES] = [
        0.31, 0.08, 0.23, 0.11, 0.26, 0.14, 0.07, 0.29, 0.12, 0.21, 0.09, 0.33, 0.16, 0.24, 0.10,
    ];
    let i = i.min(MAX_VOICES - 1);
    let tau = core::f32::consts::TAU;
    let a = m::sin(tau * RATE_A[i] * t + i as f32 * 1.7);
    let b = m::sin(tau * RATE_B[i] * t + i as f32 * 0.9 + 2.0);
    (a + 0.5 * b) / 1.5
}

/// FM の帰還（`fm_fb` 100）のときの量（ラジアン）。大きくすると鋸歯状波のような倍音が増え、さらに上ではノイズになる。
pub(in crate::synth::va::engine) const FM_FB_MAX: f32 = 3.0;

/// 無音から鳴らすときの発振器の位相。FM は出だしのプチノイズを出さないよう、キャリアと変調を 0 から始める
/// （ほかの音色は以前と同じ。スーパーソウは決まった位相で毎回同じ音にする）。
pub(in crate::synth::va::engine) fn start_phases(tone: u8) -> [f32; MAX_VOICES] {
    if tone_def(tone).osc.uses_fm_pair() {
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
            .map(|_| {
                layer(
                    tone::SAW,
                    ParamView::of::<Osc2Layer>(params),
                    &mut st,
                    dt,
                    &Mods::NONE,
                    carrier,
                )
            })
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
        assert_eq!(
            layer_noise(
                ParamView::of::<NoiseLayer>(&p),
                &mut noise,
                &mut lp,
                &Mods::NONE
            ),
            0.0
        );
        assert_eq!(noise.next(), Noise::new(1).next(), "乱数は進まない");
        let mut rough = |tone: u32| {
            p[usize::from(param::NOISE_AMT)] = 100;
            p[usize::from(param::NOISE_TONE)] = tone;
            let (mut noise, mut lp) = (Noise::new(7), 0.0);
            let v: Vec<f32> = (0..20_000)
                .map(|_| {
                    layer_noise(
                        ParamView::of::<NoiseLayer>(&p),
                        &mut noise,
                        &mut lp,
                        &Mods::NONE,
                    )
                })
                .collect();
            let d: f32 = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum();
            let a: f32 = v.iter().map(|x| x.abs()).sum();
            d / a
        };
        let (a, b, c) = (rough(100), rough(50), rough(10));
        assert!(a > b * 1.5 && b > c * 1.5, "{a} {b} {c}");
    }
}
