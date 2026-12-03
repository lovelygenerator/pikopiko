//! 取り込んだウェーブテーブル（`#wavetable スロット "パス"`・`@wavetable 名前 = 波形の名前 …`、
//! `%wt=9 %wt_slot=n`）。
//!
//! ## 何のためにあるか
//!
//! 式から作る組み込みの表（`wavetable.rs`）は 8 種類 × 8 列しかない。1 周期の波形を並べた WAV
//! （よく使われる形式は 1 周期 2048 点、最大 256 列）を取り込めば、音作りの幅が表の数だけ広がる。
//!
//! ## 作り方（曲を読み込むとき。`render` では何もしない）
//!
//! 1. WAV をモノラルの音にし、1 周期の点の数（`clm ` チャンク → `frame=` → 2048）で列に分ける
//!    （最大 [`MAX_FRAMES`] 列、端数は捨てる）。`@wavetable` は `@wave` の 32 点の波形をそのまま列に
//!    する（滑らかに組み直す既定）か、1 点を 64 点に伸ばした 2048 点の階段にする（`lofi`）。32 点の
//!    列は 15 次までの倍音しか持たないので `@wave` の `%wt=8` と同じ形になり、階段は角が作る高い倍音も
//!    持つ（どちらも次の段で、鳴らす高さに合わせて倍音を切る）。
//! 2. 列ごとに倍音（複素数の係数）に分ける。1 周期が 2 の冪なら FFT、そうでなければ倍音ごとに
//!    足し合わせる（遅いが同じ結果）。直流は捨てる。
//! 3. 倍音を 1 オクターブごとに減らした段（ミップマップ、[`MIPS`] 段）を、逆 FFT で作る。段 k は
//!    倍音が `1023 >> k` 次まで、点の数は `2048 >> k`（[`MIN_SIZE`] より下は減らさない）。点を半分に
//!    しても、その段の倍音を表すのに足りるので、1 列のメモリは全部の段で約 2 倍で済む。
//!    `morph=N` なら、2 の後で、直線で混ぜるとやせる組の間にだけ、倍音ごとに混ぜた中間の列を N−1 枚
//!    ずつ作る（スペクトルのモーフ。[`needs_morph`]・[`morph_harmonics`]）。
//! 4. 最大値をそろえる（`norm` なら列ごと、そうでなければ表全体で 1 つの倍率）。最大は 0.9。
//! 5. 16 ビットの整数にする（表全体で 1 つの倍率。メモリを半分にするため。雑音は最大値より約 96dB 下）。
//!
//! ## 読み方（高品質）
//!
//! 組み込みの表の読み方（直線補間・段を 1 つ選ぶ）と違い、サンプルの間を 3 次（エルミート、4 点）で
//! 補間し、段の境目の手前 1/2 オクターブで倍音の少ない次の段へなめらかに移る（[`mip_blend`]）。
//! 2048 点・倍音の多い表で、高い倍音の補間の雑音と、音程を動かしたときの音色の段差を抑えるため。
//! 混ぜる先はいつも倍音の少ない段なので、折り返し雑音は増えない。組み込みの表では差が聞こえなかった
//! ので、この読み方は取り込んだ表だけで使う。
//!
//! ## 約束
//!
//! - 表は中身（バイト列と取り込みの設定）のハッシュで覚えておき、曲を作り直しても同じ WAV なら作り
//!   直さない（[`cached`]）。リアルタイムに編集するときの、`Player` を作り直す時間のため。
//! - 三角関数は `m` だけ（どの機種でも同じ表になる）。
//! - 表を使わない曲には何も足さない（音は変わらない）。

use super::*;
use crate::synth::va::sample::{decode_wav_limited, SampleError};
use crate::synth::{WavetableAsset, WavetableSource};
use std::sync::{Arc, Mutex};

mod cache;
mod extract;
mod source;
mod spectrum;
mod table;
#[cfg(test)]
mod tests;

pub(in crate::synth::va::engine) use cache::*;
use extract::*;
pub(in crate::synth::va::engine) use source::*;
use spectrum::*;
pub(in crate::synth::va::engine) use table::*;

/// 取り込んだ表を置くスロットの数。
pub(in crate::synth::va::engine) const SLOTS: usize = crate::synth::WAVETABLE_SLOTS as usize;
/// 取り込んだ表の 1 周期の点の数（段 0）。
pub(in crate::synth::va::engine) const SIZE: usize = 2048;
/// 列の数の上限。
pub(in crate::synth::va::engine) const MAX_FRAMES: usize = 256;
/// 段の数（段 9 で倍音 1 次まで）。
pub(in crate::synth::va::engine) const MIPS: usize = 10;
/// 段の点の数の下限。
const MIN_SIZE: usize = 64;
/// `frame=` で書ける 1 周期の点の数の範囲。
const FRAME_MIN: usize = 32;
const FRAME_MAX: usize = 4096;

/// 段 `k` の倍音の上限。
const fn max_harmonic(k: usize) -> usize {
    (SIZE / 2 - 1) >> k
}

/// 段 `k` の 1 周期の点の数（2 の冪）。
const fn mip_size(k: usize) -> usize {
    let s = SIZE >> k;
    if s < MIN_SIZE {
        MIN_SIZE
    } else {
        s
    }
}

/// 1 列が全部の段で持つ点の数（前後の写しを含む）。
const fn frame_points() -> usize {
    let mut n = 0;
    let mut k = 0;
    while k < MIPS {
        n += stride(k);
        k += 1;
    }
    n
}

/// 1 列の前後に置く、反対の端の写し（前に 1 点、後ろに 2 点）。読むときの 4 点が、折り返しを
/// 計算せずに 1 つの続いた区間（`[i..i + 4]`）になるように。
const PAD: usize = 3;

/// 段 `k` の 1 列が `data` で占める長さ（点の数と前後の写し）。
const fn stride(k: usize) -> usize {
    mip_size(k) + PAD
}

/// 取り込んだ表。`data` は段ごとに `[列][前の写し 1 点・点・後ろの写し 2 点]` を並べたもの
/// （段 k の頭は `offsets[k]`、列 f の点 j は `offsets[k] + f * stride(k) + 1 + j`）。
///
/// メモリを抑えるため、値は 16 ビットの整数で持ち、表全体で 1 つの倍率 `scale` を掛けて読む
/// （量子化の雑音は最大値より約 96dB 小さい。配られている表の WAV もほとんどが 16 ビット）。
/// 読み出しは点の重み付きの和（線形）なので、倍率は最後に 1 回だけ掛ける。
///
/// スペクトルのモーフ（`morph=N`）の中間の列は、直線で混ぜると音がやせる組の間にだけ作る
/// （[`needs_morph`]）。そのため列の間隔はそろわず、`wt_pos` は「元の列」の上で決め、`starts` で
/// 作った列の番号に直す。
pub(crate) struct ImportedTable {
    /// 作った列の数（元の列と中間の列）。
    frames: usize,
    /// 元の列 s が、作った列の何番目か（長さは元の列の数、増え方は 1 か N）。
    starts: Vec<u32>,
    offsets: [usize; MIPS],
    data: Vec<i16>,
    /// 整数の値に掛ける倍率。
    scale: f32,
}

/// スロットごとの取り込んだ表（音源で 1 つ作り、どのチャンネルも同じものを指す）。
pub(in crate::synth::va::engine) type Slots = [Option<Arc<ImportedTable>>; SLOTS];

/// 取り込めない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ImportError {
    /// WAV として読めない（`#sample` と同じ理由）。
    Wav(SampleError),
    /// 1 周期より短い。
    TooShort { frame: usize },
    /// 列が多すぎる。
    TooManyFrames { frames: usize },
    /// `frame=` の値が範囲の外。
    BadFrame { frame: usize },
    /// `extract=` で、録音のどこからも音の高さを推定できない（無音・ノイズだけ）。
    NoPitch,
}

impl ImportError {
    /// 診断の文（E0605）。
    pub(crate) fn message(&self, path: &str) -> crate::compiler::diagnostic::Message {
        use crate::msg;
        match self {
            ImportError::Wav(e) => match *e {
                SampleError::Unsupported { format, bits } => msg!(
                    "E0605-wav-unsupported",
                    path = path,
                    format = format,
                    bits = bits
                ),
                SampleError::NoChannels => msg!("E0605-wav-no-channels", path = path),
                SampleError::Empty => msg!("E0605-wav-empty", path = path),
                SampleError::BadRate => msg!("E0605-wav-bad-rate", path = path),
                _ => msg!("E0605-wav-not-wav", path = path),
            },
            ImportError::TooShort { frame } => {
                msg!("E0605-too-short", path = path, frame = *frame)
            }
            ImportError::TooManyFrames { frames } => msg!(
                "E0605-too-many-frames",
                path = path,
                frames = *frames,
                max = MAX_FRAMES
            ),
            ImportError::NoPitch => msg!("E0605-extract-no-pitch", path = path),
            ImportError::BadFrame { frame } => msg!(
                "E0605-bad-frame",
                path = path,
                frame = *frame,
                min = FRAME_MIN,
                max = FRAME_MAX
            ),
        }
    }
}
