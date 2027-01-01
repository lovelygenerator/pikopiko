//! The language-service layer for editors: highlighting, diagnostics, completion, hover, go-to-definition and position mapping in one [`Analysis`].
//!
//! 言語サービスの層：エディタなどの使う側が、編集のたびに MML の色付け・診断・補完・ホバー・
//! 定義へ移動・ソースの位置と再生位置（tick）の対応を引く口。
//!
//! なぜあるか：これらを使う側がそれぞれ作ると、色付けの字句解析が使う側ごとにずれ、言語サーバー
//! （外のエディタ向け）と画面を持つ使う側で同じ処理を二重に書くことになる。ここを正本にして、
//! 言語サーバー（`pikopiko-cli` の `lsp` 機能）も使う側も同じ 1 か所を見る。使う側は同じプロセスの
//! 中でこの層を直接呼ぶ（言語サーバーと通信しない）。
//!
//! 形：
//!
//! - [`Analysis::new`] がソース 1 つ（と [`CompileOptions`]）から、字句（[`Token`]）・診断・構文解析の
//!   結果・展開した曲・音の時刻の表を 1 回で作り、ソースの版（`version`、使う側の変更の番号）と
//!   一緒に持つ。使う側は結果を持ち回り、版が変わったら作り直す。今は毎回ソース全体を解析し直す
//!   （作りが簡単で、結果が常に正しい）。遅くなったら変わった行から字句を解析し直す形に中だけ
//!   変える（字句解析は行ごとに閉じているので、口の形は変わらない）。
//! - 位置は [`Location`]：コアの [`Span`]（行・列は 1 始まりで文字単位、`source` で読み込んだものを
//!   区別）と、本文のバイト範囲の両方。言語サーバーの UTF-16 の列への変換は言語サーバー側で行う。
//! - 型はこのクレートの自前の型で、LSP の型（`lsp-types`）には依存しない。LSP の版の更新にコアが
//!   引きずられず、LSP を使わない側に余計な依存が入らないように。
//! - 文（ホバーの説明）は表示の言語で作り、使う側の `.ftl` で上書きできる（[`HoverContext::text`]）。
//!
//! ```
//! use pikopiko::language::{Analysis, TokenKind};
//! use pikopiko::CompileOptions;
//!
//! let src = "$riff = c d\nA t120 $riff e4";
//! let a = Analysis::new(src, 1, &CompileOptions::default());
//! assert_eq!(a.version(), 1);
//! assert!(a.diagnostics().is_empty());
//! // `$riff` の呼び出しから定義へ
//! let at = src.rfind("$riff").unwrap();
//! let def = a.definition(at).unwrap();
//! assert_eq!(def.location().unwrap().span.line, 1);
//! // `e4` が鳴る位置（トラック A、`c` `d` の後の 4 分音符 2 つ分）
//! let e = src.find("e4").unwrap();
//! let n = &a.notes_at(e)[0];
//! assert_eq!((n.track_name.as_str(), n.tick), ("A", 2 * pikopiko::PPQ as u64));
//! assert_eq!(a.tokens().iter().filter(|t| t.kind == TokenKind::Macro).count(), 2);
//! ```

mod hover;
mod navigate;
mod position;
mod tokens;

use core::ops::Range;

pub use crate::composer::complete::{Item, ItemKind};
pub use hover::{Hover, HoverContext};
pub use navigate::{DefKind, Definition, NoteTime};
pub use position::{byte_to_char, char_to_byte, LineIndex, Location};
pub use tokens::{tokens, tokens_with, Token, TokenKind};

use crate::composer::complete::{completions_in, CompleteOptions};
use crate::synth::SynthSpec;
use crate::{Ast, CompileOptions, Diagnostic, Song, Span};

/// The language-service analysis of one source: tokens for highlighting, diagnostics, completion, hover, go-to-definition and position-to-tick mapping.
///
/// ソース 1 つの解析の結果。ソースの版と一緒に持ち回る。
#[derive(Debug, Clone)]
pub struct Analysis {
    version: u64,
    source: String,
    index: LineIndex,
    tokens: Vec<Token>,
    diagnostics: Vec<Diagnostic>,
    ast: Ast,
    song: Option<Song>,
    notes: Vec<NoteTime>,
}

/// 補完の結果。置き換える範囲を文字とバイトの両方で持つ。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Completion {
    /// 置き換えるバイト範囲（末尾はカーソル）。
    pub replace: Range<usize>,
    /// 同じ範囲の文字の位置（[`crate::composer::complete::Completions::replace`] と同じ）。
    pub replace_chars: Range<usize>,
    pub items: Vec<Item>,
}

impl Analysis {
    /// `source` を解析する。`version` は使う側の変更の番号（そのまま [`Analysis::version`] で返す）。
    pub fn new(source: &str, version: u64, opts: &CompileOptions<'_>) -> Self {
        let index = LineIndex::new(source);
        let tokens = tokens_with(source, &index);
        let (ast, song, diagnostics) = crate::compile_parts(source, opts);
        let notes = song.as_ref().map(navigate::note_times).unwrap_or_default();
        Analysis {
            version,
            source: source.to_string(),
            index,
            tokens,
            diagnostics,
            ast,
            song,
            notes,
        }
    }

    /// 解析したソースの版。
    pub fn version(&self) -> u64 {
        self.version
    }

    /// 解析したソース。
    pub fn source(&self) -> &str {
        &self.source
    }

    /// ソースの行の表（位置の換算）。
    pub fn line_index(&self) -> &LineIndex {
        &self.index
    }

    /// 色を付ける区間（先頭から順、重ならない）。
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// 診断（[`crate::compile_with`] と同じ。`#include` で読み込んだものの中の診断も含む）。
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// 構文解析の結果（誤りがあっても読めた範囲）。
    pub fn ast(&self) -> &Ast {
        &self.ast
    }

    /// 展開した曲。誤りがあれば `None`（そのとき位置と tick の対応は空）。
    pub fn song(&self) -> Option<&Song> {
        self.song.as_ref()
    }

    /// 曲の音の表（tick の順）。
    pub fn note_times(&self) -> &[NoteTime] {
        &self.notes
    }

    /// `Span::source`（1 以上）の、読み込んだものの名前。0（本文）や範囲の外は `None`。
    pub fn source_name(&self, source: u16) -> Option<&str> {
        let i = (source as usize).checked_sub(1)?;
        self.ast.sources.get(i).map(String::as_str)
    }

    /// [`Span`] の [`Location`]（本文ならバイト範囲も）。
    pub fn location(&self, span: Span) -> Location {
        let bytes = if span.source == 0 {
            self.index.range_of(&self.source, span)
        } else {
            None
        };
        Location { span, bytes }
    }

    /// バイト位置 `byte` にかかる字句。字句の終わりちょうど（カーソルが字句の直後）も含める。
    pub fn token_at(&self, byte: usize) -> Option<&Token> {
        let i = self.tokens.partition_point(|t| t.bytes.end < byte);
        let t = self.tokens.get(i)?;
        (t.bytes.start <= byte && byte <= t.bytes.end).then_some(t)
    }

    /// `line` 行目（1 始まり）の中身（改行を含まない）。
    pub fn line_text(&self, line: u32) -> &str {
        self.index
            .line_range(&self.source, line)
            .map(|r| &self.source[r])
            .unwrap_or("")
    }

    /// 補完。`cursor` はバイト位置（文字の途中なら、その文字の頭）。名前の候補は、解析したときの
    /// 構文解析の結果（[`Analysis::new`] の設定で、`#include` を読んだもの）から取り、もう一度は
    /// 解析しない。`opts` は音源の一覧と読み込む口（`#include "` の後のファイル名の候補）に使うので、
    /// 解析したときと同じ設定を渡す。
    pub fn complete(&self, cursor: usize, opts: &CompileOptions<'_>, explicit: bool) -> Completion {
        let chars = byte_to_char(&self.source, cursor);
        let how = CompleteOptions { explicit };
        let c = completions_in(&self.source, chars, opts, &how, Some(&self.ast));
        Completion {
            replace: char_to_byte(&self.source, c.replace.start)
                ..char_to_byte(&self.source, c.replace.end),
            replace_chars: c.replace,
            items: c.items,
        }
    }

    /// ホバー：`byte` にある字句の説明。
    pub fn hover(&self, byte: usize, ctx: &HoverContext<'_>) -> Option<Hover> {
        hover::hover(self, byte, ctx)
    }

    /// 定義へ移動：`byte` にある名前の定義（`#include` の行では読み込む先）。
    pub fn definition(&self, byte: usize) -> Option<Definition> {
        navigate::definition_at(self, byte)
    }

    /// 本文の `byte` の位置にある音が、いつ・どのトラックで鳴るか（鳴る順）。
    pub fn notes_at(&self, byte: usize) -> Vec<&NoteTime> {
        let (line, col) = self.index.line_col(&self.source, byte);
        // 字句の直後（カーソルが音符の後ろ）でも、その音符を指すように字句の頭で探す
        let (line, col) = match self.token_at(byte) {
            Some(t) if t.kind == TokenKind::Note => (t.span.line, t.span.col),
            _ => (line, col),
        };
        self.notes
            .iter()
            .filter(|n| n.span.source == 0 && navigate::span_contains(n.span, line, col))
            .collect()
    }

    /// `tick` に鳴っている音（どのトラックの、ソースのどの位置の音か）。
    pub fn sounding_at(&self, tick: u64) -> Vec<&NoteTime> {
        self.notes
            .iter()
            .take_while(|n| n.tick <= tick)
            .filter(|n| tick < n.end)
            .collect()
    }

    /// 解析に使った音源（`#synth`、なければ一覧の既定 [`crate::synth::default_of`]）を `synths` から探す。
    pub fn synth_spec<'s>(&self, synths: &[&'s SynthSpec]) -> Option<&'s SynthSpec> {
        match self.ast.synths.first() {
            Some(s) => crate::synth::find(synths, &s.name),
            None => crate::synth::default_of(synths),
        }
    }
}
