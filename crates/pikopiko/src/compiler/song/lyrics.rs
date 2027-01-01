//! 歌詞（`#lyrics A かえるのうたが`）：読み方と、展開した音符への割り当て。
//!
//! 何のためにあるか：歌える音源（パラメータ `lyric` を持つ音源。今は `voice`）に、旋律の音符ごとの音節を渡すため。
//! 歌詞は旋律と別の行に書き、トラックの音符へ書いた順に 1 音節ずつ割り当てる（一般的な楽譜ソフトの歌詞の
//! 流し込みと同じ）。旋律と歌詞を別々に直せ、繰り返し（`[ ]`）の 2 回目には歌詞の続きが入る。
//!
//! 約束：
//!
//! - 音節は 1 拍（日本語のモーラ）ずつ：「子音＋母音」（子音は なし・k・g・t・r・n・m・s・h・y・w・d・z・b・p）、
//!   拗音（「い」の段＋小さい ゃゅょ。きゃ・しゃ・ちゃ・じゃ など）、撥音 `ん`。促音 `っ` は音節を作らず、前の
//!   音節の終わりを閉鎖にする印になる（「がっこう」は 3 音節）。ひらがな・カタカナ・ローマ字（かな漢字変換と同じ
//!   読み方。`si`・`shi` は し、`nn`・`n'` は ん、`kko` は っこ）で書ける。`ー`・`-` は前の音節の母音を伸ばす音節
//!   （子音なし）。空白と `、` `。` は区切りとして読み飛ばす。歌えない音（小さい ぁぃぅぇぉ を使う音、`ゔ`）は E0235。
//! - `ん` の形（m・n・ŋ・鼻にかかった母音）は次の音節で決まる（[`nasal_before`]）。歌詞の行をまたいでも決まるよう、
//!   読むときは仮の番号にしておき、割り当てるとき（[`apply`]）に次の音節と休符の有無から決める。
//! - 音節を受け取るのは、前の音が切れた後に鳴らす音符（`NoteOn`・和音）。`&` で前の音につないだ音符は、
//!   前の音節のまま高さだけを変える（1 つの音節を複数の音で歌う）。
//! - 音節は、その音符の直前に同じ tick のパラメータ `lyric` のイベントとして入る（値は [`encode`]）。音源は
//!   この値で、次に鳴らす音の音節・長さ・次の音節へつながるかを知る。値の形は翻訳と音源の間の約束で、
//!   バイナリにも同じ値が入る。
//! - 音節が音符より多い・少ないは W0125（少ないとき、残りの音符は前の音節の母音で歌う）。
//!
//! 音節の番号（8 ビット。値の下位 8 ビット）：
//!
//! | 番号 | 音 |
//! | --- | --- |
//! | 1〜75 | 子音（[`CONSONANTS`] の位置 `c`）＋母音（[`VOWELS`] の位置 `v`）：`1 + c·5 + v`（1〜55 は前からの番号のまま） |
//! | 76〜108 | 拗音（[`YOUON`] の位置 `r`）＋母音 a・u・o（位置 `w` = 0・1・2）：`76 + r·3 + w` |
//! | 109〜112 | 撥音 `ん`：`109 + 形`（0 = m、1 = n、2 = ŋ、3 = 鼻にかかった母音） |
//! | ＋128 | 促音：この音節の終わりを閉鎖にする（[`SOKUON`]） |
//!
//! 長さの欄（23 ビット）とつながりの 1 ビットはそのまま（空きのビットはないので、促音は番号の最上位のビットに置く）。

use super::*;
use crate::compiler::ast::LyricLine;

/// 子音の並び（音節の番号の順。0 は子音なし。11 からは後から足した濁音・半濁音）。番号の決まりを
/// 書き表した一覧で、実行するコードは引かない（ローマ字の読み方 `ROMAJI` と合成の声の子音の対応
/// `synth::voice` は、この並びの番号を直に書いてある）。読み方がこの並びの番号を出すことはテスト
/// （`every_consonant_reads_in_romaji`）が確かめる。
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) const CONSONANTS: [&str; 15] = [
    "", "k", "g", "t", "r", "n", "m", "s", "h", "y", "w", "d", "z", "b", "p",
];
/// 母音の並び（音節の番号の順）。
pub(crate) const VOWELS: [char; 5] = ['a', 'i', 'u', 'e', 'o'];
/// 拗音の行（音節の番号の順。ローマ字の書き方の代表。`sh`・`ch`・`j` は しゃ・ちゃ・じゃ の行）。
pub(crate) const YOUON: [&str; 11] = [
    "ky", "gy", "sh", "ch", "ny", "hy", "my", "ry", "by", "py", "j",
];
/// 拗音の母音（a・u・o の [`VOWELS`] の位置）。
const YOUON_VOWELS: [u8; 3] = [0, 2, 4];
/// 拗音の番号の始まり（子音＋母音の番号の次）。
const YOUON_BASE: u8 = syllable(14, 4) + 1;
/// 撥音の番号の始まり。
const NASAL_BASE: u8 = YOUON_BASE + 3 * YOUON.len() as u8;
/// 撥音の形の数（m・n・ŋ・鼻にかかった母音）。
const NASALS: u8 = 4;
/// 撥音の、鼻にかかった母音の形（句の終わりと、読んだばかりでまだ決めていない「ん」）。
pub(crate) const NASAL_VOWEL: u8 = 3;
/// 音節の番号の最大（促音の印を除く）。
pub(crate) const LAST: u8 = NASAL_BASE + NASALS - 1;
/// 促音の印（音節の番号の最上位のビット）。音節の番号は 7 ビットに収まる（[`LAST`] < 128）。
pub(crate) const SOKUON: u8 = 0x80;

const _: () = assert!(LAST < SOKUON, "音節の番号が促音の印と重なる");

/// 子音 `c`（[`CONSONANTS`] の位置）と母音 `v`（[`VOWELS`] の位置）の音節の番号（1〜75）。
pub(crate) const fn syllable(c: u8, v: u8) -> u8 {
    1 + c * 5 + v
}

/// 拗音の行 `row`（[`YOUON`] の位置）と母音 `v`（[`VOWELS`] の位置。a・u・o のどれか）の番号。ほかの母音は `None`。
pub(crate) const fn youon(row: u8, v: u8) -> Option<u8> {
    match v {
        0 => Some(YOUON_BASE + row * 3),
        2 => Some(YOUON_BASE + row * 3 + 1),
        4 => Some(YOUON_BASE + row * 3 + 2),
        _ => None,
    }
}

/// 撥音の形 `kind`（0 = m、1 = n、2 = ŋ、3 = 鼻にかかった母音）の番号。
pub(crate) const fn nasal(kind: u8) -> u8 {
    NASAL_BASE + kind
}

/// 音節の番号を読んだ形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mora {
    /// 子音（[`CONSONANTS`] の位置）＋母音（[`VOWELS`] の位置）。
    Plain { cons: u8, vowel: u8 },
    /// 拗音（[`YOUON`] の位置）＋母音（[`VOWELS`] の位置。a・u・o のどれか）。
    Youon { row: u8, vowel: u8 },
    /// 撥音（0 = m、1 = n、2 = ŋ、3 = 鼻にかかった母音）。
    Nasal(u8),
}

/// 音節の番号を読む（促音の印は見ない。0 か範囲の外は `None`）。
pub(crate) const fn mora(code: u8) -> Option<Mora> {
    let code = code & !SOKUON;
    if code == 0 || code > LAST {
        None
    } else if code < YOUON_BASE {
        Some(Mora::Plain {
            cons: (code - 1) / 5,
            vowel: (code - 1) % 5,
        })
    } else if code < NASAL_BASE {
        let k = code - YOUON_BASE;
        Some(Mora::Youon {
            row: k / 3,
            vowel: YOUON_VOWELS[(k % 3) as usize],
        })
    } else {
        Some(Mora::Nasal(code - NASAL_BASE))
    }
}

/// 促音で終わる音節か。
pub(crate) const fn has_sokuon(code: u8) -> bool {
    code & SOKUON != 0
}

/// 有声で始まる音節か（子音なし・g・r・n・m・y・w・d・z・b、有声の拗音、撥音）。次の音節へつなぐか
/// （区切りで音量を落とさないか）の判定。
pub(crate) const fn voiced(code: u8) -> bool {
    match mora(code) {
        Some(Mora::Plain { cons, .. }) => matches!(cons, 0 | 2 | 4 | 5 | 6 | 9 | 10 | 11 | 12 | 13),
        // gy・ny・my・ry・by・j
        Some(Mora::Youon { row, .. }) => matches!(row, 1 | 4 | 6 | 7 | 8 | 10),
        Some(Mora::Nasal(_)) => true,
        None => false,
    }
}

/// 次の音節 `next`（句の終わりは `None`）の前の `ん` の形（0 = m、1 = n、2 = ŋ、3 = 鼻にかかった母音）。
///
/// ま・ば・ぱ 行の前は唇を閉じた m、た・だ・な・ら・ざ 行の前は n、か・が 行の前は ŋ、母音・や・わ・さ・は 行の前と
/// 句の終わりは鼻にかかった母音（日本語の「ん」の一般的な発音）。合成の声の `voice::Nasal::before` と同じ規則
/// （あちらは子音で分ける）。
pub(crate) const fn nasal_before(next: Option<u8>) -> u8 {
    let Some(next) = next else {
        return NASAL_VOWEL;
    };
    match mora(next) {
        Some(Mora::Plain { cons, .. }) => match cons {
            6 | 13 | 14 => 0,
            3 | 11 | 5 | 4 | 12 => 1,
            1 | 2 => 2,
            _ => NASAL_VOWEL,
        },
        Some(Mora::Youon { row, .. }) => match row {
            6 | 8 | 9 => 0,
            3 | 4 | 7 | 10 => 1,
            0 | 1 => 2,
            _ => NASAL_VOWEL,
        },
        _ => NASAL_VOWEL,
    }
}

/// 長さの欄に入る tick の上限（23 ビット。4分音符 832 個ほど。長い音はここで止める）。
pub(crate) const MAX_LENGTH: u32 = (1 << 23) - 1;

/// パラメータ `lyric` の値：音節の番号（下位 8 ビット。促音の印を含む）・次の音節へつながるか（ビット 8）・
/// 音の長さ（tick、ビット 9 から。上限 [`MAX_LENGTH`]）。
pub(crate) const fn encode(code: u8, legato_next: bool, length_ticks: u64) -> u32 {
    let len = if length_ticks > MAX_LENGTH as u64 {
        MAX_LENGTH
    } else {
        length_ticks as u32
    };
    code as u32 | (legato_next as u32) << 8 | len << 9
}

/// [`encode`] の値を戻す：（音節の番号、次の音節へつながるか、長さの tick）。
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
pub(crate) const fn decode(value: u32) -> (u8, bool, u32) {
    ((value & 0xff) as u8, value & 0x100 != 0, value >> 9)
}

/// 歌詞の 1 つ分を読んだもの。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece {
    /// 音節（番号）。
    Syllable(u8),
    /// 促音 `っ`（前の音節に印を付ける）。
    Sokuon,
}

/// 「い」の段のかなの拗音の行（[`YOUON`] の位置）。ぢ は じ と同じ音。
fn youon_row(base: char) -> Option<u8> {
    let row = match base {
        'き' => 0,
        'ぎ' => 1,
        'し' => 2,
        'ち' => 3,
        'に' => 4,
        'ひ' => 5,
        'み' => 6,
        'り' => 7,
        'び' => 8,
        'ぴ' => 9,
        'じ' | 'ぢ' => 10,
        _ => return None,
    };
    Some(row)
}

/// カタカナをひらがなにする（ほかはそのまま）。
fn hiragana(c: char) -> char {
    match c {
        '\u{30a1}'..='\u{30f6}' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
        _ => c,
    }
}

/// かな 1 文字。拗音の小さい ゃゅょ は前の文字と合わせて読むので、ここでは読まない。出せない音は `None`。
fn kana(c: char) -> Option<Piece> {
    let c = hiragana(c);
    const ROWS: [(&str, u8); 14] = [
        ("あいうえお", 0),
        ("かきくけこ", 1),
        ("がぎぐげご", 2),
        ("たちつてと", 3),
        ("らりるれろ", 4),
        ("なにぬねの", 5),
        ("まみむめも", 6),
        ("さしすせそ", 7),
        ("はひふへほ", 8),
        ("やゆよ", 9),
        ("だぢづでど", 11),
        ("ざじずぜぞ", 12),
        ("ばびぶべぼ", 13),
        ("ぱぴぷぺぽ", 14),
    ];
    for (row, cons) in ROWS {
        if let Some(i) = row.chars().position(|k| k == c) {
            let (cons, v) = match (cons, i) {
                // や行は い・え の段がない
                (9, _) => (9, [0, 2, 4][i]),
                // ぢ・づ は じ・ず と同じ音
                (11, 1 | 2) => (12, i as u8),
                _ => (cons, i as u8),
            };
            return Some(Piece::Syllable(syllable(cons, v)));
        }
    }
    match c {
        'わ' => Some(Piece::Syllable(syllable(10, 0))),
        'を' => Some(Piece::Syllable(syllable(0, 4))),
        'ん' => Some(Piece::Syllable(nasal(NASAL_VOWEL))),
        'っ' => Some(Piece::Sokuon),
        _ => None,
    }
}

/// 小さい ゃゅょ の母音（[`VOWELS`] の位置）。
fn small_y(c: char) -> Option<u8> {
    match hiragana(c) {
        'ゃ' => Some(0),
        'ゅ' => Some(2),
        'ょ' => Some(4),
        _ => None,
    }
}

/// ローマ字の子音の書き方の読み方。
#[derive(Clone, Copy)]
enum Spelling {
    /// 子音（[`CONSONANTS`] の位置）。母音はどれでもよい。
    Plain(u8),
    /// 拗音の行（[`YOUON`] の位置）。母音は a・u・o。
    Youon(u8),
    /// `sh`・`ch`・`j`：a・u・o なら拗音の行（`youon`）、i なら子音＋i（し・ち・じ）。
    Palatal { youon: u8, cons_i: u8 },
    /// 決まった 1 つの母音とだけ書ける（`ts` は つ、`f` は ふ）：（母音、子音）。
    Only(u8, u8),
    /// `d`：`di`・`du` は ぢ・づ（じ・ず と同じ音）、ほかは だ行。
    D,
}

/// ローマ字の子音の書き方（長いものを先に見る。かな漢字変換と同じ読み方）。
const ROMAJI: &[(&str, Spelling)] = &[
    (
        "sh",
        Spelling::Palatal {
            youon: 2,
            cons_i: 7,
        },
    ),
    (
        "ch",
        Spelling::Palatal {
            youon: 3,
            cons_i: 3,
        },
    ),
    ("jy", Spelling::Youon(10)),
    ("ts", Spelling::Only(2, 3)),
    ("ky", Spelling::Youon(0)),
    ("gy", Spelling::Youon(1)),
    ("sy", Spelling::Youon(2)),
    ("ty", Spelling::Youon(3)),
    ("cy", Spelling::Youon(3)),
    ("ny", Spelling::Youon(4)),
    ("hy", Spelling::Youon(5)),
    ("my", Spelling::Youon(6)),
    ("ry", Spelling::Youon(7)),
    ("by", Spelling::Youon(8)),
    ("py", Spelling::Youon(9)),
    ("zy", Spelling::Youon(10)),
    ("dy", Spelling::Youon(10)),
    (
        "j",
        Spelling::Palatal {
            youon: 10,
            cons_i: 12,
        },
    ),
    ("f", Spelling::Only(2, 8)),
    ("d", Spelling::D),
    ("k", Spelling::Plain(1)),
    ("g", Spelling::Plain(2)),
    ("t", Spelling::Plain(3)),
    ("r", Spelling::Plain(4)),
    ("n", Spelling::Plain(5)),
    ("m", Spelling::Plain(6)),
    ("s", Spelling::Plain(7)),
    ("h", Spelling::Plain(8)),
    ("y", Spelling::Plain(9)),
    ("w", Spelling::Plain(10)),
    ("z", Spelling::Plain(12)),
    ("b", Spelling::Plain(13)),
    ("p", Spelling::Plain(14)),
];

/// ローマ字 1 つ分を読む（`s` は小文字にした英字の続き）。読めた物と使った文字数。読めなければ、誤りとして
/// 示す文字数（1 以上）。
fn romaji(s: &[char]) -> Result<(Piece, usize), usize> {
    let vowel = |c: Option<&char>| c.and_then(|c| VOWELS.iter().position(|v| v == c));
    let Some(&first) = s.first() else {
        return Err(1);
    };
    if let Some(v) = vowel(Some(&first)) {
        return Ok((Piece::Syllable(syllable(0, v as u8)), 1));
    }
    // ん：`nn`、後ろに母音も y もない `n`（`n'` の `'` は呼ぶ側が読み飛ばす）
    if first == 'n' {
        match s.get(1) {
            Some('n') => return Ok((Piece::Syllable(nasal(NASAL_VOWEL)), 2)),
            Some(c) if vowel(Some(c)).is_some() || *c == 'y' => {}
            _ => return Ok((Piece::Syllable(nasal(NASAL_VOWEL)), 1)),
        }
    }
    // っ：同じ子音を 2 つ（`kka`）、`tch`
    if s.get(1) == Some(&first)
        || (first == 't' && s.get(1) == Some(&'c') && s.get(2) == Some(&'h'))
    {
        return Ok((Piece::Sokuon, 1));
    }
    let text: String = s.iter().take(2).collect();
    let (spelling, kind) = ROMAJI
        .iter()
        .find(|(k, _)| text.starts_with(k))
        .ok_or(1usize)?;
    let used = spelling.len();
    let v = vowel(s.get(used)).ok_or(used + 1)? as u8;
    let code = match kind {
        Spelling::Plain(c) => Some(syllable(*c, v)),
        Spelling::Youon(r) => youon(*r, v),
        Spelling::Palatal { youon: r, cons_i } => match v {
            1 => Some(syllable(*cons_i, 1)),
            _ => youon(*r, v),
        },
        Spelling::Only(only, c) => (v == *only).then(|| syllable(*c, v)),
        Spelling::D => match v {
            1 | 2 => Some(syllable(12, v)),
            _ => Some(syllable(11, v)),
        },
    };
    code.map(|c| (Piece::Syllable(c), used + 1)).ok_or(used + 1)
}

/// `#lyrics` の行の歌詞の部分（`chars[from..]`）を音節の列にする。誤りは診断にして返す（読めたところまでは返さない。
/// 診断は大きいので箱に入れる）。`ん` は仮の番号（鼻にかかった母音）で、形は [`apply`] で決める。
pub(crate) fn parse_text(
    chars: &[char],
    from: usize,
    line: u32,
) -> Result<Vec<(u8, Span)>, Box<Diagnostic>> {
    let mut out: Vec<(u8, Span)> = Vec::new();
    let mut i = from;
    let bad = |b: usize, e: usize| {
        let e = e.min(chars.len());
        let text: String = chars[b..e].iter().collect();
        Box::new(Diagnostic::error(
            codes::BAD_LYRICS,
            Span::new(line, b as u32 + 1, (e - b) as u32),
            msg!("E0235-syllable", text = text),
        ))
    };
    while i < chars.len() {
        let c = chars[i];
        let span = Span::new(line, i as u32 + 1, 1);
        if c.is_whitespace() || matches!(c, '、' | '。') {
            i += 1;
            continue;
        }
        if matches!(c, 'ー' | '-') {
            // 伸ばし：前の音節の母音（子音なし）。「ん」の後は「ん」を伸ばす
            let Some(&(prev, _)) = out.last() else {
                return Err(Box::new(Diagnostic::error(
                    codes::BAD_LYRICS,
                    span,
                    msg!("E0235-extend"),
                )));
            };
            let code = match mora(prev) {
                Some(Mora::Plain { vowel, .. } | Mora::Youon { vowel, .. }) => syllable(0, vowel),
                Some(Mora::Nasal(_)) => nasal(NASAL_VOWEL),
                None => syllable(0, 0),
            };
            out.push((code, span));
            i += 1;
            continue;
        }
        let (piece, b, e) = if c.is_ascii_alphabetic() {
            let lower: Vec<char> = chars[i..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .map(|c| c.to_ascii_lowercase())
                .collect();
            let (piece, used) = romaji(&lower).map_err(|n| bad(i, i + n))?;
            let mut e = i + used;
            // `n'`：ん の区切り
            if piece == Piece::Syllable(nasal(NASAL_VOWEL)) && chars.get(e) == Some(&'\'') {
                e += 1;
            }
            (piece, i, e)
        } else {
            let piece = kana(c).ok_or_else(|| bad(i, i + 1))?;
            // 「い」の段＋小さい ゃゅょ は 1 つの拗音
            match (
                youon_row(hiragana(c)),
                chars.get(i + 1).and_then(|&n| small_y(n)),
            ) {
                (Some(row), Some(v)) => (Piece::Syllable(youon(row, v).unwrap_or(0)), i, i + 2),
                _ => (piece, i, i + 1),
            }
        };
        match piece {
            Piece::Syllable(code) => {
                out.push((code, Span::new(line, b as u32 + 1, (e - b) as u32)))
            }
            Piece::Sokuon => {
                // っ：前の音節の終わりを閉鎖にする（前の音節がなければ誤り）
                let Some(prev) = out.last_mut() else {
                    return Err(Box::new(Diagnostic::error(
                        codes::BAD_LYRICS,
                        Span::new(line, b as u32 + 1, (e - b) as u32),
                        msg!("E0235-sokuon"),
                    )));
                };
                prev.0 |= SOKUON;
            }
        }
        i = e;
    }
    Ok(out)
}

/// 音節を受け取る音符の位置（イベントの添字）と、その音が切れる tick。
struct Onset {
    index: usize,
    end: u64,
}

/// 展開した曲のイベントに、歌詞の音節を `lyric` のパラメータとして入れる。`param_of(トラック)` はそのトラックの
/// 音源の `lyric` の番号（ない音源は先に E0508 にしてあるので来ない）。並びは tick の順のまま（同じ tick の
/// 音符の直前に入る）。音節と音符の数が合わなければ W0125。
pub(super) fn apply(
    events: &mut Vec<Event>,
    lyrics: &[LyricLine],
    param_of: &dyn Fn(u8) -> Option<u16>,
    length_ticks: u64,
    diags: &mut Vec<Diagnostic>,
) {
    let mut tracks: Vec<u8> = lyrics.iter().map(|l| l.track).collect();
    tracks.sort_unstable();
    tracks.dedup();
    let mut inserts: Vec<(usize, Event)> = Vec::new();
    for track in tracks {
        let Some(id) = param_of(track) else { continue };
        let lines: Vec<&LyricLine> = lyrics.iter().filter(|l| l.track == track).collect();
        let sylls: Vec<(u8, Span)> = lines.iter().flat_map(|l| l.syllables.clone()).collect();
        // 音節を受け取る音符：前の音が切れた後に鳴らす音（`&` でつないだ音は前の音節のまま）
        let mut onsets: Vec<Onset> = Vec::new();
        let mut sounding = false;
        for (i, e) in events.iter().enumerate().filter(|(_, e)| e.track == track) {
            match e.kind {
                EventKind::NoteOn { .. } | EventKind::Chord { .. } => {
                    let legato = matches!(e.kind, EventKind::Chord { legato: true, .. });
                    if !sounding && !legato {
                        onsets.push(Onset {
                            index: i,
                            end: length_ticks,
                        });
                    }
                    sounding = true;
                }
                EventKind::NoteOff => {
                    if sounding {
                        if let Some(o) = onsets.last_mut() {
                            o.end = e.tick;
                        }
                    }
                    sounding = false;
                }
                _ => {}
            }
        }
        // 次の音節が隙間なく（休符をはさまず）続くか
        let joins = |k: usize| match (onsets.get(k), onsets.get(k + 1), sylls.get(k + 1)) {
            (Some(o), Some(n), Some(&(next, _))) => (events[n.index].tick == o.end).then_some(next),
            _ => None,
        };
        // 「ん」の形を次の音節で決める（休符をはさむ・最後なら句の終わり）
        let codes: Vec<u8> = (0..sylls.len().min(onsets.len()))
            .map(|k| {
                let code = sylls[k].0;
                match mora(code) {
                    Some(Mora::Nasal(_)) => nasal(nasal_before(joins(k))) | (code & SOKUON),
                    _ => code,
                }
            })
            .collect();
        for (k, o) in onsets.iter().enumerate() {
            let Some(&code) = codes.get(k) else {
                break;
            };
            let at = &events[o.index];
            // 促音で終わる音節は閉鎖で切れるので、次へはつながない
            let next_joins = !has_sokuon(code) && joins(k).is_some_and(voiced);
            let value = encode(code, next_joins, o.end.saturating_sub(at.tick));
            inserts.push((
                o.index,
                Event {
                    tick: at.tick,
                    track,
                    kind: EventKind::Param { id, value },
                    span: sylls[k].1,
                },
            ));
        }
        let span = lines[0].span;
        if sylls.len() > onsets.len() {
            diags.push(Diagnostic::warning(
                codes::LYRICS_MISMATCH,
                sylls[onsets.len()].1,
                msg!("W0125-extra", syllables = sylls.len(), notes = onsets.len()),
            ));
        } else if sylls.len() < onsets.len() {
            diags.push(Diagnostic::warning(
                codes::LYRICS_MISMATCH,
                span,
                msg!("W0125-short", syllables = sylls.len(), notes = onsets.len()),
            ));
        }
    }
    // 後ろから入れて、前の添字をずらさない
    inserts.sort_by_key(|(i, _)| core::cmp::Reverse(*i));
    for (i, e) in inserts {
        events.insert(i, e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Vec<u8>, Box<Diagnostic>> {
        let chars: Vec<char> = text.chars().collect();
        parse_text(&chars, 0, 1).map(|v| v.into_iter().map(|(c, _)| c).collect())
    }

    /// 拗音の番号（行は [`YOUON`] の書き方、母音は a・u・o の文字）。
    fn yo(row: &str, v: char) -> u8 {
        let r = YOUON.iter().position(|k| *k == row).unwrap() as u8;
        youon(r, VOWELS.iter().position(|x| *x == v).unwrap() as u8).unwrap()
    }

    #[test]
    fn kana_and_romaji_read_the_same() {
        let kana = read("かえるの うたが").unwrap();
        let kata = read("カエルノウタガ").unwrap();
        let roma = read("ka e ru no u ta ga").unwrap();
        let joined = read("kaerunoutaga").unwrap();
        assert_eq!(kana, roma);
        assert_eq!(kata, roma);
        assert_eq!(joined, roma);
        assert_eq!(read("しちつふ").unwrap(), read("shi chi tsu fu").unwrap());
        // かな漢字変換と同じ読み方（訓令式も）
        assert_eq!(read("しちつふじ").unwrap(), read("si ti tu hu zi").unwrap());
        assert_eq!(read("やゆよわを").unwrap(), read("ya yu yo wa o").unwrap());
    }

    #[test]
    fn every_consonant_reads_in_romaji() {
        for (c, k) in CONSONANTS.iter().enumerate().skip(1) {
            for (v, x) in VOWELS.iter().enumerate() {
                // di・du は ぢ・づ（じ・ず と同じ番号）
                let want = match (c, v) {
                    (11, 1 | 2) => syllable(12, v as u8),
                    _ => syllable(c as u8, v as u8),
                };
                assert_eq!(read(&format!("{k}{x}")).unwrap(), [want], "{k}{x}");
            }
        }
    }

    #[test]
    fn voiced_and_semi_voiced_rows() {
        assert_eq!(
            read("だでど ざずぜぞ ばびぶべぼ ぱぴぷぺぽ").unwrap(),
            read("da de do za zu ze zo ba bi bu be bo pa pi pu pe po").unwrap()
        );
        assert_eq!(read("ダザバパ").unwrap(), read("dazabapa").unwrap());
        // ぢ・づ は じ・ず と同じ音（同じ番号）
        assert_eq!(read("ぢづ").unwrap(), read("じず").unwrap());
        assert_eq!(read("di du").unwrap(), read("ji zu").unwrap());
        assert_eq!(read("だ").unwrap(), [syllable(11, 0)]);
        assert_eq!(read("ぽ").unwrap(), [syllable(14, 4)]);
        // 前からの音節の番号は変わらない（か = 6、を = 5）
        assert_eq!(read("かを").unwrap(), [6, 5]);
    }

    #[test]
    fn youon_is_one_syllable() {
        assert_eq!(read("きゃ").unwrap(), [yo("ky", 'a')]);
        assert_eq!(read("キャキュキョ").unwrap(), read("kya kyu kyo").unwrap());
        for (kana, roma, row) in [
            ("ぎゃ", "gya", "gy"),
            ("しゃ", "sha", "sh"),
            ("ちゃ", "cha", "ch"),
            ("にゃ", "nya", "ny"),
            ("ひゃ", "hya", "hy"),
            ("みゃ", "mya", "my"),
            ("りゃ", "rya", "ry"),
            ("びゃ", "bya", "by"),
            ("ぴゃ", "pya", "py"),
            ("じゃ", "ja", "j"),
        ] {
            assert_eq!(read(kana).unwrap(), [yo(row, 'a')], "{kana}");
            assert_eq!(read(roma).unwrap(), [yo(row, 'a')], "{roma}");
        }
        // ぢゃ は じゃ、かな漢字変換の書き方（sya・tya・zya・jya・cya）も読む
        assert_eq!(read("ぢゃ").unwrap(), read("じゃ").unwrap());
        assert_eq!(
            read("sya tyu zyo jya cyo").unwrap(),
            read("しゃ ちゅ じょ じゃ ちょ").unwrap()
        );
        // 「とうきょう」は 4 音節
        assert_eq!(read("とうきょう").unwrap().len(), 4);
    }

    #[test]
    fn hatsuon_reads_like_an_ime() {
        let n = nasal(NASAL_VOWEL);
        assert_eq!(read("ん").unwrap(), [n]);
        assert_eq!(read("ン").unwrap(), [n]);
        // `nn`・`n'`・後ろに母音も y もない `n`
        let honda = read("ほんだ").unwrap();
        assert_eq!(honda, [syllable(8, 4), n, syllable(11, 0)]);
        assert_eq!(read("honda").unwrap(), honda);
        assert_eq!(read("honnda").unwrap(), honda);
        assert_eq!(read("hon'da").unwrap(), honda);
        assert_eq!(read("hon").unwrap(), [syllable(8, 4), n]);
        // `n` の後の母音は な行、`nn` の後の母音は ん＋母音（かな漢字変換と同じ）
        assert_eq!(read("kana").unwrap(), read("かな").unwrap());
        assert_eq!(read("kanna").unwrap(), read("かんあ").unwrap());
        assert_eq!(read("kan'a").unwrap(), read("かんあ").unwrap());
        assert_eq!(read("konnnichiha").unwrap(), read("こんにちは").unwrap());
        assert_eq!(read("ほんや").unwrap(), read("hon'ya").unwrap());
        // 伸ばしは ん を伸ばす
        assert_eq!(read("んー").unwrap(), [n, n]);
    }

    #[test]
    fn sokuon_marks_the_previous_syllable() {
        let gakkou = read("がっこう").unwrap();
        assert_eq!(
            gakkou,
            [syllable(2, 0) | SOKUON, syllable(1, 4), syllable(0, 2)]
        );
        assert_eq!(read("gakkou").unwrap(), gakkou);
        assert_eq!(read("ガッコウ").unwrap(), gakkou);
        assert_eq!(read("きって").unwrap(), read("kitte").unwrap());
        assert_eq!(read("まっちゃ").unwrap(), read("matcha").unwrap());
        assert_eq!(read("まっちゃ").unwrap(), read("maccha").unwrap());
        assert_eq!(read("あっ").unwrap(), [syllable(0, 0) | SOKUON]);
        assert!(has_sokuon(read("あっ").unwrap()[0]));
        // 前に音節がない っ は誤り
        assert!(read("っか").is_err());
    }

    #[test]
    fn extension_repeats_the_vowel() {
        assert_eq!(read("らー").unwrap(), read("ra a").unwrap());
        assert_eq!(read("ra-").unwrap(), read("ra a").unwrap());
        assert_eq!(read("きゃー").unwrap(), read("kya a").unwrap());
        assert!(read("ーら").is_err());
    }

    #[test]
    fn unsupported_sounds_are_errors() {
        // 小さい ぁぃぅぇぉ を使う音・ゔ・小さい ゃ だけ・知らないローマ字
        for bad in [
            "ふぁ", "ぁ", "ゔ", "ヴ", "ゃ", "かゃ", "x", "k", "fa", "tsa", "she", "je", "la", "ca",
            "kyi",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn values_round_trip() {
        for code in 1..=LAST {
            let m = mora(code).unwrap();
            let back = match m {
                Mora::Plain { cons, vowel } => syllable(cons, vowel),
                Mora::Youon { row, vowel } => youon(row, vowel).unwrap(),
                Mora::Nasal(k) => nasal(k),
            };
            assert_eq!(back, code);
            assert_eq!(mora(code | SOKUON), Some(m));
            for c in [code, code | SOKUON] {
                let value = encode(c, true, 12_345);
                assert_eq!(decode(value), (c, true, 12_345));
            }
        }
        assert_eq!(decode(encode(1, false, u64::MAX)).2, MAX_LENGTH);
        assert!(mora(0).is_none() && mora(LAST + 1).is_none());
        assert_eq!((YOUON_BASE, NASAL_BASE, LAST), (76, 109, 112));
        assert!(voiced(syllable(0, 0)) && voiced(syllable(9, 0)) && !voiced(syllable(1, 0)));
        assert!(voiced(syllable(11, 0)) && !voiced(syllable(14, 0)) && voiced(nasal(0)));
        assert!(voiced(yo("j", 'a')) && !voiced(yo("ch", 'a')));
    }

    #[test]
    fn hatsuon_follows_the_next_row() {
        let next = |t: &str| Some(read(t).unwrap()[0]);
        for (t, want) in [
            ("ま", 0),
            ("ば", 0),
            ("ぱ", 0),
            ("みゃ", 0),
            ("た", 1),
            ("だ", 1),
            ("な", 1),
            ("ら", 1),
            ("ざ", 1),
            ("ちゃ", 1),
            ("か", 2),
            ("が", 2),
            ("きゃ", 2),
            ("あ", 3),
            ("や", 3),
            ("わ", 3),
            ("さ", 3),
            ("しゃ", 3),
            ("は", 3),
            ("ん", 3),
        ] {
            assert_eq!(nasal_before(next(t)), want, "{t}");
        }
        assert_eq!(nasal_before(None), NASAL_VOWEL);
    }
}
