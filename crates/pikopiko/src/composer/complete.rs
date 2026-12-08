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
//! | トラック行の `@`、`@e` など | コマンド `@env` `@vib` `@detune` `@arp`（正規形）と `@mark` `@bar` `@swing`、`@` の後が数字か空なら、音源の音色 `@0`… |
//! | 行頭の `@` | 定義を始めるコマンド `@env` `@vib` `@detune` `@arp` `@shot` |
//! | トラック行の `!` | 定義済みのショットの名前（`@shot 名前 = …`、`#include` で読んだものも） |
//! | トラック行の `@mark ` の後 | 曲のどこかで使った `@mark` の名前（トラックをまたいで同じ位置にそろえる） |
//! | トラック行の `@env ` `@vib ` `@detune ` `@arp ` の後（省略記法 `mp ` `ep ` `en ` の後も） | 定義済みの名前。`@vib` `@detune` `@arp` では解除の `off` も |
//! | トラック行の `mp ` `ep `（省略記法）の後 | 定義済みのビブラート・デチューンの名前 |
//! | `$`（行頭の定義の名前を除く） | 定義済みのマクロ名（`#include` で読んだものも。音色集の音色には説明） |
//! | トラック行・`#bus`・`#out` の行の `%`、`%mix.` | 音源のパラメータ `%名前=`（`#bus`・`#out` の行と `%mix.` の後はトラックのミキサーの値だけ）。説明つき |
//! | `%bus=` の後 | `#bus`・`#out` で定義したバス・出口の名前（`#bus` の行では自分の名前を除く） |
//! | `%out=` の後 | `#out` で定義した出口の名前 |
//! | `#include "` の後 | 音源の組み込みの音色集（`@va/bass` など。`opts.synths` の音源のもの）と、読み込む口が [`crate::compiler::include::Include::list`] で返すファイル名 |
//! | 何も打っていないところ（[`CompleteOptions::explicit`] が真のときだけ） | トラック行は基本のコマンド `l` `o` `t` `v` `q` `k` と `@` のコマンド、行頭は指令（`#synth` など）と定義のコマンド |
//!
//! コメントの中、ほかの指令行、定義の名前を書く位置では候補を出さない。名前は、打ちかけの文字で
//! 始まるものだけを、定義した順に出す。

use core::ops::Range;

use crate::synth::{self, SynthSpec};
use crate::{parse_with, parse_with_options, CompileOptions};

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
    /// 補足（音色の説明など、日本語）。なければ空。
    pub detail: String,
    /// `detail` をほかの言語で出すときの訳のキー（[`crate::synth::text_key`]）。なければ空。
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "String::is_empty"))]
    pub detail_key: String,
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

/// `@` で始まるコマンド（正規形）。
pub const COMMANDS: &[&str] = &["env", "vib", "detune", "arp", "duty", "wave", "wavetable"];

/// 行頭の `@` の後に出すコマンド（定義を始めるもの）。
const DEF_COMMANDS: &[&str] = &[
    "env",
    "vib",
    "detune",
    "arp",
    "duty",
    "wave",
    "wavetable",
    "fm",
    "shot",
    "layer",
];

/// トラック行の `@` の後に出すコマンド（文法 0.6 以降に足したものを含む）。
const TRACK_COMMANDS: &[&str] = &[
    "env",
    "vib",
    "detune",
    "arp",
    "duty",
    "wave",
    "wavetable",
    "fm",
    "mark",
    "bar",
    "swing",
    "layer2",
    "layer3",
];

/// 何も打っていないところで出す、トラック行の基本のコマンドと説明。
const BASIC_COMMANDS: &[(&str, &str)] = &[
    ("l", "音長の既定"),
    ("o", "オクターブ"),
    ("t", "テンポ"),
    ("v", "音量"),
    ("q", "ゲート"),
    ("k", "移調"),
];

/// 何も打っていないところ（行頭）で出す指令と説明。
const DIRECTIVES: &[(&str, &str)] = &[
    ("#synth", "音源の選択"),
    ("#include", "ファイルの読み込み"),
    ("#sample", "録音の読み込み"),
    ("#wavetable", "ウェーブテーブルの取り込み"),
    ("#title", "曲名"),
    ("#composer", "作曲者"),
    ("#frame", "フレームの長さ"),
    ("#meter", "拍子"),
    ("#swing", "スウィング"),
    ("#bus", "曲の中のバス"),
    ("#out", "曲の出口"),
    ("#dialect", "方言"),
];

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
    if let Some(c) = param_completions(src, line, line_start, cursor, opts) {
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
    let word: String = line[word_start..].iter().collect();
    let before = word_start.checked_sub(1).map(|i| line[i]);
    let abs = |i: usize| line_start + i;
    let explicit_here = |track_line: bool| -> Completions {
        if how.explicit {
            explicit_items(line, line_start, cursor, track_line, &word, word_start)
        } else {
            Completions::default()
        }
    };

    match before {
        // `@` の直後
        Some('@') => {
            let at = word_start - 1;
            let mut items = Vec::new();
            let at_line_head = at == 0;
            if track_line && word.chars().all(|c| c.is_ascii_digit()) {
                let spec = synth_of(src, opts);
                for t in spec.tones {
                    let label = format!("@{}", t.id);
                    if label[1..].starts_with(&word) {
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
            if track_line || at_line_head {
                let commands = if at_line_head {
                    DEF_COMMANDS
                } else {
                    TRACK_COMMANDS
                };
                for c in commands {
                    if c.starts_with(&word) {
                        items.push(Item {
                            insert: format!("@{c} "),
                            label: format!("@{c}"),
                            kind: ItemKind::Command,
                            detail: String::new(),
                            detail_key: String::new(),
                        });
                    }
                }
            }
            Completions {
                replace: abs(at)..cursor,
                items,
            }
        }
        // `$` の直後（行頭の定義の名前は除く）
        Some('$') if word_start - 1 > 0 => {
            // `#include` で読んだマクロ（音色集の音色など）も出すため、読み込みの口つきで解析する
            let (ast, _) = parse_with_options(src, opts);
            let items = ast
                .macros
                .iter()
                .filter(|m| m.name.starts_with(&word))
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
                    Item {
                        insert: format!("${}", m.name),
                        label: format!("${}", m.name),
                        kind: ItemKind::Macro,
                        detail,
                        detail_key,
                    }
                })
                .collect();
            Completions {
                replace: abs(word_start - 1)..cursor,
                items,
            }
        }
        // `!` の直後：ショットの名前
        Some('!') if track_line => {
            let (ast, _) = parse_with_options(src, opts);
            let items = ast
                .shots
                .iter()
                .filter(|d| d.name.starts_with(&word))
                .map(|d| named(&d.name, ItemKind::Shot))
                .collect();
            Completions {
                replace: abs(word_start)..cursor,
                items,
            }
        }
        // 空白の後：その前の語がコマンドか省略記法なら、名前
        Some(' ') | Some('\t') if track_line => {
            let gap_start = line[..word_start]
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
            let kind = match (has_at, prev.as_str()) {
                (true, "env") => Some(ItemKind::Envelope),
                (true, "vib") => Some(ItemKind::Vibrato),
                (true, "detune") => Some(ItemKind::Detune),
                (true, "arp") => Some(ItemKind::Arp),
                (true, "duty") => Some(ItemKind::Duty),
                (true, "wave") => Some(ItemKind::Wave),
                (true, "wavetable") => Some(ItemKind::Wavetable),
                (true, "fm") => Some(ItemKind::Fm),
                (false, p) if is_short_form(p, "mp") => Some(ItemKind::Vibrato),
                (false, p) if is_short_form(p, "ep") => Some(ItemKind::Detune),
                (false, p) if is_short_form(p, "en") => Some(ItemKind::Arp),
                (true, "mark") => Some(ItemKind::Mark),
                _ => None,
            };
            let Some(kind) = kind else {
                return explicit_here(track_line);
            };
            if kind == ItemKind::Mark {
                // 打ちかけの語自身は候補にしない
                let others: String = chars[..abs(word_start)]
                    .iter()
                    .chain(chars[cursor..].iter())
                    .collect();
                let items = mark_names(&others)
                    .into_iter()
                    .filter(|n| n.starts_with(&word))
                    .map(|n| named(&n, ItemKind::Mark))
                    .collect();
                return Completions {
                    replace: abs(word_start)..cursor,
                    items,
                };
            }
            let (ast, _) = parse_with(src, &opts.dialect);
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
                .filter(|n| n.starts_with(&word))
                .map(|n| Item {
                    insert: n.to_string(),
                    label: n.to_string(),
                    kind,
                    detail: String::new(),
                    detail_key: String::new(),
                })
                .collect();
            // 解除は `@` の形だけ（省略記法は `mpof` `epof` `enof`）。ウェーブテーブルには解除がない（`%wt` で別の表を選ぶ）
            if has_at
                && !matches!(kind, ItemKind::Envelope | ItemKind::Wavetable)
                && "off".starts_with(&word)
            {
                items.push(Item {
                    insert: "off".into(),
                    label: "off".into(),
                    kind: ItemKind::Off,
                    detail: String::new(),
                    detail_key: String::new(),
                });
            }
            Completions {
                replace: abs(word_start)..cursor,
                items,
            }
        }
        _ => explicit_here(track_line),
    }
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
fn explicit_items(
    line: &[char],
    line_start: usize,
    cursor: usize,
    track_line: bool,
    word: &str,
    word_start: usize,
) -> Completions {
    let replace = line_start + word_start..cursor;
    if line.is_empty() {
        let mut c = directive_items(&[], line_start, cursor);
        for name in DEF_COMMANDS {
            c.items
                .push(command_item(&format!("@{name} "), &format!("@{name}")));
        }
        return c;
    }
    if !track_line {
        return Completions::default();
    }
    let mut items = Vec::new();
    for (c, detail) in BASIC_COMMANDS {
        if c.starts_with(word) {
            items.push(Item {
                insert: (*c).to_string(),
                label: (*c).to_string(),
                kind: ItemKind::Command,
                detail: (*detail).to_string(),
                detail_key: String::new(),
            });
        }
    }
    if word.is_empty() {
        for name in TRACK_COMMANDS {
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
        .map(|(d, detail)| Item {
            insert: format!("{d} "),
            label: (*d).to_string(),
            kind: ItemKind::Directive,
            detail: (*detail).to_string(),
            detail_key: String::new(),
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
    src: &str,
    line: &[char],
    line_start: usize,
    cursor: usize,
    opts: &CompileOptions<'_>,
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
        let (ast, _) = parse_with(src, &opts.dialect);
        let items = ast
            .buses
            .iter()
            .filter(|b| Some(b.name.as_str()) != own && b.name.starts_with(word))
            .filter(|b| b.out || !only_outs)
            .map(|b| Item {
                insert: b.name.clone(),
                label: b.name.clone(),
                kind: ItemKind::Bus,
                detail: if b.out { "出口" } else { "バス" }.to_string(),
                detail_key: String::new(),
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
    let spec = synth_of(src, opts);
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

/// `#synth` で選んだ音源（なければ、知らない名前なら `basic`）。音源を組み合わせた曲では最初の `#synth`。
fn synth_of<'a>(src: &str, opts: &CompileOptions<'a>) -> &'a SynthSpec {
    let (ast, _) = parse_with(src, &opts.dialect);
    ast.synths
        .first()
        .and_then(|c| synth::find(opts.synths, &c.name))
        .unwrap_or(&synth::BASIC)
}

/// 文字の位置をバイトの位置にする（末尾も可）。
fn byte_of(s: &str, ch: usize) -> Option<usize> {
    if ch == s.chars().count() {
        return Some(s.len());
    }
    s.char_indices().nth(ch).map(|(b, _)| b)
}
