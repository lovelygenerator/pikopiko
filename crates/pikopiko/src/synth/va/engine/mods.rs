//! 変調：2 つの LFO（`LFOS`・`Mods`。行き先は音程・カットオフ・音量・パン・パルス幅・
//! 2 つ目の発振器の量・FM・母音）と、急な変化を丸める速さ（`Smoothing`）。
//!
//! `VaSynth::run_lfo`（LFO を 1 サンプル進める）もこのファイルの `impl` に置く。

use super::*;

/// 1 サンプルあたりの、なめらかにする係数(`next` で 1 回だけ求める)。
pub(super) struct Smoothing {
    pub(super) declick: f32,
    pub(super) lfo: f32,
    /// 表情（`expr`）の音量の係数を近づける速さ（`EXPR_SLEW_SECS`）。
    pub(super) expr: f32,
}

/// `lfo_dest`・`lfo2_dest` の値（揺らす先）。
pub(super) const LFO_PITCH: usize = 0;

pub(super) const LFO_CUTOFF: usize = 1;

pub(super) const LFO_VOLUME: usize = 2;

pub(super) const LFO_PAN: usize = 3;

pub(super) const LFO_PW: usize = 4;

pub(super) const LFO_OSC2_MIX: usize = 5;

pub(super) const LFO_FM: usize = 6;

pub(super) const LFO_VOWEL: usize = 7;

/// EQ の 1 バンド目の周波数（ワウ）。トラックのエフェクトの EQ が読む（深さ 100 で ±64、
/// `cutoff` と同じ目盛り）。
pub(super) const LFO_EQ_FREQ: usize = 8;

/// ウェーブテーブルの表の中の位置（`wt_pos`。深さ 100 で ±50）。
pub(super) const LFO_WT_POS: usize = 9;

/// フィルターの共振 `res`（深さ 100 で ±50）。
pub(super) const LFO_RES: usize = 10;

/// リバーブへの送り `rev`（深さ 100 で ±50%）。
pub(super) const LFO_REV: usize = 11;

/// ディレイへの送り `dly`（深さ 100 で ±50%）。
pub(super) const LFO_DLY: usize = 12;

/// 歪み `tdrive` の量（深さ 100 で ±50）。
pub(super) const LFO_DRIVE: usize = 13;

/// 2 つ目の発振器の音程（深さ 100 で ±100 セント）。
pub(super) const LFO_OSC2_PITCH: usize = 14;

/// ハードシンクのときの 2 つ目の発振器の高さの上げ幅 `sync_pitch`（深さ 100 で ±24 半音）。
/// `sync` が 0 のときは効かない。
pub(super) const LFO_SYNC_PITCH: usize = 15;

/// ノイズの層の量 `noise`（深さ 100 で ±50%）。
pub(super) const LFO_NOISE: usize = 16;

/// 揺らす先の数。
pub(super) const LFO_DESTS: usize = 17;

/// `lfo_dest`・`lfo2_dest` の最大値。
pub(super) const LFO_DEST_MAX: u32 = LFO_DESTS as u32 - 1;

/// モジュレーションのスロット（`mod1_*`〜`mod4_*`）の数。
pub(super) const MOD_SLOTS: usize = 4;

/// ソースの番号（`mod*_src`）。0 は「なし」。
pub(super) mod src {
    pub(in super::super) const LFO1: usize = 1;
    pub(in super::super) const LFO2: usize = 2;
    /// 音量のエンベロープの今の大きさ（0〜1）。
    pub(in super::super) const AMP_ENV: usize = 3;
    /// フィルターのエンベロープ（`fenv` の形、0〜1）。
    pub(in super::super) const FILTER_ENV: usize = 4;
    /// 強弱（`v`、0〜1）。
    pub(in super::super) const VELOCITY: usize = 5;
    /// 鍵盤の高さ（C4 が 0、1 オクターブで 0.2、-1〜1 に収める）。
    pub(in super::super) const KEY: usize = 6;
    /// 音を鳴らすたびに取り直す乱数（-1〜1。シード固定）。
    pub(in super::super) const RANDOM: usize = 7;
    /// 表情 `expr`（0〜1）。
    pub(in super::super) const EXPR: usize = 8;
    /// 汎用のエンベロープ 1（`menv1_*`、0〜1）。ポリフォニックでは 0。
    pub(in super::super) const MENV1: usize = 9;
    /// 汎用のエンベロープ 2（`menv2_*`、0〜1）。ポリフォニックでは 0。
    pub(in super::super) const MENV2: usize = 10;
    /// ステップ変調（`step_*`・`stp1`〜、0〜1）。曲のテンポに合って回り、ポリフォニックでも効く。
    pub(in super::super) const STEP: usize = 11;
    /// 多段エンベロープ（`mseg_*`、0〜1）。ポリフォニックでは音ごとに持つ（行き先は音ごとの音程・発振器・フィルター・音量）。
    pub(in super::super) const MSEG: usize = 12;
}

/// ソースの最大の番号（`mod*_src` の最大値）。
pub(super) const MOD_SRC_MAX: u32 = 12;

/// ソースの数（0 の「なし」を含む）。
pub(super) const MOD_SRCS: usize = MOD_SRC_MAX as usize + 1;

/// 1 つのスロットのパラメータの番号。
pub(super) struct SlotParams {
    pub(super) src: u16,
    pub(super) dst: u16,
    pub(super) amt: u16,
}

/// トラックの 4 つのスロット。
pub(super) const SLOTS: [SlotParams; MOD_SLOTS] = [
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
pub(super) struct LfoParams {
    pub(super) wave: u8,
    pub(super) rate: u8,
    pub(super) sync: u8,
    pub(super) depth: u8,
    pub(super) dest: u8,
    pub(super) key: u8,
    /// 新しい音の頭から深さを 0 から少しずつ上げる時間（10ms 単位、0 = すぐ全部）。
    pub(super) fade: u8,
}

/// トラックの 2 つの LFO（`lfo_*` と `lfo2_*`）。
pub(super) const LFOS: [LfoParams; 2] = [
    LfoParams {
        wave: param::LFO_WAVE,
        rate: param::LFO_RATE,
        sync: param::LFO_SYNC,
        depth: param::LFO_DEPTH,
        dest: param::LFO_DEST,
        key: param::LFO_KEY,
        fade: param::LFO_FADE,
    },
    LfoParams {
        wave: param::LFO2_WAVE,
        rate: param::LFO2_RATE,
        sync: param::LFO2_SYNC,
        depth: param::LFO2_DEPTH,
        dest: param::LFO2_DEST,
        key: param::LFO2_KEY,
        fade: param::LFO2_FADE,
    },
];

/// この 1 サンプルの変調（LFO を行き先ごとにまとめたものと、音程・FM のエンベロープ）。
/// 発振器・フィルター・音量・パンがここから読む。
#[derive(Clone, Copy)]
pub(super) struct Mods {
    /// 行き先ごとの、深さを掛けた LFO の値の和（LFO 1 つ分で -1〜1）。
    pub(super) sum: [f32; LFO_DESTS],
    /// LFO が向いている行き先（ビット）。向いていない行き先は計算を省き、音を変えない。
    pub(super) on: u32,
    /// 音量に掛ける値（音量へ向いた LFO の積）。
    pub(super) vol: f32,
    /// FM の深さに足す、出だしのエンベロープの分（`fm_env` × 今の大きさ）。
    pub(super) fm_env: f32,
    /// 新しい音を鳴らしてからの秒数。FM のドリフトのように、時間だけで決まるゆっくりした揺れに使う。
    pub(super) t: f32,
    /// 標本化周波数（Hz）。加算合成の音域ごとの減衰が、鳴らす高さをヘルツで知るのに使う。
    pub(super) sr: f32,
    /// 今の音の強さ（音量 `v` を 0〜1 にしたもの。`v15` が 1）。加算合成の `add_vel` が明るさと底打ち音に使う。
    pub(super) vel: f32,
}

impl Mods {
    pub(super) const NONE: Mods = Mods {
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
    pub(super) fn new(params: &[u32; param::COUNT], values: [f32; 2], t: f32) -> Mods {
        let mut md = Mods::NONE;
        md.t = t;
        for (lp, v) in LFOS.iter().zip(values) {
            let mut depth = params[lp.depth as usize] as f32 / 100.0;
            if depth <= 0.0 {
                continue;
            }
            let fade = params[lp.fade as usize] as f32 * 0.01;
            if fade > 0.0 && t < fade {
                depth *= t / fade;
            }
            let dest = params[lp.dest as usize] as usize;
            if dest >= LFO_DESTS {
                continue;
            }
            md.on |= 1 << dest;
            md.sum[dest] += v * depth;
            if dest == LFO_VOLUME {
                // 深さ 100% で 0〜1 の間を揺れる(LFO が +1 のとき元の音量)
                md.vol *= 1.0 - depth * (1.0 - v) * 0.5;
            }
        }
        md
    }

    pub(super) fn has(&self, dest: usize) -> bool {
        self.on & (1 << dest) != 0
    }

    /// スロット（`mod1_*`〜`mod4_*`）が向けた揺れを足す。`values` はソースごとの今の値（添字は
    /// [`src`]、0 は使わない）。ソースが「なし」・深さが 0（パラメータ 100）のスロットは何もしないので、
    /// スロットを使わない曲の音は変わらない。LFO と同じ表の行き先へ、LFO と同じ目盛りで足す
    /// （行き先が音量なら音量に掛ける）。
    pub(super) fn apply_slots(&mut self, params: &[u32; param::COUNT], values: &[f32; MOD_SRCS]) {
        for slot in &SLOTS {
            let s = params[usize::from(slot.src)] as usize;
            if s == 0 || s >= MOD_SRCS {
                continue;
            }
            let amt = (params[usize::from(slot.amt)] as f32 - 100.0) / 100.0;
            let dest = params[usize::from(slot.dst)] as usize;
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
    pub(super) fn apply_source(
        &mut self,
        params: &[u32; param::COUNT],
        id: usize,
        value: f32,
    ) -> f32 {
        let mut vol = 1.0;
        for slot in &SLOTS {
            if params[usize::from(slot.src)] as usize != id {
                continue;
            }
            let amt = (params[usize::from(slot.amt)] as f32 - 100.0) / 100.0;
            let dest = params[usize::from(slot.dst)] as usize;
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
    pub(super) fn slots_used(params: &[u32; param::COUNT]) -> bool {
        SLOTS.iter().any(|s| params[usize::from(s.src)] > 0)
    }

    /// 汎用のエンベロープ `n`（0 か 1）を、どれかのスロットがソースに選んでいるか。
    /// 選ばれていないエンベロープは進めない（使わない曲で計算しない）。
    pub(super) fn menv_used(params: &[u32; param::COUNT], n: usize) -> bool {
        let id = (src::MENV1 + n) as u32;
        SLOTS.iter().any(|s| params[usize::from(s.src)] == id)
    }
}

impl VaSynth {
    /// LFO `n`（0 か 1）の値が使われるか：深さが 0 でなく、またはどれかのスロットがソースに選んでいる。
    pub(super) fn lfo_needed(params: &[u32; param::COUNT], n: usize) -> bool {
        let id = if n == 0 { src::LFO1 } else { src::LFO2 };
        params[LFOS[n].depth as usize] > 0 || Mods::source_used(params, id)
    }

    /// LFO を 1 サンプル進め、今の値（-1〜1）を返す。`prev` は前のサンプルの値。
    /// `needed` が偽で値が位相だけで決まる波形なら、値は求めずに `prev` を返す。
    // 毎サンプル呼ぶ内側の関数で、値を 1 つの構造体に包むと呼ぶたびに組み立てるので、引数のまま渡す
    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_lfo(
        lfo: &mut Lfo,
        prev: f32,
        params: &[u32; param::COUNT],
        lp: &LfoParams,
        sr: f32,
        bpm: f32,
        k: &Smoothing,
        needed: bool,
    ) -> f32 {
        let wave = params[lp.wave as usize];
        let hz = match params[lp.sync as usize] {
            0 => params[lp.rate as usize] as f32 * 0.1,
            n => bpm / 60.0 * 4.0 / n as f32,
        };
        if !needed && !matches!(wave, dsp::lfo_wave::SQUARE | dsp::lfo_wave::RANDOM) {
            // 値が使われない（深さが 0 で、スロットのソースにも選ばれていない）正弦・三角・のこぎり波は、
            // 値が位相だけで決まるので、位相を進めるだけにする（使い始めたときの値は同じ）
            lfo.advance(wave, hz, sr);
            return prev;
        }
        let raw = lfo.next(wave, hz, sr);
        if matches!(wave, dsp::lfo_wave::SQUARE | dsp::lfo_wave::RANDOM) {
            // 段差のある波形は、ほんの少し(LFO_SLEW_SECS)なめらかにする(ゲートのプチノイズ対策)
            prev + (raw - prev) * k.lfo
        } else {
            raw
        }
    }
}
