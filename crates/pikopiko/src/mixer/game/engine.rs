//! オーディオスレッドで動くミキサー本体（[`Mixer`]）。
//!
//! 呼び出し側（[`super::MixerHandle`]）から届いた指示を受け、曲（`Player` か先読みした音）とクリップを
//! バスごとに混ぜ、バスの音量 → 出力の EQ → 全体の音量 → ±1 に収める、の順で出力を作る。
//!
//! 曲の出口（`#out`）をつないだ曲は、出口の音を曲のバスとは別のバスへ足す。そのため 1 回の処理を 2 段に分ける：
//! まずバスごとに曲とクリップを作ってバスごとの一時領域に足し（曲の出口の音は行き先のバスの領域へ）、
//! そのあとでバスの音量と一時停止を掛けて出力へ足す。
//!
//! 守っている約束：[`Mixer::process_stereo`] はメモリの確保も解放も、ロックも I/O もしない
//! （`tests/mixer_realtime.rs`）。曲・クリップ・先読みの読み口は、使い終わったら [`Garbage`] として
//! 呼び出し側へ戻し、そこで手放す。枠（曲 [`MAX_SOUNDS`]・クリップ [`MAX_CLIPS`]・入れ替えで消している
//! クリップ [`FADING_CLIPS`]）はミキサーを作るときに確保しておく。

use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::clip::ClipVoice;
use super::gain::Gain;
use super::lookahead::LaStream;
use super::tap::Tap;
use super::{
    pack_activity, pack_activity_ext, ClipId, Playheads, SoundId, FADING_CLIPS, MAX_BUSES,
    MAX_CLIPS, MAX_SOUNDS, MAX_TRACK_ACTIVITY, STEAL_FADE_SECS,
};
use crate::{Command, Notice, Player, MAX_OUTS};
use pikopiko_runtime::output::{EqSettings, OutputEq};

/// 戻しのキューの長さ。枠の数の合計の 2 倍（全部が同時に終わっても入る）。
pub(super) const GARBAGE_QUEUE: usize = 2 * PENDING;
/// 戻しのキューがいっぱいのときに置いておく予備の数（枠の数の合計）。
const PENDING: usize = MAX_SOUNDS + MAX_CLIPS + FADING_CLIPS;
/// 1 回に混ぜるフレーム数の上限（一時領域の大きさ）。
const CHUNK: usize = 1024;

/// 曲の音の出どころ。
pub(super) enum Source {
    /// オーディオスレッドで `Player` を動かして作る（先読みしない）。
    Player(Box<Player>),
    /// 先読みのスレッドが作って溜めた音を読む。
    Stream(Box<LaStream>),
}

impl Source {
    /// いま聞こえている音の tick。
    fn position(&self) -> u64 {
        match self {
            Source::Player(p) => p.position(),
            Source::Stream(s) => s.tick(),
        }
    }

    fn is_finished(&self) -> bool {
        match self {
            Source::Player(p) => p.is_finished(),
            Source::Stream(s) => s.is_finished(),
        }
    }

    /// 曲の出口の数。
    fn outs(&self) -> usize {
        match self {
            Source::Player(p) => p.song().outs.len().min(MAX_OUTS),
            Source::Stream(s) => s.outs(),
        }
    }

    /// 取り除くときの印（先読みのスレッドに `Player` を手放させる）。
    fn mark_removed(&self) {
        if let Source::Stream(s) = self {
            s.shared.removed.store(true, Ordering::Release);
        }
    }
}

/// 呼び出し側へ戻して手放すもの。
pub(super) enum Garbage {
    Sound(SoundId, Source),
    Clip(Arc<[[f32; 2]]>),
}

/// バスへの操作。
#[derive(Clone, Copy, Debug)]
pub(super) enum BusOp {
    Volume { target: f32, frames: u32 },
    Pause { frames: u32 },
    Resume { frames: u32 },
    Stop { frames: u32 },
}

/// 呼び出し側からの指示。
pub(super) enum Msg {
    /// 曲を足す。`after` があれば、その曲が次の小節の頭を越えたところで鳴らし始め、
    /// 同時にその曲を `fade_in` かけて下げて取り除く（曲の切り替え）。
    Add {
        id: SoundId,
        source: Source,
        fade_in: u32,
        bus: u8,
        bar_ticks: u64,
        length: u64,
        after: Option<SoundId>,
    },
    Cmd(SoundId, Command),
    /// 曲ごとの音量を `target` へ `frames` フレームかけて直線で変える。`stop` なら着いたら取り除く。
    Fade {
        id: SoundId,
        target: f32,
        frames: u32,
        stop: bool,
    },
    Remove(SoundId),
    RemoveAll,
    MasterVolume(f32),
    MasterLimiter(bool),
    /// 出力の EQ を差し替える。係数は呼び出し側で計算済み（`Copy` の値なので確保しない）。
    OutputEq(EqSettings),
    PlayClip {
        id: ClipId,
        data: Arc<[[f32; 2]]>,
        step: f64,
        pan: f32,
        volume: f32,
        bus: u8,
        looping: bool,
    },
    ClipFade {
        id: ClipId,
        target: f32,
        frames: u32,
        stop: bool,
    },
    Bus(u8, BusOp),
    /// 曲の出口 `out` を、バス `bus` へ出す（`None` なら曲のバスへ。曲の全体には戻す）。
    RouteOut {
        id: SoundId,
        out: u8,
        bus: Option<u8>,
    },
}

/// 出口をつないでいない印（[`Slot`] の `outs`。出口の音は曲のバスへ）。
const NO_OUT: u8 = u8::MAX;

/// 再生用の枠に入れた曲。
struct Slot {
    id: SoundId,
    source: Source,
    gain: Gain,
    bus: u8,
    /// 1 小節の tick（曲の拍子から。曲の切り替えの判定に使う）。
    bar_ticks: u64,
    /// 曲の長さ（tick。終わりやループで戻る位置も区切りとみなす）。
    length: u64,
    /// 直近の 1 フレームあたりの tick（終わりに着いたかたまりで、越えた位置を見積もる）。
    tpf: f64,
    /// 曲の切り替えで、この曲が小節の頭を越えるのを待っている曲（待っている間は鳴らさない）。
    after: Option<SoundId>,
    /// 鳴らし始めるときのフェードインの長さ（切り替えで待っている曲だけが使う）。
    start_fade: u32,
    /// 曲の出口の数と、出口ごとの行き先のバス（[`NO_OUT`] なら曲のバス）。
    nouts: usize,
    outs: [u8; MAX_OUTS],
}

impl Slot {
    /// 出口 `k` の音を足すバス。
    fn out_bus(&self, k: usize) -> u8 {
        match self.outs[k] {
            NO_OUT => self.bus,
            b => b,
        }
    }

    /// バス `b` へ音を出すか（曲のバスか、出口の行き先）。
    fn feeds(&self, b: u8) -> bool {
        self.bus == b || self.outs[..self.nouts].contains(&b)
    }
}

/// バスの状態。
struct Bus {
    volume: Gain,
    /// 一時停止のフェード（1 = 鳴っている、0 = 止めた）。
    pause: Gain,
    /// 一時停止を頼まれている。
    pausing: bool,
    /// 下げきって止まっている（中の曲もクリップも進めない）。
    paused: bool,
}

impl Bus {
    const NEW: Bus = Bus {
        volume: Gain::UNITY,
        pause: Gain::UNITY,
        pausing: false,
        paused: false,
    };

    fn settle(&mut self) {
        if self.pausing && self.pause.is_still() && self.pause.value() == 0.0 {
            self.paused = true;
        }
    }
}

/// オーディオスレッドで動くミキサー。[`Mixer::process_stereo`] はリアルタイム安全
/// （メモリ確保と解放、ロック、I/O をしない）。
pub struct Mixer {
    rx: rtrb::Consumer<Msg>,
    garbage: rtrb::Producer<Garbage>,
    notices: rtrb::Producer<(SoundId, Notice)>,
    slots: Vec<Option<Slot>>,
    clips: Vec<Option<ClipVoice>>,
    /// 入れ替えで追い出され、短く消しているクリップ。
    fading: Vec<Option<ClipVoice>>,
    buses: [Bus; MAX_BUSES],
    /// 戻しのキューがいっぱいだったときに一時的に置いておく場所。
    pending_garbage: Vec<Option<Garbage>>,
    /// 曲の音を作る一時領域。
    scratch: Vec<[f32; 2]>,
    /// 曲の出口の音を作る一時領域（`CHUNK × MAX_OUTS`）。
    out_scratch: Vec<[f32; 2]>,
    /// 曲の音量（フェード）をフレームごとに求めた値（全体の音と出口の音に同じ値を掛けるため）。
    gains: Vec<f32>,
    /// バスごとに混ぜる一時領域（`MAX_BUSES × CHUNK`。バス `b` は `b × CHUNK` から）。
    busbuf: Vec<[f32; 2]>,
    /// この回で小節の頭を越えた位置（枠ごと。曲の切り替えの判定）。
    crossed: Vec<Option<usize>>,
    /// この回で鳴り終わった枠（切り替えの判定のあとで取り除く）。
    ended: Vec<bool>,
    /// 全体の最後のリミッター（先読みつき。上限 0.95）。鳴らす曲の側のリミッターは外し、混ぜた後にここで
    /// 1 回だけ掛ける（曲ごとに下げた音を足すと結局また上限を超え、先読みの遅れも重なるため）。
    limiter: crate::mixer::limiter::Limiter,
    /// 最後のリミッターを掛けるか（[`super::MixerHandle::set_master_limiter`]。既定は掛ける）。
    limiter_on: bool,
    master: f32,
    /// 出力の EQ（混ぜた後、全体の音量の前）。既定は何もしない。
    eq: OutputEq,
    sample_rate: u32,
    clip_order: u64,
    heads: Arc<Playheads>,
    /// 出した音のメーターと波形（[`super::MixerHandle::take_peak`]・[`super::MixerHandle::scope`]）。
    tap: Arc<Tap>,
}

/// 小節の頭を越えた位置（このかたまりの頭からのフレーム数）。越えていなければ `None`。
///
/// tick とフレームはかたまりの中で比例する（テンポが変わらない）とみなして割り振る。曲の終わり
/// （ループで戻る位置）も区切りとみなす。終わりに着いたかたまりでは tick の進みが止まる・戻るので、
/// 直近の 1 フレームあたりの tick（`tpf`）から位置を見積もる。
fn crossing(before: u64, after: u64, bar: u64, length: u64, tpf: f64, n: usize) -> Option<usize> {
    if bar == 0 {
        return None;
    }
    let next = (before / bar + 1) * bar;
    let wrapped = after < before;
    let at_end = length > 0 && after >= length;
    if !wrapped && !at_end {
        if after >= next && after > before {
            let k = (u128::from(next - before) * n as u128 / u128::from(after - before)) as usize;
            return Some(k.min(n));
        }
        return None;
    }
    let bound = if length > 0 { next.min(length) } else { next };
    if tpf > 0.0 {
        let k = (bound.saturating_sub(before) as f64 / tpf).round();
        Some((k as usize).min(n))
    } else {
        Some(0)
    }
}

impl Mixer {
    pub(super) fn new(
        rx: rtrb::Consumer<Msg>,
        garbage: rtrb::Producer<Garbage>,
        notices: rtrb::Producer<(SoundId, Notice)>,
        heads: Arc<Playheads>,
        tap: Arc<Tap>,
        sample_rate: u32,
    ) -> Mixer {
        Mixer {
            rx,
            garbage,
            notices,
            slots: (0..MAX_SOUNDS).map(|_| None).collect(),
            clips: (0..MAX_CLIPS).map(|_| None).collect(),
            fading: (0..FADING_CLIPS).map(|_| None).collect(),
            buses: [const { Bus::NEW }; MAX_BUSES],
            pending_garbage: (0..PENDING).map(|_| None).collect(),
            scratch: vec![[0.0; 2]; CHUNK],
            out_scratch: vec![[0.0; 2]; CHUNK * MAX_OUTS],
            gains: vec![1.0; CHUNK],
            busbuf: vec![[0.0; 2]; CHUNK * MAX_BUSES],
            crossed: vec![None; MAX_SOUNDS],
            ended: vec![false; MAX_SOUNDS],
            limiter: crate::mixer::limiter::Limiter::new(sample_rate),
            limiter_on: true,
            master: 1.0,
            eq: OutputEq::flat(sample_rate),
            sample_rate,
            clip_order: 0,
            heads,
            tap,
        }
    }

    /// 出力デバイスが、いま渡した音を実際に出すまでの遅れを知らせる（出力の側から呼ぶ。確保も待ちもしない）。
    ///
    /// 画面の表示を耳に合わせるための値で、[`super::MixerHandle::output_latency_secs`] で読める。`cpal` の出力は
    /// 自動で知らせる。独自の出力につなぐときは、バッファの大きさ・デバイスの遅れから求めて呼ぶ。
    /// 1 秒を超える値は 1 秒に収める（見るための値なので、桁あふれで暴れないように）。
    pub fn report_output_latency(&self, latency: std::time::Duration) {
        let rate = self.sample_rate as f64;
        let frames = (latency.as_secs_f64() * rate).round().clamp(0.0, rate) as u32;
        self.heads.latency.store(frames, Ordering::Relaxed);
    }

    /// ミキサーのサンプルレート（作ったときのもの）。
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn handle_messages(&mut self) {
        while let Ok(msg) = self.rx.pop() {
            match msg {
                Msg::Add {
                    id,
                    source,
                    fade_in,
                    bus,
                    bar_ticks,
                    length,
                    after,
                } => {
                    let (gain, start_fade) = if after.is_some() {
                        (Gain::SILENT, fade_in)
                    } else if fade_in > 0 {
                        let mut g = Gain::SILENT;
                        g.start(1.0, fade_in, false);
                        (g, 0)
                    } else {
                        (Gain::UNITY, 0)
                    };
                    let nouts = source.outs();
                    let slot = Slot {
                        id,
                        source,
                        gain,
                        bus,
                        bar_ticks,
                        length,
                        tpf: 0.0,
                        after,
                        start_fade,
                        nouts,
                        outs: [NO_OUT; MAX_OUTS],
                    };
                    if let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) {
                        *free = Some(slot);
                    } else {
                        // 空きがない（MixerHandle が数を管理しているので通常は起きない）
                        slot.source.mark_removed();
                        self.retire(Garbage::Sound(slot.id, slot.source));
                    }
                }
                Msg::Cmd(id, cmd) => {
                    if let Some(s) = self.slots.iter_mut().flatten().find(|s| s.id == id) {
                        if let Source::Player(p) = &mut s.source {
                            p.handle(cmd);
                        }
                    }
                }
                Msg::Fade {
                    id,
                    target,
                    frames,
                    stop,
                } => {
                    if let Some(s) = self.slots.iter_mut().flatten().find(|s| s.id == id) {
                        s.gain.start(target, frames, stop);
                    }
                }
                Msg::Remove(id) => {
                    if let Some(i) = self.slot_index(id) {
                        self.remove_slot(i);
                    }
                }
                Msg::RemoveAll => {
                    for i in 0..self.slots.len() {
                        self.remove_slot(i);
                    }
                    for i in 0..self.clips.len() {
                        if let Some(c) = self.clips[i].take() {
                            self.retire(Garbage::Clip(c.data));
                        }
                    }
                    for i in 0..self.fading.len() {
                        if let Some(c) = self.fading[i].take() {
                            self.retire(Garbage::Clip(c.data));
                        }
                    }
                }
                Msg::MasterLimiter(on) => {
                    if self.limiter_on != on {
                        self.limiter_on = on;
                        self.limiter.clear();
                    }
                }
                Msg::MasterVolume(v) => {
                    self.master = if v.is_finite() { v.max(0.0) } else { 0.0 };
                }
                Msg::OutputEq(settings) => self.eq.set(settings),
                Msg::PlayClip {
                    id,
                    data,
                    step,
                    pan,
                    volume,
                    bus,
                    looping,
                } => {
                    self.clip_order += 1;
                    let voice =
                        ClipVoice::new(id, data, step, pan, volume, bus, looping, self.clip_order);
                    self.add_clip(voice);
                }
                Msg::ClipFade {
                    id,
                    target,
                    frames,
                    stop,
                } => {
                    if let Some(c) = self
                        .clips
                        .iter_mut()
                        .chain(self.fading.iter_mut())
                        .flatten()
                        .find(|c| c.id == id)
                    {
                        c.gain.start(target, frames, stop);
                    }
                }
                Msg::Bus(b, op) => self.bus_op(b as usize, op),
                Msg::RouteOut { id, out, bus } => {
                    if let Some(s) = self.slots.iter_mut().flatten().find(|s| s.id == id) {
                        let k = out as usize;
                        if k < s.nouts {
                            s.outs[k] = bus.unwrap_or(NO_OUT);
                            if let Source::Player(p) = &mut s.source {
                                p.route_out(k, bus.is_some());
                            }
                        }
                    }
                }
            }
        }
    }

    fn slot_index(&self, id: SoundId) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.id == id))
    }

    fn remove_slot(&mut self, i: usize) {
        if let Some(s) = self.slots[i].take() {
            s.source.mark_removed();
            self.retire(Garbage::Sound(s.id, s.source));
        }
    }

    /// クリップを空いた枠に入れる。満杯なら、同じバスのいちばん古いクリップ（なければ全体で
    /// いちばん古いもの）を、短く消す枠へ移して入れ替える。
    fn add_clip(&mut self, voice: ClipVoice) {
        if let Some(free) = self.clips.iter_mut().find(|c| c.is_none()) {
            *free = Some(voice);
            return;
        }
        let oldest = |same_bus: bool| {
            self.clips
                .iter()
                .enumerate()
                .filter_map(|(i, c)| c.as_ref().map(|c| (i, c)))
                .filter(|(_, c)| !same_bus || c.bus == voice.bus)
                .min_by_key(|(_, c)| c.order)
                .map(|(i, _)| i)
        };
        let Some(i) = oldest(true).or_else(|| oldest(false)) else {
            self.retire(Garbage::Clip(voice.data));
            return;
        };
        let Some(mut victim) = self.clips[i].replace(voice) else {
            return;
        };
        let frames = (STEAL_FADE_SECS * self.sample_rate as f64).round().max(1.0) as u32;
        victim.gain.start(0.0, frames, true);
        if let Some(free) = self.fading.iter_mut().find(|c| c.is_none()) {
            *free = Some(victim);
        } else {
            self.retire(Garbage::Clip(victim.data));
        }
    }

    fn bus_op(&mut self, b: usize, op: BusOp) {
        let Some(bus) = self.buses.get_mut(b) else {
            return;
        };
        match op {
            BusOp::Volume { target, frames } => bus.volume.start(target, frames, false),
            BusOp::Pause { frames } => {
                bus.pausing = true;
                bus.pause.start(0.0, frames, false);
                bus.settle();
            }
            BusOp::Resume { frames } => {
                bus.pausing = false;
                bus.paused = false;
                bus.pause.start(1.0, frames, false);
            }
            BusOp::Stop { frames } => {
                let paused = bus.paused;
                for i in 0..self.slots.len() {
                    if self.slots[i].as_ref().is_some_and(|s| s.bus as usize == b) {
                        if paused || frames == 0 {
                            self.remove_slot(i);
                        } else if let Some(s) = &mut self.slots[i] {
                            s.gain.start(0.0, frames, true);
                        }
                    }
                }
                for i in 0..self.clips.len() {
                    if self.clips[i].as_ref().is_some_and(|c| c.bus as usize == b) {
                        if paused || frames == 0 {
                            if let Some(c) = self.clips[i].take() {
                                self.retire(Garbage::Clip(c.data));
                            }
                        } else if let Some(c) = &mut self.clips[i] {
                            c.gain.start(0.0, frames, true);
                        }
                    }
                }
                for i in 0..self.fading.len() {
                    if paused && self.fading[i].as_ref().is_some_and(|c| c.bus as usize == b) {
                        if let Some(c) = self.fading[i].take() {
                            self.retire(Garbage::Clip(c.data));
                        }
                    }
                }
            }
        }
    }

    /// 終わったものを呼び出し側へ戻す。ここでは解放しない。
    fn retire(&mut self, g: Garbage) {
        if let Err(rtrb::PushError::Full(g)) = self.garbage.push(g) {
            if let Some(slot) = self.pending_garbage.iter_mut().find(|s| s.is_none()) {
                *slot = Some(g);
            } else {
                // 戻しのキューと予備は、枠の数の合計より大きく取ってあるので、ここには来ない。
                // 万一来ても、オーディオスレッドで解放はしない（手放さずに捨てる）。
                std::mem::forget(g);
            }
        }
    }

    fn flush_pending_garbage(&mut self) {
        for i in 0..self.pending_garbage.len() {
            if let Some(item) = self.pending_garbage[i].take() {
                if let Err(rtrb::PushError::Full(item)) = self.garbage.push(item) {
                    self.pending_garbage[i] = Some(item);
                    return;
                }
            }
        }
    }

    /// `out` をステレオの [左, 右] フレームで埋める。
    pub fn process_stereo(&mut self, out: &mut [[f32; 2]]) {
        self.handle_messages();
        self.flush_pending_garbage();
        out.fill([0.0, 0.0]);
        let mut done = 0;
        while done < out.len() {
            let n = (out.len() - done).min(CHUNK);
            // 1. バスごとに曲とクリップを作って、バスごとの一時領域に足す（出口の音は行き先のバスへ）
            let mut busbuf = std::mem::take(&mut self.busbuf);
            busbuf.fill([0.0, 0.0]);
            let mut live = [false; MAX_BUSES];
            for (b, l) in live.iter_mut().enumerate() {
                *l = self.render_bus(b, n, &mut busbuf);
            }
            // 2. バスの音量と一時停止のフェードをかけて足す
            for (b, &l) in live.iter().enumerate() {
                let acc = &busbuf[b * CHUNK..b * CHUNK + n];
                self.finish_bus(b, l, acc, &mut out[done..done + n]);
            }
            self.busbuf = busbuf;
            done += n;
        }
        self.publish_heads();
        self.eq.process_block(out);
        for o in out.iter_mut() {
            // 全体の音量 → リミッター（先読みの分だけ遅れて出る）→ 念のため ±1 に収める
            let x = [o[0] * self.master, o[1] * self.master];
            let y = if self.limiter_on {
                self.limiter.process(x)
            } else {
                x
            };
            o[0] = y[0].clamp(-1.0, 1.0);
            o[1] = y[1].clamp(-1.0, 1.0);
        }
        self.tap.record(out);
    }

    /// バス `b` の曲とクリップを `n` フレーム作り、`busbuf` に足す（バスの音量はまだ掛けない）。曲の出口の音は、
    /// 出口の行き先のバスの領域へ足す。バスへ音を出すもの（曲・クリップ・ほかの曲の出口）があれば `true`。
    /// 止めているバスでは何も進めない。
    fn render_bus(&mut self, b: usize, n: usize, busbuf: &mut [[f32; 2]]) -> bool {
        let bu8 = b as u8;
        let occupied = self.slots.iter().flatten().any(|s| s.feeds(bu8))
            || self.clips.iter().flatten().any(|c| c.bus == bu8)
            || self.fading.iter().flatten().any(|c| c.bus == bu8);
        if !occupied || self.buses[b].paused {
            // 止めている間は、中の曲もクリップも進めない
            return occupied;
        }

        // 1. 鳴っている曲（切り替えで待っている曲は後で）。鳴り終わった曲は、切り替えの判定のあとで取り除く
        for i in 0..self.slots.len() {
            self.crossed[i] = None;
            self.ended[i] = false;
            let Some(slot) = &mut self.slots[i] else {
                continue;
            };
            if slot.bus != bu8 || slot.after.is_some() {
                continue;
            }
            let before = slot.source.position();
            let stride = slot.nouts;
            render(
                &mut slot.source,
                slot.id,
                &mut self.scratch[..n],
                &mut self.out_scratch[..n * stride],
                &mut self.notices,
            );
            add_slot(
                busbuf,
                slot,
                0,
                &self.scratch[..n],
                &self.out_scratch[..n * stride],
                &mut self.gains[..n],
            );
            let after = slot.source.position();
            self.crossed[i] = crossing(before, after, slot.bar_ticks, slot.length, slot.tpf, n);
            if after > before && (slot.length == 0 || after < slot.length) {
                slot.tpf = (after - before) as f64 / n as f64;
            }
            self.ended[i] = slot.source.is_finished() || slot.gain.is_done();
        }

        // 2. 曲の切り替えで待っている曲：前の曲が小節の頭を越えた位置（いなくなっていれば頭）から鳴らす
        for i in 0..self.slots.len() {
            let Some(slot) = &self.slots[i] else {
                continue;
            };
            let Some(from) = slot.after else {
                continue;
            };
            if slot.bus != bu8 {
                continue;
            }
            let from_index = self.slot_index(from);
            let start = match from_index {
                // 越えていなくても、前の曲がこの回で終わったら、このかたまりの終わりから
                Some(j) => self.crossed[j].or(self.ended[j].then_some(n)),
                None => Some(0),
            };
            let Some(k) = start else {
                continue;
            };
            let fade = slot.start_fade;
            if let Some(j) = from_index {
                if let Some(f) = &mut self.slots[j] {
                    f.gain.start(0.0, fade, true);
                    if fade == 0 {
                        self.ended[j] = true;
                    }
                }
            }
            let Some(slot) = &mut self.slots[i] else {
                continue;
            };
            slot.after = None;
            slot.gain.start(1.0, fade, false);
            let m = n - k;
            if m > 0 {
                let stride = slot.nouts;
                render(
                    &mut slot.source,
                    slot.id,
                    &mut self.scratch[..m],
                    &mut self.out_scratch[..m * stride],
                    &mut self.notices,
                );
                add_slot(
                    busbuf,
                    slot,
                    k,
                    &self.scratch[..m],
                    &self.out_scratch[..m * stride],
                    &mut self.gains[..m],
                );
                self.ended[i] = slot.source.is_finished() || slot.gain.is_done();
            }
        }
        for i in 0..self.slots.len() {
            if self.ended[i] {
                self.ended[i] = false;
                self.remove_slot(i);
            }
        }

        // 3. クリップ（入れ替えで消しているものも）
        let acc = &mut busbuf[b * CHUNK..b * CHUNK + n];
        for i in 0..self.clips.len() {
            let finished = match &mut self.clips[i] {
                Some(c) if c.bus == bu8 => c.mix(acc),
                _ => false,
            };
            if finished {
                if let Some(c) = self.clips[i].take() {
                    self.retire(Garbage::Clip(c.data));
                }
            }
        }
        for i in 0..self.fading.len() {
            let finished = match &mut self.fading[i] {
                Some(c) if c.bus == bu8 => c.mix(acc),
                _ => false,
            };
            if finished {
                if let Some(c) = self.fading[i].take() {
                    self.retire(Garbage::Clip(c.data));
                }
            }
        }
        true
    }

    /// バス `b` の音（`acc`）に、バスの音量と一時停止のフェードをかけて `out` に足す。音を出すものがない
    /// バス（`live` が偽）でも、フェードの時間は進める。止めているバスは何もしない。
    fn finish_bus(&mut self, b: usize, live: bool, acc: &[[f32; 2]], out: &mut [[f32; 2]]) {
        let n = out.len();
        let bus = &mut self.buses[b];
        if !live {
            // 鳴らすものがなくても、フェードの時間は進める
            bus.volume.advance(n as u32);
            bus.pause.advance(n as u32);
            bus.settle();
            return;
        }
        if bus.paused {
            return;
        }
        if bus.volume.is_unity() && bus.pause.is_unity() {
            for (o, a) in out.iter_mut().zip(acc.iter()) {
                o[0] += a[0];
                o[1] += a[1];
            }
        } else {
            for (o, a) in out.iter_mut().zip(acc.iter()) {
                let g = bus.volume.next() * bus.pause.next();
                o[0] += a[0] * g;
                o[1] += a[1] * g;
            }
        }
        bus.settle();
    }

    /// 枠ごとの再生位置と発音の状態を公開する。先読みする曲は、聞こえている音の位置だけを公開する
    /// （発音の状態は先読みのスレッドの `Player` にあるので 0 トラックとして公開する）。
    fn publish_heads(&self) {
        for (i, slot) in self.slots.iter().enumerate() {
            match slot {
                Some(s) => {
                    self.heads.ticks[i].store(s.source.position(), Ordering::Relaxed);
                    let n = match &s.source {
                        Source::Player(p) => {
                            let n = p.track_count().min(MAX_TRACK_ACTIVITY);
                            for t in 0..n {
                                let a = p.track_activity(t);
                                let k = i * MAX_TRACK_ACTIVITY + t;
                                self.heads.tracks[k].store(pack_activity(a), Ordering::Relaxed);
                                self.heads.tracks_ext[k]
                                    .store(pack_activity_ext(a), Ordering::Relaxed);
                            }
                            n
                        }
                        Source::Stream(_) => 0,
                    };
                    self.heads.track_counts[i].store(n as u32, Ordering::Relaxed);
                    self.heads.ids[i].store(s.id.0, Ordering::Relaxed);
                }
                None => self.heads.ids[i].store(0, Ordering::Relaxed),
            }
        }
    }

    /// インターリーブ形式の `out`（`channels` チャンネル）を埋める。
    /// 1チャンネルなら左右の平均、3チャンネル以上なら先頭の2つに左右を入れ、残りは無音。
    pub fn process_interleaved(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let mut buf = [[0.0f32; 2]; 256];
        for chunk in out.chunks_mut(channels * buf.len()) {
            let frames = chunk.len() / channels;
            self.process_stereo(&mut buf[..frames]);
            for (f, s) in chunk.chunks_mut(channels).zip(&buf[..frames]) {
                match f.len() {
                    1 => f[0] = (s[0] + s[1]) * 0.5,
                    _ => {
                        f[0] = s[0];
                        f[1] = s[1];
                        for x in &mut f[2..] {
                            *x = 0.0;
                        }
                    }
                }
            }
        }
    }

    /// 鳴っている曲の数（オーディオスレッド側から見た数）。
    pub fn sounding(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// 鳴っているクリップの数（入れ替えで消しているものを含む。オーディオスレッド側から見た数）。
    pub fn sounding_clips(&self) -> usize {
        self.clips.iter().flatten().count() + self.fading.iter().flatten().count()
    }
}

/// 曲の音を `buf` に、出口の音を `outs` に作る（上書き）。通知は呼び出し側へのキューに入れる（いっぱいなら捨てる）。
fn render(
    source: &mut Source,
    id: SoundId,
    buf: &mut [[f32; 2]],
    outs: &mut [[f32; 2]],
    notices: &mut rtrb::Producer<(SoundId, Notice)>,
) {
    match source {
        Source::Player(p) => {
            p.render_outs(buf, outs);
            while let Some(n) = p.poll_notice() {
                let _ = notices.push((id, n));
            }
        }
        Source::Stream(s) => s.read(buf, outs, |n| {
            let _ = notices.push((id, n));
        }),
    }
}

/// 曲の音（`main`）と出口の音（`outs`、フレームごとに出口の数ずつ）に曲の音量を掛け、曲のバスと出口の行き先の
/// バスの領域（`busbuf`）の、かたまりの頭から `at` フレーム目以降に足す。`gains` は曲の音量の一時領域。
fn add_slot(
    busbuf: &mut [[f32; 2]],
    slot: &mut Slot,
    at: usize,
    main: &[[f32; 2]],
    outs: &[[f32; 2]],
    gains: &mut [f32],
) {
    let unity = slot.gain.is_unity();
    if !unity {
        for g in gains.iter_mut() {
            *g = slot.gain.next();
        }
    }
    let gain = |i: usize| if unity { 1.0 } else { gains[i] };
    let base = slot.bus as usize * CHUNK + at;
    for (i, s) in main.iter().enumerate() {
        let g = gain(i);
        let o = &mut busbuf[base + i];
        o[0] += s[0] * g;
        o[1] += s[1] * g;
    }
    let stride = slot.nouts;
    for k in 0..stride {
        let base = slot.out_bus(k) as usize * CHUNK + at;
        for i in 0..main.len() {
            let s = outs[i * stride + k];
            if s == [0.0, 0.0] {
                continue;
            }
            let g = gain(i);
            let o = &mut busbuf[base + i];
            o[0] += s[0] * g;
            o[1] += s[1] * g;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::crossing;

    #[test]
    fn crossing_finds_the_bar_inside_the_block() {
        // 1 小節 = 100 tick、かたまりの 100 フレームで 50 → 150 tick 進む：100 tick は 50 フレーム目
        assert_eq!(crossing(50, 150, 100, 1000, 1.0, 100), Some(50));
        // 越えていない
        assert_eq!(crossing(10, 90, 100, 1000, 0.8, 100), None);
        // ちょうど終わりで越えた
        assert_eq!(crossing(50, 100, 100, 1000, 0.5, 100), Some(100));
        // 小節の頭から始まったときは、次の小節を待つ
        assert_eq!(crossing(0, 50, 100, 1000, 0.0, 100), None);
        // ループで戻った：戻る位置（曲の終わり 400）を 1 フレーム 1 tick で見積もる
        assert_eq!(crossing(350, 20, 100, 400, 1.0, 100), Some(50));
        // 曲の終わりで止まった
        assert_eq!(crossing(380, 400, 1000, 400, 2.0, 100), Some(10));
        // 拍子がわからない曲は越えない
        assert_eq!(crossing(0, 1000, 0, 2000, 1.0, 100), None);
    }
}
