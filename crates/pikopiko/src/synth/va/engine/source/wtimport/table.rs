//! 表を作る（倍音 → 段ごとの逆 FFT → 最大値をそろえる → 16 ビット）と、高品質の読み出し
//! （列の位置・エルミート補間・段の間の混ぜ）。

use super::*;

impl ImportedTable {
    /// 取り込みの設定どおりに表を作る（キャッシュは [`cached`]）。
    pub(crate) fn build(a: &WavetableAsset) -> Result<Self, ImportError> {
        let (frame, pcm) = split(a)?;
        let sources = pcm.len() / frame;
        let morph = morph_of(a);
        // 元の列の倍音（モーフの中間の列は、隣り合う 2 列の倍音から作る）
        let hs: Vec<Vec<C>> = (0..sources)
            .map(|f| harmonics(&pcm[f * frame..(f + 1) * frame]))
            .collect();
        // モーフするときだけ、元の列の倍音を振幅と位相にしておく
        let polars: Vec<Vec<(f32, f32)>> = if morph > 1 {
            hs.iter().map(|h| polar(h)).collect()
        } else {
            Vec::new()
        };
        let mut mixed = vec![C::default(); max_harmonic(0) + 1];
        // 組ごとの中間の列の数を決め、元の列の位置（作った列の番号）を求める
        let mut starts = Vec::with_capacity(sources);
        let mut steps = Vec::with_capacity(sources);
        let mut at_frame = 0u32;
        for f in 0..sources {
            starts.push(at_frame);
            let n = if f + 1 < sources
                && morph > 1
                && needs_morph(&hs[f], &hs[f + 1], &polars[f], &polars[f + 1], &mut mixed)
            {
                morph
            } else {
                1
            };
            steps.push(n);
            at_frame += n as u32;
        }
        let frames = at_frame as usize;
        let mut offsets = [0usize; MIPS];
        let mut at = 0;
        for (k, o) in offsets.iter_mut().enumerate() {
            *o = at;
            at += frames * stride(k);
        }
        let mut data = vec![0.0f32; at];
        let mut buf = vec![C::default(); SIZE];
        let mut out = 0;
        for src in 0..sources {
            for step in 0..steps[src] {
                let h: &[C] = if step == 0 {
                    &hs[src]
                } else {
                    let t = step as f32 / steps[src] as f32;
                    morph_harmonics(&polars[src], &polars[src + 1], t, &mut mixed);
                    &mixed
                };
                write_frame(&mut data, &offsets, out, h, &mut buf);
                out += 1;
            }
        }
        debug_assert_eq!(out, frames);
        normalize(&mut data, &offsets, frames, a.norm);
        // 16 ビットへ：表全体の最大値が整数の最大値になる倍率
        let peak = data.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        let scale = if peak > 0.0 {
            peak / i16::MAX as f32
        } else {
            1.0
        };
        let data = data
            .iter()
            .map(|v| {
                (v / scale)
                    .round()
                    .clamp(-(i16::MAX as f32), i16::MAX as f32) as i16
            })
            .collect();
        Ok(ImportedTable {
            frames,
            starts,
            offsets,
            data,
            scale,
        })
    }

    /// 段 `k` の列 `f` の点（前後の写しを除き、倍率を掛けた値）。
    #[cfg(test)]
    pub(super) fn points(&self, k: usize, f: usize) -> Vec<f32> {
        self.data[self.offsets[k] + f * stride(k) + 1..][..mip_size(k)]
            .iter()
            .map(|&v| v as f32 * self.scale)
            .collect()
    }

    /// 列の数。
    #[cfg(test)]
    pub(in crate::synth::va::engine) fn frames(&self) -> usize {
        self.frames
    }

    /// 表が使うメモリ（バイト）。
    pub(in crate::synth::va::engine) fn bytes(&self) -> usize {
        self.data.len() * core::mem::size_of::<i16>()
            + self.starts.len() * core::mem::size_of::<u32>()
    }

    /// 列の位置 `pos`（0〜1）が、作った列のどこか（[`Frames`]）。
    ///
    /// `wt_pos` は元の列の上で決め、その組の中の割合を作った列の番号に直す（中間の列は組によって
    /// あったりなかったりするので、間隔はそろわない）。同じサンプルのユニゾンの声はどれも同じ位置を
    /// 読むので、1 サンプルに 1 回だけ求めて [`read`](Self::read) に渡す。
    pub(in crate::synth::va::engine) fn locate(&self, pos: f32) -> Frames {
        let last = self.frames - 1;
        let last_src = self.starts.len() - 1;
        let p = pos.clamp(0.0, 1.0) * last_src as f32;
        let s = (p as usize).min(last_src);
        let q = if s == last_src {
            last as f32
        } else {
            let (a, b) = (self.starts[s] as f32, self.starts[s + 1] as f32);
            a + (b - a) * (p - s as f32)
        };
        let c0 = (q as usize).min(last);
        let c1 = (c0 + 1).min(last);
        let cf = q - c0 as f32;
        Frames {
            c0,
            c1,
            cf,
            two: cf > 0.0 && c1 != c0,
        }
    }

    /// 列の位置 `at`（[`locate`](Self::locate)）・段の混ぜ方 `blend`（[`mip_blend`]）・位相 `phase`
    /// （0〜1）の値。サンプルの間は 3 次、列の間は直線、段の間は `blend` の割合で混ぜる。
    ///
    /// エルミート補間は 4 点について線形なので、2 つの列の 4 点を先に直線で混ぜてから 1 回だけ補間する
    /// （列ごとに補間してから混ぜるのと同じ値で、計算が少ない）。
    pub(in crate::synth::va::engine) fn read(
        &self,
        at: Frames,
        blend: (usize, f32),
        phase: f32,
    ) -> f32 {
        let Frames { c0, c1, cf, two } = at;
        let ph = phase.rem_euclid(1.0);
        let (k0, w) = blend;
        let at_mip = |k: usize| {
            let size = mip_size(k);
            let mask = size - 1;
            let at = ph * size as f32;
            let i = (at as usize).min(mask);
            let f = at - i as f32;
            // 点 i−1〜i+2 は、前後の写しのおかげで続いた 4 つ（列の頭からの位置 i〜i+3）
            // 4 点をまとめて小数にする（配列のまま変換すると、まとめて計算する命令になりやすい）
            let col = |c: usize| -> [f32; 4] {
                let p = &self.data[self.offsets[k] + c * stride(k) + i..][..4];
                [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32]
            };
            let a = col(c0);
            let y = if two {
                let b = col(c1);
                [
                    a[0] + (b[0] - a[0]) * cf,
                    a[1] + (b[1] - a[1]) * cf,
                    a[2] + (b[2] - a[2]) * cf,
                    a[3] + (b[3] - a[3]) * cf,
                ]
            } else {
                a
            };
            hermite(y[0], y[1], y[2], y[3], f)
        };
        let a = at_mip(k0);
        let v = if w <= 0.0 {
            a
        } else {
            a + (at_mip((k0 + 1).min(MIPS - 1)) - a) * w
        };
        v * self.scale
    }
}

/// 倍音 `h` から列 `f` の全部の段を逆 FFT で作り、`data` に書く（段ごとにナイキストを超える倍音を
/// 切る。前後の写しも書く）。`buf` は作業用（[`SIZE`] 点）。
pub(super) fn write_frame(
    data: &mut [f32],
    offsets: &[usize; MIPS],
    f: usize,
    h: &[C],
    buf: &mut [C],
) {
    for k in 0..MIPS {
        let size = mip_size(k);
        let top = max_harmonic(k).min(size / 2 - 1);
        let x = &mut buf[..size];
        x.iter_mut().for_each(|c| *c = C::default());
        for (i, &c) in h.iter().enumerate().take(top + 1).skip(1) {
            x[i] = c;
            x[size - i] = C {
                re: c.re,
                im: -c.im,
            };
        }
        fft(x, true);
        let dst = &mut data[offsets[k] + f * stride(k)..][..stride(k)];
        for (d, c) in dst[1..=size].iter_mut().zip(x.iter()) {
            *d = c.re;
        }
        // 前後の写し（点 -1 = 最後の点、点 size・size + 1 = 最初の 2 点）
        dst[0] = dst[size];
        dst[size + 1] = dst[1];
        dst[size + 2] = dst[2];
    }
}

/// 最大値を 0.9 にそろえる（`per_frame` なら列ごと、そうでなければ表全体で 1 つの倍率）。
/// 倍率は段 0 の最大値で決め、全部の段に同じ倍率を掛ける（段で音量が変わらないように）。
pub(super) fn normalize(data: &mut [f32], offsets: &[usize; MIPS], frames: usize, per_frame: bool) {
    let peak = |d: &[f32], f: usize| {
        d[offsets[0] + f * stride(0) + 1..][..mip_size(0)]
            .iter()
            .fold(0.0f32, |a, &b| a.max(b.abs()))
    };
    let global = (0..frames).map(|f| peak(data, f)).fold(0.0f32, f32::max);
    for f in 0..frames {
        let p = if per_frame { peak(data, f) } else { global };
        let g = if p > 1e-6 { 0.9 / p } else { 0.0 };
        for (k, &o) in offsets.iter().enumerate() {
            let base = o + f * stride(k);
            data[base..base + stride(k)]
                .iter_mut()
                .for_each(|v| *v *= g);
        }
    }
}

/// 取り込んだ表の中の位置：混ぜる 2 つの列と割合（[`ImportedTable::locate`]）。
#[derive(Clone, Copy)]
pub(in crate::synth::va::engine) struct Frames {
    c0: usize,
    c1: usize,
    cf: f32,
    /// 2 つ目の列を混ぜるか（割合が 0 か、最後の列なら混ぜない）。
    two: bool,
}

/// 4 点のエルミート補間（`y1` と `y2` の間、`f` は 0〜1）。点を通り、傾きもなめらかにつながる。
#[inline]
pub(in crate::synth::va::engine) fn hermite(y0: f32, y1: f32, y2: f32, y3: f32, f: f32) -> f32 {
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * f + c2) * f + c1) * f + y1
}

/// 段の連続値 `x`（段 k の倍音の上限がナイキスト 0.5 / dt に届く所が x = k）。対数を使うので、
/// ユニゾンの声ごとには呼ばず、基準の高さで 1 回求めて `セント / 1200` を足す。
pub(in crate::synth::va::engine) fn mip_x(dt: f32) -> f32 {
    m::ln(max_harmonic(0) as f32 * 2.0 * dt.max(1e-9)) / core::f32::consts::LN_2
}

/// 高品質の読み出しの段：`(使う段, 次の段を混ぜる割合)`。`x` は [`mip_x`]、`dt` は 1 サンプルの位相の進み。
///
/// 使う段は、倍音がナイキストを超えない最も倍音の多い段。境目の手前 1/2 オクターブ（`x` が k−0.5〜k）で、
/// 倍音が 1 オクターブ分少ない次の段を 0 から 1 まで混ぜる。境目を越えると次の段だけになるので、音程を
/// 動かしても倍音はなめらかに減る。混ぜる先は倍音の少ない段なので、折り返し雑音は増えない。
#[inline]
pub(in crate::synth::va::engine) fn mip_blend(x: f32, dt: f32) -> (usize, f32) {
    // x の切り上げ。整数の倍音の上限で境目がわずかにずれるので、折り返す段なら 1 つ上げる
    let mut k0 = (x.ceil().max(0.0) as usize).min(MIPS - 1);
    while k0 < MIPS - 1 && max_harmonic(k0) as f32 > 0.5 / dt {
        k0 += 1;
    }
    if k0 >= MIPS - 1 {
        return (MIPS - 1, 0.0);
    }
    let w = ((x - (k0 as f32 - 0.5)) * 2.0).clamp(0.0, 1.0);
    (k0, w)
}
