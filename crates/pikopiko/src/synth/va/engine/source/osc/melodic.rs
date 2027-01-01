//! 旋律の音色ごとの 1 サンプル（`melodic`）：鋸歯状波・パルス・FM・ウェーブテーブルを、音色の発振器の組み合わせ
//! （`Osc`）で振り分けて鳴らす。重ねる音色は `stack_with` から重ね方（`unison.rs`）に渡す。FM の 2 オペレーターの
//! 声の位相・ドリフト・帰還の定数もここに置く。

use super::*;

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
                let depth = fm_depth(fp.vel_tone, md.vel);
                let mut index = (fp.index + md.fm_env) * depth;
                if md.has(LFO_FM) {
                    index += md.sum[LFO_FM] * 5.0;
                }
                let mut w = FmPairWave {
                    phases,
                    ratio: fp.ratio,
                    index: index.max(0.0),
                    fb: fp.fb * depth,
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
    /// 強弱で深さを変える量（`vel_tone`）。
    vel_tone: u32,
}

impl ReadsParams for FmPairParams {
    const USES: &'static [usize] = &[
        id8(param::FM_RATIO),
        id8(param::FM_INDEX),
        id8(param::FM_FB),
        id16(param::VEL_TONE),
    ];
}

impl PartParams for FmPairParams {
    #[inline(always)]
    fn read(p: ParamView<'_>) -> Self {
        FmPairParams {
            ratio: p.get(param::FM_RATIO) / 100.0,
            index: p.get(param::FM_INDEX) / 10.0,
            fb: p.get(param::FM_FB) / 100.0 * FM_FB_MAX,
            vel_tone: p.raw(param::VEL_TONE),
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
