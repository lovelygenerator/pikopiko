//! Audio output (`output` feature): opens a device with cpal and plays the game mixer.
//!
//! cpal でオーディオデバイスを開き、[`Mixer`] の出力を流す。
//!
//! 既定の出力デバイスが変わったら（ヘッドホンの抜き差し、OS の設定での出力先の切り替えなど）、
//! または開いているデバイスが使えなくなったら、新しい既定のデバイスで開き直し、同じミキサーで鳴らし続ける。
//! 鳴っている曲・クリップ・バスの状態はそのまま続く。
//!
//! 仕組み：
//!
//! - ストリームは見張りのスレッドが開いて持つ（cpal のストリームはスレッドをまたいで渡せない環境があり、
//!   cpal がスレッドに結び付けて作るもの（Windows の機器の一覧など）もあるため、cpal の呼び出しは
//!   すべてこのスレッドで行う）。
//! - ミキサーはストリームのコールバックが持つ包み（`Holder`）に入れておき、ストリームを捨てると包みが
//!   落ちるときにミキサーを見張りのスレッドへ送り返す。見張りのスレッドは、それを次のストリームへ渡す。
//!   ロックは使わないので、コールバックが待つことはない。
//! - いつ開き直すか：開いているストリームのエラーの知らせ（使えなくなった・作り直しが要る）を受けたとき。
//!   加えて、見張りのスレッドが 0.5 秒ごとに既定のデバイスを調べる。Windows はデバイスの ID だけを比べる
//!   （設定まで問い合わせると、そのたびに音声クライアントを起動してしまうため）。macOS は、鳴らしている間に
//!   問い合わせると雑音が出ることがあるので調べない。
//! - Windows では、既定のデバイスを一覧から実際の機器として選び直して開く（`pick_device`）。cpal の
//!   「既定に付いていく仮想のデバイス」として開くと、出力先を OS の設定で切り替えたあと、開き直しが
//!   スレッドモードの不一致で失敗し続けることがあったため。
//! - 開けなかったら、100 ms から 1 秒まで間を広げながら開けるまでやり直す。エラーは画面に書かず、
//!   [`Output::take_error`](crate::output::Output::take_error) で読めるようにする（表示は使う側が決める）。
//!
//! 新しいデバイスの既定のサンプルレートがミキサーと違うときは、まずミキサーのレートで開けるか試す。
//! 開けなければ、コールバックの中で線形補間してレートを合わせる（曲の `Player` は作り直さない。音源を
//! 作り直すとメモリを確保するため）。

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, SampleFormat, SizedSample, SupportedBufferSize};

use crate::mixer::{mixer, Mixer, MixerHandle};

/// デバイスを開けなかった理由。
#[derive(Debug)]
#[non_exhaustive]
pub enum OutputError {
    /// 出力デバイスが見つからない。
    NoDevice,
    /// 名前か識別子で指定した出力デバイスが見つからない（[`Output::open_device`]）。
    DeviceNotFound(String),
    /// デバイスがこの形式のサンプルに対応していない。
    UnsupportedFormat(SampleFormat),
    /// cpal からのエラー。
    Backend(cpal::Error),
}

impl crate::text::Localized for OutputError {
    fn text_key(&self) -> &'static str {
        match self {
            OutputError::NoDevice => "err-output-no-device",
            OutputError::DeviceNotFound(_) => "err-output-device-not-found",
            OutputError::UnsupportedFormat(_) => "err-output-format",
            OutputError::Backend(e) => backend_key(e.kind()),
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::Str;
        match self {
            OutputError::UnsupportedFormat(s) => f("format", Str(&format!("{s:?}"))),
            // 種類の決まった文で足りないときだけ、cpal の文（英語）を添える
            OutputError::Backend(e) if backend_key(e.kind()) == "err-output-backend" => {
                f("error", Str(&e.to_string()))
            }
            OutputError::Backend(_) => {}
            OutputError::NoDevice => {}
            OutputError::DeviceNotFound(name) => f("name", Str(name)),
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::mixer::game::text_table::CATALOGS
    }
}

/// cpal のエラーの種類ごとの文のキー。種類の決まった文がなければ `err-output-backend`
/// （cpal の文を添える）。
fn backend_key(kind: cpal::ErrorKind) -> &'static str {
    use cpal::ErrorKind as K;
    match kind {
        K::DeviceBusy => "err-output-device-busy",
        K::DeviceNotAvailable => "err-output-device-unavailable",
        K::HostUnavailable => "err-output-host-unavailable",
        K::PermissionDenied => "err-output-permission-denied",
        K::ResourceExhausted => "err-output-resource-exhausted",
        K::StreamInvalidated => "err-output-stream-invalidated",
        K::UnsupportedConfig => "err-output-unsupported-config",
        K::UnsupportedOperation => "err-output-unsupported-operation",
        _ => "err-output-backend",
    }
}

impl core::fmt::Display for OutputError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for OutputError {}

impl From<cpal::Error> for OutputError {
    fn from(e: cpal::Error) -> Self {
        OutputError::Backend(e)
    }
}

/// デバイスを開くときの設定。既定（`Default`）はデバイスの既定の設定で、既定のデバイスの変化に追従する。
/// フィールドは増えることがあるので（`#[non_exhaustive]`）、外のクレートからは構造体の式では作れない。
/// `OutputOptions::default().with_buffer_frames(Some(256))` のように、既定から `with_…` で変えて作る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct OutputOptions {
    /// 出力のバッファの大きさ（フレーム数）。音の遅れはおおよそ「バッファの大きさ ÷ サンプルレート」で、
    /// 小さいほど効果音が早く鳴るが、処理が間に合わないと音が途切れる。`None` は OS の既定
    /// （大きめのことが多い）。デバイスが受け付ける範囲に収めて頼む（[`buffer_size`]）。
    /// OS が別の大きさにすることもある（cpal の `BufferSize::Fixed` と同じ）。
    pub buffer_frames: Option<u32>,
    /// 既定の出力デバイスが変わったら、新しいデバイスで開き直すか（既定は `true`）。`false` でも、
    /// 開いているデバイスが使えなくなったときは既定のデバイスで開き直す。
    pub follow_default_device: bool,
    /// ミキサーのサンプルレート（Hz）。`None` は最初に開くデバイスの既定のレート。デバイスがこのレートで
    /// 開けないときは、コールバックの中で補間してデバイスのレートに合わせる。
    pub sample_rate: Option<u32>,
}

pikopiko_runtime::with_setters!(impl OutputOptions {
    with_buffer_frames => buffer_frames: Option<u32>,
    with_follow_default_device => follow_default_device: bool,
    with_sample_rate => sample_rate: Option<u32>,
});

impl Default for OutputOptions {
    fn default() -> Self {
        OutputOptions {
            buffer_frames: None,
            follow_default_device: true,
            sample_rate: None,
        }
    }
}

impl OutputOptions {
    /// スマートフォンやゲームで、効果音の遅れを小さくしたいときの目安（256 フレーム。48 kHz で約 5ms）。
    pub const LOW_LATENCY: OutputOptions = OutputOptions {
        buffer_frames: Some(256),
        follow_default_device: true,
        sample_rate: None,
    };
}

/// 頼むバッファの大きさを決める。デバイスが範囲を知らせていればその中に収め、知らせていなければ
/// 頼まれたとおりにする。`None`（頼まない）か 0 なら OS の既定。
pub fn buffer_size(requested: Option<u32>, supported: &SupportedBufferSize) -> BufferSize {
    match (requested.filter(|&n| n > 0), supported) {
        (None, _) => BufferSize::Default,
        (Some(n), SupportedBufferSize::Range { min, max }) => {
            BufferSize::Fixed(n.clamp(*min, (*max).max(*min)))
        }
        (Some(n), SupportedBufferSize::Unknown) => BufferSize::Fixed(n),
    }
}

/// 出力デバイスの情報（[`devices`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DeviceInfo {
    /// 表示の名前（[`Output::open_device`] に渡せる）。
    pub name: String,
    /// OS のデバイスの識別子（名前が重なるときに [`Output::open_device`] に渡す）。得られなければ `None`。
    pub id: Option<String>,
    /// いまの既定の出力デバイスか。
    pub is_default: bool,
    /// 既定のサンプルレート（Hz）とチャンネル数。問い合わせられなければ `None`。
    pub default_sample_rate: Option<u32>,
    pub channels: Option<u16>,
}

/// Lists the audio output devices.
///
/// 出力デバイスの一覧（OS の並び順）。デバイスを開かずに問い合わせるだけ。
pub fn devices() -> Result<Vec<DeviceInfo>, OutputError> {
    let host = cpal::default_host();
    let default_id = host
        .default_output_device()
        .and_then(|d| d.id().ok())
        .map(|i| i.to_string());
    let mut out = Vec::new();
    for d in host.output_devices()? {
        let id = d.id().ok().map(|i| i.to_string());
        let config = d.default_output_config().ok();
        out.push(DeviceInfo {
            name: d.to_string(),
            is_default: id.is_some() && id == default_id,
            id,
            default_sample_rate: config.as_ref().map(|c| c.sample_rate()),
            channels: config.as_ref().map(|c| c.channels()),
        });
    }
    Ok(out)
}

/// 見張りのスレッドと共有する値。
struct Shared {
    stop: AtomicBool,
    /// 開いているデバイスが使えなくなった（コールバックのエラーで立つ）。
    lost: AtomicBool,
    /// いまストリームが開いて鳴っているか。
    connected: AtomicBool,
    changes: AtomicU32,
    channels: AtomicU32,
    buffer: AtomicU32,
    /// 開き直しに失敗したときのエラー（最後の 1 つ）。見張りのスレッドと使う側だけが触る（オーディオスレッドは触らない）。
    error: Mutex<Option<OutputError>>,
}

/// 見張りのスレッドがデバイスを調べる間隔（Windows・macOS 以外）。
const CHECK_INTERVAL: Duration = Duration::from_millis(500);
/// 開き直しに失敗したとき、最初にやり直すまでの間。失敗が続くと倍にしていく。
const RETRY_FIRST: Duration = Duration::from_millis(100);
/// やり直しの間の上限。
const RETRY_MAX: Duration = Duration::from_secs(1);
/// 開いた直後に、出力の遅れの知らせを使わないコールバックの回数（切り替えの直後は時刻が落ち着かないため）。
const LATENCY_SETTLE_CALLBACKS: u32 = 8;

/// An open audio output device. It derefs to [`MixerHandle`], stops the sound when dropped, and reopens when the default output device changes.
///
/// 開いた出力デバイス。[`MixerHandle`] のメソッドがそのまま使える（`Deref`）。
/// 落とすと（drop）音が止まる。既定の出力デバイスが変わると開き直して鳴らし続ける（[`OutputOptions`]）。
pub struct Output {
    handle: MixerHandle,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Output {
    /// 既定の出力デバイスを、既定の設定で開く。
    pub fn open_default() -> Result<Output, OutputError> {
        Output::open(&OutputOptions::default())
    }

    /// 既定の出力デバイスを、設定を指定して開く。
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use pikopiko::output::{Output, OutputOptions};
    /// let out = Output::open(&OutputOptions::default().with_buffer_frames(Some(256)))?;
    /// println!("{:?} フレーム", out.buffer_frames());
    /// # Ok(())
    /// # }
    /// ```
    pub fn open(opts: &OutputOptions) -> Result<Output, OutputError> {
        Output::open_with(None, opts)
    }

    /// Opens the output device with this name or id (see [`devices`]).
    ///
    /// 名前か識別子（[`devices`] の `name`・`id`）で選んだ出力デバイスを開く。識別子が同じもの、なければ名前が
    /// 同じもの（大文字と小文字は区別しない）を開く。見つからなければ [`OutputError::DeviceNotFound`]。
    /// 既定のデバイスが変わっても付いていかない（`follow_default_device` は見ない）。使えなくなったら、
    /// 同じデバイスが戻るまで開き直しをやり直す。
    pub fn open_device(device: &str, opts: &OutputOptions) -> Result<Output, OutputError> {
        Output::open_with(Some(device.to_string()), opts)
    }

    fn open_with(device: Option<String>, opts: &OutputOptions) -> Result<Output, OutputError> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            lost: AtomicBool::new(false),
            connected: AtomicBool::new(false),
            changes: AtomicU32::new(0),
            channels: AtomicU32::new(0),
            buffer: AtomicU32::new(0),
            error: Mutex::new(None),
        });
        let (tx, rx) = mpsc::sync_channel(1);
        let opts = *opts;
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name("pikopiko-output".into())
            .spawn(move || watch(opts, device.as_deref(), s, tx))
            .map_err(|_| OutputError::NoDevice)?;
        match rx.recv() {
            Ok(Ok(handle)) => Ok(Output {
                handle,
                shared,
                thread: Some(thread),
            }),
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                let _ = thread.join();
                Err(OutputError::NoDevice)
            }
        }
    }

    /// 頼んだバッファの大きさ（フレーム数）。OS の既定にしたときは `None`。
    pub fn buffer_frames(&self) -> Option<u32> {
        match self.shared.buffer.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n),
        }
    }

    /// 出力のチャンネル数（開き直すと変わることがある）。
    pub fn channels(&self) -> u16 {
        self.shared.channels.load(Ordering::Relaxed) as u16
    }

    /// 出力デバイスを開き直した回数（既定のデバイスが変わった・使えなくなったとき）。ログや画面の知らせに使う。
    pub fn device_changes(&self) -> u32 {
        self.shared.changes.load(Ordering::Relaxed)
    }

    /// いま出力デバイスに音を出しているか。デバイスが変わって開き直している間や、開けずにやり直している間は
    /// `false`（その間、曲もクリップも進まない）。
    pub fn is_connected(&self) -> bool {
        self.shared.connected.load(Ordering::Relaxed)
    }

    /// 開き直しに失敗したときのエラーを取り出す（最後の 1 つ。取り出すと空になる）。開けるまで自動で
    /// やり直しているので、知らせるかどうか・どう見せるかは使う側が決める。
    pub fn take_error(&mut self) -> Option<OutputError> {
        self.shared.error.lock().ok().and_then(|mut e| e.take())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}

impl Deref for Output {
    type Target = MixerHandle;
    fn deref(&self) -> &MixerHandle {
        &self.handle
    }
}

impl DerefMut for Output {
    fn deref_mut(&mut self) -> &mut MixerHandle {
        &mut self.handle
    }
}

/// ストリームのコールバックが持つ、ミキサーの包み。落ちるとき（ストリームを捨てたとき）にミキサーを
/// 見張りのスレッドへ送り返す。
struct Holder {
    mixer: Option<Box<Mixer>>,
    back: rtrb::Producer<Box<Mixer>>,
    resample: Option<Resampler>,
}

impl Drop for Holder {
    fn drop(&mut self) {
        if let Some(m) = self.mixer.take() {
            let _ = self.back.push(m);
        }
    }
}

/// ミキサーのレートから出力のレートへ、線形補間で合わせる（デバイスがミキサーのレートで開けないとき）。
/// 一時領域は開くときに確保し、コールバックの中では確保しない。
struct Resampler {
    /// 出力 1 フレームで進むミキサーのフレーム数。
    ratio: f64,
    src: Vec<[f32; 2]>,
    /// `src` の中で次に読む位置。
    next: usize,
    prev: [f32; 2],
    cur: [f32; 2],
    /// `prev` から `cur` への割合。
    frac: f64,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Resampler {
        Resampler {
            ratio: f64::from(from) / f64::from(to.max(1)),
            src: vec![[0.0; 2]; 256],
            next: 256,
            prev: [0.0; 2],
            cur: [0.0; 2],
            frac: 0.0,
        }
    }

    fn pull(&mut self, mixer: &mut Mixer) -> [f32; 2] {
        if self.next >= self.src.len() {
            mixer.process_stereo(&mut self.src);
            self.next = 0;
        }
        let f = self.src[self.next];
        self.next += 1;
        f
    }

    fn fill(&mut self, mixer: &mut Mixer, out: &mut [[f32; 2]]) {
        for o in out.iter_mut() {
            while self.frac >= 1.0 {
                self.prev = self.cur;
                self.cur = self.pull(mixer);
                self.frac -= 1.0;
            }
            let t = self.frac as f32;
            o[0] = self.prev[0] + (self.cur[0] - self.prev[0]) * t;
            o[1] = self.prev[1] + (self.cur[1] - self.prev[1]) * t;
            self.frac += self.ratio;
        }
    }
}

/// 開いているストリーム（1 つの世代）。見張りのスレッドが持ち、捨てるとミキサーが送り返される。
struct Generation {
    stream: cpal::Stream,
    device_id: Option<String>,
    /// 開いたときの出力のレート（Hz）。既定のデバイスのレートが変わったかを見る Linux などでだけ
    /// 読む（Windows は機器の識別子、macOS は使えなくなった知らせで開き直すので読まない）。
    #[cfg_attr(any(target_os = "windows", target_os = "macos"), allow(dead_code))]
    rate: u32,
}

impl Generation {
    /// ストリームを捨てる（包みが落ち、ミキサーが送り返される）。
    fn close(self) {
        drop(self.stream);
    }
}

/// 開けなかったときの結果。ミキサーを包みに入れる前に失敗したら、ミキサーをそのまま返す。
type OpenFailure = (OutputError, Option<Box<Mixer>>);

/// 開くデバイスを選ぶ。
///
/// Windows では、いまの既定のデバイスを一覧から実際の機器として選び直す。cpal の既定のデバイス
/// （`default_output_device`）は「既定に付いていく仮想のデバイス」として開かれるが、出力先を OS の設定で
/// 切り替えたあとに開き直すと、`Failed to get audio client`（スレッドモードの不一致）で開けなくなることが
/// あった。実際の機器として開く方式は、昔から使われている開き方で、切り替えの見張りは見張りのスレッドが
/// 行う（[`default_changed`]）。
#[cfg(target_os = "windows")]
fn pick_default(host: &cpal::Host) -> Option<cpal::Device> {
    let default = host.default_output_device()?;
    let id = default.id().ok();
    if let (Some(id), Ok(mut devices)) = (id, host.output_devices()) {
        if let Some(d) = devices.find(|d| d.id().ok().as_ref() == Some(&id)) {
            return Some(d);
        }
    }
    Some(default)
}

/// 開くデバイスを選ぶ（既定のデバイス）。
#[cfg(not(target_os = "windows"))]
fn pick_default(host: &cpal::Host) -> Option<cpal::Device> {
    host.default_output_device()
}

/// 開くデバイスを選ぶ。`device` があれば、識別子が同じもの、なければ名前が同じもの（大文字と小文字は区別しない）。
fn pick_device(host: &cpal::Host, device: Option<&str>) -> Result<cpal::Device, OutputError> {
    let Some(want) = device else {
        return pick_default(host).ok_or(OutputError::NoDevice);
    };
    let not_found = || OutputError::DeviceNotFound(want.to_string());
    let all: Vec<cpal::Device> = host.output_devices().map_err(|_| not_found())?.collect();
    let by_id = all
        .iter()
        .position(|d| d.id().ok().is_some_and(|i| i.to_string() == want));
    let by_name = || {
        all.iter()
            .position(|d| d.to_string().eq_ignore_ascii_case(want))
    };
    by_id
        .or_else(by_name)
        .map(|i| all.into_iter().nth(i).expect("位置は一覧の中"))
        .ok_or_else(not_found)
}

/// 既定のデバイスでストリームを開き、ミキサーを渡して鳴らし始める。開けたら世代を返す。
/// 包みに入れたあとで失敗したときのミキサーは `back` の相手（見張りのスレッドの受け口）に戻る。
fn open_generation(
    host: &cpal::Host,
    device: Option<&str>,
    mixer: Box<Mixer>,
    back: rtrb::Producer<Box<Mixer>>,
    opts: OutputOptions,
    shared: &Arc<Shared>,
) -> Result<Generation, OpenFailure> {
    let device = match pick_device(host, device) {
        Ok(d) => d,
        Err(e) => return Err((e, Some(mixer))),
    };
    let (stream, rate) = start(&device, &opts, shared, mixer, back)?;
    Ok(Generation {
        stream,
        device_id: device.id().ok().map(|i| i.to_string()),
        rate,
    })
}

/// 見張りのスレッド：最初に開いて結果を返し、そのあとはデバイスの変化を見張って開き直す。
/// cpal の呼び出しはすべてこのスレッドで行う（cpal がスレッドに結び付けて作るものがあるため）。
fn watch(
    opts: OutputOptions,
    device: Option<&str>,
    shared: Arc<Shared>,
    ready: mpsc::SyncSender<Result<MixerHandle, OutputError>>,
) {
    let host = cpal::default_host();
    // 最初のデバイスのレートでミキサーを作る
    let first = pick_device(&host, device).and_then(|d| Ok(d.default_output_config()?));
    let supported = match first {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    let (handle, m) = mixer(opts.sample_rate.unwrap_or(supported.sample_rate()));
    let (back_tx, mut back_rx) = rtrb::RingBuffer::<Box<Mixer>>::new(1);
    let generation = match open_generation(&host, device, Box::new(m), back_tx, opts, &shared) {
        Ok(g) => g,
        Err((e, _)) => {
            let _ = ready.send(Err(e));
            return;
        }
    };
    shared.connected.store(true, Ordering::Release);
    if ready.send(Ok(handle)).is_err() {
        generation.close();
        return;
    }
    let mut current = Some(generation);
    let mut spare: Option<Box<Mixer>> = None;
    let mut retry = RETRY_FIRST;
    loop {
        let wait = if current.is_some() {
            CHECK_INTERVAL
        } else {
            retry
        };
        std::thread::park_timeout(wait);
        if shared.stop.load(Ordering::Acquire) {
            break;
        }
        let lost = shared.lost.swap(false, Ordering::AcqRel);
        let need = match &current {
            None => true,
            // 名前で選んだデバイスは、既定のデバイスが変わっても付いていかない
            Some(g) => {
                lost || (device.is_none()
                    && opts.follow_default_device
                    && default_changed(&host, g))
            }
        };
        if !need {
            continue;
        }
        // 今のストリームを捨てる。包みが落ちて、ミキサーが戻ってくる
        if let Some(g) = current.take() {
            g.close();
            shared.connected.store(false, Ordering::Release);
        }
        if spare.is_none() {
            spare = back_rx.pop().ok();
        }
        let Some(m) = spare.take() else {
            // ミキサーが戻らない（起きないはず）。これ以上は開けない
            break;
        };
        let (tx, rx) = rtrb::RingBuffer::new(1);
        back_rx = rx;
        match open_generation(&host, device, m, tx, opts, &shared) {
            Ok(g) => {
                current = Some(g);
                retry = RETRY_FIRST;
                shared.connected.store(true, Ordering::Release);
                shared.changes.fetch_add(1, Ordering::Relaxed);
            }
            Err((e, m)) => {
                // 包みに入れる前に失敗したらここに、入れたあとなら受け口に戻っている
                spare = m.or_else(|| back_rx.pop().ok());
                if let Ok(mut slot) = shared.error.lock() {
                    *slot = Some(e);
                }
                retry = (retry * 2).min(RETRY_MAX);
            }
        }
    }
    if let Some(g) = current.take() {
        g.close();
    }
    shared.connected.store(false, Ordering::Release);
}

/// 既定のデバイスが、開いているものと違うか（Windows）。デバイスの ID だけを比べ、音声クライアントは
/// 起動しない（サンプルレートの変化は、開いているストリームのエラーとして届く）。
#[cfg(target_os = "windows")]
fn default_changed(host: &cpal::Host, g: &Generation) -> bool {
    let Some(id) = host
        .default_output_device()
        .and_then(|d| d.id().ok())
        .map(|i| i.to_string())
    else {
        return false;
    };
    Some(id) != g.device_id
}

/// macOS では、鳴らしている間にデバイスを問い合わせると雑音が出ることがあるので調べない
/// （使えなくなったという知らせだけで開き直す）。
#[cfg(target_os = "macos")]
fn default_changed(_host: &cpal::Host, _g: &Generation) -> bool {
    false
}

/// 既定のデバイス、またはその既定のサンプルレートが、開いているものと違うか（Windows・macOS 以外）。
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn default_changed(host: &cpal::Host, g: &Generation) -> bool {
    let Some(device) = host.default_output_device() else {
        return false;
    };
    let id = device.id().ok().map(|i| i.to_string());
    let rate = device.default_output_config().map(|c| c.sample_rate()).ok();
    id != g.device_id || rate.is_some_and(|rate| rate != g.rate)
}

/// `device` でストリームを開き、ミキサーを渡して鳴らし始める。開けたらストリームと出力のレートを返す。
fn start(
    device: &cpal::Device,
    opts: &OutputOptions,
    shared: &Arc<Shared>,
    m: Box<Mixer>,
    back: rtrb::Producer<Box<Mixer>>,
) -> Result<(cpal::Stream, u32), OpenFailure> {
    let rate = m.sample_rate();
    let default = match device.default_output_config() {
        Ok(c) => c,
        Err(e) => return Err((e.into(), Some(m))),
    };
    // ミキサーのレートで開けるなら、そちらを選ぶ（補間しなくて済む）
    let supported = if default.sample_rate() == rate {
        default
    } else {
        device
            .supported_output_configs()
            .ok()
            .and_then(|mut it| {
                it.find(|c| {
                    c.channels() == default.channels()
                        && c.sample_format() == default.sample_format()
                })
                .and_then(|c| c.try_with_sample_rate(rate))
            })
            .unwrap_or(default)
    };
    let format = supported.sample_format();
    let mut config = supported.config();
    config.buffer_size = buffer_size(opts.buffer_frames, supported.buffer_size());
    let resample = (config.sample_rate != rate).then(|| Resampler::new(rate, config.sample_rate));
    let holder = Holder {
        mixer: Some(m),
        back,
        resample,
    };
    // ここから先で失敗すると包みが落ち、ミキサーは受け口に戻る
    let built = match format {
        SampleFormat::F32 => build::<f32>(device, &config, holder, shared),
        SampleFormat::F64 => build::<f64>(device, &config, holder, shared),
        SampleFormat::I16 => build::<i16>(device, &config, holder, shared),
        SampleFormat::U16 => build::<u16>(device, &config, holder, shared),
        SampleFormat::I32 => build::<i32>(device, &config, holder, shared),
        SampleFormat::U8 => build::<u8>(device, &config, holder, shared),
        SampleFormat::I8 => build::<i8>(device, &config, holder, shared),
        other => Err(OutputError::UnsupportedFormat(other)),
    };
    let stream = built.map_err(|e| (e, None))?;
    stream.play().map_err(|e| (e.into(), None))?;
    shared
        .channels
        .store(u32::from(config.channels), Ordering::Relaxed);
    shared.buffer.store(
        match config.buffer_size {
            BufferSize::Fixed(n) => n,
            BufferSize::Default => 0,
        },
        Ordering::Relaxed,
    );
    Ok((stream, config.sample_rate))
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut holder: Holder,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, OutputError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    // コールバックの外で確保しておく変換用の一時領域
    let mut tmp = vec![0.0f32; 4096];
    let mut stereo = vec![[0.0f32; 2]; 4096 / channels.max(1)];
    let lost = shared.clone();
    let mut callbacks = 0u32;
    let stream = device.build_output_stream::<T, _, _>(
        *config,
        move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let Holder {
                mixer, resample, ..
            } = &mut holder;
            let Some(mixer) = mixer.as_deref_mut() else {
                data.fill(T::from_sample(0.0));
                return;
            };
            // 渡した音が実際に出るまでの遅れを、映像を合わせる側に知らせる（出力のレートでの時間）。
            // 開いた直後は時刻が落ち着かないので、最初の数回は知らせない
            if callbacks < LATENCY_SETTLE_CALLBACKS {
                callbacks += 1;
            } else {
                let ts = info.timestamp();
                mixer.report_output_latency(ts.playback.duration_since(ts.callback));
            }
            let step = (tmp.len() / channels.max(1)) * channels.max(1);
            for chunk in data.chunks_mut(step.max(1)) {
                let buf = &mut tmp[..chunk.len()];
                match resample {
                    None => mixer.process_interleaved(buf, channels),
                    Some(rs) => {
                        let frames = chunk.len() / channels.max(1);
                        rs.fill(mixer, &mut stereo[..frames]);
                        interleave(&stereo[..frames], buf, channels);
                    }
                }
                for (d, s) in chunk.iter_mut().zip(buf.iter()) {
                    *d = T::from_sample(*s);
                }
            }
        },
        // 使えなくなった・作り直しが要るという知らせで、見張りのスレッドが開き直す。
        // ここ（cpal のスレッド）では画面に書かず、待つ処理もしない
        move |e| {
            if matches!(
                e.kind(),
                cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated
            ) {
                lost.lost.store(true, Ordering::Release);
            }
        },
        None,
    )?;
    Ok(stream)
}

/// ステレオのフレームを `channels` チャンネルのインターリーブ形式にする（[`Mixer::process_interleaved`] と同じ並べ方）。
fn interleave(src: &[[f32; 2]], out: &mut [f32], channels: usize) {
    for (f, s) in out.chunks_mut(channels.max(1)).zip(src) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_size_is_clamped_to_the_device_range() {
        let range = SupportedBufferSize::Range { min: 64, max: 4096 };
        assert_eq!(buffer_size(None, &range), BufferSize::Default);
        assert_eq!(buffer_size(Some(0), &range), BufferSize::Default);
        assert_eq!(buffer_size(Some(256), &range), BufferSize::Fixed(256));
        assert_eq!(buffer_size(Some(16), &range), BufferSize::Fixed(64));
        assert_eq!(buffer_size(Some(10_000), &range), BufferSize::Fixed(4096));
        // 範囲を知らせないデバイスには頼まれたとおりに
        let unknown = SupportedBufferSize::Unknown;
        assert_eq!(buffer_size(Some(128), &unknown), BufferSize::Fixed(128));
        // 範囲が逆に知らされても落ちない
        let odd = SupportedBufferSize::Range { min: 512, max: 128 };
        assert_eq!(buffer_size(Some(64), &odd), BufferSize::Fixed(512));
        assert_eq!(OutputOptions::default().buffer_frames, None);
        assert_eq!(OutputOptions::LOW_LATENCY.buffer_frames, Some(256));
    }
}
