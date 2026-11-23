//! 位置の換算：バイト位置 ↔ 行・列（1 始まり、文字単位）↔ 文字の位置。
//!
//! コアの [`Span`] は行・列・長さを文字（Unicode スカラー値）で数え、Rust の文字列はバイトで切る。
//! エディタなどの使う側はどちらも使うので、言語サービスの層は位置を両方で返す（[`Location`]）。
//! その換算を 1 か所にまとめたのが [`LineIndex`]。行の頭のバイト位置だけを持ち、列は行の中の
//! 文字を数え直して求める（MML の行は短いので、行の中を数えるだけで足りる）。
//!
//! 行の区切りは `\n`。`\r\n` の `\r` は行の最後の文字として数える（コアの字句解析と同じ）。

use core::ops::Range;

use crate::Span;

/// ソースの中の位置：コアの [`Span`]（行・列・長さは文字単位、`source` は読み込んだもの）と、
/// そのテキストの中のバイト範囲。
///
/// `bytes` は曲の本文の位置（`span.source` が 0）のときだけ `Some`。`#include` で読み込んだものの
/// 位置は、そのテキストを言語サービスの層が持たないので `None`（使う側がそのテキストの
/// [`LineIndex`] で [`LineIndex::range_of`] すれば求まる）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub span: Span,
    pub bytes: Option<Range<usize>>,
}

/// 1 つのテキストの行の頭の表。位置の換算に使う。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineIndex {
    /// 各行の頭のバイト位置（0 行目 = 1 行目の頭 = 0）。
    starts: Vec<usize>,
    /// テキストの長さ（バイト）。
    len: usize,
}

impl LineIndex {
    pub fn new(text: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.match_indices('\n').map(|(i, _)| i + 1));
        LineIndex {
            starts,
            len: text.len(),
        }
    }

    /// 行の数（空のテキストも 1 行）。
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// `line` 行目（1 始まり）の、改行を含まないバイト範囲。
    pub fn line_range(&self, text: &str, line: u32) -> Option<Range<usize>> {
        let i = (line as usize).checked_sub(1)?;
        let start = *self.starts.get(i)?;
        let end = self
            .starts
            .get(i + 1)
            .map(|&n| n - 1)
            .unwrap_or(self.len)
            .min(text.len());
        Some(start..end)
    }

    /// バイト位置 `byte` の行と列（どちらも 1 始まり、列は文字単位）。`byte` は文字の境界でなくても
    /// よく、その文字の頭の列を返す。テキストの外なら最後の位置。
    pub fn line_col(&self, text: &str, byte: usize) -> (u32, u32) {
        let byte = byte.min(text.len());
        let i = self.starts.partition_point(|&s| s <= byte) - 1;
        let start = self.starts[i];
        let col = text
            .get(start..)
            .unwrap_or("")
            .char_indices()
            .take_while(|(o, _)| start + o < byte)
            .count();
        (i as u32 + 1, col as u32 + 1)
    }

    /// 行・列（1 始まり、文字単位）のバイト位置。列が行の長さを超えれば行の終わり（改行の手前）。
    pub fn byte_of(&self, text: &str, line: u32, col: u32) -> Option<usize> {
        let r = self.line_range(text, line)?;
        let skip = (col as usize).saturating_sub(1);
        let s = &text[r.clone()];
        Some(
            s.char_indices()
                .nth(skip)
                .map(|(o, _)| r.start + o)
                .unwrap_or(r.end),
        )
    }

    /// `span` のバイト範囲（`span.source` は見ない。そのテキストの位置として換算する）。
    pub fn range_of(&self, text: &str, span: Span) -> Option<Range<usize>> {
        let start = self.byte_of(text, span.line, span.col)?;
        let rest = &text[start..];
        let len = rest
            .char_indices()
            .nth(span.len as usize)
            .map(|(o, _)| o)
            .unwrap_or(rest.len());
        Some(start..start + len)
    }

    /// バイト範囲の [`Span`]（`source` は 0）。範囲が行をまたぐときも、長さは文字の数。
    pub fn span_of(&self, text: &str, bytes: Range<usize>) -> Span {
        let (line, col) = self.line_col(text, bytes.start);
        let len = text
            .get(bytes.start..bytes.end.min(text.len()))
            .map(|s| s.chars().count())
            .unwrap_or(0);
        Span::new(line, col, len as u32)
    }
}

/// テキストの頭からの文字の位置（Unicode スカラー値の数）を、バイト位置にする。外ならテキストの長さ。
pub fn char_to_byte(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map(|(o, _)| o)
        .unwrap_or(text.len())
}

/// バイト位置を、テキストの頭からの文字の位置にする。文字の途中なら、その文字の位置。
pub fn byte_to_char(text: &str, byte: usize) -> usize {
    text.char_indices().take_while(|(o, _)| *o < byte).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_both_ways() {
        let t = "A cあ4\r\nB d\n";
        let ix = LineIndex::new(t);
        assert_eq!(ix.line_count(), 3);
        // `4` は 1 行目の 5 文字目、バイトでは 6（`あ` は 3 バイト）
        assert_eq!(ix.line_col(t, 6), (1, 5));
        assert_eq!(ix.byte_of(t, 1, 5), Some(6));
        assert_eq!(ix.byte_of(t, 2, 3), Some(11));
        assert_eq!(ix.range_of(t, Span::new(1, 3, 2)), Some(2..6));
        assert_eq!(ix.span_of(t, 2..6), Span::new(1, 3, 2));
        assert_eq!(ix.line_range(t, 1), Some(0..8));
        assert_eq!(char_to_byte(t, 4), 6);
        assert_eq!(byte_to_char(t, 6), 4);
        // 外は端で止める
        assert_eq!(ix.line_col(t, 999), (3, 1));
        assert_eq!(ix.byte_of(t, 9, 1), None);
    }
}
