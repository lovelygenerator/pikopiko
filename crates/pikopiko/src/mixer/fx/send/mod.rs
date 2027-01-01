//! # センドのエフェクト（ディレイ・リバーブ・コーラス）
//!
//! 各トラックが `%dly`・`%rev`・`%cho` の量だけ送った音（モノラル）を受け、ステレオの戻りを返す
//! エフェクトを置き、[`SendBus`] にまとめる。
//!
//! ```text
//! let sends = SendBus::new().delay(sample_rate).reverb(sample_rate).chorus(sample_rate);
//! ```
//!
//! ## なぜトラックのチェーン（`FxChain`）と分けるか
//!
//! - センドは「全トラックから集めた 1 本の音を受けて、別の音（戻り）を返す」並列の形で、
//!   「音を受けて加工した音を返す」直列のチェーンとは口が違う（入力がモノラル、元の音を含まない）。
//! - ディレイの戻りの一部をリバーブへ送るといった、エフェクトどうしのつなぎ方がある。これは
//!   並べる順ではなく決まった配線なので、[`SendBus::process`] の中に書く。メソッドをつなぐのは
//!   「どのセンドを持つか」を並べるためで、順番を入れ替えるためではない。
//!
//! ## 守っている約束
//!
//! - [`SendBus::standard`] の計算と順は、分ける前の音と 1 サンプルも違わない
//!   （`tests/va/determinism.rs` が見張る）。
//! - どのエフェクトも音を作る途中でメモリを確保しない（遅延線は作るときに確保する）。

mod chorus;
mod delay;
mod hall;
mod resonance;
mod reverb;
mod shimmer;
mod tail;

pub(crate) use chorus::{Chorus, ChorusFx};
pub(crate) use delay::{delay_samples, delay_steps, DelayFx};
pub(crate) use hall::{HALL_SPACE, PLATE_SPACE, ROOM_SPACE};
pub(crate) use resonance::{tail_secs as resonance_tail_secs, ResonanceFx, ALL_FREE};
pub(crate) use reverb::{reverb_feedback, ReverbFx, REVERB_LONGEST_COMB};

use crate::mixer::fx::Params;

/// センドのエフェクトが受け取る、パラメータ以外の今の状態。
pub(crate) struct SendCtx {
    /// サンプルレート（Hz）。
    pub(crate) sample_rate: f32,
    /// 曲の今のテンポ（BPM。ディレイの間隔に使う）。
    pub(crate) bpm: f32,
}

/// センドのエフェクトの口。送られた音（モノラル）を受け、戻り（ステレオ、元の音を含まない）を返す。
/// メモリを確保しない・パニックしない。
pub(crate) trait SendFx {
    /// 1 サンプルを処理する。`p` は音源全体のパラメータ。
    fn process(&mut self, p: &Params<'_>, input: f32, ctx: &SendCtx) -> [f32; 2];

    /// 状態を作ったときに戻す（曲の頭に戻すとき）。
    fn clear(&mut self);
}

/// 各センドへ送られた音（全トラックの合計、モノラル）。
pub(crate) struct Sends {
    pub(crate) delay: f32,
    pub(crate) reverb: f32,
    pub(crate) chorus: f32,
    pub(crate) resonance: f32,
    /// 共鳴で、ダンパーが上がっている弦のビット列（`resonance::ALL_FREE` は全部）。
    pub(crate) resonance_free: u128,
}

/// 各センドの戻り（ステレオ）。持っていないセンドは無音。
pub(crate) struct Returns {
    pub(crate) delay: [f32; 2],
    pub(crate) reverb: [f32; 2],
    pub(crate) chorus: [f32; 2],
    pub(crate) resonance: [f32; 2],
}

/// ディレイの戻りのうち、リバーブへ送る割合（左右の和に掛ける）。遠くで響くやまびこにする。
const DELAY_TO_REVERB: f32 = 0.2;
/// ディレイの戻りを全体に混ぜる割合（大きすぎるとリズムが濁る）。
const DELAY_RETURN: f32 = 0.6;
/// 共鳴の戻りのうち、リバーブへ送る割合（左右の和に掛ける）。
const RESONANCE_TO_REVERB: f32 = 0.5;

impl Returns {
    /// 元の音（`dry`）に戻りを足し、全体の音量 `master` を掛ける。足す順は
    /// 「元の音 → ディレイ → リバーブ → コーラス → 共鳴」（浮動小数点の足し算の順を変えると音が変わるので、
    /// この順を守る）。
    pub(crate) fn mix(&self, dry: [f32; 2], master: f32) -> [f32; 2] {
        let (d, rv, cho, res) = (self.delay, self.reverb, self.chorus, self.resonance);
        [
            (dry[0] + d[0] * DELAY_RETURN + rv[0] + cho[0] + res[0]) * master,
            (dry[1] + d[1] * DELAY_RETURN + rv[1] + cho[1] + res[1]) * master,
        ]
    }
}

/// センドのエフェクトをまとめたバス。メソッドをつないで、持つセンドを並べて作る。
///
/// 配線は決まっている：ディレイ → （戻りの一部）→ リバーブ、コーラスは別に並列。
pub(crate) struct SendBus {
    delay: Option<DelayFx>,
    reverb: Option<ReverbFx>,
    chorus: Option<ChorusFx>,
    resonance: Option<ResonanceFx>,
}

impl SendBus {
    /// センドを何も持たないバス（戻りはすべて無音）。
    pub(crate) const fn new() -> Self {
        SendBus {
            delay: None,
            reverb: None,
            chorus: None,
            resonance: None,
        }
    }

    /// `va` の既定のバス（ディレイ・リバーブ・コーラスを全部持つ）。
    pub(crate) fn standard(sample_rate: u32) -> Self {
        Self::new()
            .delay(sample_rate)
            .reverb(sample_rate)
            .chorus(sample_rate)
            .resonance(sample_rate)
    }

    /// ディレイを持たせる（[`DelayFx`]。遅延線をここで確保する）。
    pub(crate) fn delay(mut self, sample_rate: u32) -> Self {
        self.delay = Some(DelayFx::new(sample_rate));
        self
    }

    /// リバーブ（プリディレイ・シマーを含む）を持たせる（[`ReverbFx`]）。
    pub(crate) fn reverb(mut self, sample_rate: u32) -> Self {
        self.reverb = Some(ReverbFx::new(sample_rate));
        self
    }

    /// コーラスを持たせる（[`ChorusFx`]）。
    pub(crate) fn chorus(mut self, sample_rate: u32) -> Self {
        self.chorus = Some(ChorusFx::new(sample_rate));
        self
    }

    /// 共鳴（ピアノの弦の共鳴、[`ResonanceFx`]）を持たせる。
    pub(crate) fn resonance(mut self, sample_rate: u32) -> Self {
        self.resonance = Some(ResonanceFx::new(sample_rate));
        self
    }

    /// 送られた音から、各センドの戻りを求める。
    pub(crate) fn process(&mut self, p: &Params<'_>, sends: Sends, ctx: &SendCtx) -> Returns {
        #[cfg(debug_assertions)]
        let p = &p.scoped::<SendReads>();
        let delay = match &mut self.delay {
            Some(fx) => fx.process(p, sends.delay, ctx),
            None => [0.0; 2],
        };
        let resonance = match &mut self.resonance {
            Some(fx) => fx.process_keys(p, sends.resonance, sends.resonance_free, ctx),
            None => [0.0; 2],
        };
        // 共鳴は残響にも送る（ホールの響きに溶ける）
        let reverb_in = sends.reverb
            + (delay[0] + delay[1]) * DELAY_TO_REVERB
            + (resonance[0] + resonance[1]) * RESONANCE_TO_REVERB;
        let reverb = match &mut self.reverb {
            Some(fx) => fx.process(p, reverb_in, ctx),
            None => [0.0; 2],
        };
        let chorus = match &mut self.chorus {
            Some(fx) => fx.process(p, sends.chorus, ctx),
            None => [0.0; 2],
        };
        Returns {
            delay,
            reverb,
            chorus,
            resonance,
        }
    }

    /// すべてのセンドを作ったときの状態に戻す。
    pub(crate) fn clear(&mut self) {
        if let Some(fx) = &mut self.delay {
            fx.clear();
        }
        if let Some(fx) = &mut self.reverb {
            fx.clear();
        }
        if let Some(fx) = &mut self.chorus {
            fx.clear();
        }
        if let Some(fx) = &mut self.resonance {
            fx.clear();
        }
    }
}

/// センド（ディレイ・リバーブ・コーラス・共鳴）が読むパラメータ（開発のビルドでは、ほかの番号を読むとパニックする）。
// 開発のビルドの確かめとテストだけが使う
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub(crate) struct SendReads;

impl crate::mixer::param::ReadsParams for SendReads {
    const USES: &'static [usize] = &[
        crate::mixer::param::id8(crate::mixer::param::DLY_STEPS),
        crate::mixer::param::id8(crate::mixer::param::DLY_FB),
        crate::mixer::param::id8(crate::mixer::param::REV_SIZE),
        crate::mixer::param::id8(crate::mixer::param::CHO_RATE),
        crate::mixer::param::id8(crate::mixer::param::CHO_DEPTH),
        crate::mixer::param::id8(crate::mixer::param::REV_PRE),
        crate::mixer::param::id8(crate::mixer::param::REV_DAMP),
        crate::mixer::param::id8(crate::mixer::param::DLY_TONE),
        crate::mixer::param::id8(crate::mixer::param::DLY_LOWCUT),
        crate::mixer::param::id8(crate::mixer::param::SHIMMER),
        crate::mixer::param::id8(crate::mixer::param::REV_LOW),
        crate::mixer::param::id16(crate::mixer::param::RESO_DECAY),
        crate::mixer::param::id16(crate::mixer::param::DLY_MODE),
        crate::mixer::param::id16(crate::mixer::param::DLY_STEPS_R),
        crate::mixer::param::id16(crate::mixer::param::DLY_FEEL),
        crate::mixer::param::id16(crate::mixer::param::DLY_WOW),
        crate::mixer::param::id16(crate::mixer::param::DLY_SAT),
        crate::mixer::param::id16(crate::mixer::param::REV_TYPE),
        crate::mixer::param::id16(crate::mixer::param::REV_LEN),
    ];
}

// `va` の曲で確かめるテスト（ミキサーは `va` 以外の音源でも組み込むので、`va` の機能があるときだけ）
#[cfg(all(test, feature = "va"))]
mod tests {
    use super::*;
    use crate::mixer::param;
    use crate::synth::va::VA;

    fn defaults() -> Vec<u32> {
        VA.params.iter().map(|p| p.default).collect()
    }

    const CTX: SendCtx = SendCtx {
        sample_rate: 48_000.0,
        bpm: 120.0,
    };

    fn sends(x: f32) -> Sends {
        Sends {
            delay: x,
            reverb: x,
            chorus: x,
            resonance: 0.0,
            resonance_free: 0,
        }
    }

    #[test]
    fn empty_bus_returns_silence() {
        let mut bus = SendBus::new();
        let d = defaults();
        let r = bus.process(&Params::new(&d), sends(0.5), &CTX);
        assert_eq!(
            (r.delay, r.reverb, r.chorus),
            ([0.0; 2], [0.0; 2], [0.0; 2])
        );
        assert_eq!(r.mix([0.25, -0.25], 1.0), [0.25, -0.25]);
    }

    #[test]
    fn delay_feeds_reverb() {
        // リバーブへ直接は送らなくても、ディレイの戻りの一部がリバーブに入って響く
        let mut d = defaults();
        d[param::DLY_STEPS as usize] = 1;
        let p = Params::new(&d);
        let mut bus = SendBus::new().delay(48_000).reverb(48_000);
        let mut reverb_energy = 0.0;
        for i in 0..48_000 {
            let x = if i < 100 { 0.5 } else { 0.0 };
            let s = Sends {
                delay: x,
                reverb: 0.0,
                chorus: 0.0,
                resonance: 0.0,
                resonance_free: 0,
            };
            let r = bus.process(&p, s, &CTX);
            reverb_energy += r.reverb[0].abs() + r.reverb[1].abs();
        }
        assert!(reverb_energy > 0.0);
    }

    #[test]
    fn clear_returns_to_unused_state() {
        let mut d = defaults();
        d[param::SHIMMER as usize] = 50;
        let p = Params::new(&d);
        let mut bus = SendBus::standard(48_000);
        let run = |bus: &mut SendBus| {
            (0..2_000)
                .map(|i| {
                    let r = bus.process(&p, sends(((i % 50) as f32 / 25.0 - 1.0) * 0.3), &CTX);
                    r.mix([0.0; 2], 1.0)
                })
                .collect::<Vec<_>>()
        };
        let first = run(&mut bus);
        bus.clear();
        assert_eq!(run(&mut bus), first);
    }

    /// 一度も音が入っていないあいだ飛ばす（`active` が立つまで）と、毎回処理する（`force_active`）で、
    /// 全サンプルがビット単位で一致する。頭が無音で途中から音が入る列を、入力に関係なく動く状態
    /// （ワウ・ローカット・テープ・リバース・シマー・ゲート・プレディレイ・低域）の設定を、無音の途中の
    /// いろいろな時点で入れたり戻したりしながら流す（やまびこが戻ってくるまで流して比べる）。
    #[test]
    fn silence_skip_is_bit_exact() {
        const SR: u32 = 8_000;
        let ctx = SendCtx {
            sample_rate: SR as f32,
            bpm: 300.0,
        };
        let hi = |id: u16| usize::from(id);
        let lo = |id: u8| usize::from(id);
        // (名前, 無音の途中で入れる設定)
        let scenarios: Vec<(&str, Vec<(usize, u32)>)> = vec![
            ("既定", vec![]),
            ("ワウ", vec![(hi(param::DLY_WOW), 60)]),
            ("テープ", vec![(hi(param::DLY_MODE), 2)]),
            ("ローカット", vec![(lo(param::DLY_LOWCUT), 40)]),
            (
                "フリー",
                vec![(hi(param::DLY_MODE), 1), (hi(param::DLY_SAT), 30)],
            ),
            (
                "リバース",
                vec![(hi(param::REV_TYPE), 3), (hi(param::REV_LEN), 10)],
            ),
            (
                "ゲート",
                vec![(hi(param::REV_TYPE), 2), (hi(param::REV_LEN), 10)],
            ),
            ("プレート", vec![(hi(param::REV_TYPE), 1)]),
            ("ホール", vec![(hi(param::REV_TYPE), 4)]),
            ("シマー", vec![(lo(param::SHIMMER), 50)]),
            ("プレディレイ", vec![(lo(param::REV_PRE), 40)]),
            ("低域", vec![(lo(param::REV_LOW), 80)]),
        ];
        // (設定を入れる時点, 戻す時点, もう一度入れる時点)。音が入るのは 3,000 サンプル目。
        // 戻した設定が、音が入ったあとでもう一度入るときの食い違いも見る
        let flavors: [(usize, Option<usize>, Option<usize>); 5] = [
            (1_000, Some(2_000), None),
            (1_000, None, None),
            // 音が入る直前に入れる（ローカットの係数を求め直す周期の途中で音が入る）
            (2_999, None, None),
            (2_517, None, None),
            (1_000, Some(2_000), Some(3_500)),
        ];
        for (name, changes) in &scenarios {
            for &(apply_at, restore_at, reapply_at) in &flavors {
                let mut base = defaults();
                // 間隔を 1 ステップにして、やまびこを早く戻す
                base[usize::from(param::DLY_STEPS)] = 1;
                let mut vals = base.clone();
                let (mut dl_a, mut dl_b) = (DelayFx::new(SR), DelayFx::new(SR));
                let (mut rv_a, mut rv_b) = (ReverbFx::new(SR), ReverbFx::new(SR));
                dl_b.force_active();
                rv_b.force_active();
                let mut seed = 7u32;
                for i in 0..8_000usize {
                    if i == apply_at || Some(i) == reapply_at {
                        for &(id, v) in changes {
                            vals[id] = v;
                        }
                    }
                    if Some(i) == restore_at {
                        vals.clone_from(&base);
                    }
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let x = if (3_000..3_100).contains(&i) {
                        (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
                    } else {
                        0.0
                    };
                    let p = Params::new(&vals);
                    let (a, b) = (dl_a.process(&p, x, &ctx), dl_b.process(&p, x, &ctx));
                    let at = format!(
                        "{name} 入れる={apply_at} 戻す={restore_at:?} 再び={reapply_at:?} サンプル={i}"
                    );
                    assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits), "delay {at}");
                    let (a, b) = (rv_a.process(&p, x, &ctx), rv_b.process(&p, x, &ctx));
                    assert_eq!(a.map(f32::to_bits), b.map(f32::to_bits), "reverb {at}");
                }
            }
        }
    }

    /// 尾が聞こえないほど小さくなったら 0 にして飛ばす側へ戻る。0 にする側と、尾を続ける側（`disable_tail_flush`）の
    /// 全サンプルの差が敷居値の数倍以内で、0 にしたあとに音を入れ直しても差が広がらない。
    /// 帰還の利得が 1 以上になりうる設定（ディレイの歪み・帰還の大きいテープ）では 0 にせず、ビット単位で同じ。
    #[test]
    fn tail_flush_stays_within_floor() {
        use super::tail::TAIL_FLOOR;
        const SR: u32 = 8_000;
        let ctx = SendCtx {
            sample_rate: SR as f32,
            bpm: 300.0,
        };
        let hi = |id: u16| usize::from(id);
        let lo = |id: u8| usize::from(id);
        // (名前, 設定, ディレイが 0 にするはずか, リバーブが 0 にするはずか)
        type Scenario = (&'static str, Vec<(usize, u32)>, bool, bool);
        let scenarios: Vec<Scenario> = vec![
            ("既定", vec![], true, true),
            // 尾がゆっくり減る：1 周のあいだはまだ聞こえるので、その時点では 0 にしてはいけない
            (
                "長い尾",
                vec![(lo(param::DLY_FB), 90), (lo(param::REV_SIZE), 60)],
                true,
                true,
            ),
            ("ワウ", vec![(hi(param::DLY_WOW), 60)], true, true),
            ("ローカット", vec![(lo(param::DLY_LOWCUT), 40)], true, true),
            ("フリー", vec![(hi(param::DLY_MODE), 1)], true, true),
            ("プレート", vec![(hi(param::REV_TYPE), 1)], true, true),
            ("ホール", vec![(hi(param::REV_TYPE), 4)], true, true),
            (
                "リバース",
                vec![(hi(param::REV_TYPE), 3), (hi(param::REV_LEN), 10)],
                true,
                true,
            ),
            (
                "ゲート",
                vec![(hi(param::REV_TYPE), 2), (hi(param::REV_LEN), 10)],
                true,
                true,
            ),
            ("プレディレイ", vec![(lo(param::REV_PRE), 40)], true, true),
            ("低域", vec![(lo(param::REV_LOW), 80)], true, true),
            // 歪みで小さい音が大きくなる（帰還の利得 1 以上）ディレイ：0 にしない
            ("歪み", vec![(hi(param::DLY_SAT), 100)], false, true),
            ("テープ", vec![(hi(param::DLY_MODE), 2)], true, true),
            // テープは帰還を少し歪ませる（小さい音の利得が 1.6 倍）ので、帰還が大きいと 1 以上になる
            (
                "テープ帰還大",
                vec![(hi(param::DLY_MODE), 2), (lo(param::DLY_FB), 90)],
                false,
                true,
            ),
            // シマーの戻す量は 1 回りで増えない利得にしてある：尾が敷居値を切れば 0 にする
            ("シマー", vec![(lo(param::SHIMMER), 30)], true, true),
        ];
        for (idx, (name, changes, dl_flushes, rv_flushes)) in scenarios.iter().enumerate() {
            // 音を入れ直す時点は設定ごとにずらす（走査の周回のいろいろな位置で入るように）
            let again = 190_000 + 1_237 * idx;
            let mut vals = defaults();
            vals[usize::from(param::DLY_STEPS)] = 1;
            vals[usize::from(param::REV_SIZE)] = 20;
            for &(id, v) in changes {
                vals[id] = v;
            }
            let p = Params::new(&vals);
            let (mut dl_a, mut dl_b) = (DelayFx::new(SR), DelayFx::new(SR));
            let (mut rv_a, mut rv_b) = (ReverbFx::new(SR), ReverbFx::new(SR));
            dl_b.disable_tail_flush();
            rv_b.disable_tail_flush();
            let mut seed = 11u32;
            // [ディレイ, リバーブ] ごとの、差の最大とビット一致
            let mut worst = [0.0f32; 2];
            let mut identical = [true; 2];
            for i in 0..again + 10_000 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                // 頭と、尾が消えたあと（`again` サンプル目）の 2 回、音を入れる
                // （ディレイの遅延線は 9 秒ぶんあり、古い値が上書きされるまで走査に残る）
                let x = if (1_000..1_100).contains(&i) || (again..again + 100).contains(&i) {
                    (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
                } else {
                    0.0
                };
                let pairs = [
                    (dl_a.process(&p, x, &ctx), dl_b.process(&p, x, &ctx)),
                    (rv_a.process(&p, x, &ctx), rv_b.process(&p, x, &ctx)),
                ];
                for (n, (a, b)) in pairs.into_iter().enumerate() {
                    for k in 0..2 {
                        worst[n] = worst[n].max((a[k] - b[k]).abs());
                        identical[n] &= a[k].to_bits() == b[k].to_bits();
                    }
                }
                if i == again - 1 {
                    assert_eq!(dl_a.is_idle(), *dl_flushes, "{name}: ディレイ");
                    assert_eq!(rv_a.is_idle(), *rv_flushes, "{name}: リバーブ");
                    assert!(!dl_b.is_idle() && !rv_b.is_idle(), "{name}");
                }
            }
            for (n, flushes) in [dl_flushes, rv_flushes].into_iter().enumerate() {
                if *flushes {
                    assert!(
                        worst[n] <= 64.0 * TAIL_FLOOR,
                        "{name} [{n}]: 差 {:e}",
                        worst[n]
                    );
                } else {
                    assert!(
                        identical[n],
                        "{name} [{n}]: 0 にしない設定でビットが変わった"
                    );
                }
            }
        }
    }
}
