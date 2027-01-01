//! # ミキサー（mixer・cpal 機能）
//!
//! pikopiko の曲と効果音を、実際のオーディオデバイスで鳴らす。ゲームの BGM（MML の曲）と
//! 効果音（作っておいた音）を、1 つのミキサー・1 本の出力で混ぜるための部品。
//!
//! ```no_run
//! # #[cfg(feature = "output")]
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use std::sync::Arc;
//! use std::time::Duration;
//! use pikopiko::mixer::{BusId, Clip, ClipOptions, PlayOptions};
//! use pikopiko::output::Output;
//!
//! const MUSIC: BusId = BusId(1);
//! const SFX: BusId = BusId(2);
//!
//! let mut out = Output::open_default()?;
//! let bgm = Arc::new(pikopiko::compile("A t150 o5 l8 * cdefgab>c").expect("MMLの誤り"));
//! let mut player = pikopiko::synth::player(bgm, out.sample_rate());
//! player.handle(pikopiko::Command::SetLooping(true));
//! // BGM は先読みして鳴らす（重い音源でも途切れにくい。操作は先読みの分だけ遅れて効く）
//! let id = out.play_with(
//!     player,
//!     PlayOptions::default()
//!         .with_bus(MUSIC)
//!         .with_lookahead(Duration::from_millis(200)),
//! )?;
//! // 効果音は作っておいた音（クリップ）を、遅れなく混ぜる
//! let coin = Clip::render(&pikopiko::compile("A t240 o6 l32 b>e4").unwrap(), out.sample_rate());
//! out.play_clip(&coin, ClipOptions::default().with_bus(SFX).with_rate(1.2).with_pan(-0.5))?;
//! // ダッキング：BGM のバスだけを下げる
//! out.set_bus_volume(MUSIC, 0.5, Duration::from_millis(300))?;
//! out.send(id, pikopiko::Command::SetTempoScale(1.2))?;
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "output"))]
//! # fn main() {}
//! ```
//!
//! ## 鳴らすもの
//!
//! - **曲**（[`MixerHandle::play_with`] など）：`Player` をその場で動かして音を作る。テンポ・シーク・
//!   ミュート・マーカーへの移動などの操作（`Command`）が使える。同時に [`MAX_SOUNDS`] 曲まで。
//! - **クリップ**（[`MixerHandle::play_clip`]）：作っておいたステレオの音（[`Clip`]）を、音量・再生速度
//!   （音程も変わる）・定位を付けて鳴らす。音を作る処理がなく読んで足すだけなので軽く、効果音向き。
//!   同時に [`MAX_CLIPS`] 本まで。満杯なら、同じバスのいちばん古いクリップを短く消して入れ替える。
//!
//! ## バス
//!
//! 曲もクリップも、鳴らすときにバス（[`BusId`]、[`MAX_BUSES`] 本）を 1 本選ぶ。バスごとに音量・一時停止・
//! 停止をフェード付きで操作できる（BGM のダッキング、ポーズでの一時停止など）。バスに名前はなく、
//! 使う側が番号に意味を付ける。既定は [`BusId::MAIN`]。
//!
//! ## 先読み
//!
//! 曲は、オーディオスレッドで音を作る（既定）か、別のスレッド（先読みのスレッド）で少し先まで作って
//! 溜めておくかを、鳴らし始めるときに選べる（[`PlayOptions::lookahead`]）。先読みすると重い瞬間を
//! 溜めた分で吸収でき、音が途切れにくい。その代わり、曲への操作（`send` で送る `Command`）は溜めた分だけ
//! 遅れて聞こえる。いま溜まっている量（＝遅れ）は [`MixerHandle::lookahead`] で読める。音量・フェード・
//! バスの操作は混ぜるときにかけるので遅れない。再生位置（[`MixerHandle::position`]）と通知は、
//! 先読みしていてもいま聞こえている音に合わせる。クリップは先読みしない。
//!
//! ## 曲の切り替え
//!
//! [`MixerHandle::switch`] で、鳴っている曲から次の曲へクロスフェードで切り替える。今すぐか、
//! 鳴っている曲の次の小節の頭（[`SwitchAt::NextBar`]）かを選べる。小節の頭の判定はオーディオスレッドで
//! 行うので、呼び出し側のフレームの遅れに左右されない。
//!
//! ## スレッドの約束
//!
//! - `Player`・クリップの音・先読みの溜め場所はこちら（呼び出し側のスレッド）で作り、ロックフリーの
//!   リングバッファでオーディオスレッドへ**移す**。オーディオスレッドではメモリの確保も解放もしない。
//! - 鳴り終わったものは、別のリングバッファでこちらへ戻し、こちらで解放する
//!   （[`MixerHandle::collect_garbage`]。ほかのメソッドも内部で呼ぶ）。先読みする曲の `Player` は
//!   先読みのスレッドが持ち、そこで解放する。
//!
//! ## 効果音の声の上限と鳴らし直し
//!
//! 効果音を曲（MML）のまま鳴らすときは、[`PlayOptions::with_group`] で声のグループと同時に鳴らす数の上限を、
//! [`PlayOptions::with_restart`] で鳴らし直しの印を付けられる。上限を超えたらグループのいちばん古いものを、
//! 同じ印のものが鳴っていればそれを、短いフェード（[`PlayOptions::steal_fade`]、既定 5 ミリ秒）で下げて止めてから
//! 鳴らす。使う側が id の表を持って毎フレーム掃除する必要はない（表はこの操作口の中にあり、
//! オーディオスレッドは知らない）。クリップは満杯のときだけ同じバスの古いものを入れ替える（下の「鳴らすもの」）。
//!
//! ```
//! use std::sync::Arc;
//! use pikopiko::mixer::{GroupId, PlayOptions};
//!
//! const STEPS: GroupId = GroupId(1);
//! let (mut handle, mut mixer) = pikopiko::mixer::mixer(48_000);
//! let jump = Arc::new(pikopiko::compile("A t240 o5 l16 c e g").unwrap());
//! // 足音のグループは 4 声まで。同じ効果音（印 1）は重ねずに頭から鳴らし直す
//! let opts = PlayOptions::default().with_group(STEPS, 4).with_restart(1);
//! handle.play_with(pikopiko::synth::player(jump.clone(), 48_000), opts).unwrap();
//! handle.play_with(pikopiko::synth::player(jump, 48_000), opts).unwrap();
//! # let mut out = [[0.0f32; 2]; 480];
//! # mixer.process_stereo(&mut out);
//! assert_eq!(handle.active_count(), 1);
//! ```
//!
//! ## 出力デバイスを持たない使い方（ゲームのループ・Wasm・AudioWorklet）
//!
//! オーディオデバイスを使わない部分（[`mixer`]、[`Mixer`]、[`MixerHandle`]）は、`output` 機能を入れなくても
//! （`mixer` 機能だけで）使え、`wasm32-unknown-unknown` でも組み立てられる。ゲームエンジンが自分の音声出力を持つとき、
//! ブラウザで AudioWorklet から音を引くとき、ゲームのループで音を作って溜めるときはこちらを使う。
//!
//! - [`Mixer::process_stereo`]（または [`Mixer::process_interleaved`]）を、出力が欲しい長さで呼ぶ。メモリの確保も解放もしない。
//! - スレッドが 1 本なら、`handle` と `mixer` を同じ場所に持ってよい（例：ゲームの状態の中に両方を置き、
//!   毎フレーム `handle` で鳴らしてから `mixer` で 1 フレーム分の音を引く）。鳴り終わった曲は `handle` のメソッドを
//!   呼んだとき（または [`MixerHandle::collect_garbage`]）に解放される。
//! - 先読み（[`PlayOptions::lookahead`]）はスレッドを立てるので、スレッドのない環境（ブラウザの Wasm など）では使わない。
//! - 作る単位（ゲームの 1 フレーム）と鳴らす単位（AudioWorklet の 128 フレーム）が違うときは、作った音を [`FrameRing`] に
//!   溜めて、鳴らす側の長さで取り出す（ブラウザの AudioWorklet へ渡す形は取扱説明書の「自分の wasm から AudioWorklet で鳴らす」）。
//! - [`Output`] は [`MixerHandle`] に `Deref` するので、鳴らす側のコードを `&mut MixerHandle` を受け取る形で書けば、
//!   デバイスあり（`&mut *output`）となし（`&mut handle`）で同じコードを使える。混ぜ方・リミッター・声の上限も同じになる。
//!
//! ```
//! use std::sync::Arc;
//! use pikopiko::mixer::{MixerHandle, PlayOptions};
//!
//! // デバイスあり・なしで共通の、効果音を鳴らすコード
//! fn play_jump(h: &mut MixerHandle, song: &Arc<pikopiko::Song>) {
//!     let p = pikopiko::synth::player(song.clone(), h.sample_rate());
//!     let _ = h.play_with(p, PlayOptions::default().with_restart(1));
//! }
//!
//! let jump = Arc::new(pikopiko::compile("A t240 o5 l16 c e g").unwrap());
//! let (mut handle, mut mixer) = pikopiko::mixer::mixer(48_000);
//! play_jump(&mut handle, &jump);
//! // ゲームのループ：1 フレーム（60fps なら 800 フレーム）ずつ引く
//! let mut frame = vec![[0.0f32; 2]; 800];
//! mixer.process_stereo(&mut frame);
//! ```
//!
//! `output` の出力（[`Output`]）は、既定の出力デバイスが変わると開き直して鳴らし続ける。
//!
//! ## 出力の EQ
//!
//! 全部の音を混ぜた後に、出力の EQ（`pikopiko::runtime::output`）をかけられる
//! （[`MixerHandle::set_output_eq`]）。曲は変えずに、鳴らす機器に合わせて帯域を整える
//! （スマートフォンのスピーカーでは鳴らない低音を削る、実機の出力回路を模すなど）。
//! 既定は何もしない。順番は「曲とクリップをバスごとに混ぜる → バスの音量 → EQ → 全体の音量 → ±1 に収める」。
//!
//! ## 出力のメーターと波形
//!
//! 最後に出した音のピーク（[`MixerHandle::take_peak`]）と最新の波形（[`MixerHandle::scope`]）を、
//! ロックなしで読める（エディタのメーター・オシロスコープ用。画面側のスレッドが、曲ごとではなく
//! 実際に出した音を見るための口）。

/// このモジュールの文の表（`locales/` の機能の部分。音源の説明・エラーの文）。機能を入れたときだけ入る。
pub(crate) mod text_table {
    use crate::text::{Catalog, Seg};
    include!(concat!(env!("OUT_DIR"), "/text-mixer.rs"));
}

use std::sync::atomic::{AtomicU32, AtomicU64};
use std::sync::Arc;
use std::time::Duration;

use crate::player::TrackActivity;
use crate::Song;

mod clip;
mod engine;
mod gain;
mod handle;
mod lookahead;
mod ring;
mod tap;

pub use engine::Mixer;
pub use handle::MixerHandle;
pub use ring::FrameRing;
use tap::Tap;
pub use tap::{TapRead, SCOPE_LEN, STREAM_LEN};

/// 同時に鳴らせる曲の数。
pub const MAX_SOUNDS: usize = 32;
/// 同時に鳴らせるクリップの数。満杯で鳴らすと、同じバスのいちばん古いクリップを短く消して入れ替える。
pub const MAX_CLIPS: usize = 64;
/// バスの数（[`BusId`] の 0〜7）。
pub const MAX_BUSES: usize = 8;
/// 先読みの長さの上限。これより長い値は切り詰める。
pub const MAX_LOOKAHEAD: Duration = Duration::from_secs(2);
/// 先読みの長さの最短。これと「出力の遅れの 2 倍」の長いほうより短い値は、そこまで引き上げる。
///
/// 先読みのスレッドは溜まり具合を数 ms ごとに見て補うので、出力が 1 回に持っていく量（出力のバッファ）
/// より十分長く溜めておかないと間に合わず、尽きて曲が遅れる。実機で 10 ms の先読みが尽き続けたことから、
/// 出力のバッファの 2 倍と 50 ms の長いほうを最短にした。
pub const MIN_LOOKAHEAD: Duration = Duration::from_millis(50);
/// 通知のキューの長さ。あふれた通知は捨てる。
pub const NOTICE_QUEUE: usize = 256;

/// コマンドのキューの長さ。
const QUEUE: usize = 256;
/// 先読みのスレッドが 1 回に作るフレーム数。先読みの長さの最小でもある。
const LOOKAHEAD_BLOCK: usize = 512;
/// 入れ替えで消しているクリップを置いておく枠の数。
const FADING_CLIPS: usize = 16;
/// 入れ替えで古いクリップを消す長さ（秒）。プチッという音を防ぐための短いフェード。
const STEAL_FADE_SECS: f64 = 0.002;

/// 鳴らしている曲の番号。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SoundId(u64);

/// 鳴らしているクリップの番号。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClipId(u64);

/// バスの番号（0〜[`MAX_BUSES`] − 1）。曲とクリップをまとめて音量・一時停止・停止をかける単位。
///
/// 名前は持たず、使う側が番号に意味を付ける（ゲームなら `const MUSIC: BusId = BusId(1);` など）。
/// 範囲外の番号は、鳴らすとき・操作するときに [`MixerError::NoSuchBus`] になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BusId(pub u8);

impl BusId {
    /// 既定のバス（0）。バスを選ばずに鳴らしたものはここに入る。
    pub const MAIN: BusId = BusId(0);

    fn index(self) -> Result<usize, MixerError> {
        let i = self.0 as usize;
        if i < MAX_BUSES {
            Ok(i)
        } else {
            Err(MixerError::NoSuchBus)
        }
    }
}

impl Default for BusId {
    fn default() -> Self {
        BusId::MAIN
    }
}

/// 効果音などを束ねる声のグループの番号（[`PlayOptions::with_group`]）。
///
/// 何のためにあるか：ゲームの効果音は「同時に鳴るのは N 個まで、超えたら古いものを止める」で管理するのが普通で、
/// その数を種類ごと（足音・銃声・声など）に決めたい。グループに名前はなく、バス（[`BusId`]）と同じく使う側が
/// 番号に意味を付ける。番号の数に上限はない（グループの表は呼び出し側のスレッドにだけあり、オーディオスレッドは知らない）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct GroupId(pub u16);

/// 曲を鳴らすときの設定（[`MixerHandle::play_with`]）。作るときは `..Default::default()` で残りを埋める
/// （フィールドは増えることがある）。
///
/// 効果音を MML のまま鳴らすときは、声の上限（[`PlayOptions::with_group`]）と鳴らし直し
/// （[`PlayOptions::with_restart`]）で、一般的なゲームのオーディオエンジンと同じ「ボイスの上限・古いものを奪う」
/// 管理を任せられる。止めるものは [`PlayOptions::steal_fade`] の短いフェードで下げてから取り除く（クリックノイズを防ぐ）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct PlayOptions {
    /// 鳴らすバス。既定は [`BusId::MAIN`]。
    pub bus: BusId,
    /// 無音から等倍まで上げる長さ。既定は 0（すぐ等倍）。
    pub fade_in: Duration,
    /// 先読みの長さ。0（既定）ならオーディオスレッドで音を作る。0 より長ければ先読みのスレッドで
    /// 作って溜め、操作はその分だけ遅れて聞こえる。最短は [`MIN_LOOKAHEAD`] と出力の遅れ
    /// （[`MixerHandle::output_latency_frames`]）の 2 倍の長いほうで、それより短い値は最短に、
    /// [`MAX_LOOKAHEAD`] より長い値は上限に揃える。先読みするかどうかは鳴らし始めに決まり、
    /// 途中で変えられるのは長さだけ（[`MixerHandle::set_lookahead`]）。
    pub lookahead: Duration,
    /// 声のグループ。`None`（既定）ならどのグループにも入らない。
    pub group: Option<GroupId>,
    /// グループで同時に鳴らす数の上限。0（既定）なら上限なし。鳴らすときに、同じグループで鳴っている
    /// （止めている途中でない）曲がこの数以上なら、古く鳴らし始めたものから止めて空ける。`group` が `None` なら使わない。
    pub group_max: u16,
    /// 鳴らし直しの印。同じグループ（`None` どうしも同じとみなす）で同じ印の曲が鳴っていれば、それを止めてから鳴らす
    /// （同じ効果音を連打したとき、重ねずに頭から鳴らし直す）。`None`（既定）なら重ねて鳴らす。印の値は使う側が決める
    /// （効果音の番号など。名前なら [`PlayOptions::with_restart_name`]・[`restart_key`]）。
    pub restart: Option<u64>,
    /// 上限と鳴らし直しで止めるときに、無音まで下げる長さ。既定は 5 ミリ秒（プチッという音を防ぐ短いフェード）。
    /// 0 ならすぐ止める。
    pub steal_fade: Duration,
}

pikopiko_runtime::with_setters!(impl PlayOptions {
    with_bus => bus: BusId,
    with_fade_in => fade_in: Duration,
    with_lookahead => lookahead: Duration,
    with_steal_fade => steal_fade: Duration,
});

impl PlayOptions {
    /// 声のグループ `group` に入れ、同時に鳴らす数を `max` までにする（0 なら上限なし）。
    ///
    /// 上限を超えるときは、同じグループのいちばん古く鳴らし始めた曲を [`PlayOptions::steal_fade`] で下げて止める。
    #[must_use]
    pub fn with_group(mut self, group: GroupId, max: u16) -> Self {
        self.group = Some(group);
        self.group_max = max;
        self
    }

    /// 鳴らし直しの印を付ける（[`PlayOptions::restart`]）。同じグループで同じ印の曲が鳴っていれば、止めてから鳴らす。
    #[must_use]
    pub fn with_restart(mut self, key: u64) -> Self {
        self.restart = Some(key);
        self
    }

    /// 鳴らし直しの印を名前で付ける（`with_restart(restart_key(name))` と同じ）。効果音の名前を
    /// そのまま印にでき、使う側で hash を作らなくてよい。
    #[must_use]
    pub fn with_restart_name(self, name: &str) -> Self {
        self.with_restart(restart_key(name))
    }
}

/// Turns a name into a restart key for [`PlayOptions::with_restart`] (64-bit FNV-1a of the UTF-8 bytes).
///
/// 名前（効果音の名前など）を鳴らし直しの印（[`PlayOptions::restart`]）にする。名前の UTF-8 のバイト列の
/// 64 ビットの FNV-1a で、版・環境・実行によらず同じ値になる（数で付けた印と並べて使ってよいが、
/// まれに重なりうる）。
#[must_use]
pub const fn restart_key(name: &str) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let bytes = name.as_bytes();
    let mut hash = OFFSET;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(PRIME);
        i += 1;
    }
    hash
}

impl Default for PlayOptions {
    fn default() -> Self {
        PlayOptions {
            bus: BusId::MAIN,
            fade_in: Duration::ZERO,
            lookahead: Duration::ZERO,
            group: None,
            group_max: 0,
            restart: None,
            steal_fade: DEFAULT_STEAL_FADE,
        }
    }
}

/// 声の上限と鳴らし直しで止めるときの既定のフェード（[`PlayOptions::steal_fade`]）。
pub const DEFAULT_STEAL_FADE: Duration = Duration::from_millis(5);

/// クリップを鳴らすときの設定（[`MixerHandle::play_clip`]）。作るときは `..Default::default()` で
/// 残りを埋める（フィールドは増えることがある）。
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct ClipOptions {
    /// 音量（1.0 が等倍、0 以上）。
    pub volume: f32,
    /// 再生速度（1.0 が等倍）。音程も一緒に変わる（2.0 で 1 オクターブ上・半分の長さ）。
    /// 0 以下や有限でない値は 1.0 として扱う。
    pub rate: f32,
    /// 定位（-1.0 = 左、0 = 中央、1.0 = 右）。曲の `%pan` と同じ掛け方：モノの音は等パワー（寄せても聞こえる大きさが
    /// 変わらない。中央は左右とも等倍、寄せきると寄せた側が √2 倍・反対側が 0）、ステレオの音の広がりの成分は
    /// バランス方式（片側に寄せるともう片側だけが下がる）。範囲外は -1〜1 に収める。
    pub pan: f32,
    /// 鳴らすバス。既定は [`BusId::MAIN`]。
    pub bus: BusId,
    /// 終わりまで来たら頭から繰り返すか（止めるまで鳴る）。
    pub looping: bool,
}

pikopiko_runtime::with_setters!(impl ClipOptions {
    with_volume => volume: f32,
    with_rate => rate: f32,
    with_pan => pan: f32,
    with_bus => bus: BusId,
    with_looping => looping: bool,
});

impl Default for ClipOptions {
    fn default() -> Self {
        ClipOptions {
            volume: 1.0,
            rate: 1.0,
            pan: 0.0,
            bus: BusId::MAIN,
            looping: false,
        }
    }
}

/// 曲の切り替えで、次の曲を鳴らし始める時点（[`SwitchOptions::at`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum SwitchAt {
    /// すぐ。
    #[default]
    Now,
    /// 鳴っている曲の、次の小節の頭（曲の拍子 `#meter` で数える。曲の頭から同じ拍子として数える）。
    /// その前に鳴っている曲が終わったら、その時点で始める。
    NextBar,
}

/// 曲の切り替えの設定（[`MixerHandle::switch`]）。作るときは `..Default::default()` で残りを埋める。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub struct SwitchOptions {
    /// クロスフェードの長さ（次の曲を上げ、前の曲を下げる長さ）。0 ならすぐ入れ替わる。
    pub fade: Duration,
    /// 次の曲を鳴らし始める時点。
    pub at: SwitchAt,
    /// 次の曲の先読みの長さ（[`PlayOptions::lookahead`] と同じ）。先読みするなら、待っている間に溜めておく。
    pub lookahead: Duration,
}

pikopiko_runtime::with_setters!(impl SwitchOptions {
    with_fade => fade: Duration,
    with_at => at: SwitchAt,
    with_lookahead => lookahead: Duration,
});

/// 作っておいたステレオの音（効果音など）。[`MixerHandle::play_clip`] で鳴らす。
///
/// 中身は `Arc` で持つので、複製（`clone`）しても音のデータは写さない。同じ音を何度鳴らしても、
/// 鳴らすたびに確保するのは小さな管理用の値だけ。サンプルレートがミキサーと違っても、鳴らすときに
/// 合わせる（線形補間）。
#[derive(Debug, Clone)]
pub struct Clip {
    frames: Arc<[[f32; 2]]>,
    sample_rate: u32,
}

impl Clip {
    /// ステレオの [左, 右] フレームと、そのサンプルレートから作る。
    pub fn new(frames: impl Into<Arc<[[f32; 2]]>>, sample_rate: u32) -> Self {
        Clip {
            frames: frames.into(),
            sample_rate: sample_rate.max(1),
        }
    }

    /// 曲を、曲が選んだ音源（`synth::ALL` から探す）で `sample_rate` で最後まで鳴らした音から作る
    /// （ループ点へは戻らない。曲の終わりの余韻まで含む）。効果音を MML で書いて、起動時に作っておく使い方。
    pub fn render(song: &Song, sample_rate: u32) -> Self {
        Clip::new(crate::synth::render(song, sample_rate, 0), sample_rate)
    }

    /// フレーム数。
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// 音がないか。
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// サンプルレート。
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// 等倍で鳴らしたときの長さ。
    pub fn duration(&self) -> Duration {
        Duration::from_secs_f64(self.frames.len() as f64 / self.sample_rate as f64)
    }

    /// 音のフレーム。
    pub fn frames(&self) -> &[[f32; 2]] {
        &self.frames
    }
}

/// ミキサーへの操作が失敗した理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MixerError {
    /// コマンドのキューがいっぱい（オーディオスレッドが止まっている可能性がある）。
    QueueFull,
    /// 同時に鳴らせる曲の数（[`MAX_SOUNDS`]）を超えた。
    TooManySounds,
    /// その番号の曲はもう鳴っていない。
    NotPlaying,
    /// 出力の EQ の設定を、ミキサーと違うサンプルレートで作った（係数がずれて別の帯域にかかる）。
    SampleRateMismatch,
    /// バスの番号が範囲外（[`MAX_BUSES`] 以上）。
    NoSuchBus,
    /// 先読みせずに鳴らしている曲の先読みの長さを変えようとした（先読みするかは鳴らし始めに決まる）。
    NotLookahead,
    /// 曲にその名前の出口（`#out`）がない（[`MixerHandle::route_out`]）。
    NoSuchOut,
}

impl crate::text::Localized for MixerError {
    fn text_key(&self) -> &'static str {
        match self {
            MixerError::QueueFull => "err-mixer-queue-full",
            MixerError::TooManySounds => "err-mixer-too-many-sounds",
            MixerError::NotPlaying => "err-mixer-not-playing",
            MixerError::SampleRateMismatch => "err-mixer-sample-rate-mismatch",
            MixerError::NoSuchBus => "err-mixer-no-such-bus",
            MixerError::NotLookahead => "err-mixer-not-lookahead",
            MixerError::NoSuchOut => "err-mixer-no-such-out",
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::mixer::game::text_table::CATALOGS
    }
}

impl core::fmt::Display for MixerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for MixerError {}

/// オーディオスレッドが公開する再生位置（エディタの再生カーソルなどに使う）。
/// 枠ごとに「曲の番号」と「いまの tick」を持つ。読み書きは待たず、確保もしない。
struct Playheads {
    ids: Vec<AtomicU64>,
    ticks: Vec<AtomicU64>,
    /// 枠ごとのトラックの数。
    track_counts: Vec<AtomicU32>,
    /// 枠ごと・トラックごとの発音の状態（[`pack_activity`] で 1 つの数に詰めたもの）。
    tracks: Vec<AtomicU64>,
    /// 枠ごと・トラックごとの発音の状態の続き（[`pack_activity_ext`]）。
    tracks_ext: Vec<AtomicU64>,
    /// 出力デバイスが音を出すまでの遅れ（フレーム数）。出力の側が知らせる（[`Mixer::report_output_latency`]）。
    latency: AtomicU32,
}

/// 曲 1 つあたりの、発音の状態を公開するトラックの数の上限（ミュートの印と同じ 32）。
pub const MAX_TRACK_ACTIVITY: usize = 32;

/// 発音の状態を 1 つの数に詰める（下位 32 ビットが回数、続いて音の高さ 8・音量 4・鳴っている 1）。
fn pack_activity(a: TrackActivity) -> u64 {
    a.note_ons as u64
        | (a.key as u64) << 32
        | ((a.volume & 0x0f) as u64) << 40
        | (a.sounding as u64) << 44
}

/// 発音の状態の続きを詰める（下位 32 ビットが音を離した回数、続いて和音の構成音の集合 16・和音の音の数 8）。
fn pack_activity_ext(a: TrackActivity) -> u64 {
    a.note_offs as u64 | (a.chord_pcs as u64) << 32 | (a.chord_len as u64) << 48
}

fn unpack_activity(v: u64, ext: u64) -> TrackActivity {
    TrackActivity {
        sounding: v >> 44 & 1 == 1,
        key: (v >> 32) as u8,
        volume: (v >> 40) as u8 & 0x0f,
        note_ons: v as u32,
        chord_len: (ext >> 48) as u8,
        chord_pcs: (ext >> 32) as u16,
        note_offs: ext as u32,
    }
}

/// ミキサーの最後のリミッターの先読みで、音が遅れて出るフレーム数（サンプルレート `sample_rate` のとき）。
///
/// ミキサーは混ぜた音に最後に 1 回だけ先読みつきのリミッター（上限 0.95）を掛けるので、`process_*` が返す音は
/// 鳴らした曲・録音よりこの分だけ遅れる（48kHz で 96 フレーム＝2 ミリ秒）。映像を音に合わせるときは、出力デバイスの
/// 遅れ（[`MixerHandle::output_latency_frames`]）にこれを足す。
pub fn limiter_latency_frames(sample_rate: u32) -> u32 {
    crate::mixer::limiter::lookahead_frames(sample_rate.max(1)) as u32
}

/// Creates a game mixer: the [`MixerHandle`] stays on your game thread, the [`Mixer`] goes to the audio thread.
///
/// ミキサーを作る。`sample_rate` は出力のサンプルレート。
/// [`Mixer`] をオーディオスレッドへ渡し、[`MixerHandle`] をこちらで持つ。
pub fn mixer(sample_rate: u32) -> (MixerHandle, Mixer) {
    let (tx, rx) = rtrb::RingBuffer::new(QUEUE);
    let (gtx, grx) = rtrb::RingBuffer::new(engine::GARBAGE_QUEUE);
    let (ntx, nrx) = rtrb::RingBuffer::new(NOTICE_QUEUE);
    let heads = Arc::new(Playheads {
        ids: (0..MAX_SOUNDS).map(|_| AtomicU64::new(0)).collect(),
        ticks: (0..MAX_SOUNDS).map(|_| AtomicU64::new(0)).collect(),
        track_counts: (0..MAX_SOUNDS).map(|_| AtomicU32::new(0)).collect(),
        tracks: (0..MAX_SOUNDS * MAX_TRACK_ACTIVITY)
            .map(|_| AtomicU64::new(0))
            .collect(),
        tracks_ext: (0..MAX_SOUNDS * MAX_TRACK_ACTIVITY)
            .map(|_| AtomicU64::new(0))
            .collect(),
        latency: AtomicU32::new(0),
    });
    let tap = Arc::new(Tap::new());
    let handle = MixerHandle::new(tx, grx, nrx, heads.clone(), tap.clone(), sample_rate);
    let mixer = Mixer::new(rx, gtx, ntx, heads, tap, sample_rate);
    (handle, mixer)
}
