//! 曲が使う音源の設定（`#synth` のオプションと `#sample` の録音・`#wavetable` の表・トラックごとの音色）。

use super::SynthSpec;

/// 曲が使う音源と、そのオプション（既定値を補った完全な形）。
///
/// 欄は今後も増える（`#[non_exhaustive]`）。使う側は [`SynthConfig::defaults`] で作ってから欄を書き換える。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct SynthConfig {
    /// 音源の正式名（別名ではなく [`SynthSpec::name`]）。
    pub name: String,
    pub options: Vec<(String, String)>,
    /// `#sample` で読み込んだ録音（WAV のバイト列）。音源を作るときに、その音源が使う（`va` のサンプラー）。
    /// 直列化（`serde`）の対象ではない（バイト列を持たない形に戻る）。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub samples: Vec<SampleAsset>,
    /// `#wavetable` で読み込んだ表（WAV のバイト列と取り込みの設定）。音源を作るときに、その音源が表に
    /// する（`va` のウェーブテーブル `%wt=9`）。直列化（`serde`）の対象ではない。
    #[cfg_attr(feature = "serde", serde(skip))]
    pub wavetables: Vec<WavetableAsset>,
    /// トラックごとに、曲の中で選ぶ音色の番号（最初の音色と `@n`。重複なし、小さい順）。添字はトラックの
    /// 番号（[`Song::tracks`](crate::Song::tracks) と同じ。層の隠れたトラックも含む）。
    ///
    /// 翻訳が曲から作る。音色によって大きな状態が要る音源（`va` の物理モデルの弦 `@17` は、1 トラック
    /// あたり数百 KB の遅延線）が、使うトラックにだけ前もって確保するために読む（`render()` で確保しない
    /// 約束を守りつつ、使わない曲・トラックでメモリを取らない）。空なら「知らせなし」で、音源はそれぞれの
    /// 既定の扱いをする（`va` は `Synth::prepare_tone` で知らされた音色を全部のトラックに用意する）。
    /// 直列化（`serde`）では書き出し、読むときになければ空にする（この欄のない前の形も読める）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub track_tones: Vec<Vec<u8>>,
    /// トラックごとに、曲の中で 0 でない値にするパラメータの番号（[`SynthSpec::params`](crate::synth::SynthSpec)
    /// の添字。重複なし、小さい順）。添字は [`SynthConfig::track_tones`] と同じ。
    ///
    /// 翻訳が曲から作る。大きなバッファの要るエフェクト（`va` のグラニュラー・スタッター・テープ
    /// ストップは 1 トラックあたり約 1MB）を、使うトラックにだけ前もって作るために読む。空なら
    /// 「知らせなし」で、音源は全部のトラックに作る（音源を直接作って鳴らす使い方でも音は正しい）。
    /// 直列化（`serde`）では書き出し、読むときになければ空にする（この欄のない前の形も読める）。
    #[cfg_attr(feature = "serde", serde(default))]
    pub track_params: Vec<Vec<u16>>,
}

/// 音源にウェーブテーブルとして渡す表（スロットと中身）。
///
/// 中身は 2 通り（[`WavetableSource`]）：`#wavetable スロット "パス" [キー=値 …]` で読み込んだ WAV と、
/// `@wavetable 名前 = 波形の名前 …` で `@wave` の波形を並べたもの。どちらも同じスロットの並び
/// （[`WAVETABLE_SLOTS`] 個）を分け合い、音源は同じ形の表にする（`va` は `%wt=9 %wt_slot=スロット`）。
/// `@wavetable` の表は、曲の中で使われたときに空いているスロットへ翻訳が置く。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WavetableAsset {
    /// 登録先のスロット（0〜[`WAVETABLE_SLOTS`] 未満）。
    pub slot: u8,
    /// 中身。
    pub source: WavetableSource,
    /// 列ごとに最大値をそろえるか（`#wavetable` の `norm=0|1`、既定 `true`。`false` なら表全体で 1 つの
    /// 倍率にして、列ごとの音量の差を残す）。`@wavetable` は `true`。
    pub norm: bool,
    /// `#wavetable` か、`@wavetable` を初めて使った所の位置（診断に使う）。
    pub span: crate::compiler::diagnostic::Span,
}

/// 表の中身（[`WavetableAsset::source`]）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavetableSource {
    /// `#wavetable`：1 周期の波形を並べた WAV。1 周期の点の数は、WAV の `clm ` チャンク → `frame` →
    /// 2048 の順で決まる。
    Wav {
        /// 曲に書いたパス（表示用）。
        path: String,
        /// `frame=N`：1 周期の点の数（WAV に書いてあればそちらが優先）。
        frame: Option<u32>,
        /// `morph=N`（1・2・4・8）：隣り合う列の間に、倍音ごとに混ぜた中間の列を N−1 枚ずつ作る
        /// （スペクトルのモーフ）。波形をそのまま混ぜるとやせる組の間にだけ作る。1 なら作らない。
        morph: u8,
        /// `extract=N`（2〜256）：1 周期ずつ並んだ表ではなく録音として読み、音のある所を N 等分した
        /// 位置から 1 周期ずつ取り出して N 列の表にする（音の高さを推定し、基音の位相をそろえる）。
        /// このときは `frame` と `clm ` チャンクを使わない。
        extract: Option<u16>,
        /// WAV ファイルの中身。
        data: std::sync::Arc<[u8]>,
    },
    /// `@wavetable`：`@wave` の波形（32 点ずつ）を書いた順に並べたもの。
    Waves {
        /// `@wavetable` の名前（表示用）。
        name: String,
        /// 列ごとの波形（2〜64 枚）。
        waves: Vec<[i8; pikopiko_runtime::WAVE_LEN]>,
        /// `lofi`：32 段の階段の形のまま組み直す（角が作る高い倍音も入れる）。`false` なら 32 点で
        /// 表せる倍音（15 次まで）だけで滑らかに組み直す（`@wave` の `%wt=8` と同じ）。
        lofi: bool,
    },
}

impl WavetableAsset {
    /// 診断などに出す名前（`#wavetable` はパス、`@wavetable` は `@wavetable 名前`）。
    pub fn label(&self) -> String {
        match &self.source {
            WavetableSource::Wav { path, .. } => path.clone(),
            WavetableSource::Waves { name, .. } => format!("@wavetable {name}"),
        }
    }
}

/// `#wavetable` で使えるスロットの数（0〜7）。
pub const WAVETABLE_SLOTS: u8 = 8;

/// 1 曲で取り込んだ表が使ってよいメモリの合計（バイト）。超えると E0605。
pub const WAVETABLE_MEMORY_LIMIT: usize = 64 << 20;

/// `#wavetable … extract=N` で録音から取り出せる列の数の上限（下限は 2。表の列の上限と同じ）。
pub const WAVETABLE_EXTRACT_MAX: u16 = 256;

/// 録音のループ点の決め方（`#sample … loop=`）。ループするのは、ループを使う音源（`pcm`）だけ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SampleLoop {
    /// WAV の `smpl` チャンクにループがあればそれを使う（書かないときの既定。音を作るソフトが
    /// 書き込むループをそのまま使えるように）。
    #[default]
    Auto,
    /// ループしない（`loop=off`。WAV にループがあっても使わない）。
    Off,
    /// 元の WAV のサンプル（フレーム）の位置で決める（`loop=始まり` か `loop=始まり,終わり`。終わりは
    /// 含まない。省略すると録音の終わりまで）。
    Frames {
        /// ループの始まり。
        start: u32,
        /// ループの終わり（含まない）。`None` は録音の終わり。
        end: Option<u32>,
    },
}

/// `#sample スロット "パス" [元の高さ] [loop=…]` で読み込んだ録音。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct SampleAsset {
    /// 登録先のスロット（0〜[`SAMPLE_SLOTS`] 未満）。
    pub slot: u8,
    /// 曲に書いたパス（表示用）。
    pub path: String,
    /// 録音の元の高さ（MIDI ノート番号。`o4 c` = 60）。書かなければ音源の既定。
    pub root_key: Option<u8>,
    /// WAV ファイルの中身。
    pub data: std::sync::Arc<[u8]>,
    /// ループ点の決め方。
    pub looping: SampleLoop,
    /// 渡す音源（`on=トラック`。そのトラックを受け持つ音源だけに渡す。トラックの番号 `A` = 0 〜 `Z` = 25）。
    /// `None` は曲の全部の音源に渡す（書かないときの既定）。
    pub on: Option<u8>,
    /// `#sample` の位置（診断に使う）。
    pub span: crate::compiler::diagnostic::Span,
}

/// `#sample` で使えるスロットの数（0〜7）。
pub const SAMPLE_SLOTS: u8 = 8;

impl SampleAsset {
    /// 録音を作る（元の高さなし・ループは WAV に従う・どの音源にも渡す・位置なし）。
    ///
    /// 曲から読むときはコンパイラが作る。使う側が [`SynthConfig::samples`] に録音を直接足すときの口
    /// （項目が増えても使う側のコードが壊れないよう、型は `#[non_exhaustive]` にしてこの口から作る）。
    /// ほかの項目は作った後で書き換える。`data` は WAV のファイルの中身。
    pub fn new(slot: u8, path: impl Into<String>, data: impl Into<std::sync::Arc<[u8]>>) -> Self {
        Self {
            slot,
            path: path.into(),
            root_key: None,
            data: data.into(),
            looping: SampleLoop::default(),
            on: None,
            span: Default::default(),
        }
    }

    /// ループ点（元の WAV のフレームの位置で、始まりと終わり（含まない））。`loop=off`・ループのない WAV は `None`。
    ///
    /// `loop=始まり` の終わりは `src_len`（録音のフレーム数）。書かなければ WAV の `smpl` チャンクのループを使う。
    /// 録音の中に収めるのは使う側（音源ごとに読み込んだ後の長さが違うため）。`pcm` と `va` のサンプラーが同じ決め方を使う。
    #[cfg(any(feature = "va", feature = "pcm"))]
    pub(crate) fn loop_frames(&self, src_len: u32) -> Option<(u32, u32)> {
        match self.looping {
            SampleLoop::Off => None,
            SampleLoop::Frames { start, end } => Some((start, end.unwrap_or(src_len))),
            SampleLoop::Auto => crate::synth::wavfile::smpl_loop(&self.data),
        }
    }
}

impl SynthConfig {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn get_u32(&self, key: &str) -> Option<u32> {
        self.get(key).and_then(|v| v.parse().ok())
    }

    /// 既定のオプションで設定を作る。
    pub fn defaults(spec: &SynthSpec) -> Self {
        SynthConfig {
            name: spec.name.to_string(),
            options: spec
                .options
                .iter()
                .map(|o| (o.name.to_string(), o.default.to_string()))
                .collect(),
            samples: Vec::new(),
            wavetables: Vec::new(),
            track_tones: Vec::new(),
            track_params: Vec::new(),
        }
    }
}

impl Default for SynthConfig {
    fn default() -> Self {
        SynthConfig::defaults(super::basic::FALLBACK)
    }
}
