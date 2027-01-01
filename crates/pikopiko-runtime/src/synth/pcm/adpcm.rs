//! 4 ビットの ADPCM（IMA 方式）。録音を半分の大きさで持つための符号化と、鳴らすときの復号。
//!
//! 何のためにあるか：マイコンのフラッシュに置く録音を小さくするため（8 ビットの PCM の半分）。
//! 一般的な IMA 方式（89 段の刻みの表と、段の増減の表）にそろえ、整数だけで計算する。符号化（PC の
//! 本体が `#sample` の WAV から作る）も同じ [`decode`] で予測を進めるので、戻した値は符号化の側と一致する。

/// 刻みの表（段 0〜88）。
pub const STEPS: [u16; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// 4 ビットの値（下の 3 ビット）で段を増減する表。
const INDEX: [i8; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// 段の最大。
pub const MAX_INDEX: u8 = 88;

/// 復号の状態：予測値（16 ビット）と刻みの段（0〜88）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct State {
    pub pred: i16,
    pub index: u8,
}

/// 4 ビットの値 `nibble` を 1 つ戻し、状態を進める。戻した値（= 新しい予測値）を返す。
pub fn decode(st: &mut State, nibble: u8) -> i16 {
    let step = i32::from(STEPS[usize::from(st.index.min(MAX_INDEX))]);
    let mut diff = step >> 3;
    if nibble & 4 != 0 {
        diff += step;
    }
    if nibble & 2 != 0 {
        diff += step >> 1;
    }
    if nibble & 1 != 0 {
        diff += step >> 2;
    }
    let pred = if nibble & 8 != 0 {
        i32::from(st.pred) - diff
    } else {
        i32::from(st.pred) + diff
    };
    st.pred = pred.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
    let index = i32::from(st.index) + i32::from(INDEX[usize::from(nibble & 7)]);
    st.index = index.clamp(0, i32::from(MAX_INDEX)) as u8;
    st.pred
}

/// 値 `x` を 4 ビットにする（今の状態からの差を刻みで量子化し、[`decode`] と同じく状態を進める）。
pub fn encode(st: &mut State, x: i16) -> u8 {
    let step = i32::from(STEPS[usize::from(st.index.min(MAX_INDEX))]);
    let mut diff = i32::from(x) - i32::from(st.pred);
    let mut nibble = 0u8;
    if diff < 0 {
        nibble = 8;
        diff = -diff;
    }
    if diff >= step {
        nibble |= 4;
        diff -= step;
    }
    if diff >= step >> 1 {
        nibble |= 2;
        diff -= step >> 1;
    }
    if diff >= step >> 2 {
        nibble |= 1;
    }
    decode(st, nibble);
    nibble
}

/// 値の並び `xs` を符号化するときの、始まりの状態を選ぶ：予測値は最初の値の 1 つ前の値として 0 から
/// 始め、段は頭の 32 個を符号化したときの誤差（二乗の和）が最も小さいもの。録音の頭の大きな音
/// （ドラムの打撃）に、刻みが小さいまま追いつけず鈍る（一般的な ADPCM の弱点）のを避ける。
pub fn pick_start(xs: &[i16]) -> State {
    let head = &xs[..xs.len().min(32)];
    let mut best = (u64::MAX, State::default());
    for index in 0..=MAX_INDEX {
        let start = State { pred: 0, index };
        let mut st = start;
        let mut err = 0u64;
        for &x in head {
            encode(&mut st, x);
            let d = i64::from(x) - i64::from(st.pred);
            err += (d * d) as u64;
        }
        if err < best.0 {
            best = (err, start);
        }
    }
    best.1
}

/// 中身のバイト列 `data` の `k` 番目の 4 ビットの値（1 バイトに下の 4 ビットから 2 つ）。
pub fn nibble(data: &[u8], k: usize) -> u8 {
    data.get(k / 2)
        .map_or(0, |&b| if k % 2 == 0 { b & 15 } else { b >> 4 })
}
