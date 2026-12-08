//! 出力の見張り口（メーター・波形・音の流れ）。ミキサーが最後に出す音を、画面側が読めるようにする。
//!
//! なぜ必要か：エディタのメーター・オシロスコープ・ステレオ表示・ラウドネスは、曲ごとではなく
//! 「実際に出た音」を見たい。オーディオスレッドが書く側、画面のスレッドが読む側で、間はアトミック
//! だけ（ロックも確保もしない）。
//!
//! - **ピーク**：直近に読んでから出た最大の絶対値（左右）。読むと 0 に戻る（`take_peak`）。
//!   非負の `f32` はビット列の大小が値の大小と同じなので、`fetch_max` で更新する。
//! - **波形**：左右それぞれの最新のサンプルの輪（[`STREAM_LEN`] サンプル）。最新の [`SCOPE_LEN`]
//!   サンプルまでを、そのまま（`scope_stereo`）か左右の平均（`scope`）で読める。読み書きは同期しない
//!   ので、書いている最中の境目は数サンプルずれうる。表示用で、音には影響しない。
//! - **音の流れ**：これまでに書いたサンプルの通し番号（カーソル）から先を、取りこぼさず順に読める
//!   （`read_since`）。ラウドネスのように、全サンプルを 1 回ずつ見る計算のため。読む側が遅れて輪の
//!   長さを超えたぶんは、読めなかった数（`missed`）として返す。
//!
//! 値は「全体の音量と ±1 への収め」の後（実際に機器へ渡す音）。出力の EQ・全体の音量も含む。

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// 波形（`scope`・`scope_stereo`）で一度に読める最大のサンプル数。2 のべき乗。
pub const SCOPE_LEN: usize = 2048;

/// 輪の長さ（サンプル数）。2 のべき乗。音の流れ（`read_since`）で遅れて読んでも取りこぼさない長さ
/// （48kHz で約 340 ミリ秒）。
pub const STREAM_LEN: usize = 16384;

/// 書いている途中のブロックに追い越されないよう、音の流れで遡って読むのを控えるサンプル数。
/// オーディオのブロックの長さ（多くは 2048 以下）より大きくしておく。
const GUARD: usize = 4096;

/// 音の流れを読んだ結果（[`MixerHandle::read_since`](super::MixerHandle::read_since)）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TapRead {
    /// 読めたサンプル数（`left`・`right` の先頭から、古い順）。
    pub frames: usize,
    /// 次に読むときの `since`。
    pub next: u64,
    /// 読む側が遅れて、輪から消えてしまい読めなかったサンプル数。
    pub missed: u64,
}

/// オーディオスレッドと画面のスレッドで共有する、メーターと波形。
pub(super) struct Tap {
    /// 左右のピークの `f32::to_bits`（非負）。
    peak: [AtomicU32; 2],
    /// 左右の輪（`f32::to_bits`）。
    left: Vec<AtomicU32>,
    right: Vec<AtomicU32>,
    /// これまでに書いたサンプルの総数（輪の書き位置は `% STREAM_LEN`）。
    written: AtomicU64,
}

impl Tap {
    pub(super) fn new() -> Self {
        let ring = || (0..STREAM_LEN).map(|_| AtomicU32::new(0)).collect();
        Self {
            peak: [AtomicU32::new(0), AtomicU32::new(0)],
            left: ring(),
            right: ring(),
            written: AtomicU64::new(0),
        }
    }

    /// 出した 1 ブロックを記録する（オーディオスレッド。確保しない）。
    pub(super) fn record(&self, block: &[[f32; 2]]) {
        let (mut l, mut r) = (0.0f32, 0.0f32);
        let mut w = self.written.load(Ordering::Relaxed);
        for f in block {
            l = l.max(f[0].abs());
            r = r.max(f[1].abs());
            let i = (w as usize) & (STREAM_LEN - 1);
            self.left[i].store(f[0].to_bits(), Ordering::Relaxed);
            self.right[i].store(f[1].to_bits(), Ordering::Relaxed);
            w += 1;
        }
        self.peak[0].fetch_max(l.to_bits(), Ordering::Relaxed);
        self.peak[1].fetch_max(r.to_bits(), Ordering::Relaxed);
        self.written.store(w, Ordering::Release);
    }

    pub(super) fn take_peak(&self) -> [f32; 2] {
        [
            f32::from_bits(self.peak[0].swap(0, Ordering::Relaxed)),
            f32::from_bits(self.peak[1].swap(0, Ordering::Relaxed)),
        ]
    }

    /// 輪の位置 `pos`（通し番号）の左右の値。
    fn at(&self, pos: u64) -> (f32, f32) {
        let i = (pos as usize) & (STREAM_LEN - 1);
        (
            f32::from_bits(self.left[i].load(Ordering::Relaxed)),
            f32::from_bits(self.right[i].load(Ordering::Relaxed)),
        )
    }

    /// 最新の `out.len()` サンプルの左右の平均を古い順に入れる（長さは [`SCOPE_LEN`] まで。超えた分は 0）。
    /// まだ足りないときは、前を 0 で埋める。
    pub(super) fn scope(&self, out: &mut [f32]) {
        let w = self.written.load(Ordering::Acquire);
        let n = out.len().min(SCOPE_LEN);
        let (pad, body) = out.split_at_mut(out.len() - n);
        pad.fill(0.0);
        for (i, o) in body.iter_mut().enumerate() {
            let back = (n - i) as u64;
            *o = if w >= back {
                let (l, r) = self.at(w - back);
                (l + r) * 0.5
            } else {
                0.0
            };
        }
    }

    /// 最新のサンプルを、左右別に古い順に入れる。長さは短いほうに合わせ、[`SCOPE_LEN`] まで
    /// （超えた分とまだ出ていない分は 0）。
    pub(super) fn scope_stereo(&self, left: &mut [f32], right: &mut [f32]) {
        let w = self.written.load(Ordering::Acquire);
        let len = left.len().min(right.len());
        let n = len.min(SCOPE_LEN);
        for o in [&mut left[..], &mut right[..]] {
            o.fill(0.0);
        }
        for i in 0..n {
            let back = (n - i) as u64;
            if w >= back {
                let (l, r) = self.at(w - back);
                left[i] = l;
                right[i] = r;
            }
        }
        // 長い側の余り（短い側の長さより後ろ）は 0 のまま
    }

    /// いまの書き位置（通し番号）。ここから先を `read_since` で読めば、これから出る音を順に取れる。
    pub(super) fn cursor(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// 通し番号 `since` から先のサンプルを、左右別に古い順に入れる。`left`・`right` の短いほうの
    /// 長さまで読む。`since` が輪から消えるほど古いときは、読める一番古い所まで進める（飛ばした数を
    /// `missed` に入れる）。`since` が新しすぎる（まだ書いていない）ときは何も読まない。
    pub(super) fn read_since(&self, since: u64, left: &mut [f32], right: &mut [f32]) -> TapRead {
        let w = self.written.load(Ordering::Acquire);
        let oldest = w.saturating_sub((STREAM_LEN - GUARD) as u64);
        let start = since.max(oldest);
        let missed = start - since;
        if start >= w {
            // まだ書いていない（読む側が追いついている）。次はいまの書き位置から
            return TapRead {
                frames: 0,
                next: w,
                missed: 0,
            };
        }
        let n = ((w - start) as usize).min(left.len()).min(right.len());
        for i in 0..n {
            let (l, r) = self.at(start + i as u64);
            left[i] = l;
            right[i] = r;
        }
        TapRead {
            frames: n,
            next: start + n as u64,
            missed,
        }
    }
}
