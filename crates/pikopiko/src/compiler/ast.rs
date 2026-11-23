//! 構文解析の結果。構造だけを持つ薄いAST。状態（オクターブや既定音長）はまだ解決しない。

use crate::Span;

/// 音長。`value` と `ticks` がどちらも `None` のときは既定音長（`l`）を使う。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Length {
    /// 音符の種類（4 なら4分音符）。
    pub value: Option<u32>,
    /// 付点の数。
    pub dots: u8,
    /// tick で書いた音長（`c%120` の `120`）。表記上の tick（全音符 = 1920）で、
    /// 内部の tick は [`crate::NOTATION_SCALE`] 倍。このとき `value` は `None`、`dots` は 0。
    #[cfg_attr(feature = "serde", serde(default))]
    pub ticks: Option<u32>,
}

/// 音名と臨時記号。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Pitch {
    /// `c` `d` `e` `f` `g` `a` `b` のいずれか。
    pub letter: char,
    /// 半音単位の変化（`+` は 1、`-` は -1）。
    pub accidental: i8,
}

impl Pitch {
    /// オクターブ内の半音位置（c = 0）。臨時記号を含むので -1〜12 になりうる。
    pub fn semitone(&self) -> i32 {
        let base = match self.letter {
            'c' => 0,
            'd' => 2,
            'e' => 4,
            'f' => 5,
            'g' => 7,
            'a' => 9,
            _ => 11,
        };
        base + self.accidental as i32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
pub enum Node {
    Note {
        pitch: Pitch,
        len: Length,
        span: Span,
    },
    Rest {
        len: Length,
        span: Span,
    },
    /// `^`：直前の音符か休符を伸ばす。
    Extend {
        len: Length,
        span: Span,
    },
    /// `&`：前後の音符を切らずにつなぐ。
    Tie {
        span: Span,
    },
    Octave {
        value: u8,
        span: Span,
    },
    OctaveUp {
        span: Span,
    },
    OctaveDown {
        span: Span,
    },
    DefaultLength {
        len: Length,
        span: Span,
    },
    /// テンポ。値は 1/1000 BPM（`t128.5` なら 128500）。
    /// `ramp` があれば加速・減速（`t140,2`）：今のテンポから `value` へ、その長さをかけて直線で変える。
    Tempo {
        value: u32,
        ramp: Option<Length>,
        span: Span,
    },
    Volume {
        value: u8,
        span: Span,
    },
    /// `v+2` / `v-2`：今の音量に足す・引く。0〜15 の外になれば端で止める（W0108）。
    VolumeRel {
        delta: i8,
        span: Span,
    },
    /// `k-3`：以降の音を半音単位でずらす（移調、-24〜24、絶対値）。
    Transpose {
        value: i8,
        span: Span,
    },
    Gate {
        value: u8,
        span: Span,
    },
    /// `@swing 8 62` / `@swing off`：このトラックのスウィングを、この位置から変える
    /// （`off` は `None`、曲の `#swing` を打ち消す）。音符の長さの計算には影響せず、展開の最後に
    /// 拍の裏の音の時刻だけをずらす（[`Swing`]）。
    Swing {
        value: Option<Swing>,
        span: Span,
    },
    /// `@mark 名前`：この位置に名前を付ける（マーカー）。音には影響しない。
    Mark {
        name: String,
        span: Span,
    },
    /// `@bar` / `@bar 9`：ここが小節の頭（`bar` があればその番号の小節の頭）であることを確かめる。
    /// 音には影響せず、イベントも作らない。ずれていれば警告 W0113（`compiler::song::bars`）。
    /// MML を手で書くときや AI に書かせるときに、1 拍の数え違いでトラックがずれたまま鳴るのを
    /// `check` で見つけるためにある。ループやマクロの中にも書ける（通るたびに確かめる）。
    BarCheck {
        bar: Option<u32>,
        span: Span,
    },
    /// `q%30`：音の終わりを表記上の tick（全音符 = 1920）で切り詰める量（0〜1920）。
    /// `q`（割合）とは別の状態で、両方効く（まず `q` で縮め、そこから引く）。
    GateCut {
        ticks: u32,
        span: Span,
    },
    Tone {
        value: u8,
        span: Span,
    },
    Loop {
        body: Vec<Node>,
        /// `|` の位置（`body` の何番目の手前か）。
        break_at: Option<usize>,
        count: u16,
        span: Span,
    },
    MacroRef {
        name: String,
        span: Span,
    },
    /// `%名前=値`：音源のパラメータ。名前と値は音源ごとに展開のときに確かめる。
    Param {
        name: String,
        value: u32,
        /// `%cutoff=100,2`：今の値から `value` へ、その長さをかけて直線で変える。
        #[cfg_attr(feature = "serde", serde(default))]
        ramp: Option<Length>,
        span: Span,
    },
    /// `*`：曲のループ点（ループ再生でここへ戻る）。
    LoopPoint {
        span: Span,
    },
    /// `@env 名前`：以降の音に使う音量エンベロープを選ぶ。
    Envelope {
        name: String,
        span: Span,
    },
    /// `@vib 名前` / `mp 名前`（`off` は解除）：以降の音に使うビブラートを選ぶ。
    Vibrato {
        name: String,
        span: Span,
    },
    /// `@detune 名前` / `ep 名前`（`off` は解除）：以降の音に使うデチューンを選ぶ。
    Detune {
        name: String,
        span: Span,
    },
    /// `@arp 名前` / `en 名前`（`off` は解除）：以降の音に使うアルペジオを選ぶ。
    Arp {
        name: String,
        span: Span,
    },
    /// `@duty 名前`（`off` は解除）：以降の音に使う音色のエンベロープ（デューティ比・波形番号の切り替え）を選ぶ。
    Duty {
        name: String,
        span: Span,
    },
    /// `@wave 名前`：音源の波形メモリを、定義した波形（`@wave 名前 = 値×32`）で書き換える。
    Wave {
        name: String,
        span: Span,
    },
    /// `{c e}4`：ポルタメント。`from` から `to` へ音程を滑らせる。後ろの音長が全体の長さ。
    /// `shift` は 2 つの音符の間に書いた `>` `<` の差引（オクターブ、`to` と以降に効く）。
    Portamento {
        from: Pitch,
        to: Pitch,
        shift: i8,
        len: Length,
        span: Span,
    },
    /// `'c e g'4`：和音。後ろの音長が全体の長さ。中の `>` `<` は和音の後に残さない。
    Chord {
        notes: Vec<ChordNote>,
        len: Length,
        span: Span,
    },
    /// `!名前` / `!名前,音量`：ショット（`@shot 名前 = …`）をこの位置で鳴らす。時間は進めない。
    /// `volume` が `None` ならトラックの今の音量（`v`）。
    Shot {
        name: String,
        volume: Option<u8>,
        span: Span,
    },
    /// エラー回復で読み飛ばした範囲。
    Error {
        span: Span,
    },
}

/// 和音の 1 音。`octave` は和音の前のオクターブからのずれ（その音より前に書いた `>` `<` の差引）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ChordNote {
    pub pitch: Pitch,
    pub octave: i8,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Track {
    /// トラック名（`A`〜`Z` の1文字）。
    pub name: String,
    pub nodes: Vec<Node>,
    /// 最初に現れたトラック名の位置。
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MacroDef {
    pub name: String,
    pub nodes: Vec<Node>,
    /// 定義行の `$名前` の位置。
    pub span: Span,
}

/// 音量エンベロープの1段：値（0〜15）を `frames` フレーム（1/60 秒単位）保つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EnvelopeStep {
    pub value: u8,
    /// 1〜255。
    pub frames: u8,
}

/// `@env 名前 = 値 …` で定義した音量エンベロープ。定義に誤りがあったときは `steps` が空になる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EnvelopeDef {
    pub name: String,
    pub steps: Vec<EnvelopeStep>,
    /// `*` の位置（`steps` の何番目の手前か）。ここから持続部の終わりまでを繰り返す。
    pub loop_at: Option<usize>,
    /// `/` の位置（`steps` の何番目の手前か）。ここから後ろが余韻。
    pub release_at: Option<usize>,
    /// 定義行の `@env 名前` の位置。
    pub span: Span,
}

/// `@wave 名前 = 値×32` で定義した波形メモリの波形。値は符号つき 8 ビット（-128〜127）。
///
/// 音源が持つ分解能に合わせて使われる（SCC は符号つき 8 ビットのまま、ゲームボーイは上位 4 ビット）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WaveDef {
    pub name: String,
    pub values: [i8; pikopiko_runtime::WAVE_LEN],
    /// 定義行の `@wave 名前` の位置。
    pub span: Span,
}

/// `@vib 名前 = 遅れ 速さ 深さ` で定義したビブラート。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct VibratoDef {
    pub name: String,
    /// 鳴り始めてからかかるまでのフレーム数（0〜255、1/60 秒）。
    pub delay: u8,
    /// 速さ（1〜200、0.1Hz 単位）。
    pub speed: u8,
    /// 深さ（0〜200、セント）。
    pub depth: u8,
    /// 定義行の `@vib 名前` の位置。
    pub span: Span,
}

/// デチューンの1段：`cents`（-4800〜4800）を `frames` フレーム保つ。
/// アルペジオ（[`Ast::arps`]）の段もこの形で、`cents` は半音 × 100。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DetuneStep {
    pub cents: i16,
    /// 1〜255。
    pub frames: u8,
}

/// `@detune 名前 = セント値 …` で定義したデチューン（ピッチエンベロープ）。
/// 定義に誤りがあったときは `steps` が空になる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DetuneDef {
    pub name: String,
    pub steps: Vec<DetuneStep>,
    /// `*` の位置（`steps` の何番目の手前か）。
    pub loop_at: Option<usize>,
    /// `/` の位置（`steps` の何番目の手前か）。
    pub release_at: Option<usize>,
    /// 定義行の `@detune 名前` の位置。
    pub span: Span,
}

/// `@shot 名前 = 音源 MML` で定義したショット（ワンショットの層）。中身は `音源` の 1 トラックの曲。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ShotDef {
    pub name: String,
    /// `@shot 名前 duck = …`：鳴らすたびに音源へ知らせて沈める（サイドチェインの起点）。
    pub duck: bool,
    /// 中身を鳴らす音源の名前。
    pub synth: String,
    pub synth_span: Span,
    /// 中身の MML（1 トラック分）。
    pub nodes: Vec<Node>,
    /// 定義行の `@shot 名前` の位置。
    pub span: Span,
}

/// `#synth 名前 キー=値 ...` 指令。中身の検査は展開のときに行う。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SynthDirective {
    pub name: String,
    pub name_span: Span,
    /// (キー, 値, 位置)。`=` のない語は値が空文字列になる。
    pub options: Vec<(String, String, Span)>,
    /// `#synth` の位置。
    pub span: Span,
}

/// スウィング（拍の裏を後ろへずらして跳ねさせる）。`#swing 8 62` / `@swing 8 62`。
///
/// 8 分音符（`unit` = 8）か 16 分音符（`unit` = 16）を 2 つ 1 組にして、組の長さのうち前の音が
/// `percent`% を占めるように、後ろの音の始まりを動かす。50 が「ずらさない」、66 付近が 3 連符の
/// 2:1、58〜62 が控えめな跳ね。組の頭と終わりは動かないので、拍・小節の位置と曲の長さは変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Swing {
    /// 8 か 16。
    pub unit: u8,
    /// 組の長さに対する前の音の割合（50〜75）。
    pub percent: u8,
}

impl Swing {
    /// 書ける粒度。
    pub const UNITS: [u8; 2] = [8, 16];
    /// 書ける割合の範囲（%）。
    pub const PERCENT: std::ops::RangeInclusive<u8> = 50..=75;

    /// `tick`（内部の tick）をスウィングでずらした時刻にする。組の頭と終わりは動かさず、組の中を
    /// 折れ線で写すので、単調で、音の長さも自然に伸び縮みする。
    pub fn warp(self, tick: u64) -> u64 {
        // 1 つ分の長さ（全音符 = WHOLE_TICKS）。組はその 2 倍
        let unit_len = crate::WHOLE_TICKS as u64 / self.unit as u64;
        let pair = unit_len * 2;
        let base = tick - tick % pair;
        let pos = tick - base;
        // 前の音の長さの新しい値
        let first = pair * self.percent as u64 / 100;
        let warped = if pos < unit_len {
            pos * first / unit_len
        } else {
            first + (pos - unit_len) * (pair - first) / (pair - unit_len)
        };
        base + warped
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Ast {
    /// 読むのに使った方言の名前。
    pub dialect: String,
    /// `#synth` 指令（なければ `basic`）。
    pub synth: Option<SynthDirective>,
    pub macros: Vec<MacroDef>,
    /// 音量エンベロープの定義（書いた順）。
    pub envelopes: Vec<EnvelopeDef>,
    /// ビブラートの定義（書いた順）。
    pub vibratos: Vec<VibratoDef>,
    /// デチューンの定義（書いた順）。
    pub detunes: Vec<DetuneDef>,
    /// アルペジオの定義（書いた順）。段の `cents` は半音 × 100。
    pub arps: Vec<DetuneDef>,
    /// 音色のエンベロープ（`@duty`）の定義（書いた順）。段の値は音色の番号（0〜15）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub duties: Vec<EnvelopeDef>,
    /// 波形メモリの波形（`@wave`）の定義（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub waves: Vec<WaveDef>,
    /// ショットの定義（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub shots: Vec<ShotDef>,
    /// `#sample` で読み込んだ録音（書いた順）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub samples: Vec<crate::synth::SampleAsset>,
    /// 最初に現れた順。
    pub tracks: Vec<Track>,
    /// 曲の情報（`#title` など）。
    pub meta: crate::compiler::song::SongMeta,
    /// `#frame` の値（50 か 60）。書いていなければ `None`（60）。
    pub frame: Option<u8>,
    /// `#meter` の値（拍の数、拍の音符）。書いていなければ `None`（4/4）。
    pub meter: Option<(u8, u8)>,
    /// `#swing` の値。書いていなければ `None`（スウィングなし）。
    pub swing: Option<Swing>,
    /// `#include` で読み込んだもの・共有の定義の名前（読んだ順）。[`Span::source`] が
    /// `n`（1 以上）の位置は、`sources[n - 1]` の中の位置。
    pub sources: Vec<String>,
}

impl Node {
    /// このノードの位置（変更用）。
    pub fn span_mut(&mut self) -> &mut Span {
        match self {
            Node::Note { span, .. }
            | Node::Rest { span, .. }
            | Node::Extend { span, .. }
            | Node::Tie { span }
            | Node::Octave { span, .. }
            | Node::OctaveUp { span }
            | Node::OctaveDown { span }
            | Node::DefaultLength { span, .. }
            | Node::Tempo { span, .. }
            | Node::Volume { span, .. }
            | Node::VolumeRel { span, .. }
            | Node::Transpose { span, .. }
            | Node::Gate { span, .. }
            | Node::GateCut { span, .. }
            | Node::Mark { span, .. }
            | Node::Swing { span, .. }
            | Node::BarCheck { span, .. }
            | Node::Tone { span, .. }
            | Node::Loop { span, .. }
            | Node::MacroRef { span, .. }
            | Node::Param { span, .. }
            | Node::LoopPoint { span }
            | Node::Envelope { span, .. }
            | Node::Vibrato { span, .. }
            | Node::Detune { span, .. }
            | Node::Arp { span, .. }
            | Node::Duty { span, .. }
            | Node::Wave { span, .. }
            | Node::Portamento { span, .. }
            | Node::Chord { span, .. }
            | Node::Shot { span, .. }
            | Node::Error { span } => span,
        }
    }

    /// 位置（入れ子の中も）の `source` が 0 なら `source` にする。
    pub(crate) fn set_source(&mut self, source: u16) {
        let sp = self.span_mut();
        if sp.source == 0 {
            sp.source = source;
        }
        match self {
            Node::Loop { body, .. } => body.iter_mut().for_each(|n| n.set_source(source)),
            Node::Chord { notes, .. } => {
                for n in notes {
                    if n.span.source == 0 {
                        n.span.source = source;
                    }
                }
            }
            _ => {}
        }
    }
}
