//! ステップ変調 [`StepMod`]（`step_*`・`stp1`〜`stp16`）と多段エンベロープ [`Mseg`]（`mseg_*`）。
//! どちらもモジュレーションのスロットのソース（11 = ステップ、12 = 多段エンベロープ）として使う。
//!
//! ## 何のためにあるか
//!
//! LFO は周期的な波形、エンベロープは音ごとの 1 回の形だった。ダブステップのうなり・トランスゲート・
//! 刻みのフィルターのように「拍に合わせた自由な形の繰り返し」と、「音ごとの自由な多段の形」を
//! フィルター・音量・音程などへ向けたいので、スロットのソースに足した。
//!
//! ## 形と単位
//!
//! - **ステップ**：`step_n`（2〜16）個の値 `stp1`〜（0〜100 → 0〜1）を、1 つあたり 16 分音符 `step_rate` 個の
//!   長さで順に回す。曲のテンポに合い、曲の頭から止まらずに回る（`step_key` が 1 のときだけ、新しい音の頭で 1 つ目に戻る）。
//!   `step_glide`（0〜100）は次の値へなめらかに動く割合で、0 なら段差のまま。
//! - **多段エンベロープ**：新しい音で 0 から始め、4 つの区間を順に進む。区間 i は `mseg_t{i}`（10ms 単位、0 なら
//!   すぐ）をかけて、直線で `mseg_l{i}`（0〜100 → 0〜1）へ動く。最後の区間のあとは、`mseg_loop` が 1 なら
//!   最初の区間へ戻り、0 ならその値を保つ。音を離しても進み続ける（離したときの動きは音量のエンベロープが決める）。
//!
//! ## 守っている約束
//!
//! - スロットのソースに選ばれていないときは進めない（使わない曲の音と計算を変えない）。
//! - 状態は数個の数値だけで、確保しない。
//! - 多段エンベロープは、単音・パラフォニックではトラックで 1 つ、ポリフォニックでは音ごとに持つ
//!   （汎用のエンベロープと同じ）。ステップはトラックの時間だけで決まるので、トラックで 1 つ。

use super::*;

/// ステップの最大数。
pub(in crate::synth::va::engine) const STEP_MAX: usize = 16;

/// 多段エンベロープの区間の数。
pub(in crate::synth::va::engine) const MSEG_SEGS: usize = 4;

/// ステップ変調の状態。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct StepMod {
    /// 曲の頭からのサンプル数（小数）。
    pos: f32,
    /// 今の値（0〜1。なめらかにした後）。
    pub(in crate::synth::va::engine) value: f32,
}

impl StepMod {
    pub(in crate::synth::va::engine) const NEW: StepMod = StepMod {
        pos: 0.0,
        value: 0.0,
    };

    /// 位置を 1 つ目の値に戻す（`step_key` が 1 のとき、新しい音の頭で呼ぶ）。
    pub(in crate::synth::va::engine) fn restart(&mut self) {
        self.pos = 0.0;
    }

    /// 1 サンプル進める。
    pub(in crate::synth::va::engine) fn step(&mut self, pv: ParamView<'_>, sr: f32, bpm: f32) {
        let n = (pv.raw(param::STEP_N) as usize).clamp(1, STEP_MAX);
        let rate = pv.raw(param::STEP_RATE).max(1) as f32;
        let step_len = (60.0 / bpm.max(1.0) / 4.0 * rate * sr).max(1.0);
        let idx = ((self.pos / step_len) as usize) % n;
        self.pos += 1.0;
        // 1 周したら数値の桁が増えすぎないよう折り返す
        let cycle = step_len * n as f32;
        if self.pos >= cycle {
            self.pos -= cycle;
        }
        let target = pv.raw(usize::from(param::STP1) + idx) as f32 / 100.0;
        let glide = pv.raw(param::STEP_GLIDE) as f32 / 100.0;
        if glide <= 0.0 {
            self.value = target;
        } else {
            // 1 つの値の長さの `glide` 倍をかけて近づく（直線に近い 1 次の動き）
            let span = (step_len * glide).max(1.0);
            self.value += (target - self.value) / span;
        }
    }
}

/// 多段エンベロープの状態。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Mseg {
    seg: usize,
    from: f32,
    /// 今の区間に入ってからの秒数。
    t: f32,
    pub(in crate::synth::va::engine) value: f32,
    done: bool,
}

impl Mseg {
    pub(in crate::synth::va::engine) const NEW: Mseg = Mseg {
        seg: 0,
        from: 0.0,
        t: 0.0,
        value: 0.0,
        done: true,
    };

    /// 新しい音で 0 から始める。
    pub(in crate::synth::va::engine) fn start(&mut self) {
        *self = Mseg {
            done: false,
            ..Mseg::NEW
        };
    }

    /// 1 サンプル進める。
    pub(in crate::synth::va::engine) fn step(&mut self, pv: ParamView<'_>, sr: f32) {
        if self.done {
            return;
        }
        let level = |i: usize| pv.raw(usize::from(param::MSEG_L1) + i) as f32 / 100.0;
        let secs = |i: usize| pv.raw(usize::from(param::MSEG_T1) + i) as f32 * 0.01;
        let to = level(self.seg);
        let d = secs(self.seg);
        self.t += 1.0 / sr;
        if d <= 0.0 || self.t >= d {
            self.value = to;
            self.from = to;
            self.t = 0.0;
            self.seg += 1;
            if self.seg >= MSEG_SEGS {
                if pv.raw(usize::from(param::MSEG_LOOP)) > 0 {
                    self.seg = 0;
                } else {
                    self.done = true;
                }
            }
        } else {
            self.value = self.from + (to - self.from) * self.t / d;
        }
    }
}

impl Mods {
    /// ステップ（11）・多段エンベロープ（12）を、どれかのスロットがソースに選んでいるか。
    pub(in crate::synth::va::engine) fn source_used(pv: ParamView<'_>, id: usize) -> bool {
        SLOTS
            .iter()
            .any(|s| pv.raw(usize::from(s.src)) as usize == id)
    }
}

/// ステップ変調と多段エンベロープ（MSEG）が読むパラメータ。
pub(in crate::synth::va::engine) struct SeqMods;

impl ReadsParams for SeqMods {
    const USES: &'static [usize] = &[
        id16(param::STEP_N),
        id16(param::STEP_RATE),
        id16(param::STEP_GLIDE),
        id16(param::STP1),
        id16(param::MSEG_L1),
        id16(param::MSEG_T1),
        id16(param::MSEG_LOOP),
        // 名前のない番号（ブロックの先頭からのずれで読む）
        id16(param::STP1) + 1,
        id16(param::STP1) + 2,
        id16(param::STP1) + 3,
        id16(param::STP1) + 4,
        id16(param::STP1) + 5,
        id16(param::STP1) + 6,
        id16(param::STP1) + 7,
        id16(param::STP1) + 8,
        id16(param::STP1) + 9,
        id16(param::STP1) + 10,
        id16(param::STP1) + 11,
        id16(param::STP1) + 12,
        id16(param::STP1) + 13,
        id16(param::STP1) + 14,
        id16(param::STP1) + 15,
        id16(param::MSEG_L1) + 1,
        id16(param::MSEG_L1) + 2,
        id16(param::MSEG_L1) + 3,
        id16(param::MSEG_T1) + 1,
        id16(param::MSEG_T1) + 2,
        id16(param::MSEG_T1) + 3,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> [u32; param::COUNT] {
        let mut p = [0u32; param::COUNT];
        for (i, info) in PARAMS.iter().enumerate() {
            p[i] = info.default;
        }
        p
    }

    #[test]
    fn step_cycles_through_the_values_in_time() {
        let mut p = params();
        p[usize::from(param::STEP_N)] = 4;
        p[usize::from(param::STEP_RATE)] = 4;
        for (i, v) in [100u32, 0, 50, 0].iter().enumerate() {
            p[usize::from(param::STP1) + i] = *v;
        }
        // 120BPM・4 つ×16 分 4 個 = 1 つ 0.5 秒（sr 1000 で 500 サンプル）
        let mut s = StepMod::NEW;
        let mut seen = [0.0f32; 4];
        for n in 0..2000 {
            s.step(ParamView::of::<SeqMods>(&p), 1000.0, 120.0);
            if n % 500 == 250 {
                seen[(n / 500) as usize] = s.value;
            }
        }
        assert_eq!(seen, [1.0, 0.0, 0.5, 0.0]);
    }

    #[test]
    fn glide_moves_toward_the_next_value_without_a_jump() {
        let mut p = params();
        p[usize::from(param::STEP_N)] = 2;
        p[usize::from(param::STEP_RATE)] = 4;
        p[usize::from(param::STP1)] = 100;
        p[usize::from(param::STP1) + 1] = 0;
        p[usize::from(param::STEP_GLIDE)] = 50;
        let mut s = StepMod::NEW;
        let mut prev = 0.0;
        let mut max_jump = 0.0f32;
        for _ in 0..2000 {
            s.step(ParamView::of::<SeqMods>(&p), 1000.0, 120.0);
            max_jump = max_jump.max((s.value - prev).abs());
            prev = s.value;
        }
        assert!(max_jump < 0.05, "{max_jump}");
    }

    #[test]
    fn mseg_walks_the_segments_and_holds_or_loops() {
        let mut p = params();
        for (i, (l, t)) in [(100u32, 10u32), (50, 10), (50, 0), (0, 10)]
            .iter()
            .enumerate()
        {
            p[usize::from(param::MSEG_L1) + i] = *l;
            p[usize::from(param::MSEG_T1) + i] = *t;
        }
        let mut m = Mseg::NEW;
        m.start();
        let mut peak = 0.0f32;
        for _ in 0..350 {
            m.step(ParamView::of::<SeqMods>(&p), 1000.0);
            peak = peak.max(m.value);
        }
        assert!((peak - 1.0).abs() < 1e-3);
        assert_eq!(m.value, 0.0); // 最後の値を保つ
                                  // ループ：保たずにまた上がる
        p[usize::from(param::MSEG_LOOP)] = 1;
        m.start();
        let mut second_peak = false;
        let mut was_low = false;
        for _ in 0..500 {
            m.step(ParamView::of::<SeqMods>(&p), 1000.0);
            if m.value < 0.1 {
                was_low = true;
            }
            if was_low && m.value > 0.9 {
                second_peak = true;
            }
        }
        assert!(second_peak);
    }
}
