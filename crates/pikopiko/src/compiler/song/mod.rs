//! 展開：ループ、マクロ、状態を解決したフラットなイベント列を作る。

use crate::compiler::ast::{
    Ast, ChordNote, EnvelopeDef, Length, Node, OrnamentKind, Pitch, Swing, SynthDirective,
};
use crate::compiler::diagnostic::{codes, term, DiagArg, Diagnostic, Message, Span};
use crate::compiler::parser::dots_ok;
use crate::msg;
use crate::synth::{self, OptionKind, SynthConfig, SynthSpec};
use crate::{MAX_LENGTH_NUMBER, NOTATION_SCALE, NOTATION_WHOLE, PPQ, WHOLE_TICKS};

// 展開の部品。展開の流れ・1 トラックの展開・1 項目の処理・時間で変わる値・警告に分け、
// 名前はこのファイルの `use` を通して共有する（どれも `song` の中だけで使う）。
// このファイル自身には、展開の結果の型（`Song`・`Event` など、公開している形）を置く。
mod bars;
mod buses;
mod expand;
mod expander;
mod lanes;
mod layers;
pub(crate) mod lyrics;
mod node;
mod ornament;
mod ramps;
mod roll;
mod swing;
mod until;
mod warnings;
mod wavetable;

pub(crate) use bars::repeat_target;
use bars::{position_args, BarMemo};
use buses::*;
use expand::*;
use expander::*;
use lanes::*;
use layers::*;
use ramps::*;
use warnings::*;

pub(crate) use expander::node_span;
pub use expander::MAX_ENVELOPES;
pub use lanes::{MIX_TRACK, NO_SYNTH};
pub(crate) use warnings::notation_ticks;

/// 既定値（`docs/spec.md` と一致させる）。
pub const DEFAULT_TEMPO: u16 = pikopiko_runtime::defaults::TEMPO;
/// 既定のテンポ（1/1000 BPM）。[`EventKind::Tempo`] と同じ単位。
pub const DEFAULT_TEMPO_MILLI: u32 = pikopiko_runtime::defaults::TEMPO_MILLI;
pub const DEFAULT_OCTAVE: u8 = 4;
pub const DEFAULT_LENGTH_TICKS: u32 = WHOLE_TICKS / 4;
/// 前打音 1 つの既定の長さ（64 分音符。`@grace` で変える）。t120 で約 31 ms で、笛のカットやフィドルの
/// 装飾の短さ（20〜40 ms ほど）に近い。
pub const DEFAULT_GRACE_TICKS: u32 = WHOLE_TICKS / 64;
pub const DEFAULT_VOLUME: u8 = pikopiko_runtime::defaults::VOLUME;
pub const DEFAULT_GATE: u8 = 8;
/// `basic` 音源の既定の音色。音源ごとの既定は [`Song::default_tone`]。
pub const DEFAULT_TONE: u8 = 2;

/// 展開後のイベント数の上限。
pub const MAX_EVENTS: usize = 1_000_000;
/// 展開中に訪れるノード数の上限（休符だけの巨大ループ対策）。
pub const MAX_STEPS: usize = 10_000_000;
/// 1 つの和音の音の数の上限（`'c e g'`）。
pub const MAX_CHORD_NOTES: usize = 8;

/// 和音の音（MIDI ノート番号、書いた順）。最大 [`MAX_CHORD_NOTES`] 音の固定長で、確保しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChordKeys {
    len: u8,
    keys: [u8; MAX_CHORD_NOTES],
}

impl ChordKeys {
    /// `keys` から作る。空か [`MAX_CHORD_NOTES`] 音を超えるときは `None`。
    pub fn new(keys: &[u8]) -> Option<Self> {
        if keys.is_empty() || keys.len() > MAX_CHORD_NOTES {
            return None;
        }
        let mut k = [0u8; MAX_CHORD_NOTES];
        k[..keys.len()].copy_from_slice(keys);
        Some(ChordKeys {
            len: keys.len() as u8,
            keys: k,
        })
    }

    /// 音（書いた順）。
    pub fn as_slice(&self) -> &[u8] {
        &self.keys[..self.len as usize]
    }

    pub fn len(&self) -> usize {
        self.len as usize
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(tag = "type", content = "value", rename_all = "snake_case")
)]
#[non_exhaustive]
pub enum EventKind {
    /// 音を鳴らす。直前の音が鳴っていればつなぐ（`&`）。
    NoteOn {
        key: u8,
        vel: u8,
    },
    NoteOff,
    /// 和音を鳴らす（`'c e g'4`）。`legato` は、和音の前の `&` で前の音（単音か和音）につないだとき `true`
    /// （そのときは前の音の `NoteOff` を置かない）。音源には [`crate::Synth::chord_on`] で渡す。
    Chord {
        keys: ChordKeys,
        vel: u8,
        legato: bool,
    },
    /// テンポ（1/1000 BPM。`t120` なら 120000、`t128.5` なら 128500）。曲全体に効く。
    Tempo(u32),
    Tone(u8),
    /// 音源のパラメータ。`id` は [`SynthSpec::params`] の添字。
    Param {
        id: u16,
        value: u32,
    },
    /// 以降の音に使う音量エンベロープ（`@env 名前`）。値は [`Song::envelopes`] の添字。
    Envelope(u8),
    /// 以降の音に使うビブラート（`@vib 名前`）。値は [`Song::vibratos`] の添字、`None` は解除（`off`）。
    Vibrato(Option<u8>),
    /// 以降の音に使うデチューン（`@detune 名前`）。値は [`Song::detunes`] の添字、`None` は解除（`off`）。
    Detune(Option<u8>),
    /// 以降の音に使うアルペジオ（`@arp 名前`）。値は [`Song::arps`] の添字、`None` は解除（`off`）。
    Arp(Option<u8>),
    /// 以降の音に使う音色のエンベロープ（`@duty 名前`）。値は [`Song::duties`] の添字、`None` は解除（`off`）。
    Duty(Option<u8>),
    /// 波形メモリを書く（`@wave 名前`）。値は [`Song::waves`] の添字。音源のそのトラックのチャンネルの
    /// 波形メモリを書き換える（`Synth::set_wave`）。音色（`Tone`）と同じく、次の音から効く状態を作る。
    Wave(u8),
    /// FM 音源の音色を書く（`@fm 名前`）。値は [`Song::fm_patches`] の添字。音源のそのトラックのチャンネルの
    /// 音色を書き換える（`Synth::set_patch`）。音色（`Tone`）と同じく、次の音から効く状態を作る。
    FmPatch(u8),
    /// ポルタメント（`{c e}4`）。直前の `NoteOn` の音程から `cents` セントだけ、`frames` フレーム
    /// （[`Song::frame_hz`] 分の 1 秒）かけて直線で動かし、そのあとは保つ。`NoteOn` と同じ tick の、その直後に置く。
    /// フレーム数は展開のときのテンポ（曲全体のテンポの変化を含む）から決めてある。
    Portamento {
        cents: i16,
        frames: u16,
    },
    /// ショットを鳴らす（`!名前`）。`id` は [`Song::shots`] の添字、`vel` は音量（0〜15）。
    /// 音源には渡さず、`Player` が音源の音に重ねる。
    Shot {
        id: u8,
        vel: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Event {
    pub tick: u64,
    pub track: u8,
    pub kind: EventKind,
    /// このイベントを生んだソース位置。
    pub span: Span,
}

/// A compiled song, ready to play: the expanded events of each track, the chosen synths, markers, metadata and tables.
///
/// 再生できる形の曲。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Song {
    /// 4分音符あたりのtick数。
    pub ppq: u32,
    /// tick順に並んだイベント。
    pub events: Vec<Event>,
    /// ループ再生で戻る位置。`None` なら先頭。
    pub loop_tick: Option<u64>,
    /// 曲の長さ（最も長いトラックの終わり）。
    pub length_ticks: u64,
    /// トラック名（`A` から、書いたいちばん後ろの名前まで。書かなかった名前も空のトラックとして入る）。
    /// `Event::track` はこの添字で、音源のチャンネルの番号と同じ（名前で決まり、書いた順ではない）。
    pub tracks: Vec<String>,
    /// 使う音源と、そのオプション（`#synth` を書いた順。必ず 1 つ以上。範囲のない曲は 1 つ）。
    ///
    /// 1 曲で音源を組み合わせた曲（`#synth fm4 A-F` と `#synth sn76489 G-J`）は 2〜4 つ。どのトラックが
    /// どの音源で鳴るかは [`Song::track_synths`]。各音源の [`SynthConfig::track_tones`]・
    /// [`SynthConfig::track_params`] の添字は、その音源のチャンネルの番号。
    pub synths: Vec<SynthConfig>,
    /// トラック（[`Song::tracks`]。隠れたトラックも含む）ごとの音源の番号（[`Song::synths`] の添字）。
    /// どの音源にも属さない空のトラック（範囲の外の、書いていない名前）は [`NO_SYNTH`]、範囲つきの曲の
    /// バス・出口の隠れたトラック（PC の曲全体のミキサーのトラック）は [`MIX_TRACK`]。
    ///
    /// 音源の中のチャンネルは、その音源に属するトラックを番号の順に並べた位置（[`Song::synth_tracks`]）。
    /// 音源が 1 つの曲では全部 0 で、チャンネルはトラックの番号と同じ。読むときになければ全部 0 とみなす。
    #[cfg_attr(feature = "serde", serde(default))]
    pub track_synths: Vec<u8>,
    /// 各トラックの最初の音色（音源の既定）。
    pub default_tone: u8,
    /// 曲で使う音量エンベロープ（最初に使われた順）。[`EventKind::Envelope`] はこの添字。
    pub envelopes: Vec<VolumeEnvelope>,
    /// 曲で使うビブラート（最初に使われた順）。[`EventKind::Vibrato`] はこの添字。
    pub vibratos: Vec<Vibrato>,
    /// 曲で使うデチューン（最初に使われた順）。[`EventKind::Detune`] はこの添字。
    pub detunes: Vec<DetuneEnvelope>,
    /// 曲で使うアルペジオ（最初に使われた順）。[`EventKind::Arp`] はこの添字。
    /// 段の値は半音 × 100 セントで、デチューンと同じ形。
    #[cfg_attr(feature = "serde", serde(default))]
    pub arps: Vec<DetuneEnvelope>,
    /// 曲で使う音色のエンベロープ（最初に使われた順）。[`EventKind::Duty`] はこの添字。
    /// 段の値は音色の番号で、形は音量エンベロープと同じ。
    #[cfg_attr(feature = "serde", serde(default))]
    pub duties: Vec<VolumeEnvelope>,
    /// 曲で使う波形メモリの波形（最初に使われた順）。[`EventKind::Wave`] はこの添字。
    /// 値は符号つき 8 ビットで、[`pikopiko_runtime::WAVE_LEN`] 個。
    #[cfg_attr(feature = "serde", serde(default))]
    pub waves: Vec<[i8; pikopiko_runtime::WAVE_LEN]>,
    /// 曲で使う FM 音源の音色（最初に使われた順）。[`EventKind::FmPatch`] はこの添字。
    /// 並びは [`pikopiko_runtime::PATCH_LEN`] を参照。
    #[cfg_attr(feature = "serde", serde(default, with = "serde_patches"))]
    pub fm_patches: Vec<[u8; pikopiko_runtime::PATCH_LEN]>,
    /// 曲の情報（`#title` など）。再生には使わない。
    #[cfg_attr(feature = "serde", serde(default))]
    pub meta: SongMeta,
    /// 1 秒あたりのフレーム数（`#frame`、50 か 60。既定 60）。音量エンベロープ・音程エフェクト・
    /// ポルタメントの 1 フレームの長さ。
    #[cfg_attr(feature = "serde", serde(default = "default_frame_hz"))]
    pub frame_hz: u8,
    /// マーカー（`@mark 名前`）。tick の順。音には影響しない。
    #[cfg_attr(feature = "serde", serde(default))]
    pub markers: Vec<Marker>,
    /// 拍子（`#meter`、既定 4/4）。小節と拍の通知、拍・小節に合わせた移動に使う。
    #[cfg_attr(feature = "serde", serde(default))]
    pub meter: Meter,
    /// 曲で使うショット（最初に使われた順）。[`EventKind::Shot`] はこの添字。
    #[cfg_attr(feature = "serde", serde(default))]
    pub shots: Vec<Shot>,
    /// 曲の出口（`#out`、書いた順。どのトラックからも送られない出口は入らない）。使う側がつなぐときの番号は
    /// この添字（[`Song::out_index`]）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub outs: Vec<SongOut>,
}

/// 1 曲の出口（`#out`）の数の上限。使う側（ゲーム全体のミキサー・`Player`）は出口を決まった数の枠で扱う
/// （鳴らしている間にメモリを確保しないため）。
pub const MAX_OUTS: usize = 8;

/// 曲の出口（`#out 名前 %値…`）。
///
/// 何のためにあるか：ゲームでは、曲の一部（ドラムだけ・声だけなど）をゲーム側のバスへ分けて出したいことがある
/// （ポーズ中はドラムだけ止める、効果音と一緒に下げるなど）。曲は「出口の名前」を書くだけにして、どのバスへ
/// つなぐかは使う側が決める（[`crate::Player::route_out`]、ゲーム全体のミキサーの `MixerHandle::route_out`）。
/// 出口は曲の中のバスと同じ隠れたトラック（名前は `#出口の名前`）で、つないだときだけ、そのトラックの音が
/// 曲の全体の仕上げ（マスターのエフェクト・リミッター）を通らずに外へ出る（全体の音量 `master` は掛ける）。
/// つながなければバスと同じ音。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SongOut {
    /// 出口の名前（`#out` に書いた名前）。
    pub name: String,
    /// 出口の隠れたトラックの番号（[`Song::tracks`] の添字。音源のチャンネルの番号と同じ）。
    pub track: u8,
}

/// ショット（`@shot 名前 = 音源 MML`）。中身は 1 トラックの曲で、`Player` を作るときに音にする。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Shot {
    pub name: String,
    /// 鳴らすたびに音源へ知らせる（[`crate::Synth::shot_duck`]、サイドチェインの起点）。
    pub duck: bool,
    /// 中身の曲（音源は `song.primary_synth()`）。
    pub song: Box<Song>,
}

/// 1 つのショットの長さの上限（秒）。
pub const MAX_SHOT_SECS: f64 = 10.0;

/// マーカー（`@mark 名前`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Marker {
    pub name: String,
    /// 位置（tick）。
    pub tick: u64,
}

/// 拍子（`#meter 3/4` なら `num` = 3、`den` = 4）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Meter {
    /// 1 小節の拍の数（1〜32）。
    pub num: u8,
    /// 拍の音符（1・2・4・8・16・32）。
    pub den: u8,
}

impl Default for Meter {
    fn default() -> Self {
        Meter { num: 4, den: 4 }
    }
}

impl Meter {
    /// 1 拍の tick 数（`ppq` は 4 分音符の tick 数）。
    pub fn beat_ticks(&self, ppq: u32) -> u64 {
        (ppq as u64 * 4 / self.den.max(1) as u64).max(1)
    }

    /// 1 小節の tick 数。
    pub fn bar_ticks(&self, ppq: u32) -> u64 {
        self.beat_ticks(ppq) * self.num.max(1) as u64
    }
}

impl Song {
    /// 先頭の音源（音源が 1 つの曲では、その音源）。
    ///
    /// 音源を組み合わせた曲では最初の `#synth` の音源で、ほかのトラックの音源とは限らない。曲全体を 1 つの
    /// 音源で扱う処理（イベント列バイナリの書き出しなど）は、先に [`Song::is_multi_synth`] を確かめる。
    pub fn primary_synth(&self) -> &SynthConfig {
        &self.synths[0]
    }

    /// 1 曲で 2 つ以上の音源を組み合わせているか。
    pub fn is_multi_synth(&self) -> bool {
        self.synths.len() > 1
    }

    /// トラックの番号と音源のチャンネルの番号がずれているか：音源を組み合わせた曲か、範囲つきの `#synth` で
    /// 範囲の外のトラックがある曲（`#synth ay B-D` なら `B` が `ay` のチャンネル 0）。
    ///
    /// 鳴らす側は、ずれている曲をトラックごとの対応表（[`Song::track_synths`]）で音源に振り分ける。イベント列
    /// バイナリはまだ対応表を持たないので、ずれている曲は書き出せない。
    pub fn has_synth_ranges(&self) -> bool {
        self.synths.len() > 1 || self.track_synths.iter().any(|&l| l != 0)
    }

    /// トラック `track` の音源の番号（[`Song::synths`] の添字）。どの音源にも属さなければ（曲全体のミキサーの
    /// トラック [`MIX_TRACK`] も）`None`。
    pub fn synth_index(&self, track: usize) -> Option<usize> {
        match self.track_synths.get(track) {
            Some(&NO_SYNTH) | Some(&MIX_TRACK) => None,
            Some(&i) => Some(usize::from(i)),
            None => (track < self.tracks.len()).then_some(0),
        }
    }

    /// 音源 `synth` で鳴らすトラックの番号を、その音源のチャンネルの順に並べたもの。
    pub fn synth_tracks(&self, synth: usize) -> Vec<usize> {
        (0..self.tracks.len())
            .filter(|&t| self.synth_index(t) == Some(synth))
            .collect()
    }

    /// トラック `track` が曲全体のミキサーのトラック（範囲つきの曲のバス・出口の隠れたトラック）か。
    pub fn is_mix_track(&self, track: usize) -> bool {
        self.track_synths.get(track) == Some(&MIX_TRACK)
    }

    /// 名前で出口の番号（[`Song::outs`] の添字）を引く。どのトラックからも送られない出口は `None`。
    pub fn out_index(&self, name: &str) -> Option<usize> {
        self.outs.iter().position(|o| o.name == name)
    }

    /// 名前でマーカーの番号（[`Song::markers`] の添字）を引く。
    pub fn marker_index(&self, name: &str) -> Option<u8> {
        self.markers
            .iter()
            .position(|m| m.name == name)
            .and_then(|i| u8::try_from(i).ok())
    }

    /// トラック `track` が層（`@layer2 名前` などで作った隠れたトラック）なら、親のトラックの番号。
    ///
    /// 層のトラックは書いたトラックの後ろに置かれ、名前は `親:層の番号`（`A:2` など）。トラックの一覧や
    /// トラックごとの表示では、層を親にまとめて見せる（層は親の演奏を写したもので、利用者が書いた
    /// トラックではない）。
    pub fn layer_parent(&self, track: usize) -> Option<u8> {
        let (parent, slot) = self.tracks.get(track)?.split_once(':')?;
        if !matches!(slot, "2" | "3") {
            return None;
        }
        self.tracks
            .iter()
            .position(|n| n == parent)
            .and_then(|i| u8::try_from(i).ok())
    }
}

#[cfg(feature = "serde")]
fn default_frame_hz() -> u8 {
    pikopiko_runtime::envelope::FRAME_HZ as u8
}

/// 曲の情報（`#title` `#composer` `#copyright` `#artist` `#comment`）。書いていないものは `None`。
/// `#comment` を何行も書いたときは、改行でつないだ 1 つの文字列になる。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SongMeta {
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub title: Option<String>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub composer: Option<String>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub copyright: Option<String>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub artist: Option<String>,
    #[cfg_attr(
        feature = "serde",
        serde(skip_serializing_if = "Option::is_none", default)
    )]
    pub comment: Option<String>,
}

impl SongMeta {
    /// 指令の名前（`title` など）。classic 方言では大文字小文字を区別せずに比べる。
    pub const NAMES: [&'static str; 5] = ["title", "composer", "copyright", "artist", "comment"];

    /// 何も書いていないか。
    pub fn is_empty(&self) -> bool {
        self == &SongMeta::default()
    }

    /// 名前（[`SongMeta::NAMES`] のどれか）の値。
    pub fn get(&self, name: &str) -> Option<&str> {
        match name {
            "title" => self.title.as_deref(),
            "composer" => self.composer.as_deref(),
            "copyright" => self.copyright.as_deref(),
            "artist" => self.artist.as_deref(),
            "comment" => self.comment.as_deref(),
            _ => None,
        }
    }

    pub(crate) fn slot(&mut self, name: &str) -> Option<&mut Option<String>> {
        match name {
            "title" => Some(&mut self.title),
            "composer" => Some(&mut self.composer),
            "copyright" => Some(&mut self.copyright),
            "artist" => Some(&mut self.artist),
            "comment" => Some(&mut self.comment),
            _ => None,
        }
    }
}

/// 展開したビブラート。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Vibrato {
    /// 定義した名前。
    pub name: String,
    /// かかり始めるまでのフレーム数（1/60 秒）。
    pub delay: u8,
    /// 速さ（0.1Hz 単位）。
    pub speed: u8,
    /// 深さ（セント）。
    pub depth: u8,
}

/// 展開したデチューン（ピッチエンベロープ）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct DetuneEnvelope {
    /// 定義した名前。
    pub name: String,
    /// 段 `(セント, フレーム数)`。
    pub steps: Vec<(i16, u8)>,
    /// 繰り返しの始まり（`*`）の段の番号。
    pub loop_at: Option<u16>,
    /// 余韻（`/`）の始まりの段の番号。
    pub release_at: Option<u16>,
}

impl Vibrato {
    /// 再生側で使う形。
    pub fn view(&self) -> pikopiko_runtime::pitch::Vibrato {
        pikopiko_runtime::pitch::Vibrato {
            delay: self.delay,
            speed: self.speed,
            depth: self.depth,
        }
    }
}

impl DetuneEnvelope {
    /// 定義（`@detune`・`@arp`。段の値はセント）から作る。段はそのまま写す（音量のエンベロープと
    /// 違い、長い段を分けない）。
    pub(crate) fn from_def(def: &crate::compiler::ast::DetuneDef) -> Self {
        DetuneEnvelope {
            name: def.name.clone(),
            steps: def.steps.iter().map(|s| (s.cents, s.frames)).collect(),
            loop_at: def.loop_at.map(|v| v as u16),
            release_at: def.release_at.map(|v| v as u16),
        }
    }

    /// 再生側で使う形（借用）。
    pub fn view(&self) -> pikopiko_runtime::pitch::Detune<'_> {
        pikopiko_runtime::pitch::Detune {
            steps: self.steps.as_slice().into(),
            loop_at: self.loop_at,
            release_at: self.release_at,
        }
    }
}

/// 展開した音量エンベロープ。段は1バイトに詰めた形
/// （[`pikopiko_runtime::envelope::pack_step`]）で、イベント列バイナリにもそのまま入る。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct VolumeEnvelope {
    /// 定義した名前。
    pub name: String,
    /// 詰めた段。17フレーム以上の段は、同じ値の段に分けてある。
    pub steps: Vec<u8>,
    /// 繰り返しの始まり（`*`）の段の番号。
    pub loop_at: Option<u16>,
    /// 余韻（`/`）の始まりの段の番号。
    pub release_at: Option<u16>,
}

impl VolumeEnvelope {
    /// 定義から作る。
    pub fn from_def(def: &EnvelopeDef) -> Self {
        use pikopiko_runtime::envelope::{pack_step, MAX_STEP_FRAMES};
        let mut steps = Vec::new();
        let mut loop_at = None;
        let mut release_at = None;
        for (i, st) in def.steps.iter().enumerate() {
            if def.loop_at == Some(i) {
                loop_at = Some(steps.len() as u16);
            }
            if def.release_at == Some(i) {
                release_at = Some(steps.len() as u16);
            }
            let mut left = st.frames.max(1);
            while left > 0 {
                let f = left.min(MAX_STEP_FRAMES);
                steps.push(pack_step(st.value, f));
                left -= f;
            }
        }
        VolumeEnvelope {
            name: def.name.clone(),
            steps,
            loop_at,
            release_at,
        }
    }

    /// 再生側で使う形（借用）。
    pub fn view(&self) -> pikopiko_runtime::envelope::Envelope<'_> {
        pikopiko_runtime::envelope::Envelope {
            steps: &self.steps,
            loop_at: self.loop_at,
            release_at: self.release_at,
        }
    }
}

fn rank(k: &EventKind) -> u8 {
    match k {
        EventKind::NoteOff => 0,
        EventKind::Tempo(_) => 1,
        EventKind::Tone(_)
        | EventKind::Param { .. }
        | EventKind::Envelope(_)
        | EventKind::Vibrato(_)
        | EventKind::Detune(_)
        | EventKind::Arp(_)
        | EventKind::Duty(_)
        | EventKind::Wave(_)
        | EventKind::FmPatch(_) => 2,
        EventKind::NoteOn { .. } | EventKind::Chord { .. } | EventKind::Shot { .. } => 3,
        EventKind::Portamento { .. } => 4,
    }
}

/// ASTを展開して `Song` にする。エラーがあれば `None`。警告だけなら `Some`。
/// `synths` は `#synth` で選べる音源の一覧。
pub fn expand(ast: &Ast, synths: &[&SynthSpec]) -> (Option<Song>, Vec<Diagnostic>) {
    expand_impl(ast, synths, false)
}

impl<'a> Expander<'a> {}

/// `[u8; 42]` の列は serde が直接扱えない長さなので、列の列として読み書きする。
#[cfg(feature = "serde")]
mod serde_patches {
    use pikopiko_runtime::PATCH_LEN;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[[u8; PATCH_LEN]], s: S) -> Result<S::Ok, S::Error> {
        let rows: Vec<&[u8]> = v.iter().map(|p| p.as_slice()).collect();
        rows.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<[u8; PATCH_LEN]>, D::Error> {
        Vec::<Vec<u8>>::deserialize(d)?
            .into_iter()
            .map(|p| {
                p.try_into()
                    .map_err(|_| serde::de::Error::custom("FM patch must have 42 values"))
            })
            .collect()
    }
}
