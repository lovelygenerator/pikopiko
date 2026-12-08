//! # kira 機能
//!
//! pikopiko の曲を [kira](https://crates.io/crates/kira) のサウンドとして鳴らすアダプタ。
//! ミキシング、フェード、エフェクト、トラックの音量は kira に任せ、このモジュールは
//! `pikopiko::Player` を kira の [`Sound`] として包むだけにする。
//!
//! - **BGM**：[`PikoSoundData`] を `AudioManager::play` に渡すと、リアルタイムに生成しながら鳴らす。
//!   戻り値の [`PikoSoundHandle`] で、フェードつきの一時停止・再開・停止、音量、パン、
//!   シーク、テンポ倍率、ループ、ミュート、ソロを操作できる。
//! - **効果音・ジングル**：[`static_sound_data`] で事前レンダリングした `StaticSoundData` を作る。
//!   kira の機能（逆再生、再生速度、区間ループなど）がそのまま使える。
//!
//! ```no_run
//! use std::sync::Arc;
//! use kira::{AudioManager, AudioManagerSettings, DefaultBackend, Tween};
//! use pikopiko::player::kira::{PikoSoundData, static_sound_data};
//!
//! let mut manager = AudioManager::<DefaultBackend>::new(AudioManagerSettings::default()).unwrap();
//! let bgm = Arc::new(pikopiko::compile("A t140 l8 o5 c e g >c< * d f a >d<").unwrap());
//! let mut handle = manager.play(PikoSoundData::new(bgm).looping(true)).unwrap();
//!
//! let se = pikopiko::compile("A t240 @0 o6 l32 c e g >c").unwrap();
//! manager.play(static_sound_data(&se, 48_000)).unwrap();
//!
//! handle.set_tempo_scale(1.2).unwrap();
//! handle.stop(Tween::default());
//! ```
//!
//! ## 出力の EQ
//!
//! [`PikoSoundData::set_output_eq`]・[`PikoSoundHandle::set_output_eq`] で、ミキサーや
//! マイコンのランタイムと同じ出力の EQ（[`crate::runtime::output`]、同じ係数）を曲にかけられる。
//! かけるのは `Player` の出力（`Player` のサンプルレート）で、レートを合わせる補間・音量・
//! パンの前。用意した補正（実機の出力回路を模す `FAMICOM` など）をミキサーと同じ音で使うためにある。
//! kira のトラックの EQ（`EqFilterBuilder`）でも帯域は整えられるので、kira の中だけで済むなら
//! そちらでもよい。
//!
//! `process` の中では、メモリ確保、ロック、I/O をしない（`tests/realtime.rs`）。

use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use crate::runtime::output::{EqSettings, OutputEq};
use crate::{Command, Notice, Player, SfxChannels, SfxError, SfxId, Song};
pub use kira;
use kira::command::{command_writer_and_reader, CommandReader, CommandWriter, ValueChangeCommand};
use kira::info::Info;
use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};
use kira::sound::{PlaybackState, Sound, SoundData};
use kira::{Decibels, Frame, Panning, Parameter, Tween, Value};

/// [`PikoSoundData::new`] で `Player` を動かすサンプルレート。kira の出力のレートと
/// 違うときは、線形補間でレートを合わせる。同じなら補間なしで、`Player` と同じサンプル列になる。
pub const DEFAULT_SAMPLE_RATE: u32 = 48_000;

/// ハンドルからオーディオスレッドへ送る `Command` のキューの長さ。
pub const COMMAND_CAPACITY: usize = 64;
/// オーディオスレッドからハンドルへ送る通知のキューの長さ。あふれた通知は捨てる。
pub const NOTICE_CAPACITY: usize = 128;

/// [`PikoSoundData`] の設定。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PikoSoundSettings {
    /// 音量（kira の値。トゥイーンやモジュレータも使える）。
    pub volume: Value<Decibels>,
    /// 左右の位置（kira の値）。曲の中の `%pan` とは別に、曲全体を振る。
    pub panning: Value<Panning>,
    /// 鳴らし始めのフェードイン。
    pub fade_in_tween: Option<Tween>,
    /// 終わりまで来たらループ点（`*`、なければ頭）へ戻るか。
    pub looping: bool,
    /// ループで戻る回数の上限（`None` なら無限）。
    pub loop_limit: Option<u32>,
}

pikopiko_runtime::with_setters!(impl PikoSoundSettings {
    with_volume => volume: Value<Decibels>,
    with_panning => panning: Value<Panning>,
    with_fade_in_tween => fade_in_tween: Option<Tween>,
    with_looping => looping: bool,
    with_loop_limit => loop_limit: Option<u32>,
});

impl Default for PikoSoundSettings {
    fn default() -> Self {
        PikoSoundSettings {
            volume: Value::Fixed(Decibels::IDENTITY),
            panning: Value::Fixed(Panning::CENTER),
            fade_in_tween: None,
            looping: false,
            loop_limit: None,
        }
    }
}

/// kira で鳴らす pikopiko の曲（BGM 向け、リアルタイム生成）。`AudioManager::play` に渡す。
pub struct PikoSoundData {
    player: Player,
    settings: PikoSoundSettings,
    eq: OutputEq,
}

impl PikoSoundData {
    /// 曲の内蔵音源で、[`DEFAULT_SAMPLE_RATE`] で鳴らす。
    pub fn new(song: Arc<Song>) -> Self {
        Self::with_sample_rate(song, DEFAULT_SAMPLE_RATE)
    }

    /// `Player` を動かすサンプルレートを指定する。kira の出力と同じにすると補間が要らない。
    pub fn with_sample_rate(song: Arc<Song>, sample_rate: u32) -> Self {
        Self::from_player(Player::new(song, sample_rate))
    }

    /// 用意した `Player`（独自の音源やボイス、シーク済みなど）で鳴らす。
    /// `Player` の状態（一時停止、ミュート、範囲など）はそのまま引き継ぐ。
    pub fn from_player(player: Player) -> Self {
        let rate = player.sample_rate();
        PikoSoundData {
            player,
            settings: PikoSoundSettings::default(),
            eq: OutputEq::flat(rate),
        }
    }

    /// 出力の EQ を設定する（既定は何もしない）。鳴らし始めからかかる。
    ///
    /// `settings` は `Player` のサンプルレート（[`PikoSoundData::sample_rate`]）で作る。
    /// 違うと係数がずれて別の帯域にかかるので、受け付けずに `false` を返す（受け付けたら `true`）。
    #[must_use = "サンプルレートが違うと受け付けない（false）"]
    pub fn set_output_eq(&mut self, settings: EqSettings) -> bool {
        if settings.sample_rate() != self.player.sample_rate() {
            return false;
        }
        self.eq.set(settings);
        true
    }

    /// `Player` を動かすサンプルレート（出力の EQ の設定はこのレートで作る）。
    pub fn sample_rate(&self) -> u32 {
        self.player.sample_rate()
    }

    /// 効果音を登録する（[`Player::register_sfx`]）。鳴らすのは [`PikoSoundHandle::play_sfx`]。
    /// 効果音は BGM と同じ音源の曲で、BGM のチャンネルを借りて鳴る。
    pub fn register_sfx(&mut self, sfx: &Song) -> Result<SfxId, SfxError> {
        self.player.register_sfx(sfx)
    }

    /// 設定をまとめて差し替える。
    pub fn settings(mut self, settings: PikoSoundSettings) -> Self {
        self.settings = settings;
        self
    }

    /// ループ再生するか（BGM なら `true`）。
    pub fn looping(mut self, looping: bool) -> Self {
        self.settings.looping = looping;
        self
    }

    /// ループで戻る回数の上限。
    pub fn loop_limit(mut self, limit: Option<u32>) -> Self {
        self.settings.loop_limit = limit;
        self
    }

    /// 音量。
    pub fn volume(mut self, volume: impl Into<Value<Decibels>>) -> Self {
        self.settings.volume = volume.into();
        self
    }

    /// 左右の位置。
    pub fn panning(mut self, panning: impl Into<Value<Panning>>) -> Self {
        self.settings.panning = panning.into();
        self
    }

    /// 鳴らし始めのフェードイン。
    pub fn fade_in_tween(mut self, tween: impl Into<Option<Tween>>) -> Self {
        self.settings.fade_in_tween = tween.into();
        self
    }
}

/// フェードつきの再生状態の変更。
#[derive(Debug, Clone, Copy, PartialEq)]
enum StateCommand {
    Pause(Tween),
    Resume(Tween),
    Stop(Tween),
}

/// オーディオスレッドからハンドルへ知らせる値。
#[derive(Debug, Default)]
struct Shared {
    position: AtomicU64,
    loops_done: AtomicU32,
    state: AtomicU8,
}

fn state_to_u8(s: PlaybackState) -> u8 {
    match s {
        PlaybackState::Playing => 0,
        PlaybackState::Pausing => 1,
        PlaybackState::Paused => 2,
        PlaybackState::WaitingToResume => 3,
        PlaybackState::Resuming => 4,
        PlaybackState::Stopping => 5,
        PlaybackState::Stopped => 6,
    }
}

fn state_from_u8(v: u8) -> PlaybackState {
    match v {
        0 => PlaybackState::Playing,
        1 => PlaybackState::Pausing,
        2 => PlaybackState::Paused,
        3 => PlaybackState::WaitingToResume,
        4 => PlaybackState::Resuming,
        5 => PlaybackState::Stopping,
        _ => PlaybackState::Stopped,
    }
}

impl SoundData for PikoSoundData {
    type Error = std::convert::Infallible;
    type Handle = PikoSoundHandle;

    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), Self::Error> {
        let PikoSoundData {
            mut player,
            settings,
            eq,
        } = self;
        player.handle(Command::SetLooping(settings.looping));
        player.handle(Command::SetLoopLimit(settings.loop_limit));
        let (producer, consumer) = rtrb::RingBuffer::new(COMMAND_CAPACITY);
        let (notice_tx, notice_rx) = rtrb::RingBuffer::new(NOTICE_CAPACITY);
        let (volume_w, volume_r) = command_writer_and_reader();
        let (panning_w, panning_r) = command_writer_and_reader();
        let (state_w, state_r) = command_writer_and_reader();
        let (eq_w, eq_r) = command_writer_and_reader();
        let shared = Arc::new(Shared::default());
        let (fade, state) = match settings.fade_in_tween {
            Some(tween) => {
                let mut p = Parameter::new(Value::Fixed(Decibels::SILENCE), Decibels::SILENCE);
                p.set(Value::Fixed(Decibels::IDENTITY), tween);
                (p, PlaybackState::Resuming)
            }
            None => (
                Parameter::new(Value::Fixed(Decibels::IDENTITY), Decibels::IDENTITY),
                PlaybackState::Playing,
            ),
        };
        shared.state.store(state_to_u8(state), Ordering::Relaxed);
        let eq_rate = player.sample_rate();
        let sound = PikoSound {
            player_rate: player.sample_rate() as f64,
            player,
            commands: consumer,
            notices: notice_tx,
            volume: Parameter::new(settings.volume, Decibels::IDENTITY),
            volume_reader: volume_r,
            panning: Parameter::new(settings.panning, Panning::CENTER),
            panning_reader: panning_r,
            state_reader: state_r,
            eq,
            eq_reader: eq_r,
            fade,
            state,
            shared: shared.clone(),
            prev: [0.0; 2],
            next: [0.0; 2],
            frac: 0.0,
            primed: false,
            prev_ended: false,
            next_ended: false,
        };
        let handle = PikoSoundHandle {
            commands: producer,
            notices: notice_rx,
            volume: volume_w,
            panning: panning_w,
            state: state_w,
            eq: eq_w,
            eq_rate,
            shared,
        };
        Ok((Box::new(sound), handle))
    }
}

/// kira の中で動く pikopiko の曲。[`PikoSoundData`] から作られる。
pub struct PikoSound {
    player: Player,
    player_rate: f64,
    commands: rtrb::Consumer<Command>,
    notices: rtrb::Producer<Notice>,
    volume: Parameter<Decibels>,
    volume_reader: CommandReader<ValueChangeCommand<Decibels>>,
    panning: Parameter<Panning>,
    panning_reader: CommandReader<ValueChangeCommand<Panning>>,
    state_reader: CommandReader<StateCommand>,
    /// 出力の EQ（`Player` の出力にかける。補間・音量・パンの前）。
    eq: OutputEq,
    /// ハンドルからの EQ の差し替え（最後に書いた設定だけが届く）。
    eq_reader: CommandReader<EqSettings>,
    /// 一時停止・再開・停止のフェード。
    fade: Parameter<Decibels>,
    state: PlaybackState,
    shared: Arc<Shared>,
    // レートを合わせるための補間（`prev` と `next` の間の `frac` の位置を出す）
    prev: [f32; 2],
    next: [f32; 2],
    frac: f64,
    primed: bool,
    /// `prev` / `next` が、曲が終わった後の（無音の）フレームか。
    prev_ended: bool,
    next_ended: bool,
}

impl PikoSound {
    /// `Player` の次の1フレームと、それが曲の終わった後の無音か。
    fn render_one(&mut self) -> ([f32; 2], bool) {
        let ended = self.player.is_finished();
        let mut b = [[0.0f32; 2]; 1];
        self.player.render(&mut b);
        (self.eq.process(b[0]), ended)
    }

    /// 出力の1フレーム。`step` は出力1フレームあたりに進める `Player` のフレーム数。
    fn next_frame(&mut self, step: f64) -> [f32; 2] {
        if !self.primed {
            (self.prev, self.prev_ended) = self.render_one();
            (self.next, self.next_ended) = self.render_one();
            self.frac = 0.0;
            self.primed = true;
        }
        let f = self.frac as f32;
        let out = [
            self.prev[0] + (self.next[0] - self.prev[0]) * f,
            self.prev[1] + (self.next[1] - self.prev[1]) * f,
        ];
        self.frac += step;
        while self.frac >= 1.0 {
            self.frac -= 1.0;
            self.prev = self.next;
            self.prev_ended = self.next_ended;
            (self.next, self.next_ended) = self.render_one();
        }
        out
    }

    fn apply_state_command(&mut self, c: StateCommand) {
        if self.state == PlaybackState::Stopped {
            return;
        }
        match c {
            StateCommand::Pause(t) => {
                self.state = PlaybackState::Pausing;
                self.fade.set(Value::Fixed(Decibels::SILENCE), t);
            }
            StateCommand::Resume(t) => {
                self.state = PlaybackState::Resuming;
                self.fade.set(Value::Fixed(Decibels::IDENTITY), t);
            }
            StateCommand::Stop(t) => {
                self.state = PlaybackState::Stopping;
                self.fade.set(Value::Fixed(Decibels::SILENCE), t);
            }
        }
    }

    fn publish(&mut self) {
        // 通知をハンドルへ（いっぱいなら捨てる）
        while let Some(n) = self.player.poll_notice() {
            let _ = self.notices.push(n);
        }
        let s = &self.shared;
        s.position.store(self.player.position(), Ordering::Relaxed);
        s.loops_done
            .store(self.player.loops_done(), Ordering::Relaxed);
        s.state.store(state_to_u8(self.state), Ordering::Release);
    }
}

impl Sound for PikoSound {
    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        // ハンドルからの操作
        let mut moved = false;
        while let Ok(c) = self.commands.pop() {
            self.player.handle(c);
            moved = true;
        }
        if moved {
            // 位置が変わったかもしれないので、先読みしたフレームを捨てる
            self.primed = false;
        }
        self.volume.read_command(&mut self.volume_reader);
        self.panning.read_command(&mut self.panning_reader);
        if let Some(c) = self.state_reader.read() {
            self.apply_state_command(c);
        }
        if let Some(eq) = self.eq_reader.read() {
            self.eq.set(eq);
        }
        let block = dt * out.len() as f64;
        self.volume.update(block, info);
        self.panning.update(block, info);
        let fade_done = self.fade.update(block, info);
        if fade_done {
            self.state = match self.state {
                PlaybackState::Pausing => PlaybackState::Paused,
                PlaybackState::Resuming => PlaybackState::Playing,
                PlaybackState::Stopping => PlaybackState::Stopped,
                s => s,
            };
        }
        if matches!(self.state, PlaybackState::Paused | PlaybackState::Stopped) {
            out.fill(Frame::ZERO);
            self.publish();
            return;
        }
        let mut step = self.player_rate * dt;
        if (step - 1.0).abs() < 1e-9 {
            // 同じレートなら補間しない（Player と同じサンプル列）
            step = 1.0;
        }
        if !step.is_finite() || step <= 0.0 {
            out.fill(Frame::ZERO);
            self.publish();
            return;
        }
        let n = out.len() as f64;
        for (i, frame) in out.iter_mut().enumerate() {
            let t = (i + 1) as f64 / n;
            let [l, r] = self.next_frame(step);
            let amp = self.volume.interpolated_value(t).as_amplitude()
                * self.fade.interpolated_value(t).as_amplitude();
            *frame = (Frame::new(l, r) * amp).panned(self.panning.interpolated_value(t));
        }
        // 曲の最後のフレームまで出し切ったら終わり
        if self.primed && self.prev_ended {
            self.state = PlaybackState::Stopped;
        }
        self.publish();
    }

    fn finished(&self) -> bool {
        self.state == PlaybackState::Stopped
    }
}

/// [`PikoSoundData`] を鳴らしているサウンドの操作。ゲームのスレッドから使う。
///
/// ハンドルを捨てても音は鳴り続ける（kira の `StaticSoundHandle` と同じ）。
pub struct PikoSoundHandle {
    commands: rtrb::Producer<Command>,
    notices: rtrb::Consumer<Notice>,
    volume: CommandWriter<ValueChangeCommand<Decibels>>,
    panning: CommandWriter<ValueChangeCommand<Panning>>,
    state: CommandWriter<StateCommand>,
    eq: CommandWriter<EqSettings>,
    /// `Player` のサンプルレート（EQ の設定の検査に使う）。
    eq_rate: u32,
    shared: Arc<Shared>,
}

impl PikoSoundHandle {
    /// 出力の EQ を差し替える。次の `process` から効く（続けて呼ぶと最後の設定だけが届く）。
    /// レートを合わせる補間のために `Player` の出力を 2 フレーム先読みしているので、
    /// 先読み済みの 2 フレームは前の設定のまま鳴る。
    ///
    /// `settings` は `Player` のサンプルレート（[`PikoSoundHandle::sample_rate`]）で作る。
    /// 違うと受け付けずに `false` を返す（受け付けたら `true`）。外すときは `EqSettings::flat` を渡す。
    /// 係数が大きく変わると小さなプチッという音が出ることがあるので、曲の切れ目などで差し替える。
    #[must_use = "サンプルレートが違うと受け付けない（false）"]
    pub fn set_output_eq(&mut self, settings: EqSettings) -> bool {
        if settings.sample_rate() != self.eq_rate {
            return false;
        }
        self.eq.write(settings);
        true
    }

    /// `Player` を動かすサンプルレート（出力の EQ の設定はこのレートで作る）。
    pub fn sample_rate(&self) -> u32 {
        self.eq_rate
    }

    /// 再生状態。曲が終わるか `stop` のフェードが終わると `Stopped` になり、
    /// kira はそのサウンドを取り除く。
    pub fn state(&self) -> PlaybackState {
        state_from_u8(self.shared.state.load(Ordering::Acquire))
    }

    /// 現在の再生位置（tick。4分音符 = [`crate::PPQ`] tick）。
    pub fn position(&self) -> u64 {
        self.shared.position.load(Ordering::Relaxed)
    }

    /// ループ再生で戻った回数。
    pub fn loops_done(&self) -> u32 {
        self.shared.loops_done.load(Ordering::Relaxed)
    }

    /// フェードアウトしながら一時停止する（位置は保つ）。
    pub fn pause(&mut self, tween: Tween) {
        self.state.write(StateCommand::Pause(tween));
    }

    /// フェードインしながら再開する。
    pub fn resume(&mut self, tween: Tween) {
        self.state.write(StateCommand::Resume(tween));
    }

    /// フェードアウトしてから止める。止めたサウンドは再開できない（kira が取り除く）。
    pub fn stop(&mut self, tween: Tween) {
        self.state.write(StateCommand::Stop(tween));
    }

    /// 音量を変える。
    pub fn set_volume(&mut self, volume: impl Into<Value<Decibels>>, tween: Tween) {
        self.volume.write(ValueChangeCommand {
            target: volume.into(),
            tween,
        });
    }

    /// 左右の位置を変える。
    pub fn set_panning(&mut self, panning: impl Into<Value<Panning>>, tween: Tween) {
        self.panning.write(ValueChangeCommand {
            target: panning.into(),
            tween,
        });
    }

    /// `pikopiko::Command` をそのまま送る。キューが満杯なら `Err` で返す。
    ///
    /// `Command::Pause` / `Play` / `Stop` / `SetVolume` は `Player` そのものを操作する
    /// （フェードなし）。フェードつきの操作と kira の音量は、このハンドルのメソッドを使う。
    pub fn send(&mut self, command: Command) -> Result<(), Command> {
        self.commands.push(command).map_err(|e| match e {
            rtrb::PushError::Full(c) => c,
        })
    }

    /// 登録した効果音（[`PikoSoundData::register_sfx`]）を、BGM のチャンネルを借りて鳴らす
    /// （`Command::PlaySfx`）。鳴らせなかったときは通知 [`Notice::SfxRejected`] が来る。
    pub fn play_sfx(
        &mut self,
        sfx: SfxId,
        channels: SfxChannels,
        priority: u8,
    ) -> Result<(), Command> {
        self.send(Command::PlaySfx {
            sfx,
            channels,
            priority,
            looping: false,
        })
    }

    /// 通知（マーカー・ループ・終わり・効果音など）を 1 つ取り出す。受け取る通知は
    /// `Command::SetNotify` で選ぶ。キュー（[`NOTICE_CAPACITY`] 件）があふれた分は捨てられる。
    pub fn poll_notice(&mut self) -> Option<Notice> {
        self.notices.pop().ok()
    }

    /// 指定の tick へ移動する（`Command::Seek`）。
    pub fn seek(&mut self, tick: u64) -> Result<(), Command> {
        self.send(Command::Seek(tick))
    }

    /// テンポ倍率（`Command::SetTempoScale`）。音量エンベロープの速さは変わらない。
    pub fn set_tempo_scale(&mut self, scale: f32) -> Result<(), Command> {
        self.send(Command::SetTempoScale(scale))
    }

    /// ループ再生するか（`Command::SetLooping`）。
    pub fn set_looping(&mut self, looping: bool) -> Result<(), Command> {
        self.send(Command::SetLooping(looping))
    }

    /// ループで戻る回数の上限（`Command::SetLoopLimit`）。
    pub fn set_loop_limit(&mut self, limit: Option<u32>) -> Result<(), Command> {
        self.send(Command::SetLoopLimit(limit))
    }

    /// トラックの消音（`Command::SetMute`）。パート切り替えに使える。
    pub fn set_mute(&mut self, track: u8, muted: bool) -> Result<(), Command> {
        self.send(Command::SetMute { track, muted })
    }

    /// 1トラックだけを鳴らす（`Command::SetSolo`）。
    pub fn set_solo(&mut self, track: Option<u8>) -> Result<(), Command> {
        self.send(Command::SetSolo(track))
    }

    /// 移調（`Command::SetTranspose`、半音）。
    pub fn set_transpose(&mut self, semitones: i8) -> Result<(), Command> {
        self.send(Command::SetTranspose(semitones))
    }

    /// 再生範囲（`Command::SetRange`）。
    pub fn set_range(&mut self, start: u64, end: Option<u64>) -> Result<(), Command> {
        self.send(Command::SetRange { start, end })
    }
}

/// 曲を事前レンダリングして kira の `StaticSoundData` にする（効果音・ジングル向け）。
/// 内蔵音源で鳴らす。逆再生、再生速度、区間ループなどは kira の設定で行う。
pub fn static_sound_data(song: &Song, sample_rate: u32) -> StaticSoundData {
    frames_to_static(crate::render_to_vec(song, sample_rate), sample_rate)
}

/// ループ点（`*`、なければ頭）へ `loops` 回戻りながら事前レンダリングする。
pub fn static_sound_data_looped(song: &Song, sample_rate: u32, loops: u32) -> StaticSoundData {
    frames_to_static(
        crate::render_to_vec_looped(song, sample_rate, loops),
        sample_rate,
    )
}

fn frames_to_static(samples: Vec<[f32; 2]>, sample_rate: u32) -> StaticSoundData {
    let frames: Vec<Frame> = samples.into_iter().map(|[l, r]| Frame::new(l, r)).collect();
    StaticSoundData {
        sample_rate,
        frames: frames.into(),
        settings: StaticSoundSettings::default(),
        slice: None,
    }
}
