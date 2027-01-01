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

impl Length {
    /// 付点を除いた長さ（内部の tick）。音符の種類を書かなければ（`value` が `None` か 0 なら）`default`
    /// （既定の音長 `l`）。tick で書いた音長（`ticks`）は見ない。
    pub(crate) fn base_ticks(self, default: u32) -> u32 {
        match self.value {
            Some(v) if v > 0 => crate::WHOLE_TICKS / v,
            _ => default,
        }
    }

    /// 音長（内部の tick）。tick で書いた音長はその [`crate::NOTATION_SCALE`] 倍、ほかは
    /// [`Length::base_ticks`] に付点の分（半分ずつ）を足す。展開（`song::Expander`）と、書き換えの
    /// ために長さを数える作曲支援（`composer::edit`）が同じ数え方をするためにある。付点が多すぎて
    /// 割り切れない音長（`parser::dots_ok` が偽）は、呼ぶ前に断っておく（付点は 31 個まで）。
    pub(crate) fn total_ticks(self, default: u32) -> u64 {
        if let Some(t) = self.ticks {
            return u64::from(t) * u64::from(crate::NOTATION_SCALE);
        }
        let base = self.base_ticks(default);
        let mut t = u64::from(base);
        for d in 1..=self.dots {
            t += u64::from(base >> d);
        }
        t
    }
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

/// Where a repeat written with bars ends: `[ … ]:17` (until the start of bar 17) or `[ … ]:+8` (for 8 bars from
/// where it starts).
///
/// くり返しの行き先（`]:17`）か、くり返す長さ（`]:+8`）。小節で書けば回数を数えなくてよいようにするためのもの。
/// 小節の長さは `#meter` で決まる。番号は `@bar` と同じく曲の頭から 1 で数える。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct UntilBar {
    /// 小節の番号（1 以上）。`relative` なら、くり返す小節の数（1 以上）。
    pub bar: u32,
    /// `]:+8`：曲の頭からの番号ではなく、くり返しを始めた位置から数えた小節の数。同じマクロを曲のどこで
    /// 呼んでも使えるようにするためのもの。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "std::ops::Not::not")
    )]
    pub relative: bool,
    /// `]:17`・`]:+8` の位置（[`Node::Loop`] の `span` は始まりの `[` だけなので、行き先の誤りと説明はここを指す）。
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(tag = "type", rename_all = "snake_case"))]
#[non_exhaustive]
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
    /// `[ … ]n`（n 回くり返す）・`[ … ]:n`（n 小節目の頭までくり返す）・`[ … ]:+n`（n 小節分くり返す）。
    Loop {
        body: Vec<Node>,
        /// `|` の位置（`body` の何番目の手前か）。
        break_at: Option<usize>,
        /// くり返す回数。小節で書いたとき（`until` があるとき）は 0
        /// （回数は、曲の中の位置と中身の長さから展開のときに決まる）。
        count: u16,
        /// `]:17`・`]:+8`：行き先の小節か、くり返す小節の数。
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        until: Option<UntilBar>,
        span: Span,
    },
    MacroRef {
        name: String,
        span: Span,
    },
    /// 引数つきマクロの呼び出し `$名前(引数, …)`。引数を当てはめた中身は [`Ast::expansions`] にある。
    MacroCall {
        name: String,
        /// [`Ast::expansions`] の添字。
        index: u32,
        /// `$` から `)` まで。
        span: Span,
    },
    /// `%名前=値`：音源のパラメータ。名前と値は音源ごとに展開のときに確かめる。名前が `mix.` で始まるもの
    /// （`%mix.pan=4`）はトラックのミキサーの値。
    Param {
        name: String,
        value: u32,
        /// 値を名前で書いたとき（`%bus=drums`。`#bus` で定義したバス）の名前。`value` は 0。
        #[cfg_attr(
            feature = "serde",
            serde(default, skip_serializing_if = "Option::is_none")
        )]
        word: Option<String>,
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
    /// `@fm 名前`：FM 音源のチャンネルの音色を、定義した音色（`@fm 名前 = …`）で書き換える。
    Fm {
        name: String,
        span: Span,
    },
    /// `@wavetable 名前`：定義したウェーブテーブル（`@wavetable 名前 = 波形の名前 …`）を鳴らす
    /// （ウェーブテーブルを持つ音源で、`%wt=9 %wt_slot=…` にする）。
    Wavetable {
        name: String,
        span: Span,
    },
    /// `@layer2 名前` / `@layer3 名前`：このトラックに、定義した層（`@layer 名前 = 音色`）を重ねる。
    /// `name` が `None` なら外す（`off`）。次の音から効く。
    Layer {
        slot: u8,
        name: Option<String>,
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
    /// `e1:32` / `'d a'1:32,15`：ロール。`note`（音符 [`Node::Note`] か和音 [`Node::Chord`]）の長さを、
    /// `div` の長さで打ち続ける。翻訳のときに `div` の長さの音符を並べたイベントへ展開するので、
    /// バイナリや音源はロールを知らない（どの音源でも鳴る）。`target` があれば、1 打目は今の `v`、
    /// 最後の 1 打が `target`（0〜15）になるよう打つたびに直線で音量を変え、ロールの後の `v` も
    /// `target` になる。音長を `div` で割り切れないときは翻訳で E0233。
    Roll {
        note: Box<Node>,
        div: Length,
        target: Option<u8>,
        span: Span,
    },
    /// `(e)d4` / `d4:cut` / `d4.:roll` / `d4.:cran` / `d4:slide`：装飾音（アイリッシュ・ケルトの笛やフィドルの装飾）。
    /// `note` は音符（[`Node::Note`]）だけ。`graces` は前打音（`(…)` の中の音。和音の 1 音と同じく、
    /// `octave` は前打音の前のオクターブからのずれ）、`kind` は名前つきの装飾で、どちらか一方だけを持つ。
    /// 翻訳のときに、前打音の長さ（`@grace`）の短い音と本音符を切らずにつないだ（`&` と同じ）音符へ
    /// 展開するので、バイナリや音源は装飾を知らない（どの音源でも鳴る）。前打音の長さは本音符から取る。
    Ornament {
        note: Box<Node>,
        graces: Vec<ChordNote>,
        kind: Option<OrnamentKind>,
        span: Span,
    },
    /// `@grace 64` / `@grace %20`：このトラックの前打音 1 つの長さ（既定は 64 分音符）。
    GraceLength {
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

/// 名前つきの装飾（`:cut` など）。音程は本音符からの半音で決まり、ほかの音程は前打音 `(…)` で書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum OrnamentKind {
    /// `:cut`：2 半音上の前打音（指を上で一瞬開ける「カット」）。
    Cut,
    /// `:tap`：2 半音下の前打音（下の指で一瞬たたく「タップ」）。
    Tap,
    /// `:roll`：本音符を 3 つ（付点のとき。ロング・ロール）か 2 つ（付点なし。ショート・ロール）に分け、
    /// 2 つ目の頭にカット、3 つ目（2 つに分けたときは 1 つ目と 2 つ目）の頭にタップを入れる。
    Roll,
    /// `:cran`：本音符を 4 つに分け、2〜4 つ目の頭に 7・5・4 半音上の前打音を入れる（パイプの低音の
    /// 「クラン」。低い D なら A・G・F#）。
    Cran,
    /// `:slide`：2 半音下から本音符の高さへ、前打音 2 つ分の長さで滑り上がる（笛・フィドルの「スライド」）。
    Slide,
}

impl OrnamentKind {
    /// 全部の種類（[`OrnamentKind::from_name`] が名前を引く。種類を足したらここにも足す）。
    const ALL: [Self; 5] = [Self::Cut, Self::Tap, Self::Roll, Self::Cran, Self::Slide];

    /// 文法の名前（`:` の後ろ）から。
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    /// 文法の名前。
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Tap => "tap",
            Self::Roll => "roll",
            Self::Cran => "cran",
            Self::Slide => "slide",
        }
    }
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
#[non_exhaustive]
pub struct Track {
    /// トラック名（`A`〜`Z` の1文字）。
    pub name: String,
    pub nodes: Vec<Node>,
    /// 最初に現れたトラック名の位置。
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct MacroDef {
    pub name: String,
    /// 仮引数（`$名前(x, y) = …`、書いた順）。引数のないマクロでは空。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub params: Vec<MacroParam>,
    /// 本文。引数つきマクロでは空（中身は引数で変わるので、呼び出しごとに [`Ast::expansions`] に入れる）。
    pub nodes: Vec<Node>,
    /// 定義行の `$名前` の位置。
    pub span: Span,
}

/// One parameter of a macro with arguments (`x` in `$stab(x) = …`).
///
/// 引数つきマクロの仮引数。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct MacroParam {
    pub name: String,
    pub span: Span,
}

impl MacroParam {
    pub(crate) fn new(name: impl Into<String>, span: Span) -> Self {
        MacroParam {
            name: name.into(),
            span,
        }
    }
}

/// The body of a macro with the arguments of one call filled in.
///
/// 引数つきマクロの本文に、1 つの呼び出しの引数を当てはめたもの。引数から来た項目の位置は呼び出しの中、
/// ほかは定義の行を指す。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct MacroExpansion {
    /// マクロの名前。
    pub name: String,
    pub nodes: Vec<Node>,
    /// 当てはめた呼び出し（同じ呼び出しを何度か通るときは最初のもの）の位置。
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
#[non_exhaustive]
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
#[non_exhaustive]
pub struct WaveDef {
    pub name: String,
    pub values: [i8; pikopiko_runtime::WAVE_LEN],
    /// 定義行の `@wave 名前` の位置。
    pub span: Span,
}

/// `@fm 名前 = ALG FB / AR DR SR RR SL TL KS ML DT AM / …` で定義した FM 音源の音色。
///
/// 値は [`pikopiko_runtime::PATCH_LEN`] 個（アルゴリズム・帰還と、オペレーター 1〜4 の 10 個ずつ）。並びは
/// FM 音源の音色表の一般的な順。`/` は読みやすくするための区切りで、なくてもよい。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct FmDef {
    pub name: String,
    #[cfg_attr(feature = "serde", serde(with = "serde_patch"))]
    pub values: [u8; pikopiko_runtime::PATCH_LEN],
    /// 定義行の `@fm 名前` の位置。
    pub span: Span,
}

/// `[u8; 42]` は serde が直接扱えない長さなので、列として読み書きする。
#[cfg(feature = "serde")]
mod serde_patch {
    use pikopiko_runtime::PATCH_LEN;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &[u8; PATCH_LEN], s: S) -> Result<S::Ok, S::Error> {
        v.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; PATCH_LEN], D::Error> {
        let v = Vec::<u8>::deserialize(d)?;
        v.try_into()
            .map_err(|_| serde::de::Error::custom("FM patch must have 42 values"))
    }
}

/// `@wavetable 名前 [lofi] = 波形の名前 …` で定義したウェーブテーブル。
///
/// `@wave` の波形（32 点）を書いた順に列にした表。曲の中で `@wavetable 名前` を初めて使ったときに、
/// 翻訳が空いているスロットへ置き（`#wavetable` と分け合う）、`%wt=9 %wt_slot=スロット` にする。
/// 波形の名前は使うときに引く（`@wave` の定義は後ろや読み込んだものにあってもよい）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct WavetableDef {
    pub name: String,
    /// `lofi`：32 段の階段の形のまま組み直す。
    pub lofi: bool,
    /// 列にする `@wave` の名前と、それぞれの位置（2〜[`MAX_WAVETABLE_WAVES`] 枚）。
    pub waves: Vec<(String, Span)>,
    /// 定義行の `@wavetable 名前` の位置。
    pub span: Span,
}

/// `@wavetable` に並べられる波形の数。
pub const MAX_WAVETABLE_WAVES: usize = 64;

/// `@vib 名前 = 遅れ 速さ 深さ` で定義したビブラート。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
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
#[non_exhaustive]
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
#[non_exhaustive]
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

/// `@layer 名前 = 音色` で定義した層。中身は 1 トラック分の音色（`@n`・`%名前=値`・マクロ）だけで、
/// 音符などの演奏は書けない。`@layer2 名前` などで選んだトラック（親）の演奏を写した隠れたトラックで鳴らす。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct LayerDef {
    pub name: String,
    /// 中身の音色（1 トラック分の MML）。
    pub nodes: Vec<Node>,
    /// 定義行の `@layer 名前` の位置。
    pub span: Span,
}

/// `#synth 名前 キー=値 ... [範囲]` 指令。中身の検査は展開のときに行う。
///
/// 範囲（`A-F`・`G`）を書くと、1 曲で音源を組み合わせられる（最大 4 つ）。範囲のない `#synth` は全部の
/// トラックの音源で、1 つしか書けない。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SynthDirective {
    pub name: String,
    pub name_span: Span,
    /// (キー, 値, 位置)。`=` のない語は値が空文字列になる。
    pub options: Vec<(String, String, Span)>,
    /// `#synth` の位置。
    pub span: Span,
    /// この音源で鳴らすトラックの範囲（なければ全部のトラック）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub range: Option<TrackRange>,
}

/// トラック名の連続した範囲（`A-F`・`G`）。`#synth` で音源にトラックを割り当てる。
///
/// 範囲の先頭の名前が、その音源のチャンネル 0 になる（チャンネルは名前で決まる、の範囲版）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct TrackRange {
    /// 最初のトラックの番号（`A` = 0）。
    pub first: u8,
    /// 最後のトラックの番号（`first` 以上）。
    pub last: u8,
    /// 範囲を書いた位置。
    pub span: Span,
}

impl TrackRange {
    /// トラックの番号 `track` が範囲に入るか。
    pub fn contains(&self, track: u8) -> bool {
        (self.first..=self.last).contains(&track)
    }
}

/// スウィング（拍の裏を後ろへずらして跳ねさせる）。`#swing 8 62` / `@swing 8 62`。
///
/// 8 分音符（`unit` = 8）か 16 分音符（`unit` = 16）を 2 つ 1 組にして、組の長さのうち前の音が
/// `percent`% を占めるように、後ろの音の始まりを動かす。50 が「ずらさない」、66 付近が 3 連符の
/// 2:1、58〜62 が控えめな跳ね。組の頭と終わりは動かないので、拍・小節の位置と曲の長さは変わらない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

/// `#bus 名前 %値…`：音を鳴らさない曲の中のバス。トラックは `%bus=名前` でここへ送り、バスのエフェクト
/// （トラックのミキサーの値）を通してから全体へ出す。値は曲の頭で決まり、途中では変えない。
/// `#out 名前 %値…`（曲の出口）も同じ形で、[`BusDef::out`] が真になる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct BusDef {
    /// バスの名前（小文字で始まり小文字・数字・`_`）。
    pub name: String,
    /// バスの値（`%名前=値` を書いた順。名前の確かめは展開で行う）。
    pub params: Vec<BusParam>,
    /// 曲の出口（`#out`）か。出口はバスと同じに働き、使う側（ゲーム全体のミキサー）がつなげば、
    /// 曲の全体の仕上げ（マスターのエフェクト・リミッター）を通さずに曲の外へ出る（[`crate::Song::outs`]）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub out: bool,
    /// `#bus`（`#out`）の行の位置。
    pub span: Span,
}

/// `#bus` の 1 つの値（`%comp=60`・`%bus=master_bus`）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct BusParam {
    pub name: String,
    pub value: u32,
    /// 値を名前で書いたとき（`%bus=名前`。ほかのバスへ送る）の名前。
    pub word: Option<String>,
    pub span: Span,
}

/// `#lyrics` の 1 行（歌詞）。トラックの音符に、書いた順に 1 音節ずつ割り当てる。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct LyricLine {
    /// トラックの番号（`A` = 0）。
    pub track: u8,
    /// 音節の番号（子音と母音を 1 つの番号にしたもの。0 は使わない）と、書いた位置。
    pub syllables: Vec<(u8, Span)>,
    /// `#lyrics` の行の位置。
    pub span: Span,
}

/// 解析した MML の構文木（曲の定義と、トラックごとの並び）。
///
/// 欄は今後も増える（`#[non_exhaustive]`）。翻訳（`parse`）が作る。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct Ast {
    /// 読むのに使った方言の名前。
    pub dialect: String,
    /// `#synth` 指令（書いた順。なければ `basic`）。範囲のない指令は 1 つだけ、範囲つきは 4 つまで
    /// （解析で確かめる）。
    pub synths: Vec<SynthDirective>,
    pub macros: Vec<MacroDef>,
    /// 引数つきマクロの呼び出しごとの中身（[`Node::MacroCall`] の `index` が指す）。
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Vec::is_empty")
    )]
    pub expansions: Vec<MacroExpansion>,
    /// 音量エンベロープの定義（書いた順）。
    pub envelopes: Vec<EnvelopeDef>,
    /// ビブラートの定義（書いた順）。
    pub vibratos: Vec<VibratoDef>,
    /// `#bus` で定義したバス（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub buses: Vec<BusDef>,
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
    /// FM 音源の音色（`@fm`）の定義（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub fm_defs: Vec<FmDef>,
    /// ウェーブテーブル（`@wavetable`）の定義（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub wavetable_defs: Vec<WavetableDef>,
    /// ショットの定義（書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub shots: Vec<ShotDef>,
    /// 層の定義（`@layer 名前 = 音色`、書いた順）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub layers: Vec<LayerDef>,
    /// `#sample` で読み込んだ録音（書いた順）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub samples: Vec<crate::synth::SampleAsset>,
    /// `#wavetable` で読み込んだ表（書いた順）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub wavetables: Vec<crate::synth::WavetableAsset>,
    /// `#lyrics` の歌詞（書いた順。同じトラックの行は続けて読む）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub lyrics: Vec<LyricLine>,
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

impl Ast {
    /// 曲の本文の `line` 行目が引数つきマクロの定義なら、その仮引数 `name`。
    pub(crate) fn macro_param(&self, line: u32, name: &str) -> Option<&MacroParam> {
        self.macros
            .iter()
            .find(|m| m.span.is_main() && m.span.line == line)?
            .params
            .iter()
            .find(|p| p.name == name)
    }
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
            | Node::MacroCall { span, .. }
            | Node::Param { span, .. }
            | Node::LoopPoint { span }
            | Node::Envelope { span, .. }
            | Node::Vibrato { span, .. }
            | Node::Detune { span, .. }
            | Node::Arp { span, .. }
            | Node::Duty { span, .. }
            | Node::Wave { span, .. }
            | Node::Fm { span, .. }
            | Node::Wavetable { span, .. }
            | Node::Layer { span, .. }
            | Node::Portamento { span, .. }
            | Node::Chord { span, .. }
            | Node::Roll { span, .. }
            | Node::Ornament { span, .. }
            | Node::GraceLength { span, .. }
            | Node::Shot { span, .. }
            | Node::Error { span } => span,
        }
    }

    /// 位置（入れ子の中も）の `source` が 0 なら `source` にする。
    pub(crate) fn set_source(&mut self, source: u16) {
        self.span_mut().set_source(source);
        match self {
            Node::Loop { body, until, .. } => {
                body.iter_mut().for_each(|n| n.set_source(source));
                if let Some(u) = until {
                    u.span.set_source(source);
                }
            }
            Node::Roll { note, .. } => note.set_source(source),
            Node::Ornament { note, graces, .. } => {
                note.set_source(source);
                graces.iter_mut().for_each(|n| n.span.set_source(source));
            }
            Node::Chord { notes, .. } => {
                notes.iter_mut().for_each(|n| n.span.set_source(source));
            }
            _ => {}
        }
    }
}
