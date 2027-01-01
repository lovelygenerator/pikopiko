//! 入力補助（補完の候補）。MML のエディタなどが、カーソルの手前の文字から
//! 「いま書けるもの」の一覧を作るのに使う。
//!
//! 画面を持たず、テキストとカーソルの位置だけで決まる（決定的）。候補の表示や
//! 選び方は呼び出し側に任せる。
//!
//! ```
//! use pikopiko::composer::complete::{completions, ItemKind};
//! use pikopiko::CompileOptions;
//!
//! let src = "@vib wide = 0 55 30\nA @vib w";
//! let c = completions(src, src.chars().count(), &CompileOptions::default());
//! assert_eq!(c.items[0].insert, "wide");
//! assert_eq!(c.items[0].kind, ItemKind::Vibrato);
//! // 置き換える範囲は、打ちかけの `w`（文字の位置）
//! assert_eq!(c.replace, 27..28);
//! ```
//!
//! 出す候補：
//!
//! | カーソルの手前 | 候補 |
//! | --- | --- |
//! | トラック行の `@`、`@e` など | コマンド `@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@fm`（正規形）と `@mark` `@bar` `@swing` `@grace` `@layer2` `@layer3`、`@` の後が数字か空なら、音源の音色 `@0`… |
//! | 行頭の `@` | 定義を始めるコマンド `@env` `@vib` `@detune` `@arp` `@duty` `@wave` `@wavetable` `@fm` `@shot` `@layer` |
//! | トラック行の `!` | 定義済みのショットの名前（`@shot 名前 = …`、`#include` で読んだものも） |
//! | トラック行の `@mark ` の後 | 曲のどこかで使った `@mark` の名前（トラックをまたいで同じ位置にそろえる） |
//! | トラック行の `@env ` `@vib ` `@detune ` `@arp ` `@duty ` `@wave ` `@wavetable ` `@fm ` の後（省略記法 `mp ` `ep ` `en ` の後も） | 定義済みの名前（`#include` で読んだもの・共有の定義も）。`@env` `@wavetable` と省略記法を除いて、解除の `off` も |
//! | トラック行の `mp ` `ep ` `en `（省略記法）の後 | 定義済みのビブラート・デチューン・アルペジオの名前 |
//! | `$`（行頭の定義の名前を除く） | 定義済みのマクロ名（`#include` で読んだものも。音色集の音色には説明）。引数つきマクロは `$名前(` まで入れ、その本文では仮引数も（`${` の後は仮引数だけ） |
//! | トラック行・`#bus`・`#out` の行の `%`、`%mix.` | 音源のパラメータ `%名前=`（`#bus`・`#out` の行と `%mix.` の後はトラックのミキサーの値だけ）。説明つき |
//! | `%bus=` の後 | `#bus`・`#out` で定義したバス・出口の名前（`#bus` の行では自分の名前を除く） |
//! | `%out=` の後 | `#out` で定義した出口の名前 |
//! | `#include "` の後 | 音源の組み込みの音色集（`@va/bass` など。`opts.synths` の音源のもの）と、読み込む口が [`crate::compiler::include::Include::list`] で返すファイル名 |
//! | 何も打っていないところ（[`CompleteOptions::explicit`] が真のときだけ） | トラック行は基本のコマンド `l` `o` `t` `v` `q` `k` と `@` のコマンド、行頭は指令（`#synth` など）と定義のコマンド |
//!
//! コメントの中、ほかの指令行、定義の名前を書く位置では候補を出さない。名前は、打ちかけの文字で
//! 始まるものだけを、定義した順に出す。
//!
//! 名前の候補は、`#include` を読む構文解析（[`crate::parse_with_options`]）の結果から取る。読み込んだ
//! 定義も本文の定義と同じように使えるので、候補にも出す（候補の種類によって読み込んだものが出たり
//! 出なかったりしないように、どの候補も同じ解析の結果を使う）。解析は 1 回の呼び出しで多くても 1 回。
//! 言語サービス（[`crate::language::Analysis`]）は、解析済みの結果を使い回す。
//!
//! `@` のコマンドの一覧は、色付け・定義へ移動と同じ表（`compiler::commands`）から作る。
//!
//! 補足（[`Item::detail`]）は既定の言語（英語）の文で、[`Item::detail_key`] がその訳のキー。
//! ほかの言語の文は [`Item::detail_in`] で引く。

use core::cell::OnceCell;
use core::ops::Range;

use crate::compiler::ast::Ast;
use crate::compiler::commands::{self, NameKind, AT_COMMANDS};
use crate::compiler::diagnostic;
use crate::synth::{self, SynthSpec};
use crate::{parse_with_options, CompileOptions};

/// 候補の種類。画面で印や説明を出し分けるのに使う。
///
/// 項目は今後も増える（`#[non_exhaustive]`）。`match` では残りを受ける腕（`_ =>`）を書く。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum ItemKind {
    /// `@env` `@vib` `@detune` `@arp` `@duty`。
    Command,
    /// 音源の音色 `@番号`。
    Tone,
    /// 音量エンベロープの名前。
    Envelope,
    /// ビブラートの名前。
    Vibrato,
    /// デチューンの名前。
    Detune,
    /// アルペジオの名前。
    Arp,
    /// 音色のエンベロープ（`@duty`）の名前。
    Duty,
    /// 波形メモリの波形（`@wave`）の名前。
    Wave,
    /// ウェーブテーブル（`@wavetable`）の名前。
    Wavetable,
    /// FM 音色（`@fm`）の名前。
    Fm,
    /// 解除の `off`（`@vib off`、`@detune off`、`@arp off`）。
    Off,
    /// マクロ名（`$名前`）。
    Macro,
    /// 組み込みの音色集のファイル（`#include "@va/bass"`）。
    Library,
    /// ショットの名前（`!名前`）。
    Shot,
    /// マーカーの名前（`@mark 名前`）。
    Mark,
    /// 指令（`#synth` `#include` など）。
    Directive,
    /// `#include` で読み込めるファイル（[`crate::compiler::include::Include::list`] が返したもの）。
    File,
    /// 音源のパラメータ（`%cutoff=` など。トラックのミキサーの値 `%mix.名前=` も）。
    Param,
    /// 曲の中のバス・出口の名前（`%bus=名前`。`#bus`・`#out` で定義したもの）。
    Bus,
}

/// 補完の候補 1 つ。
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Item {
    /// 置き換える範囲（[`Completions::replace`]）に入れる文字列。コマンドは後ろに空白を付ける
    /// （続けて名前を書けるように）。
    pub insert: String,
    /// 一覧に出す文字列。
    pub label: String,
    pub kind: ItemKind,
    /// 補足（音色の説明など）。既定の言語（[`crate::text::DEFAULT_LANG`]、英語）の文。なければ空。
    /// ほかの言語では [`Item::detail_in`]。音色集・ファイルの候補の補足（音色の名前の並び）は
    /// 言語によらない。
    pub detail: String,
    /// `detail` をほかの言語で出すときの訳のキー。音色・パラメータ・音色集の音色の説明は音源の表の
    /// キー（[`crate::synth::text_key`]）、基本のコマンド・指令・バスの説明はこのクレートの表のキー
    /// （`complete-…`）。訳さない補足では空。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "String::is_empty"))]
    pub detail_key: String,
}

impl Item {
    /// 補足（[`Item::detail`]）の `lang` の言語の文。[`Item::detail_key`] を音源の表（`spec`。
    /// 曲の音源）、このクレートの表の順に引き、どちらにもなければ `detail` のまま。表にない言語は
    /// 基準の英語。
    pub fn detail_in(&self, lang: &str, spec: Option<&SynthSpec>) -> String {
        if !self.detail_key.is_empty() {
            if let Some(t) = spec
                .map(|s| s.text(&self.detail_key, lang))
                .filter(|t| !t.is_empty())
            {
                return t.to_string();
            }
            if let Some(segs) = diagnostic::lookup(lang, &self.detail_key) {
                return diagnostic::plain(segs);
            }
        }
        self.detail.clone()
    }
}

/// 補完の結果。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Completions {
    /// 候補を選んだときに置き換える、ソースの文字範囲（Unicode スカラー値の位置）。
    /// 末尾はカーソルの位置。
    pub replace: Range<usize>,
    pub items: Vec<Item>,
}

impl Completions {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// `index` 番目の候補を選んだ後のテキストと、カーソルの位置（文字）。
    pub fn apply(&self, src: &str, index: usize) -> Option<(String, usize)> {
        let item = self.items.get(index)?;
        let start = byte_of(src, self.replace.start)?;
        let end = byte_of(src, self.replace.end)?;
        let mut out = String::with_capacity(src.len() + item.insert.len());
        out.push_str(&src[..start]);
        out.push_str(&item.insert);
        out.push_str(&src[end..]);
        Some((out, self.replace.start + item.insert.chars().count()))
    }
}

/// `@` で始まるコマンド（正規形、`@` を除く）。トラック行で書くもの（`env` `vib` … `layer3`）、定義
/// だけに書くもの（`shot` `layer`）の順。色付け・定義へ移動・補完と同じ表から作る。
pub const COMMANDS: &[&str] = &commands::COMMAND_NAMES;

/// 何も打っていないところで出す、トラック行の基本のコマンドと説明のキー（`locales/language-*.ftl`）。
const BASIC_COMMANDS: &[(&str, &str)] = &[
    ("l", "complete-command-l"),
    ("o", "complete-command-o"),
    ("t", "complete-command-t"),
    ("v", "complete-command-v"),
    ("q", "complete-command-q"),
    ("k", "complete-command-k"),
];

/// 何も打っていないところ（行頭）で出す指令と説明のキー（`locales/language-*.ftl`）。
const DIRECTIVES: &[(&str, &str)] = &[
    ("#synth", "complete-directive-synth"),
    ("#include", "complete-directive-include"),
    ("#sample", "complete-directive-sample"),
    ("#wavetable", "complete-directive-wavetable"),
    ("#title", "complete-directive-title"),
    ("#composer", "complete-directive-composer"),
    ("#copyright", "complete-directive-copyright"),
    ("#artist", "complete-directive-artist"),
    ("#comment", "complete-directive-comment"),
    ("#lyrics", "complete-directive-lyrics"),
    ("#frame", "complete-directive-frame"),
    ("#meter", "complete-directive-meter"),
    ("#swing", "complete-directive-swing"),
    ("#bus", "complete-directive-bus"),
    ("#out", "complete-directive-out"),
    ("#dialect", "complete-directive-dialect"),
];

/// 説明のキー `key` の既定の言語の文と、キー（[`Item::detail`]・[`Item::detail_key`] にする）。
fn detail_of(key: &str) -> (String, String) {
    let text = diagnostic::lookup(crate::text::DEFAULT_LANG, key)
        .map(diagnostic::plain)
        .unwrap_or_default();
    (text, key.to_string())
}

/// 行頭の `@` の後に出すコマンド（定義を始めるもの）。
fn def_commands() -> impl Iterator<Item = &'static str> {
    AT_COMMANDS.iter().filter(|c| c.defines).map(|c| c.name)
}

/// トラック行の `@` の後に出すコマンド。
fn track_commands() -> impl Iterator<Item = &'static str> {
    AT_COMMANDS.iter().filter(|c| c.in_track).map(|c| c.name)
}

/// コマンドが取る名前の種類の、候補の種類。名前の候補を出さないもの（ショット・層）は `None`。
fn item_kind(k: NameKind) -> Option<ItemKind> {
    Some(match k {
        NameKind::Envelope => ItemKind::Envelope,
        NameKind::Vibrato => ItemKind::Vibrato,
        NameKind::Detune => ItemKind::Detune,
        NameKind::Arp => ItemKind::Arp,
        NameKind::Duty => ItemKind::Duty,
        NameKind::Wave => ItemKind::Wave,
        NameKind::Wavetable => ItemKind::Wavetable,
        NameKind::Fm => ItemKind::Fm,
        NameKind::Mark => ItemKind::Mark,
        NameKind::Shot | NameKind::Layer => return None,
    })
}

/// 補完の呼び方の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CompleteOptions {
    /// 利用者が補完を明示的に開いたとき（Ctrl+Space など）に真。何も打っていないところでも、
    /// その場で書けるコマンドを出す。打つたびに自動で呼ぶときは偽にして、全部の候補で邪魔しない。
    pub explicit: bool,
}

pikopiko_runtime::with_setters!(impl CompleteOptions {
    with_explicit => explicit: bool,
});

/// `src` の文字位置 `cursor`（Unicode スカラー値の数）での補完の候補。
/// 候補がなければ空の [`Completions`]。`opts` の方言は `#dialect` がないときに使い、
/// 音色の一覧は `#synth` の音源（`opts.synths` から探す。なければ `basic`）から取る。
pub fn completions(src: &str, cursor: usize, opts: &CompileOptions<'_>) -> Completions {
    completions_with(src, cursor, opts, &CompleteOptions::default())
}

/// [`completions`] に、呼び方の指定（[`CompleteOptions`]）を足したもの。
pub fn completions_with(
    src: &str,
    cursor: usize,
    opts: &CompileOptions<'_>,
    how: &CompleteOptions,
) -> Completions {
    completions_in(src, cursor, opts, how, None)
}

/// [`completions_with`] の本体。`ast` は `src` を `opts` で解析した結果（言語サービスが持っているもの）。
/// `None` なら、候補に要るときだけ解析する。
pub(crate) fn completions_in(
    src: &str,
    cursor: usize,
    opts: &CompileOptions<'_>,
    how: &CompleteOptions,
    ast: Option<&Ast>,
) -> Completions {
    let parsed = Parsed {
        src,
        opts,
        given: ast,
        own: OnceCell::new(),
    };
    let chars: Vec<char> = src.chars().collect();
    let cursor = cursor.min(chars.len());
    // カーソルのある行の、行頭からカーソルまで
    let line_start = chars[..cursor]
        .iter()
        .rposition(|&c| c == '\n')
        .map_or(0, |i| i + 1);
    let line: &[char] = &chars[line_start..cursor];
    if let Some(c) = include_completions(line, line_start, cursor, opts) {
        return c;
    }
    if line.contains(&';') {
        return Completions::default();
    }
    if let Some(c) = param_completions(&parsed, line, line_start, cursor) {
        return c;
    }
    if line.first() == Some(&'#') {
        // 指令の名前を打っている最中（空白がまだない）だけ、明示的に開いたときに候補を出す
        if how.explicit && !line.contains(&' ') {
            return directive_items(line, line_start, cursor);
        }
        return Completions::default();
    }
    let first = line.first().copied();
    let track_line = first.is_some_and(|c| c.is_ascii_uppercase());
    let def_line = matches!(first, Some('@') | Some('$'));
    if !track_line && !def_line && !line.is_empty() {
        return Completions::default();
    }

    // 打ちかけの語（英小文字・数字・`_`）
    let word_start = line
        .iter()
        .rposition(|c| !is_name_char(*c))
        .map_or(0, |i| i + 1);
    let here = Here {
        parsed: &parsed,
        chars: &chars,
        line,
        line_start,
        cursor,
        word: line[word_start..].iter().collect(),
        word_start,
        track_line,
    };
    let before = word_start.checked_sub(1).map(|i| line[i]);
    let found = match before {
        Some('@') => Some(at_items(&here)),
        // 行頭の定義の名前は除く
        Some('$') if word_start - 1 > 0 => Some(macro_items(&here)),
        Some('{') if word_start > 2 && line[word_start - 2] == '$' => Some(brace_items(&here)),
        Some('!') if track_line => Some(shot_items(&here)),
        Some(' ') | Some('\t') if track_line => name_items(&here),
        _ => None,
    };
    match found {
        Some(c) => c,
        None if how.explicit => explicit_items(&here),
        None => Completions::default(),
    }
}

/// 補完に使う構文解析の結果。要るときに 1 回だけ、`#include` を読む形で解析する（読み込んだ定義・
/// マクロも候補に出すため）。解析済みの結果（`given`）があれば、それを使う。
struct Parsed<'s, 'o> {
    src: &'s str,
    opts: &'s CompileOptions<'o>,
    given: Option<&'s Ast>,
    own: OnceCell<Ast>,
}

impl<'o> Parsed<'_, 'o> {
    fn ast(&self) -> &Ast {
        match self.given {
            Some(ast) => ast,
            None => self
                .own
                .get_or_init(|| parse_with_options(self.src, self.opts).0),
        }
    }

    /// `#synth` で選んだ音源（なければ一覧の既定 [`synth::default_of`]、知らない名前なら `basic`）。
    /// 音源を組み合わせた曲では最初の `#synth`。
    fn synth(&self) -> &'o SynthSpec {
        let synths = self.opts.synths;
        self.ast()
            .synths
            .first()
            .map_or_else(
                || synth::default_of(synths),
                |c| synth::find(synths, &c.name),
            )
            .unwrap_or(synth::basic::FALLBACK)
    }
}

/// 補完する所：カーソルのある行の、行頭からカーソルまでと、打ちかけの語。
struct Here<'s, 'o> {
    /// 全体のテキストと、その解析の結果。
    parsed: &'s Parsed<'s, 'o>,
    /// 全体のテキストの文字。
    chars: &'s [char],
    /// カーソルのある行の、行頭からカーソルまで。
    line: &'s [char],
    /// 行頭の文字の位置。
    line_start: usize,
    /// カーソルの文字の位置。
    cursor: usize,
    /// 打ちかけの語（英小文字・数字・`_`）。
    word: String,
    /// 打ちかけの語の始まり（行の中の位置）。
    word_start: usize,
    /// トラック行（行頭が英大文字）か。
    track_line: bool,
}

impl Here<'_, '_> {
    /// 行の中の位置 `i` を、テキストの中の文字の位置にする。
    fn abs(&self, i: usize) -> usize {
        self.line_start + i
    }

    /// 打ちかけの語を置き換える範囲。
    fn word_range(&self) -> Range<usize> {
        self.abs(self.word_start)..self.cursor
    }
}

/// `@` の直後：トラック行で `@` の後が数字か空なら音源の音色 `@番号`、トラック行と行頭ではコマンド
/// （行頭は定義を始めるもの）。置き換えるのは `@` から。
fn at_items(here: &Here<'_, '_>) -> Completions {
    let at = here.word_start - 1;
    let word = &here.word;
    let mut items = Vec::new();
    let at_line_head = at == 0;
    if here.track_line && word.chars().all(|c| c.is_ascii_digit()) {
        let spec = here.parsed.synth();
        for t in spec.tones {
            let label = format!("@{}", t.id);
            if label[1..].starts_with(word.as_str()) {
                items.push(Item {
                    insert: label.clone(),
                    label,
                    kind: ItemKind::Tone,
                    detail: spec
                        .tone_description(t.id, crate::text::DEFAULT_LANG)
                        .to_string(),
                    detail_key: synth::text_key::tone(spec.name, t.id),
                });
            }
        }
    }
    if here.track_line || at_line_head {
        let commands: Vec<&str> = if at_line_head {
            def_commands().collect()
        } else {
            track_commands().collect()
        };
        for c in commands {
            if c.starts_with(word.as_str()) {
                items.push(command_item(&format!("@{c} "), &format!("@{c}")));
            }
        }
    }
    Completions {
        replace: here.abs(at)..here.cursor,
        items,
    }
}

/// カーソルのある行が引数つきマクロの定義なら、打ちかけの語で始まる仮引数の候補。`form` は入れる形。
fn macro_params(here: &Here<'_, '_>, form: impl Fn(&str) -> String) -> Vec<Item> {
    let line = here.chars[..here.line_start]
        .iter()
        .filter(|&&c| c == '\n')
        .count() as u32
        + 1;
    let detail_key = "complete-macro-param";
    here.parsed
        .ast()
        .macros
        .iter()
        .filter(|m| m.span.is_main() && m.span.line == line)
        .flat_map(|m| &m.params)
        .filter(|p| p.name.starts_with(here.word.as_str()))
        .map(|p| Item {
            insert: form(&p.name),
            label: form(&p.name),
            kind: ItemKind::Macro,
            detail: diagnostic::lookup(crate::text::DEFAULT_LANG, detail_key)
                .map(diagnostic::plain)
                .unwrap_or_default(),
            detail_key: detail_key.to_string(),
        })
        .collect()
}

/// `${` の直後：引数つきマクロの本文の仮引数。置き換えるのは `$` から。
fn brace_items(here: &Here<'_, '_>) -> Completions {
    Completions {
        replace: here.abs(here.word_start - 2)..here.cursor,
        items: macro_params(here, |p| format!("${{{p}}}")),
    }
}

/// `$` の直後：定義済みのマクロ名。`#include` で読んだマクロ（音色集の音色など）も出すため、読み込みの
/// 口つきで解析する。音色集の音色には説明を付ける。置き換えるのは `$` から。
fn macro_items(here: &Here<'_, '_>) -> Completions {
    let ast = here.parsed.ast();
    let opts = here.parsed.opts;
    let mut items = macro_params(here, |p| format!("${p}"));
    let names = ast
        .macros
        .iter()
        .filter(|m| m.name.starts_with(here.word.as_str()))
        .map(|m| {
            let library = (m.span.source as usize)
                .checked_sub(1)
                .and_then(|i| ast.sources.get(i))
                .and_then(|path| library_spec(path, opts));
            let (detail, detail_key) = match library {
                Some(spec) => (
                    spec.library_description(&m.name, crate::text::DEFAULT_LANG)
                        .to_string(),
                    synth::text_key::library(spec.name, &m.name),
                ),
                None => (String::new(), String::new()),
            };
            // 引数つきマクロは、続けて引数を書けるように `(` まで入れる
            let params: Vec<&str> = m.params.iter().map(|p| p.name.as_str()).collect();
            let (open, list) = match params.as_slice() {
                [] => ("", String::new()),
                list => ("(", format!("({})", list.join(", "))),
            };
            Item {
                insert: format!("${}{open}", m.name),
                label: format!("${}{list}", m.name),
                kind: ItemKind::Macro,
                detail,
                detail_key,
            }
        });
    items.extend(names);
    Completions {
        replace: here.abs(here.word_start - 1)..here.cursor,
        items,
    }
}

/// トラック行の `!` の直後：ショットの名前（`#include` で読んだものも）。
fn shot_items(here: &Here<'_, '_>) -> Completions {
    let ast = here.parsed.ast();
    let items = ast
        .shots
        .iter()
        .filter(|d| d.name.starts_with(here.word.as_str()))
        .map(|d| named(&d.name, ItemKind::Shot))
        .collect();
    Completions {
        replace: here.word_range(),
        items,
    }
}

/// トラック行の空白の後：その前の語がコマンド（`@env` など）か省略記法（`mp` `ep` `en`）なら、定義済みの
/// 名前（`@mark` の後はマーカーの名前）。前の語がそれ以外なら `None`（明示的に開いたときの候補に任せる）。
fn name_items(here: &Here<'_, '_>) -> Option<Completions> {
    let line = here.line;
    let word = here.word.as_str();
    let gap_start = line[..here.word_start]
        .iter()
        .rposition(|c| *c != ' ' && *c != '\t')
        .map_or(0, |i| i + 1);
    let prev_end = gap_start;
    let prev_start = line[..prev_end]
        .iter()
        .rposition(|c| !c.is_ascii_lowercase())
        .map_or(0, |i| i + 1);
    let prev: String = line[prev_start..prev_end].iter().collect();
    let has_at = prev_start > 0 && line[prev_start - 1] == '@';
    // `@コマンド` か省略記法（前に音符・休符が付いてよい）が取る名前の種類
    let command = if has_at {
        commands::at_command(&prev).filter(|c| c.in_track)
    } else {
        AT_COMMANDS
            .iter()
            .find(|c| c.short.is_some_and(|s| is_short_form(&prev, s)))
    };
    let kind = item_kind(command?.names?)?;
    if kind == ItemKind::Mark {
        // 打ちかけの語自身は候補にしない
        let others: String = here.chars[..here.abs(here.word_start)]
            .iter()
            .chain(here.chars[here.cursor..].iter())
            .collect();
        let items = mark_names(&others)
            .into_iter()
            .filter(|n| n.starts_with(word))
            .map(|n| named(&n, ItemKind::Mark))
            .collect();
        return Some(Completions {
            replace: here.word_range(),
            items,
        });
    }
    let ast = here.parsed.ast();
    let names: Vec<&str> = match kind {
        ItemKind::Envelope => ast.envelopes.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Vibrato => ast.vibratos.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Arp => ast.arps.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Duty => ast.duties.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Wave => ast.waves.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Wavetable => ast.wavetable_defs.iter().map(|d| d.name.as_str()).collect(),
        ItemKind::Fm => ast.fm_defs.iter().map(|d| d.name.as_str()).collect(),
        _ => ast.detunes.iter().map(|d| d.name.as_str()).collect(),
    };
    let mut items: Vec<Item> = names
        .into_iter()
        .filter(|n| n.starts_with(word))
        .map(|n| named(n, kind))
        .collect();
    // 解除は `@` の形だけ（省略記法は `mpof` `epof` `enof`）。波形・ウェーブテーブル・FM の音色には解除が
    // ない（`@wave off`・`@fm off` は E0409。内蔵のものへは音色 `@番号`、別の表は `%wt` で選ぶ）
    if has_at
        && !matches!(
            kind,
            ItemKind::Envelope | ItemKind::Wave | ItemKind::Wavetable | ItemKind::Fm
        )
        && "off".starts_with(word)
    {
        items.push(named("off", ItemKind::Off));
    }
    Some(Completions {
        replace: here.word_range(),
        items,
    })
}

/// 名前だけの候補。
fn named(name: &str, kind: ItemKind) -> Item {
    Item {
        insert: name.to_string(),
        label: name.to_string(),
        kind,
        detail: String::new(),
        detail_key: String::new(),
    }
}

/// 本文の `@mark 名前` の名前（現れた順、重ならない）。トラックをまたいで同じ位置にそろえるための候補で、
/// 展開は要らないので、テキストを直接見る（壊れた曲でも出せる）。
fn mark_names(src: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in src.lines() {
        let line = line.split(';').next().unwrap_or("");
        let mut rest = line;
        while let Some(i) = rest.find("@mark") {
            rest = &rest[i + 5..];
            let name: String = rest
                .trim_start_matches([' ', '\t'])
                .chars()
                .take_while(|c| is_name_char(*c))
                .collect();
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// 何も打っていないところ・語の頭で、明示的に開いたときの候補。トラック行は基本のコマンドと
/// `@` のコマンド、行頭は指令と定義のコマンド。`word`（打ちかけの語）で始まるものだけを出す。
fn explicit_items(here: &Here<'_, '_>) -> Completions {
    let word = here.word.as_str();
    let replace = here.word_range();
    if here.line.is_empty() {
        let mut c = directive_items(&[], here.line_start, here.cursor);
        for name in def_commands() {
            c.items
                .push(command_item(&format!("@{name} "), &format!("@{name}")));
        }
        return c;
    }
    if !here.track_line {
        return Completions::default();
    }
    let mut items = Vec::new();
    for (c, key) in BASIC_COMMANDS {
        if c.starts_with(word) {
            let (detail, detail_key) = detail_of(key);
            items.push(Item {
                insert: (*c).to_string(),
                label: (*c).to_string(),
                kind: ItemKind::Command,
                detail,
                detail_key,
            });
        }
    }
    if word.is_empty() {
        for name in track_commands() {
            items.push(command_item(&format!("@{name} "), &format!("@{name}")));
        }
    }
    Completions { replace, items }
}

fn command_item(insert: &str, label: &str) -> Item {
    Item {
        insert: insert.to_string(),
        label: label.to_string(),
        kind: ItemKind::Command,
        detail: String::new(),
        detail_key: String::new(),
    }
}

/// 行頭で打ちかけの指令（`line` は `#` で始まる行頭からカーソルまで、または空）の候補。
fn directive_items(line: &[char], line_start: usize, cursor: usize) -> Completions {
    let typed: String = line.iter().collect();
    let items = DIRECTIVES
        .iter()
        .filter(|(d, _)| d.starts_with(&typed))
        .map(|(d, key)| {
            let (detail, detail_key) = detail_of(key);
            Item {
                insert: format!("{d} "),
                label: (*d).to_string(),
                kind: ItemKind::Directive,
                detail,
                detail_key,
            }
        })
        .collect();
    Completions {
        replace: line_start..cursor,
        items,
    }
}

/// `#include "` の後ろなら、音色集（組み込みと、読み込む口の `libraries`）のファイルの候補。ほかの行なら `None`。
/// 候補の補足は、そのファイルの音色の名前（言語に依らない）。閉じの `"` は足さない。
fn include_completions(
    line: &[char],
    line_start: usize,
    cursor: usize,
    opts: &CompileOptions<'_>,
) -> Option<Completions> {
    let text: String = line.iter().collect();
    let rest = text.get(..8)?;
    if !rest.eq_ignore_ascii_case("#include") || !text[8..].starts_with([' ', '\t', '"']) {
        return None;
    }
    let after = text[8..].trim_start();
    let typed = after.strip_prefix('"')?;
    if typed.contains('"') || typed.contains(';') {
        return Some(Completions::default());
    }
    let mut items = Vec::new();
    for spec in opts.synths {
        for f in spec.tone_files {
            let path = format!("@{}/{}", spec.library_prefix(), f.name);
            if !path.starts_with(typed) {
                continue;
            }
            let names: Vec<&str> = f.tones().map(|(n, _)| n).collect();
            items.push(Item {
                insert: path.clone(),
                label: path,
                kind: ItemKind::Library,
                detail: names.join(", "),
                detail_key: String::new(),
            });
        }
    }
    // 読み込む口が持つ組み込み以外の音色集（利用者の音色集。`@名前/種類`）
    if let Some(inc) = opts.include {
        for (path, names) in inc.libraries() {
            if path.starts_with(typed) && !items.iter().any(|i| i.insert == path) {
                items.push(Item {
                    insert: path.clone(),
                    label: path,
                    kind: ItemKind::Library,
                    detail: names.join(", "),
                    detail_key: String::new(),
                });
            }
        }
    }
    // 読み込む口が知っているファイル（同じフォルダーの `.mml` など）。`@` で始まる組み込みの音色集と
    // 重ならないよう、`@` を打っているときは出さない
    if !typed.starts_with('@') {
        if let Some(inc) = opts.include {
            let (dir, prefix) = match typed.rfind('/') {
                Some(i) => (&typed[..=i], &typed[i + 1..]),
                None => ("", typed),
            };
            for name in inc.list(dir) {
                if name.starts_with(prefix) {
                    let path = format!("{dir}{name}");
                    items.push(Item {
                        insert: path.clone(),
                        label: path,
                        kind: ItemKind::File,
                        detail: String::new(),
                        detail_key: String::new(),
                    });
                }
            }
        }
    }
    let typed_len = typed.chars().count();
    Some(Completions {
        replace: line_start + line.len() - typed_len..cursor,
        items,
    })
}

/// 読み込んだものの名前が組み込みの音色集（`@va/bass`）なら、その音源。
fn library_spec<'a>(path: &str, opts: &CompileOptions<'a>) -> Option<&'a SynthSpec> {
    let (name, _) = path.strip_prefix('@')?.split_once('/')?;
    synth::find(opts.synths, name)
}

/// `%` から始まるパラメータの名前と、`%bus=` の値の候補。トラック行と `#bus`・`#out` の行だけで出す。
/// ほかの場所なら `None`（ほかの補完に任せる）。
fn param_completions(
    parsed: &Parsed<'_, '_>,
    line: &[char],
    line_start: usize,
    cursor: usize,
) -> Option<Completions> {
    let first = line.first().copied()?;
    let text: String = line.iter().collect();
    let bus_line = text.starts_with("#bus ") || text.starts_with("#out ");
    if !(first.is_ascii_uppercase() || bus_line) {
        return None;
    }
    // カーソルの手前の `%名前` か `%bus=名前`（名前は英小文字・数字・`_`・`.`）
    let start = line
        .iter()
        .rposition(|c| !(is_name_char(*c) || *c == '.' || *c == '='))
        .map_or(0, |i| i + 1);
    if start == 0 || line[start - 1] != '%' {
        return None;
    }
    let typed: String = line[start..].iter().collect();
    // `c%120`（音長の tick）・`q%2`（ゲートの切り詰め）は数字が続く。音符やコマンドの直後の `%` だけでは
    // まだ決まらないので、名前を打ち始めるまで出さない
    let after_letter = start >= 2 && line[start - 2].is_ascii_alphanumeric();
    if typed.starts_with(|c: char| c.is_ascii_digit()) || (typed.is_empty() && after_letter) {
        return None;
    }
    let pct = line_start + start - 1;
    let target = typed
        .strip_prefix("bus=")
        .map(|w| (w, false))
        .or_else(|| typed.strip_prefix("out=").map(|w| (w, true)));
    if let Some((word, only_outs)) = target {
        // 送り先のバス・出口の名前（`#bus` の行では自分を除く）
        let own = bus_line.then(|| text[5..].split_whitespace().next().unwrap_or(""));
        let items = parsed
            .ast()
            .buses
            .iter()
            .filter(|b| Some(b.name.as_str()) != own && b.name.starts_with(word))
            .filter(|b| b.out || !only_outs)
            .map(|b| {
                let (detail, detail_key) = detail_of(if b.out {
                    "complete-out"
                } else {
                    "complete-bus"
                });
                Item {
                    insert: b.name.clone(),
                    label: b.name.clone(),
                    kind: ItemKind::Bus,
                    detail,
                    detail_key,
                }
            })
            .collect();
        return Some(Completions {
            replace: line_start + start + 4..cursor,
            items,
        });
    }
    if typed.contains('=') {
        return Some(Completions::default());
    }
    let (mix, word) = match typed.strip_prefix("mix.") {
        Some(w) => (true, w),
        None => (false, typed.as_str()),
    };
    let spec = parsed.synth();
    let mut items: Vec<Item> = Vec::new();
    for p in spec.params {
        // `mix.pan`（チップの音源の、音源と名前が重なるミキサーの値）
        let bare = p.name.strip_prefix("mix.");
        let mixer = bare.is_some() || synth::is_mixer_param(p.name);
        if (mix || bus_line) && !mixer {
            continue;
        }
        // ミキサーの値を書く所では、音源と名前が重なる音源のほう（チップの音源の `pan`）は出さない
        if (mix || bus_line)
            && bare.is_none()
            && spec.param_index(&format!("mix.{}", p.name)).is_some()
        {
            continue;
        }
        // `#bus` の行と `%mix.` の後は `mix.` を付けない名前で書く
        let name = if mix || bus_line {
            bare.unwrap_or(p.name)
        } else {
            p.name
        };
        if !name.starts_with(word) || items.iter().any(|i| i.label.ends_with(&format!("%{name}"))) {
            continue;
        }
        let prefix = if mix { "%mix." } else { "%" };
        items.push(Item {
            insert: format!("{prefix}{name}="),
            label: format!("{prefix}{name}"),
            kind: ItemKind::Param,
            detail: spec
                .param_description(p.name, crate::text::DEFAULT_LANG)
                .to_string(),
            detail_key: synth::text_key::param(spec.name, p.name),
        });
    }
    Some(Completions {
        replace: pct..cursor,
        items,
    })
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
}

/// `p` が省略記法 `short`（`mp` `ep` `en`）で終わる英小文字の並びか。前に付いてよいのは音符と休符だけ
/// （`cmp w` は `c` と `mp w`）。
fn is_short_form(p: &str, short: &str) -> bool {
    p.strip_suffix(short)
        .is_some_and(|head| head.chars().all(|c| "abcdefgr".contains(c)))
}

/// 文字の位置をバイトの位置にする（末尾も可）。
fn byte_of(s: &str, ch: usize) -> Option<usize> {
    if ch == s.chars().count() {
        return Some(s.len());
    }
    s.char_indices().nth(ch).map(|(b, _)| b)
}
