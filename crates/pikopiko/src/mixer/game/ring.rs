//! A fixed-size stereo frame queue between the code that makes sound and the code that plays it, for single-threaded hosts such as the web.
//!
//! 音を作る側と鳴らす側の間に置く、大きさの決まったステレオのフレームの待ち行列。
//!
//! # 何のためにあるか
//!
//! ブラウザで自分の wasm（ゲームのランタイムと一緒）に pikopiko を組み込むと、[`Mixer`] はゲームと
//! 同じメインスレッド（または Worker）にあり、音を鳴らす AudioWorklet は別のスレッドにある。ゲームは
//! 1 フレームごと（60fps・48kHz なら 800 フレーム）にまとめて音を作り、worklet は 128 フレームずつ
//! 引くので、作る単位と渡す単位が合わない。この型は作った音を溜めておき、渡す側の都合のよい長さで
//! 取り出せるようにする。
//!
//! - [`FrameRing::top_up`] で「溜まっている量が目標に届くまで」[`Mixer::process_stereo`] で作る。
//!   作りすぎも足りなさも、溜まっている量で判断できる。
//! - [`FrameRing::pop_planar`]・[`FrameRing::pop_interleaved`] で、Web Audio の形（左右別の
//!   `Float32Array`）や交互に並べた形で取り出す。足りないときは残りを無音で埋め、取り出せた数を返す。
//!
//! # 約束
//!
//! - 作るとき（[`FrameRing::new`]）に 1 回だけ確保し、溜める・取り出すときはメモリを確保しない
//!   （ゲームのループやオーディオのコールバックから毎回呼んでよい）。
//! - スレッドをまたいで共有する仕組みは持たない（`&mut self` で使う 1 スレッドの部品）。スレッドを
//!   またぐのは JS の側（`postMessage` か `SharedArrayBuffer`）で、使い方は取扱説明書の
//!   「自分の wasm から AudioWorklet で鳴らす」にある。
//! - 単位はフレーム（左右 1 組）。値は [`Mixer`] が出したまま（±1 に収めた後）で、手を加えない。

use super::Mixer;

/// A fixed-capacity queue of stereo frames filled from a [`Mixer`] and drained in whatever block size the player wants.
///
/// [`Mixer`] で作った音を溜め、鳴らす側の好きな長さで取り出す、大きさの決まったステレオの待ち行列。
///
/// ```
/// use pikopiko::mixer::{mixer, FrameRing};
///
/// let (_handle, mut mixer) = mixer(48_000);
/// let mut ring = FrameRing::new(4_096);
///
/// // ゲームの 1 フレームごとに：溜まっている量が 2,048 フレーム（約 43ms）に届くまで作る
/// ring.top_up(&mut mixer, 2_048);
/// assert_eq!(ring.len(), 2_048);
///
/// // 鳴らす側へ渡す：128 フレームずつ左右別に取り出す
/// let (mut l, mut r) = ([0.0f32; 128], [0.0f32; 128]);
/// assert_eq!(ring.pop_planar(&mut l, &mut r), 128);
/// assert_eq!(ring.len(), 1_920);
/// ```
pub struct FrameRing {
    buf: Box<[[f32; 2]]>,
    /// 次に取り出す位置。
    read: usize,
    /// 溜まっているフレームの数。
    len: usize,
}

impl FrameRing {
    /// Makes an empty queue that can hold `capacity` frames. This is the only allocation.
    ///
    /// `capacity` フレームまで溜められる空の待ち行列を作る。確保するのはここだけ。`capacity` が 0 なら
    /// 1 にする（何も溜められない待ち行列は使い道がないため）。目安は「worklet へ渡すまでに溜めたい
    /// 長さ」の 2 倍ほど（48kHz で 4,096 なら約 85ms）。
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(1);
        Self {
            buf: vec![[0.0, 0.0]; capacity].into_boxed_slice(),
            read: 0,
            len: 0,
        }
    }

    /// The most frames the queue can hold.
    ///
    /// 溜められるフレームの数の上限。
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Frames waiting to be taken.
    ///
    /// 溜まっていて、まだ取り出していないフレームの数。
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether nothing is waiting.
    ///
    /// 何も溜まっていないか。
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Frames that can still be added.
    ///
    /// あと何フレーム溜められるか。
    pub fn free(&self) -> usize {
        self.buf.len() - self.len
    }

    /// Drops everything waiting (for example after a pause, so that old sound is not played late).
    ///
    /// 溜まっている音を捨てる（一時停止の後などに、古い音を遅れて鳴らさないため）。
    pub fn clear(&mut self) {
        self.read = 0;
        self.len = 0;
    }

    /// Makes up to `frames` new frames with [`Mixer::process_stereo`] and adds them. Returns how many were made.
    ///
    /// [`Mixer::process_stereo`] で `frames` フレームまで作って溜める。空きが足りなければ空きの分だけ
    /// 作る。作った数を返す。曲は作った分だけ進むので、作りすぎると鳴るまでの遅れが増える。
    pub fn fill_from(&mut self, mixer: &mut Mixer, frames: usize) -> usize {
        let n = frames.min(self.free());
        let cap = self.buf.len();
        let start = (self.read + self.len) % cap;
        // 空きは最大で 2 つの続いた区間（末尾まで・先頭から）になる
        let first = n.min(cap - start);
        mixer.process_stereo(&mut self.buf[start..start + first]);
        if n > first {
            mixer.process_stereo(&mut self.buf[..n - first]);
        }
        self.len += n;
        n
    }

    /// Makes frames until at least `target` frames are waiting (capped by the capacity). Returns how many were made.
    ///
    /// 溜まっている量が `target` フレームに届くまで作る（上限は [`FrameRing::capacity`]）。もう届いて
    /// いれば何もしない。作った数を返す。ゲームのループで毎回呼べば、鳴らす側がどれだけ引いても、
    /// 溜まっている量（＝鳴るまでの遅れ）がおよそ `target` に保たれる。
    pub fn top_up(&mut self, mixer: &mut Mixer, target: usize) -> usize {
        let want = target.saturating_sub(self.len);
        self.fill_from(mixer, want)
    }

    /// Adds frames made elsewhere. Returns how many fitted.
    ///
    /// ほかで作ったフレームを溜める。入った数を返す（空きを超えた分は捨てる）。
    pub fn push(&mut self, frames: &[[f32; 2]]) -> usize {
        let n = frames.len().min(self.free());
        let cap = self.buf.len();
        let start = (self.read + self.len) % cap;
        let first = n.min(cap - start);
        self.buf[start..start + first].copy_from_slice(&frames[..first]);
        self.buf[..n - first].copy_from_slice(&frames[first..n]);
        self.len += n;
        n
    }

    /// Takes frames into separate left and right buffers (the Web Audio layout). Missing frames become silence. Returns how many were taken.
    ///
    /// 左右別の領域（Web Audio の `outputs[0][0]`・`[1]` の形）へ取り出す。長さは短いほうに合わせる。
    /// 溜まっている量が足りなければ残りを無音（0）で埋める。取り出せた数（足りなかったときは
    /// 要求より少ない）を返すので、音切れを数えられる。
    pub fn pop_planar(&mut self, left: &mut [f32], right: &mut [f32]) -> usize {
        let want = left.len().min(right.len());
        let n = self.take(want, |i, f| {
            left[i] = f[0];
            right[i] = f[1];
        });
        left[n..want].fill(0.0);
        right[n..want].fill(0.0);
        n
    }

    /// Takes frames into one buffer with left and right interleaved. Missing frames become silence. Returns how many frames were taken.
    ///
    /// 左右を交互に並べた 1 つの領域（`[左, 右, 左, 右, …]`）へ取り出す。フレームの数は
    /// `out.len() / 2`（余りの 1 つは 0 にする）。足りなければ残りを無音で埋め、取り出せたフレームの
    /// 数を返す。
    pub fn pop_interleaved(&mut self, out: &mut [f32]) -> usize {
        let want = out.len() / 2;
        let n = self.take(want, |i, f| {
            out[2 * i] = f[0];
            out[2 * i + 1] = f[1];
        });
        out[2 * n..].fill(0.0);
        n
    }

    /// 先頭から `want` フレームまで取り出して `put(何番目, フレーム)` に渡し、取り出した数を返す。
    fn take(&mut self, want: usize, mut put: impl FnMut(usize, [f32; 2])) -> usize {
        let n = want.min(self.len);
        let cap = self.buf.len();
        for i in 0..n {
            put(i, self.buf[(self.read + i) % cap]);
        }
        self.read = (self.read + n) % cap;
        self.len -= n;
        n
    }
}
