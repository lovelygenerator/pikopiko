//! 音源の静的な説明（[`SynthSpec`]）と、その部品（音色・パラメータ・オプション・プリセット）。
//!
//! コンパイル時の検査と、一覧・補完・説明（CLI の `synths`、MCP の `list_synths`）に使う。
//! 音を作る実体は [`crate::synth::Synth`]。

use super::{text_key, Knob, SynthConfig, ToneFile};
use crate::synth::Synth;

/// 音色の説明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToneInfo {
    pub id: u8,
}

/// パラメータが効く範囲。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Scope {
    /// 書いたトラック（チャンネル）だけ。
    Track,
    /// 音源全体（どのトラックから書いても同じものが変わる）。
    Synth,
}

/// `%名前=値` で設定するパラメータの説明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamInfo {
    pub name: &'static str,
    pub min: u32,
    pub max: u32,
    pub default: u32,
    pub scope: Scope,
}

/// `#synth` のオプションの値の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionKind {
    Range { min: u32, max: u32 },
    Choice(&'static [&'static str]),
}

/// `#synth 名前 キー=値` のオプションの説明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OptionInfo {
    pub name: &'static str,
    pub kind: OptionKind,
    pub default: &'static str,
}

/// 音源の音色のプリセット。独自の記法は持たず、本体のマクロ `$名前 = 中身` で使う。
///
/// 中身は音色 `@n` と `%` パラメータの並び。曲の先頭に [`SynthPreset::lines`]（使う定義の行と
/// マクロの行）を書き、トラックで `$名前` と呼ぶ。呼んだ後に `%` を書けば値を上書きできる。
///
/// 中身が `@wavetable 名前` などの定義を使う音色は、その定義の行を [`defs`](Self::defs) に持つ
/// （音色集では同じファイルに書いてあり、`#include` で読むときはそちらが使われる。プリセットとして
/// 1 つだけ曲に書くときに要る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SynthPreset {
    /// マクロの名前（`$` の後ろ）。英小文字・数字・`_`。
    pub name: &'static str,
    /// 種類（`lead` `pluck` `pad` `bass` `drum` など。一覧の並べ方に使う）。
    pub kind: &'static str,
    /// 中身（音色と `%` パラメータ）。
    pub body: &'static str,
    /// 中身が使う定義の行（`@wave 名前 = …`・`@wavetable 名前 = …`・`@layer 名前 = …`）。曲に書く順（参照される側が
    /// 先）。ほとんどの音色は空。
    pub defs: &'static [&'static str],
}

impl SynthPreset {
    /// 曲の先頭に書くマクロの定義（`$名前 = 中身`）。
    pub fn macro_line(&self) -> String {
        format!("${} = {}", self.name, self.body)
    }

    /// 曲の先頭に書く行：使う定義の行（[`defs`](Self::defs)）と、マクロの定義の行。
    pub fn lines(&self) -> Vec<String> {
        self.defs
            .iter()
            .map(|d| d.to_string())
            .chain(core::iter::once(self.macro_line()))
            .collect()
    }
}

/// `SynthSpec::check_sample` の型：曲に書いたパスと録音のバイト列を受け取り、読めなければ理由の文を返す。
pub type CheckSample = fn(&str, &[u8]) -> Result<(), crate::compiler::diagnostic::Message>;

/// `SynthSpec::check_wavetable` の型：`#wavetable` の中身を調べ、表にできれば表が使うメモリのバイト数、
/// できなければ理由の文を返す。
pub type CheckWavetable =
    fn(&super::WavetableAsset) -> Result<usize, crate::compiler::diagnostic::Message>;

/// 音源の静的な説明。
pub struct SynthSpec {
    /// `#synth` で指定する正式名。
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    /// 説明の文の表（[`text_key`] のキー）。`pikopiko-textgen` で `locales/synths-*.ftl` から作る。
    /// 表を持たない音源は空（説明は空の文になる）。
    pub texts: &'static [crate::text::Catalog],
    /// トラック数の上限（= チャンネル数）。
    pub max_tracks: usize,
    /// 1 トラックで同時に鳴らせる音の数（和音 `'c e g'` の音の数の上限）。単音の音源は 1。
    /// 超える和音は検査で誤り（E0506）にする。2 以上にするなら [`Synth::chord_on`] を実装する。
    pub polyphony: u8,
    pub tones: &'static [ToneInfo],
    pub default_tone: u8,
    /// 音の高さを持たない音色（AY のノイズのみ `@1` など）。ここで音程エフェクトを使うと警告 W0106
    /// （AY / YM のバズ音も同じ警告。`%env` `%env_shape` `%env_period` と `clock` から見分ける）。
    pub unpitched_tones: &'static [u8],
    /// 音色の番号がパルス幅（デューティ比）や波形の選択になる音源か。音色エンベロープ `@duty` は
    /// 段ごとに音色の番号を切り替えるので、`true` の音源でだけ意味がある。`false`（AY・`va` など、
    /// 音色の番号が別の意味のもの）で `@duty` を使うと警告 W0114。
    pub duty_tones: bool,
    /// `@wave` で書いた波形を受け取る波形メモリを持つ音源か（`Synth::set_wave` を実装している）。
    /// `false`（AY・`buzzer` など）で `@wave` を使っても波形は何も変わらないので、警告 W0116。
    pub wave_memory: bool,
    pub params: &'static [ParamInfo],
    pub options: &'static [OptionInfo],
    /// 音色のプリセット（なければ空）。`list_synths` や `pikopiko synths` で案内する。
    /// 音色集（`tone_files`）の音色から作ってもよい（`va` はそうしている）。
    pub presets: &'static [SynthPreset],
    /// 音色を大まかに寄せるつまみ（なければ空）。[`Knob`] を参照。
    pub knobs: &'static [Knob],
    /// 組み込みの音色集（`#include "@<音源>/<名前>"` で読む。なければ空）。[`ToneFile`] を参照。
    pub tone_files: &'static [ToneFile],
    /// `#sample` で読み込んだ録音の中身を調べる（なければ `None` で、調べない）。読めなければ理由の文（E0604）。
    /// 第 1 引数は曲に書いたパス、第 2 引数は録音のバイト列。
    pub check_sample: Option<CheckSample>,
    /// `#wavetable` で読み込んだ表の中身を調べる（なければ `None` で、取り込んだ表を持たない音源）。
    /// 表にできなければ理由の文（E0605）。曲の合計のメモリが上限を超えたときの診断にも使う。
    pub check_wavetable: Option<CheckWavetable>,
    /// 正しい高さで出せる音域（MIDIノート番号、両端を含む）。外れると警告 W0501。
    pub key_range: fn(&SynthConfig) -> (u8, u8),
    /// 音を作る実体を作る。`channels` は曲のトラック数。
    pub create: fn(&SynthConfig, u32, usize) -> Box<dyn Synth>,
}

impl core::fmt::Debug for SynthSpec {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SynthSpec")
            .field("name", &self.name)
            .finish()
    }
}

impl SynthSpec {
    /// 説明の表から `key` の文を `lang` で引く（なければ基準の英語、それもなければ空）。
    ///
    /// パラメータの説明（`synth-<音源>-param-<名前>`）が音源の表になく、名前がトラックのミキサーの
    /// パラメータなら、ミキサーの説明（`mixer-param-<名前>`）を引く。ミキサーを使う音源
    /// （`va`・`sfx-hd`）が同じ説明を 1 組だけ持つため。
    pub fn text(&self, key: &str, lang: &str) -> &'static str {
        match crate::text::find(self.texts, lang, key) {
            Some([crate::text::Seg::Lit(t)]) => t,
            Some(_) => "",
            None => self.mixer_text(key, lang),
        }
    }

    /// [`SynthSpec::text`] の、トラックのミキサーの説明への引き直し。
    #[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
    fn mixer_text(&self, key: &str, lang: &str) -> &'static str {
        let Some(name) = key
            .strip_prefix(&text_key::param(self.name, ""))
            .filter(|n| self.params.iter().any(|p| p.name == *n))
        else {
            return "";
        };
        crate::mixer::param_text(name, lang)
    }

    #[cfg(not(any(feature = "va", feature = "sfx", feature = "sfx-hd")))]
    fn mixer_text(&self, _key: &str, _lang: &str) -> &'static str {
        ""
    }

    /// 音源の説明。
    pub fn description(&self, lang: &str) -> &'static str {
        self.text(&text_key::synth(self.name), lang)
    }

    /// 音色 `@id` の説明。
    pub fn tone_description(&self, id: u8, lang: &str) -> &'static str {
        self.text(&text_key::tone(self.name, id), lang)
    }

    /// パラメータ `%name` の説明。
    pub fn param_description(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::param(self.name, name), lang)
    }

    /// `#synth` のオプション `name` の説明。
    pub fn option_description(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::option(self.name, name), lang)
    }

    /// プリセット `name` の説明。
    pub fn preset_description(&self, name: &str, lang: &str) -> &'static str {
        self.text(&self.preset_text_key(name), lang)
    }

    /// プリセット `name` の説明の文のキー。プリセットが音色集（[`SynthSpec::tone_files`]）の音色と
    /// 同じもの（`va` のプリセットは音色集から作る）なら音色集の説明のキー（[`text_key::library`]）、
    /// そうでなければプリセットのキー（[`text_key::preset`]）。同じ音色の説明を 2 つ持たないため。
    pub fn preset_text_key(&self, name: &str) -> String {
        if self
            .tone_files
            .iter()
            .any(|f| f.tones().any(|(n, _)| n == name))
        {
            text_key::library(self.name, name)
        } else {
            text_key::preset(self.name, name)
        }
    }

    /// つまみ `name` の表示名（「明るさ」など）。
    pub fn knob_label(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::knob(self.name, name), lang)
    }

    /// つまみ `name` の説明（何を動かすか）。
    pub fn knob_description(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::knob_help(self.name, name), lang)
    }

    /// 名前でつまみを探す。
    pub fn knob(&self, name: &str) -> Option<&'static Knob> {
        self.knobs.iter().find(|k| k.name == name)
    }

    /// 音色 `tone` が音の高さを持たないか（[`SynthSpec::unpitched_tones`]）。
    pub fn is_unpitched(&self, tone: u8) -> bool {
        self.unpitched_tones.contains(&tone)
    }

    /// 音色集の音色 `name` の説明。
    pub fn library_description(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::library(self.name, name), lang)
    }

    /// 音色集を読むときの音源の名前（`#include "@ay/lead"` の `ay`）。正式名と別名のうち一番短いもの
    /// （同じ長さなら正式名）。`@ay-3-8912/lead` でも読めるが、一覧・補完・案内は短い名前で出す。
    pub fn library_prefix(&self) -> &'static str {
        self.aliases
            .iter()
            .copied()
            .fold(self.name, |a, b| if b.len() < a.len() { b } else { a })
    }

    /// 名前で音色集のファイルを探す。
    pub fn tone_file(&self, name: &str) -> Option<&'static ToneFile> {
        self.tone_files.iter().find(|f| f.name == name)
    }

    /// 名前でプリセットを探す。
    pub fn preset(&self, name: &str) -> Option<&'static SynthPreset> {
        self.presets.iter().find(|p| p.name == name)
    }

    pub fn has_tone(&self, tone: u8) -> bool {
        self.tones.iter().any(|t| t.id == tone)
    }

    pub fn param_index(&self, name: &str) -> Option<usize> {
        self.params.iter().position(|p| p.name == name)
    }

    /// トラックのミキサーの値 `name`（`%mix.名前`・`#bus` の値）の、パラメータの番号。音源が同じ名前を自分でも
    /// 持つとき（チップの音源の `pan`）は、一覧の後ろに `mix.名前` で並べたミキサーのほうを選ぶ。
    /// 解析・補完・ホバーが同じ引き方をするための口。
    pub(crate) fn mixer_param_index(&self, name: &str) -> Option<usize> {
        let mut prefixed = String::with_capacity(name.len() + 4);
        prefixed.push_str("mix.");
        prefixed.push_str(name);
        self.param_index(&prefixed)
            .or_else(|| self.param_index(name))
    }

    pub fn matches(&self, name: &str) -> bool {
        self.name == name || self.aliases.contains(&name)
    }
}

/// `name`（`mix.` を外した名前）がトラックのミキサーの値か。ミキサーを組み込まないビルドでは偽。
pub(crate) fn is_mixer_param(name: &str) -> bool {
    #[cfg(any(feature = "va", feature = "sfx", feature = "sfx-hd"))]
    {
        crate::mixer::param::INFO.iter().any(|p| p.name == name)
    }
    #[cfg(not(any(feature = "va", feature = "sfx", feature = "sfx-hd")))]
    {
        let _ = name;
        false
    }
}
