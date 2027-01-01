//! 音源の静的な説明（[`SynthSpec`]）と、その部品（音色・パラメータ・オプション・プリセット）。
//!
//! コンパイル時の検査と、一覧・補完・説明（CLI の `synths`、MCP の `list_synths`）に使う。
//! 音を作る実体は [`crate::synth::Synth`]。

use super::{text_key, Knob, SynthConfig, ToneFile};
use crate::synth::Synth;

/// 音色の説明。
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`ToneInfo::new`] で作る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ToneInfo {
    pub id: u8,
    /// この音色を選んだときのパラメータの値（[`SynthSpec::params`] の先頭からの順。数は少なくてよい）。
    /// 音色がパラメータの組（プリセット）で決まる音源（`sfx`）だけが持ち、ほかは空。
    ///
    /// 何のためにあるか：つまみの画面などが、音色ごとの既定値を音源の説明の JSON（`report`）から読めるようにするため
    /// （使う側が値の表を手で持たずに済む）。
    pub params: &'static [u16],
}

impl ToneInfo {
    /// 音色の番号（`@番号`）から作る。
    pub const fn new(id: u8) -> Self {
        Self { id, params: &[] }
    }

    /// 音色を選んだときのパラメータの値（[`ToneInfo::params`]）を付けて作る。
    pub const fn with_params(id: u8, params: &'static [u16]) -> Self {
        Self { id, params }
    }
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
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`ParamInfo::new`] で作る
/// （効く範囲は [`ParamInfo::with_scope`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ParamInfo {
    pub name: &'static str,
    pub min: u32,
    pub max: u32,
    pub default: u32,
    pub scope: Scope,
}

impl ParamInfo {
    /// 名前・範囲（両端を含む）・既定値から作る。効く範囲は書いたトラックだけ（[`Scope::Track`]）。
    pub const fn new(name: &'static str, min: u32, max: u32, default: u32) -> Self {
        Self {
            name,
            min,
            max,
            default,
            scope: Scope::Track,
        }
    }

    /// 効く範囲（[`Scope::Synth`] で音源全体）。
    pub const fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }
}

/// `#synth` のオプションの値の種類。種類は今後も増えるので `#[non_exhaustive]`（`match` には `_` の腕が要る）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OptionKind {
    Range { min: u32, max: u32 },
    Choice(&'static [&'static str]),
}

/// `#synth 名前 キー=値` のオプションの説明。
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`OptionInfo::new`] で作る。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct OptionInfo {
    pub name: &'static str,
    pub kind: OptionKind,
    pub default: &'static str,
}

impl OptionInfo {
    /// 名前・値の種類・既定値（書かなかったときの値の文字列）から作る。
    pub const fn new(name: &'static str, kind: OptionKind, default: &'static str) -> Self {
        Self {
            name,
            kind,
            default,
        }
    }
}

/// 音源の音色のプリセット。独自の記法は持たず、本体のマクロ `$名前 = 中身` で使う。
///
/// 中身は音色 `@n` と `%` パラメータの並び。曲の先頭に [`SynthPreset::lines`]（使う定義の行と
/// マクロの行）を書き、トラックで `$名前` と呼ぶ。呼んだ後に `%` を書けば値を上書きできる。
///
/// 中身が `@wavetable 名前` などの定義を使う音色は、その定義の行を [`defs`](Self::defs) に持つ
/// （音色集では同じファイルに書いてあり、`#include` で読むときはそちらが使われる。プリセットとして
/// 1 つだけ曲に書くときに要る）。
///
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、このクレートの外では [`SynthPreset::new`] で作る
/// （定義の行は [`SynthPreset::with_defs`]）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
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
    /// 名前・種類・中身から作る（使う定義の行はなし）。
    pub const fn new(name: &'static str, kind: &'static str, body: &'static str) -> Self {
        Self {
            name,
            kind,
            body,
            defs: &[],
        }
    }

    /// 中身が使う定義の行（[`defs`](Self::defs)）。
    pub const fn with_defs(mut self, defs: &'static [&'static str]) -> Self {
        self.defs = defs;
        self
    }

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

/// The static description of a synth: its name, tracks, tones, parameters, options, and how to create it. The list of all synths is [`ALL`](crate::synth::ALL).
///
/// 音源の静的な説明。
///
/// 使う側が独自の音源を足すときは [`SynthSpec::new`] から `with_…` でつないで作る（`const` で書ける）。
/// 項目は今後も増えるので `#[non_exhaustive]` にしてあり、構造体リテラルではこのクレートの外から作れない
/// （増えた項目は `new` が既定の値で埋めるので、使う側のコードは壊れない）。既存の音源を土台にするときは
/// `AY_3_8912.with_name("mychip")` のようにつなぐ（項目はどれも値なので `Copy`）。
#[derive(Clone, Copy)]
#[non_exhaustive]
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
    /// `@fm` で定義した FM 音源の音色を受け取る音源か（`Synth::set_patch` を実装している。`fm4`）。
    /// `false` で `@fm` を使っても音色は何も変わらないので、警告 W0116。
    pub fm_patches: bool,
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

/// 番号だけの音色 `@0`〜`@N-1` の並び（音色が番号で波形やスロットを選ぶだけの音源の [`SynthSpec::tones`] 用）。
///
/// 何のためにあるか：チップの音源の多くは音色が続き番号だけなので、`ToneInfo::new(0), ToneInfo::new(1), …` を
/// 音源ごとに並べずに済むようにする。
// 番号だけの音色を持つ音源をすべて機能で外したビルドでは使わない
#[cfg_attr(
    not(any(
        feature = "basic",
        feature = "ay",
        feature = "buzzer",
        feature = "apu2a03",
        feature = "scc",
        feature = "dmg",
        feature = "fm4",
        feature = "pcm",
        feature = "voice"
    )),
    allow(dead_code)
)]
pub(crate) const fn numbered_tones<const N: usize>() -> [ToneInfo; N] {
    let mut out = [ToneInfo::new(0); N];
    let mut i = 0;
    while i < N {
        out[i] = ToneInfo::new(i as u8);
        i += 1;
    }
    out
}

/// [`SynthSpec::new`] の既定の音色の一覧（`@0` だけ）。
const DEFAULT_TONES: &[ToneInfo] = &[ToneInfo::new(0)];

/// [`SynthSpec::new`] の既定の音域（MIDI のノート番号の全部）。
fn full_key_range(_: &SynthConfig) -> (u8, u8) {
    (0, 127)
}

/// 組み立て役：独自の音源の説明を `const` で作る口。どれも値を受け取って書き換えた `SynthSpec` を返す。
impl SynthSpec {
    /// 名前・トラック数の上限（= チャンネル数）・音を作る実体を作る関数から作る。
    ///
    /// ほかの項目の既定：別名なし・説明の文なし・単音（`polyphony` 1）・音色は `@0` だけ（既定も `@0`）・
    /// 音の高さを持たない音色なし・`@duty`・`@wave`・`@fm` を受け取らない・パラメータ・オプション・
    /// プリセット・つまみ・音色集なし・`#sample`・`#wavetable` を調べない・音域は 0〜127。
    pub const fn new(
        name: &'static str,
        max_tracks: usize,
        create: fn(&SynthConfig, u32, usize) -> Box<dyn Synth>,
    ) -> Self {
        Self {
            name,
            aliases: &[],
            texts: &[],
            max_tracks,
            polyphony: 1,
            tones: DEFAULT_TONES,
            default_tone: 0,
            unpitched_tones: &[],
            duty_tones: false,
            wave_memory: false,
            fm_patches: false,
            params: &[],
            options: &[],
            presets: &[],
            knobs: &[],
            tone_files: &[],
            check_sample: None,
            check_wavetable: None,
            key_range: full_key_range,
            create,
        }
    }

    /// 名前（[`name`](Self::name)）。既存の音源を土台にした音源を作るときに使う。
    pub const fn with_name(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// 別名（[`aliases`](Self::aliases)）。
    pub const fn with_aliases(mut self, aliases: &'static [&'static str]) -> Self {
        self.aliases = aliases;
        self
    }

    /// 説明の文の表（[`texts`](Self::texts)）。
    pub const fn with_texts(mut self, texts: &'static [crate::text::Catalog]) -> Self {
        self.texts = texts;
        self
    }

    /// トラック数の上限（[`max_tracks`](Self::max_tracks)）。
    pub const fn with_max_tracks(mut self, max_tracks: usize) -> Self {
        self.max_tracks = max_tracks;
        self
    }

    /// 1 トラックで同時に鳴らせる音の数（[`polyphony`](Self::polyphony)）。
    pub const fn with_polyphony(mut self, polyphony: u8) -> Self {
        self.polyphony = polyphony;
        self
    }

    /// 音色の一覧と既定の音色（[`tones`](Self::tones)・[`default_tone`](Self::default_tone)）。
    pub const fn with_tones(mut self, tones: &'static [ToneInfo], default_tone: u8) -> Self {
        self.tones = tones;
        self.default_tone = default_tone;
        self
    }

    /// 音の高さを持たない音色（[`unpitched_tones`](Self::unpitched_tones)）。
    pub const fn with_unpitched_tones(mut self, tones: &'static [u8]) -> Self {
        self.unpitched_tones = tones;
        self
    }

    /// 音色の番号がパルス幅や波形の選択になるか（[`duty_tones`](Self::duty_tones)）。
    pub const fn with_duty_tones(mut self, on: bool) -> Self {
        self.duty_tones = on;
        self
    }

    /// `@wave` の波形を受け取るか（[`wave_memory`](Self::wave_memory)）。
    pub const fn with_wave_memory(mut self, on: bool) -> Self {
        self.wave_memory = on;
        self
    }

    /// `@fm` の音色を受け取るか（[`fm_patches`](Self::fm_patches)）。
    pub const fn with_fm_patches(mut self, on: bool) -> Self {
        self.fm_patches = on;
        self
    }

    /// `%` パラメータ（[`params`](Self::params)）。
    pub const fn with_params(mut self, params: &'static [ParamInfo]) -> Self {
        self.params = params;
        self
    }

    /// `#synth` のオプション（[`options`](Self::options)）。
    pub const fn with_options(mut self, options: &'static [OptionInfo]) -> Self {
        self.options = options;
        self
    }

    /// 音色のプリセット（[`presets`](Self::presets)）。
    pub const fn with_presets(mut self, presets: &'static [SynthPreset]) -> Self {
        self.presets = presets;
        self
    }

    /// 音色を大まかに寄せるつまみ（[`knobs`](Self::knobs)）。
    pub const fn with_knobs(mut self, knobs: &'static [Knob]) -> Self {
        self.knobs = knobs;
        self
    }

    /// 組み込みの音色集（[`tone_files`](Self::tone_files)）。
    pub const fn with_tone_files(mut self, files: &'static [ToneFile]) -> Self {
        self.tone_files = files;
        self
    }

    /// `#sample` の録音を調べる口（[`check_sample`](Self::check_sample)。`None` で調べない）。
    pub const fn with_check_sample(mut self, check: Option<CheckSample>) -> Self {
        self.check_sample = check;
        self
    }

    /// `#wavetable` の表を調べる口（[`check_wavetable`](Self::check_wavetable)。`None` で取り込んだ表を持たない）。
    pub const fn with_check_wavetable(mut self, check: Option<CheckWavetable>) -> Self {
        self.check_wavetable = check;
        self
    }

    /// 正しい高さで出せる音域（[`key_range`](Self::key_range)）。
    pub const fn with_key_range(mut self, key_range: fn(&SynthConfig) -> (u8, u8)) -> Self {
        self.key_range = key_range;
        self
    }

    /// 音を作る実体を作る関数（[`create`](Self::create)）。
    pub const fn with_create(
        mut self,
        create: fn(&SynthConfig, u32, usize) -> Box<dyn Synth>,
    ) -> Self {
        self.create = create;
        self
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
    #[cfg(track_mixer)]
    fn mixer_text(&self, key: &str, lang: &str) -> &'static str {
        let Some(name) = key
            .strip_prefix(&text_key::param(self.name, ""))
            .filter(|n| self.params.iter().any(|p| p.name == *n))
        else {
            return "";
        };
        crate::mixer::param_text(name, lang)
    }

    #[cfg(not(track_mixer))]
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

    /// 音色集の楽器 `name` の表示名（「ピアノ」など。[`ToneFile::instruments`]）。
    pub fn instrument_label(&self, name: &str, lang: &str) -> &'static str {
        self.text(&text_key::instrument(self.name, name), lang)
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
    #[cfg(track_mixer)]
    {
        crate::mixer::param::INFO.iter().any(|p| p.name == name)
    }
    #[cfg(not(track_mixer))]
    {
        let _ = name;
        false
    }
}
