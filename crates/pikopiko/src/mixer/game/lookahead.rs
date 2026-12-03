//! 先読み：曲を別のスレッド（先読みのスレッド）で少し先まで作って溜め、オーディオスレッドは溜めた音を
//! 読んで混ぜるだけにする。
//!
//! なぜあるか：重い音源（`va` など）の曲は、まれに 1 ブロックを作るのに長くかかる瞬間がある。
//! オーディオスレッドで作ると、その瞬間に出力の持ち時間を超えて音が途切れる。先に作って溜めておけば、
//! 溜めた分で吸収できる。その代わり、曲への操作（`Command`）は先読みのスレッドの `Player` に届くので、
//! 溜めた分だけ遅れて聞こえる。どれだけ遅れてよいかは使い方しだいなので、長さは呼び出し側が曲ごとに決める。
//!
//! 守っている約束：
//!
//! - 溜め場所（リングバッファ）は、鳴らし始めるときに呼び出し側のスレッドで上限の長さぶん確保する。
//!   長さを変えても確保しない。
//! - オーディオスレッド側（[`LaStream`]）は読むだけで、確保も解放もしない。使い終わった [`LaStream`] は
//!   呼び出し側へ戻して、そこで手放す。
//! - 先読みする曲の `Player` は先読みのスレッドが持ち、そこで解放する。
//! - 再生位置と通知は、作ったときではなく、オーディオスレッドがその音を混ぜたときに公開する
//!   （拍の時計が先読みの分だけ早く進まないように）。音のかたまりごとに、その終わりのフレームの通し番号と
//!   tick を一緒に溜める。
//! - 曲の出口（`#out`）を持つ曲は、1 フレームごとに全体の音と出口の音（出口の数だけ）を続けて溜める
//!   （幅 = 1 + 出口の数。溜め場所の大きさもその倍）。出口につなぐ指示は先読みのスレッドの `Player` に届くので、
//!   ほかの操作と同じく溜めた分だけ遅れて効く。

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::Duration;

use super::{SoundId, LOOKAHEAD_BLOCK};
use crate::{Command, Notice, Player, MAX_OUTS};

/// 1 つの曲の先読みの、スレッドをまたいで共有する値（どれも待たずに読み書きする）。
#[derive(Debug)]
pub(super) struct LaShared {
    /// 先読みのスレッドが作ったフレームの数（通し番号）。
    pub(super) produced: AtomicU64,
    /// オーディオスレッドが混ぜたフレームの数（通し番号）。
    pub(super) consumed: AtomicU64,
    /// 溜めておく長さ（フレーム数。呼び出し側で最短と上限に収めてある）。
    pub(super) target: AtomicU32,
    /// 溜めた音が尽きて無音を出した回数。
    pub(super) underruns: AtomicU32,
    /// オーディオスレッドが曲を取り除いた（先読みのスレッドはこれを見て `Player` を手放す）。
    pub(super) removed: AtomicBool,
    /// 先読みのスレッドが曲を最後まで作り終えた。
    pub(super) ended: AtomicBool,
}

impl LaShared {
    /// いま溜まっているフレーム数。
    pub(super) fn buffered(&self) -> u64 {
        self.produced
            .load(Ordering::Acquire)
            .saturating_sub(self.consumed.load(Ordering::Acquire))
    }
}

/// 音のかたまりの区切り。かたまりの終わりのフレームの通し番号と、そこでの曲の状態。
#[derive(Clone, Copy, Debug)]
pub(super) struct Mark {
    end_frame: u64,
    tick: u64,
    finished: bool,
}

/// オーディオスレッド側の、先読みした音の読み口。
pub(super) struct LaStream {
    frames: rtrb::Consumer<[f32; 2]>,
    marks: rtrb::Consumer<Mark>,
    notices: rtrb::Consumer<(u64, Notice)>,
    pub(super) shared: Arc<LaShared>,
    /// 混ぜたフレームの数。
    consumed: u64,
    /// いま聞こえている音の tick（混ぜた最後のかたまりの終わり）。
    tick: u64,
    /// 曲の終わりのフレームの通し番号（先読みのスレッドが曲を作り終えたら決まる）。
    end: Option<u64>,
    /// 鳴らし始められるだけ溜まったか（溜まるまでは無音を出し、尽きた回数に数えない）。
    primed: bool,
    /// 曲の出口の数（1 フレームに溜める値は `1 + outs` 個）。
    outs: usize,
}

impl LaStream {
    /// いま聞こえている音の tick（混ぜた最後のかたまりの終わり）。
    pub(super) fn tick(&self) -> u64 {
        self.tick
    }

    /// 曲を最後まで鳴らし終えたか。
    pub(super) fn is_finished(&self) -> bool {
        self.end.is_some_and(|e| self.consumed >= e)
    }

    /// 曲の出口の数。
    pub(super) fn outs(&self) -> usize {
        self.outs
    }

    /// 溜めた音を `out` に、出口の音を `outs`（`outs[フレーム × 出口の数 + 出口]`、短ければ入る分だけ）に写す
    /// （足さずに上書き）。足りなければ残りは無音。通知を `notice` に渡す。確保も解放もしない。
    pub(super) fn read(
        &mut self,
        out: &mut [[f32; 2]],
        outs: &mut [[f32; 2]],
        mut notice: impl FnMut(Notice),
    ) {
        let width = 1 + self.outs;
        if !self.primed {
            let want = u64::from(self.shared.target.load(Ordering::Relaxed));
            // 曲が溜める長さより短く作り終えている場合や、溜め場所がいっぱいの場合も鳴らし始める
            if self.shared.buffered() >= want
                || self.shared.ended.load(Ordering::Acquire)
                || self.frames.slots() >= self.frames.buffer().capacity()
            {
                self.primed = true;
            } else {
                out.fill([0.0, 0.0]);
                outs.fill([0.0, 0.0]);
                return;
            }
        }
        let available = (self.frames.slots() / width).min(out.len());
        let mut got = 0;
        if available > 0 {
            if let Ok(chunk) = self.frames.read_chunk(available * width) {
                let (a, b) = chunk.as_slices();
                if width == 1 {
                    out[..a.len()].copy_from_slice(a);
                    out[a.len()..a.len() + b.len()].copy_from_slice(b);
                } else {
                    // 全体の音と出口の音を分ける
                    for (k, v) in a.iter().chain(b).enumerate() {
                        let (f, j) = (k / width, k % width);
                        if j == 0 {
                            out[f] = *v;
                        } else if let Some(o) = outs.get_mut(f * self.outs + j - 1) {
                            *o = *v;
                        }
                    }
                }
                got = available;
                chunk.commit_all();
            }
        }
        if got < out.len() {
            out[got..].fill([0.0, 0.0]);
            if let Some(rest) = outs.get_mut(got * self.outs..) {
                rest.fill([0.0, 0.0]);
            }
        }
        self.consumed += got as u64;
        self.shared.consumed.store(self.consumed, Ordering::Release);
        self.pull_marks();
        if got < out.len() && !self.is_finished() {
            self.shared.underruns.fetch_add(1, Ordering::Relaxed);
        }
        while let Ok(&(frame, _)) = self.notices.peek() {
            if frame > self.consumed {
                break;
            }
            if let Ok((_, n)) = self.notices.pop() {
                notice(n);
            }
        }
    }

    /// 混ぜ終えたところまでの区切りを読み、tick と終わりを更新する。
    fn pull_marks(&mut self) {
        while let Ok(m) = self.marks.peek() {
            if m.end_frame > self.consumed {
                break;
            }
            self.tick = m.tick;
            if m.finished {
                self.end = Some(m.end_frame);
            }
            let _ = self.marks.pop();
        }
    }
}

/// 先読みのスレッドが持つ、1 つの曲の仕事。
pub(super) struct LaJob {
    id: SoundId,
    player: Box<Player>,
    frames: rtrb::Producer<[f32; 2]>,
    marks: rtrb::Producer<Mark>,
    notices: rtrb::Producer<(u64, Notice)>,
    shared: Arc<LaShared>,
    produced: u64,
    done: bool,
    /// 曲の出口の数と、出口の音を作る一時領域（`LOOKAHEAD_BLOCK × 出口の数`。作るときに確保する）。
    outs: usize,
    out_buf: Vec<[f32; 2]>,
}

/// 先読みする曲の、両側の部品を作る（呼び出し側のスレッドで。ここで溜め場所を確保する）。
/// `capacity` は溜め場所の大きさ（フレーム数、上限の長さ）、`target` は最初に溜める長さ（フレーム数）。
pub(super) fn channel(
    id: SoundId,
    player: Player,
    capacity: usize,
    target: u32,
) -> (Box<LaJob>, Box<LaStream>) {
    let capacity = capacity.max(LOOKAHEAD_BLOCK) + LOOKAHEAD_BLOCK;
    let outs = player.song().outs.len().min(MAX_OUTS);
    let (ftx, frx) = rtrb::RingBuffer::new(capacity * (1 + outs));
    let (mtx, mrx) = rtrb::RingBuffer::new(capacity / LOOKAHEAD_BLOCK + 4);
    let (ntx, nrx) = rtrb::RingBuffer::new(super::NOTICE_QUEUE);
    let shared = Arc::new(LaShared {
        produced: AtomicU64::new(0),
        consumed: AtomicU64::new(0),
        target: AtomicU32::new(target),
        underruns: AtomicU32::new(0),
        removed: AtomicBool::new(false),
        ended: AtomicBool::new(false),
    });
    let job = Box::new(LaJob {
        id,
        player: Box::new(player),
        frames: ftx,
        marks: mtx,
        notices: ntx,
        shared: shared.clone(),
        produced: 0,
        done: false,
        outs,
        out_buf: vec![[0.0; 2]; LOOKAHEAD_BLOCK * outs],
    });
    let stream = Box::new(LaStream {
        frames: frx,
        marks: mrx,
        notices: nrx,
        shared,
        consumed: 0,
        tick: 0,
        end: None,
        primed: false,
        outs,
    });
    (job, stream)
}

impl LaJob {
    /// 決めた長さまで溜める。何か作ったら `true`。
    fn fill(&mut self, buf: &mut [[f32; 2]]) -> bool {
        let mut worked = false;
        while !self.done {
            let target =
                u64::from(self.shared.target.load(Ordering::Relaxed)).max(LOOKAHEAD_BLOCK as u64);
            let consumed = self.shared.consumed.load(Ordering::Acquire);
            let width = 1 + self.outs;
            if self.produced.saturating_sub(consumed) >= target
                || self.frames.slots() < buf.len() * width
                || self.marks.slots() == 0
            {
                break;
            }
            let n = buf.len();
            let outs = &mut self.out_buf[..n * self.outs];
            self.player.render_outs(buf, outs);
            if let Ok(chunk) = self.frames.write_chunk_uninit(n * width) {
                // 1 フレームごとに、全体の音、出口の音の順に並べる
                let s = self.outs;
                let frames = buf.iter().enumerate().flat_map(|(i, f)| {
                    std::iter::once(*f).chain(outs[i * s..(i + 1) * s].iter().copied())
                });
                let written = chunk.fill_from_iter(frames);
                debug_assert_eq!(written, n * width);
            }
            self.produced += buf.len() as u64;
            while let Some(n) = self.player.poll_notice() {
                let _ = self.notices.push((self.produced, n));
            }
            let finished = self.player.is_finished();
            let _ = self.marks.push(Mark {
                end_frame: self.produced,
                tick: self.player.position(),
                finished,
            });
            self.shared.produced.store(self.produced, Ordering::Release);
            if finished {
                self.shared.ended.store(true, Ordering::Release);
            }
            self.done = finished;
            worked = true;
        }
        worked
    }
}

/// 先読みのスレッドへの指示。
pub(super) enum WorkerMsg {
    Add(Box<LaJob>),
    Cmd(SoundId, Command),
    /// 曲の出口（番号）を外へ出すか（`Player::route_out`）。
    RouteOut(SoundId, usize, bool),
}

/// 先読みのスレッド。ミキサーに 1 本で、最初に先読みする曲を鳴らすときに立てる。
/// 落とすと（呼び出し側の [`super::MixerHandle`] を落とすと）止まり、持っている `Player` を手放す。
pub(super) struct Worker {
    tx: Option<mpsc::Sender<WorkerMsg>>,
    join: Option<JoinHandle<()>>,
}

impl Worker {
    pub(super) fn spawn() -> Worker {
        let (tx, rx) = mpsc::channel();
        let join = std::thread::Builder::new()
            .name("pikopiko-lookahead".into())
            .spawn(move || run(rx))
            .ok();
        Worker { tx: Some(tx), join }
    }

    pub(super) fn send(&self, msg: WorkerMsg) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(msg);
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // 送り口を閉じるとスレッドは抜ける
        self.tx = None;
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// 先読みのスレッドの本体。仕事がなければ少し待って、指示と溜まり具合を見直す。
fn run(rx: mpsc::Receiver<WorkerMsg>) {
    let mut jobs: Vec<LaJob> = Vec::new();
    let mut buf = vec![[0.0f32; 2]; LOOKAHEAD_BLOCK];
    loop {
        loop {
            match rx.try_recv() {
                Ok(msg) => apply(&mut jobs, msg),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => return,
            }
        }
        // 取り除かれた曲は、ここ（先読みのスレッド）で手放す
        jobs.retain(|j| !j.shared.removed.load(Ordering::Acquire));
        let mut worked = false;
        for job in jobs.iter_mut() {
            worked |= job.fill(&mut buf);
        }
        if !worked {
            // 仕事がないときは、指示が来るか少し経つまで待つ（溜め場所が減るのを待つ）
            match rx.recv_timeout(Duration::from_millis(2)) {
                Ok(msg) => apply(&mut jobs, msg),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

fn apply(jobs: &mut Vec<LaJob>, msg: WorkerMsg) {
    match msg {
        WorkerMsg::Add(job) => jobs.push(*job),
        WorkerMsg::Cmd(id, cmd) => {
            if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
                j.player.handle(cmd);
            }
        }
        WorkerMsg::RouteOut(id, out, on) => {
            if let Some(j) = jobs.iter_mut().find(|j| j.id == id) {
                j.player.route_out(out, on);
            }
        }
    }
}
