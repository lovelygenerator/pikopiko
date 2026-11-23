//! センドの尾の見張り：入力が止まったあと、ディレイ・リバーブの中身が聞こえないほど小さくなったら、
//! 状態を 0 に戻してよいと知らせる（`DelayFx`・`ReverbFx` が使う）。
//!
//! # なぜ要るか
//!
//! 残響・エコーの尾は式の上では 0 にならず、一度でも音を送ると、聞こえなくなったあとも毎サンプル
//! 全部を処理し続ける（「一度も音が入っていないあいだ飛ばす」は効かなくなる）。さらに尾は小さく
//! なりすぎると非正規化数の範囲に入り、CPU によっては処理が約 10 倍遅くなる。小さくなりきったら 0 に
//! して、飛ばす側へ戻す。
//!
//! # どう見つけるか
//!
//! 入力が 0 のあいだ、状態の配列（遅延線・くし形・オールパス・フィルターの状態など）を 1 周するのに
//! [`CYCLE_SECS`] かかる速さで、一定の数ずつ読んで絶対値の最大を溜める。1 周して最大が
//! [`TAIL_FLOOR`] 未満なら「全部が敷居値未満」と言える：入力が 0 のあいだ、中身は帰還の利得 1 未満で
//! 小さくなるだけなので、周回の途中で読んだ値は、周回の終わりの本当の値以上だから（利得が 1 以上に
//! なりうるときや、入力が来たときは、周回を捨てて最初からにする）。1 サンプルあたりの費用は一定で、
//! `render()` で確保せず、急に重くなる瞬間もない。
//!
//! 状態の並びは [`Tail::regions`] が、いつも同じ順・同じ長さで返す。

/// これ未満の尾は聞こえないとして 0 にする（2⁻²⁴、約 −144 dB。24 ビットの最下位ビットより小さい）。
pub(crate) const TAIL_FLOOR: f32 = 1.0 / 16_777_216.0;

/// 走査を進める単位（入力が 0 のサンプル数）。
const CHUNK: u32 = 64;

/// 状態の全部を 1 周するのにかける時間（秒）。尾が敷居値を切ってから flush するまでの最長の目安。
const CYCLE_SECS: f32 = 2.0;

/// 尾を持つエフェクト。状態の数値の並びを、いつも同じ順・同じ長さで渡す。
pub(crate) trait Tail {
    /// 状態の数値（遅延線・フィルターの状態など）を、並びを変えずに 1 つずつ `f` に渡す。
    fn regions(&self, f: &mut dyn FnMut(&[f32]));
}

/// 走査の途中経過。
#[derive(Default)]
pub(crate) struct TailWatch {
    /// 前の走査から数えた、入力が 0 のサンプル数。
    count: u32,
    /// 全体の中で、ここまで読んだ位置。
    cursor: usize,
    /// 今回の周回で読んだ絶対値の最大。
    max: f32,
    /// テスト用：見張りを止める（flush しない側）。
    off: bool,
}

impl TailWatch {
    /// 周回を最初からにする（入力が来たとき・尾が増えうるとき）。
    pub(crate) fn reset(&mut self) {
        self.count = 0;
        self.cursor = 0;
        self.max = 0.0;
    }

    /// テスト用：flush しない側にする。
    #[cfg(test)]
    pub(crate) fn disable(&mut self) {
        self.off = true;
    }

    /// 入力が 0 のサンプルごとに呼ぶ。1 周して全部が敷居値未満だったときだけ `true`
    /// （呼んだ側が状態を 0 にする）。
    pub(crate) fn tick<T: Tail>(&mut self, fx: &T, sample_rate: f32) -> bool {
        self.count += 1;
        if self.count < CHUNK {
            return false;
        }
        self.count = 0;
        let mut total = 0usize;
        fx.regions(&mut |r| total += r.len());
        let budget = ((total as f32 * CHUNK as f32) / (CYCLE_SECS * sample_rate.max(1.0))).ceil()
            as usize
            + 1;
        let start = self.cursor;
        let mut max = self.max;
        let mut left = budget;
        let mut pos = 0usize;
        fx.regions(&mut |r| {
            let end = pos + r.len();
            if left > 0 && end > start {
                let from = start.max(pos) - pos;
                let n = (r.len() - from).min(left);
                max = r[from..from + n].iter().fold(max, |m, &v| m.max(v.abs()));
                left -= n;
            }
            pos = end;
        });
        self.cursor = start + (budget - left);
        self.max = max;
        if self.cursor < total {
            return false;
        }
        let quiet = self.max < TAIL_FLOOR;
        self.cursor = 0;
        self.max = 0.0;
        quiet && !self.off
    }
}
