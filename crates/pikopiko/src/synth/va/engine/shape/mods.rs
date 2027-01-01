//! 変調：2 つの LFO（`LFOS`・`Mods`。行き先は音程・カットオフ・音量・パン・パルス幅・
//! 2 つ目の発振器の量・FM・母音）と、急な変化を丸める速さ（`Smoothing`）。
//!
//! `VaSynth::run_lfo`（LFO を 1 サンプル進める）もこのファイルの `impl` に置く。

use super::*;

/// マクロのつまみの数（`macro1`〜`macro3`）と、つまみごとの行き先の数（`mcN_dst1`〜`mcN_dst3`）。
pub(in crate::synth::va::engine) const MACROS: usize = 3;
pub(in crate::synth::va::engine) const MACRO_DESTS: usize = 3;

/// 1 サンプルあたりの、なめらかにする係数(`next` で 1 回だけ求める)。
pub(in crate::synth::va::engine) struct Smoothing {
    pub(in crate::synth::va::engine) declick: f32,
    pub(in crate::synth::va::engine) lfo: f32,
    /// 表情（`expr`）の音量の係数を近づける速さ（`EXPR_SLEW_SECS`）。
    pub(in crate::synth::va::engine) expr: f32,
}

/// `lfo_dest`・`lfo2_dest` の値（揺らす先）。
pub(in crate::synth::va::engine) const LFO_PITCH: usize = 0;

pub(in crate::synth::va::engine) const LFO_CUTOFF: usize = 1;

pub(in crate::synth::va::engine) const LFO_VOLUME: usize = 2;

pub(in crate::synth::va::engine) const LFO_PAN: usize = 3;

pub(in crate::synth::va::engine) const LFO_PW: usize = 4;

pub(in crate::synth::va::engine) const LFO_OSC2_MIX: usize = 5;

pub(in crate::synth::va::engine) const LFO_FM: usize = 6;

pub(in crate::synth::va::engine) const LFO_VOWEL: usize = 7;

/// EQ の 1 バンド目の周波数（ワウ）。トラックのエフェクトの EQ が読む（深さ 100 で ±64、
/// `cutoff` と同じ目盛り）。
pub(in crate::synth::va::engine) const LFO_EQ_FREQ: usize = 8;

/// ウェーブテーブルの表の中の位置（`wt_pos`。深さ 100 で ±50）。
pub(in crate::synth::va::engine) const LFO_WT_POS: usize = 9;

/// フィルターの共振 `res`（深さ 100 で ±50）。
pub(in crate::synth::va::engine) const LFO_RES: usize = 10;

/// リバーブへの送り `rev`（深さ 100 で ±50%）。
pub(in crate::synth::va::engine) const LFO_REV: usize = 11;

/// ディレイへの送り `dly`（深さ 100 で ±50%）。
pub(in crate::synth::va::engine) const LFO_DLY: usize = 12;

/// 歪み `tdrive` の量（深さ 100 で ±50）。
pub(in crate::synth::va::engine) const LFO_DRIVE: usize = 13;

/// 2 つ目の発振器の音程（深さ 100 で ±100 セント）。
pub(in crate::synth::va::engine) const LFO_OSC2_PITCH: usize = 14;

/// ハードシンクのときの 2 つ目の発振器の高さの上げ幅 `sync_pitch`（深さ 100 で ±24 半音）。
/// `sync` が 0 のときは効かない。
pub(in crate::synth::va::engine) const LFO_SYNC_PITCH: usize = 15;

/// ノイズの層の量 `noise`（深さ 100 で ±50%）。
pub(in crate::synth::va::engine) const LFO_NOISE: usize = 16;

/// グラニュラーの読む位置 `gr_pos`（深さ 100 で ±50）。
pub(in crate::synth::va::engine) const LFO_GR_POS: usize = 17;

/// グラニュラーの粒の長さ `gr_size`（深さ 100 で 1/2〜2 倍）。
pub(in crate::synth::va::engine) const LFO_GR_SIZE: usize = 18;

/// グラニュラーのかかり具合 `grain`（深さ 100 で ±50）。
pub(in crate::synth::va::engine) const LFO_GRAIN: usize = 19;

/// 揺らす先の数。
pub(in crate::synth::va::engine) const LFO_DESTS: usize = 20;

/// `lfo_dest`・`lfo2_dest` の最大値。
pub(in crate::synth::va::engine) const LFO_DEST_MAX: u32 = LFO_DESTS as u32 - 1;

/// モジュレーションのスロット（`mod1_*`〜`mod4_*`）の数。
pub(in crate::synth::va::engine) const MOD_SLOTS: usize = 4;

/// ソースの番号（`mod*_src`）。0 は「なし」。
pub(in crate::synth::va::engine) mod src {
    pub(in crate::synth::va::engine) const LFO1: usize = 1;
    pub(in crate::synth::va::engine) const LFO2: usize = 2;
    /// 音量のエンベロープの今の大きさ（0〜1）。
    pub(in crate::synth::va::engine) const AMP_ENV: usize = 3;
    /// フィルターのエンベロープ（`fenv` の形、0〜1）。
    pub(in crate::synth::va::engine) const FILTER_ENV: usize = 4;
    /// 強弱（`v`、0〜1）。
    pub(in crate::synth::va::engine) const VELOCITY: usize = 5;
    /// 鍵盤の高さ（C4 が 0、1 オクターブで 0.2、-1〜1 に収める）。
    pub(in crate::synth::va::engine) const KEY: usize = 6;
    /// 音を鳴らすたびに取り直す乱数（-1〜1。シード固定）。
    pub(in crate::synth::va::engine) const RANDOM: usize = 7;
    /// 表情 `expr`（0〜1）。
    pub(in crate::synth::va::engine) const EXPR: usize = 8;
    /// 汎用のエンベロープ 1（`menv1_*`、0〜1）。ポリフォニックでは音ごとに持つ。
    pub(in crate::synth::va::engine) const MENV1: usize = 9;
    /// 汎用のエンベロープ 2（`menv2_*`、0〜1）。ポリフォニックでは音ごとに持つ。
    pub(in crate::synth::va::engine) const MENV2: usize = 10;
    /// ステップ変調（`step_*`・`stp1`〜、0〜1）。曲のテンポに合って回り、ポリフォニックでも効く。
    pub(in crate::synth::va::engine) const STEP: usize = 11;
    /// 多段エンベロープ（`mseg_*`、0〜1）。ポリフォニックでは音ごとに持つ（行き先は音ごとの音程・発振器・フィルター・音量）。
    pub(in crate::synth::va::engine) const MSEG: usize = 12;
}

/// ソースの最大の番号（`mod*_src` の最大値）。
pub(in crate::synth::va::engine) const MOD_SRC_MAX: u32 = 12;

/// ソースの数（0 の「なし」を含む）。
pub(in crate::synth::va::engine) const MOD_SRCS: usize = MOD_SRC_MAX as usize + 1;

/// 1 つのスロットのパラメータの番号。
pub(in crate::synth::va::engine) struct SlotParams {
    pub(in crate::synth::va::engine) src: u16,
    pub(in crate::synth::va::engine) dst: u16,
    pub(in crate::synth::va::engine) amt: u16,
}

/// トラックの 4 つのスロット。
pub(in crate::synth::va::engine) const SLOTS: [SlotParams; MOD_SLOTS] = [
    SlotParams {
        src: param::MOD1_SRC,
        dst: param::MOD1_DST,
        amt: param::MOD1_AMT,
    },
    SlotParams {
        src: param::MOD2_SRC,
        dst: param::MOD2_DST,
        amt: param::MOD2_AMT,
    },
    SlotParams {
        src: param::MOD3_SRC,
        dst: param::MOD3_DST,
        amt: param::MOD3_AMT,
    },
    SlotParams {
        src: param::MOD4_SRC,
        dst: param::MOD4_DST,
        amt: param::MOD4_AMT,
    },
];

/// 1 つの LFO のパラメータの番号。
pub(in crate::synth::va::engine) struct LfoParams {
    pub(in crate::synth::va::engine) wave: u8,
    pub(in crate::synth::va::engine) rate: u8,
    pub(in crate::synth::va::engine) sync: u8,
    pub(in crate::synth::va::engine) depth: u8,
    pub(in crate::synth::va::engine) dest: u8,
    pub(in crate::synth::va::engine) key: u8,
    /// 新しい音の頭から深さを 0 から少しずつ上げる時間（10ms 単位、0 = すぐ全部）。
    pub(in crate::synth::va::engine) fade: u8,
    /// 始める位置（1 周を 100）と、1 回だけの形（256 番以降のパラメータ）。
    pub(in crate::synth::va::engine) phase: u16,
    pub(in crate::synth::va::engine) once: u16,
}

/// トラックの 2 つの LFO（`lfo_*` と `lfo2_*`）。
pub(in crate::synth::va::engine) const LFOS: [LfoParams; 2] = [
    LfoParams {
        wave: param::LFO_WAVE,
        rate: param::LFO_RATE,
        sync: param::LFO_SYNC,
        depth: param::LFO_DEPTH,
        dest: param::LFO_DEST,
        key: param::LFO_KEY,
        fade: param::LFO_FADE,
        phase: param::LFO_PHASE,
        once: param::LFO_ONCE,
    },
    LfoParams {
        wave: param::LFO2_WAVE,
        rate: param::LFO2_RATE,
        sync: param::LFO2_SYNC,
        depth: param::LFO2_DEPTH,
        dest: param::LFO2_DEST,
        key: param::LFO2_KEY,
        fade: param::LFO2_FADE,
        phase: param::LFO2_PHASE,
        once: param::LFO2_ONCE,
    },
];

/// この 1 サンプルの変調（LFO を行き先ごとにまとめたものと、音程・FM のエンベロープ）。
/// 発振器・フィルター・音量・パンがここから読む。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Mods {
    /// 行き先ごとの、深さを掛けた LFO の値の和（LFO 1 つ分で -1〜1）。
    pub(in crate::synth::va::engine) sum: [f32; LFO_DESTS],
    /// LFO が向いている行き先（ビット）。向いていない行き先は計算を省き、音を変えない。
    pub(in crate::synth::va::engine) on: u32,
    /// 音量に掛ける値（音量へ向いた LFO の積）。
    pub(in crate::synth::va::engine) vol: f32,
    /// FM の深さに足す、出だしのエンベロープの分（`fm_env` × 今の大きさ）。
    pub(in crate::synth::va::engine) fm_env: f32,
    /// 新しい音を鳴らしてからの秒数。FM のドリフトのように、時間だけで決まるゆっくりした揺れに使う。
    pub(in crate::synth::va::engine) t: f32,
    /// 標本化周波数（Hz）。加算合成の音域ごとの減衰が、鳴らす高さをヘルツで知るのに使う。
    pub(in crate::synth::va::engine) sr: f32,
    /// 今の音の強さ（音量 `v` を 0〜1 にしたもの。`v15` が 1）。加算合成の `add_vel` が明るさと底打ち音に使う。
    pub(in crate::synth::va::engine) vel: f32,
}

impl Mods {
    pub(in crate::synth::va::engine) const NONE: Mods = Mods {
        sum: [0.0; LFO_DESTS],
        on: 0,
        vol: 1.0,
        fm_env: 0.0,
        t: 0.0,
        sr: 44100.0,
        vel: 1.0,
    };

    /// LFO の今の値（`values`、-1〜1）から作る。深さが 0 の LFO は効かない。
    /// `t` は新しい音を鳴らしてからの秒数で、`lfo_fade`・`lfo2_fade` が 0 でなければ
    /// 深さをその時間かけて 0 から上げる（弦楽器や歌のように、伸ばした音の途中から揺れ始めるビブラート）。
    /// フェードが 0 のときは深さに何も掛けないので、足す前と同じ音になる。
    /// `skip` のビット（1 = LFO1、2 = LFO2）の LFO は足さない（ポリフォニックで音ごとに LFO を持つとき
    /// （`lfo_key` 1）、その LFO は音ごとに [`Mods::add_lfo`] で足すため）。
    // 毎サンプル呼ぶ。呼び出しの分だけ遅くならないよう埋め込む
    #[inline(always)]
    pub(in crate::synth::va::engine) fn new_except(
        pv: ParamView<'_>,
        values: [f32; 2],
        t: f32,
        skip: u8,
    ) -> Mods {
        let mut md = Mods::NONE;
        md.t = t;
        for (n, v) in values.into_iter().enumerate() {
            if skip & (1 << n) == 0 {
                md.add_lfo(pv, n, v, t);
            }
        }
        md
    }

    /// LFO `n`（0 = LFO1、1 = LFO2）の今の値 `v` を、行き先へ深さの分だけ足す。`t` は音を鳴らして
    /// からの秒（`lfo_fade` のかかり始め）。
    #[inline(always)]
    pub(in crate::synth::va::engine) fn add_lfo(
        &mut self,
        pv: ParamView<'_>,
        n: usize,
        v: f32,
        t: f32,
    ) {
        let lp = &LFOS[n];
        let mut depth = pv.raw(lp.depth as usize) as f32 / 100.0;
        if depth <= 0.0 {
            return;
        }
        let fade = pv.raw(lp.fade as usize) as f32 * 0.01;
        if fade > 0.0 && t < fade {
            depth *= t / fade;
        }
        let dest = pv.raw(lp.dest as usize) as usize;
        if dest >= LFO_DESTS {
            return;
        }
        self.on |= 1 << dest;
        self.sum[dest] += v * depth;
        if dest == LFO_VOLUME {
            // 深さ 100% で 0〜1 の間を揺れる(LFO が +1 のとき元の音量)
            self.vol *= 1.0 - depth * (1.0 - v) * 0.5;
        }
    }

    /// ポリフォニックで音ごとに持つ LFO のビット（`lfo_key` が 1 で、深さがあるかスロットのソースに
    /// 選ばれている LFO。1 = LFO1、2 = LFO2）。
    pub(in crate::synth::va::engine) fn per_voice_lfos(pv: ParamView<'_>) -> u8 {
        let mut mask = 0;
        for (n, lp) in LFOS.iter().enumerate() {
            let id = if n == 0 { src::LFO1 } else { src::LFO2 };
            let used = pv.raw(lp.depth as usize) > 0
                || (Mods::slots_used(pv) && Mods::source_used(pv, id));
            if pv.raw(lp.key as usize) > 0 && used {
                mask |= 1 << n;
            }
        }
        mask
    }

    pub(in crate::synth::va::engine) fn has(&self, dest: usize) -> bool {
        self.on & (1 << dest) != 0
    }

    /// スロット（`mod1_*`〜`mod4_*`）が向けた揺れを足す。`values` はソースごとの今の値（添字は
    /// [`src`]、0 は使わない）。ソースが「なし」・深さが 0（パラメータ 100）のスロットは何もしないので、
    /// スロットを使わない曲の音は変わらない。LFO と同じ表の行き先へ、LFO と同じ目盛りで足す
    /// （行き先が音量なら音量に掛ける）。
    pub(in crate::synth::va::engine) fn apply_slots(
        &mut self,
        pv: ParamView<'_>,
        values: &[f32; MOD_SRCS],
    ) {
        for slot in &SLOTS {
            let s = pv.raw(usize::from(slot.src)) as usize;
            if s == 0 || s >= MOD_SRCS {
                continue;
            }
            let amt = (pv.raw(usize::from(slot.amt)) as f32 - 100.0) / 100.0;
            let dest = pv.raw(usize::from(slot.dst)) as usize;
            if amt == 0.0 || dest >= LFO_DESTS {
                continue;
            }
            let v = values[s] * amt;
            self.on |= 1 << dest;
            self.sum[dest] += v;
            if dest == LFO_VOLUME {
                // 1 + 値 を掛ける（深さ -100% でソースが 1 なら無音）
                self.vol *= (1.0 + v).max(0.0);
            }
        }
    }

    /// ソース `id` を選んだスロットだけに、`value` を渡して足す（ポリフォニックで、音ごとに持つソース
    /// （多段エンベロープ）の値を、その音のコピーに足すため）。足し方は [`Mods::apply_slots`] と同じ。
    /// 行き先が音量のスロットが掛けた分の積を返す（音ごとに音量へ掛けるため。なければ 1）。
    pub(in crate::synth::va::engine) fn apply_source(
        &mut self,
        pv: ParamView<'_>,
        id: usize,
        value: f32,
    ) -> f32 {
        let mut vol = 1.0;
        for slot in &SLOTS {
            if pv.raw(usize::from(slot.src)) as usize != id {
                continue;
            }
            let amt = (pv.raw(usize::from(slot.amt)) as f32 - 100.0) / 100.0;
            let dest = pv.raw(usize::from(slot.dst)) as usize;
            if amt == 0.0 || dest >= LFO_DESTS {
                continue;
            }
            let v = value * amt;
            self.on |= 1 << dest;
            self.sum[dest] += v;
            if dest == LFO_VOLUME {
                vol *= (1.0 + v).max(0.0);
            }
        }
        vol
    }

    /// スロットが 1 つでも使われているか（ソースが「なし」でないスロットがあるか）。
    pub(in crate::synth::va::engine) fn slots_used(pv: ParamView<'_>) -> bool {
        SLOTS.iter().any(|s| pv.raw(usize::from(s.src)) > 0)
    }

    /// マクロのつまみ（`macro1`〜`macro3`）のどれかが 0 でないか。
    pub(in crate::synth::va::engine) fn macros_used(pv: ParamView<'_>) -> bool {
        (0..MACROS).any(|k| pv.raw(usize::from(param::MACRO1) + k) > 0)
    }

    /// マクロのつまみを足す：つまみの値（0〜1）× 量を、つまみごとの 3 つの行き先に足す。
    /// 足し方はスロット（[`Mods::apply_slots`]）と同じ（行き先の番号・量の目盛り・音量の掛け方）。
    ///
    /// マクロは、1 つの値で音色を大きく動かす演奏の口（明るさ・荒さなど）。スロットはソースが時間で
    /// 動くのに対し、マクロの値は曲（`%macro1=値,音長`）や使う側のつまみが決める。層（`@layer2` など）
    /// にも同じ値が写るので、層ごとの行き先を 1 つのつまみで動かせる。
    pub(in crate::synth::va::engine) fn apply_macros(&mut self, pv: ParamView<'_>) {
        for k in 0..MACROS {
            let knob = pv.raw(usize::from(param::MACRO1) + k) as f32 / 100.0;
            if knob == 0.0 {
                continue;
            }
            for j in 0..MACRO_DESTS {
                let at = usize::from(param::MC1_DST1) + (k * MACRO_DESTS + j) * 2;
                let dest = pv.raw(at) as usize;
                let amt = (pv.raw(at + 1) as f32 - 100.0) / 100.0;
                if amt == 0.0 || dest >= LFO_DESTS {
                    continue;
                }
                let v = knob * amt;
                self.on |= 1 << dest;
                self.sum[dest] += v;
                if dest == LFO_VOLUME {
                    self.vol *= (1.0 + v).max(0.0);
                }
            }
        }
    }

    /// 汎用のエンベロープ `n`（0 か 1）を、どれかのスロットがソースに選んでいるか。
    /// 選ばれていないエンベロープは進めない（使わない曲で計算しない）。
    pub(in crate::synth::va::engine) fn menv_used(pv: ParamView<'_>, n: usize) -> bool {
        let id = (src::MENV1 + n) as u32;
        SLOTS.iter().any(|s| pv.raw(usize::from(s.src)) == id)
    }
}

impl VaSynth {
    /// LFO `n`（0 か 1）の値が使われるか：深さが 0 でなく、またはどれかのスロットがソースに選んでいる。
    pub(in crate::synth::va::engine) fn lfo_needed(pv: ParamView<'_>, n: usize) -> bool {
        let id = if n == 0 { src::LFO1 } else { src::LFO2 };
        pv.raw(LFOS[n].depth as usize) > 0 || Mods::source_used(pv, id)
    }

    /// LFO を 1 サンプル進め、今の値（-1〜1）を返す。`prev` は前のサンプルの値。
    /// `needed` が偽で値が位相だけで決まる波形なら、値は求めずに `prev` を返す。
    // 毎サンプル呼ぶ内側の関数で、値を 1 つの構造体に包むと呼ぶたびに組み立てるので、引数のまま渡す
    #[allow(clippy::too_many_arguments)]
    pub(in crate::synth::va::engine) fn run_lfo(
        lfo: &mut Lfo,
        prev: f32,
        pv: ParamView<'_>,
        lp: &LfoParams,
        sr: f32,
        bpm: f32,
        k: &Smoothing,
        needed: bool,
    ) -> f32 {
        Self::run_lfo_for(lfo, prev, pv, lp, sr, bpm, k, needed, 1)
    }

    /// LFO を `frames` サンプル（1 以上）進め、最後のサンプルの値を返す。[`VaSynth::run_lfo`] を続けて呼んだ
    /// ときと同じ値・同じ状態になる。値が前の値によらない波形は、途中の値を求めずに位相だけを進める。
    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    pub(in crate::synth::va::engine) fn run_lfo_for(
        lfo: &mut Lfo,
        prev: f32,
        pv: ParamView<'_>,
        lp: &LfoParams,
        sr: f32,
        bpm: f32,
        k: &Smoothing,
        needed: bool,
        frames: usize,
    ) -> f32 {
        let wave = pv.raw(lp.wave as usize);
        let hz = match pv.raw(lp.sync as usize) {
            0 => pv.raw(lp.rate as usize) as f32 * 0.1,
            n => bpm / 60.0 * 4.0 / n as f32,
        };
        let offset = pv.raw(usize::from(lp.phase)) as f32 / 100.0;
        let once = pv.raw(usize::from(lp.once)) > 0;
        if matches!(wave, dsp::lfo_wave::SQUARE | dsp::lfo_wave::RANDOM) {
            // 段差のある波形は、ほんの少し(LFO_SLEW_SECS)なめらかにする(ゲートのプチノイズ対策)
            let mut value = prev;
            for _ in 0..frames {
                let raw = lfo.next(wave, hz, sr, offset, once);
                value += (raw - value) * k.lfo;
            }
            return value;
        }
        for _ in 1..frames {
            lfo.advance(wave, hz, sr, once);
        }
        if needed {
            lfo.next(wave, hz, sr, offset, once)
        } else {
            // 値が使われない（深さが 0 で、スロットのソースにも選ばれていない）正弦・三角・のこぎり波は、
            // 値が位相だけで決まるので、位相を進めるだけにする（使い始めたときの値は同じ）
            lfo.advance(wave, hz, sr, once);
            prev
        }
    }
}

/// 変調（LFO 2 本・スロット 4 本・マクロ 3 つ・汎用のエンベロープの使い方）が読むパラメータ。
pub(in crate::synth::va::engine) struct ModMatrix;

impl ReadsParams for ModMatrix {
    const USES: &'static [usize] = &[
        id8(param::LFO_WAVE),
        id8(param::LFO_RATE),
        id8(param::LFO_SYNC),
        id8(param::LFO_DEPTH),
        id8(param::LFO_DEST),
        id8(param::LFO_KEY),
        id8(param::LFO2_WAVE),
        id8(param::LFO2_RATE),
        id8(param::LFO2_SYNC),
        id8(param::LFO2_DEPTH),
        id8(param::LFO2_DEST),
        id8(param::LFO2_KEY),
        id8(param::LFO_FADE),
        id8(param::LFO2_FADE),
        id16(param::MOD1_SRC),
        id16(param::MOD1_DST),
        id16(param::MOD1_AMT),
        id16(param::MOD2_SRC),
        id16(param::MOD2_DST),
        id16(param::MOD2_AMT),
        id16(param::MOD3_SRC),
        id16(param::MOD3_DST),
        id16(param::MOD3_AMT),
        id16(param::MOD4_SRC),
        id16(param::MOD4_DST),
        id16(param::MOD4_AMT),
        id16(param::MACRO1),
        id16(param::MC1_DST1),
        // 名前のない番号（ブロックの先頭からのずれで読む）
        id16(param::MACRO1) + 1,
        id16(param::MACRO1) + 2,
        id16(param::MC1_DST1) + 1,
        id16(param::MC1_DST1) + 2,
        id16(param::MC1_DST1) + 3,
        id16(param::MC1_DST1) + 4,
        id16(param::MC1_DST1) + 5,
        id16(param::MC1_DST1) + 6,
        id16(param::MC1_DST1) + 7,
        id16(param::MC1_DST1) + 8,
        id16(param::MC1_DST1) + 9,
        id16(param::MC1_DST1) + 10,
        id16(param::MC1_DST1) + 11,
        id16(param::MC1_DST1) + 12,
        id16(param::MC1_DST1) + 13,
        id16(param::MC1_DST1) + 14,
        id16(param::MC1_DST1) + 15,
        id16(param::MC1_DST1) + 16,
        id16(param::MC1_DST1) + 17,
        id16(param::LFO_PHASE),
        id16(param::LFO2_PHASE),
        id16(param::LFO_ONCE),
        id16(param::LFO2_ONCE),
    ];
}
