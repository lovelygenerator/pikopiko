//! トークンの並びを後方参照（REF）で縮める。参照できるのは、入るときのデコーダの状態が同じで、ループ点を
//! またがない、すでに書いた並びだけ。

use super::*;

/// 出力の1要素：生のトークンか、前の要素の並びへの参照。
pub(super) struct Item {
    /// 入力トークンの範囲 [from, to)。
    from: usize,
    to: usize,
    /// 出力での開始バイト位置。
    offset: usize,
    len: usize,
    depth: usize,
    barrier: bool,
}

/// 後方参照で圧縮する。参照の対象は、入るときのデコーダの状態が同じで、
/// ループ点をまたがない、すでに出力した要素の並び。
pub(super) fn compress(tokens: &[Token]) -> Vec<u8> {
    let window = if tokens.len() > 100_000 { 64 } else { 1024 };
    let mut out: Vec<u8> = Vec::new();
    let mut items: Vec<Item> = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        // (節約できるバイト数, 先頭の要素, 要素数, 覆うトークン数)
        let mut best: Option<(usize, usize, usize, usize)> = None;
        if !tokens[i].barrier {
            let lo = items.len().saturating_sub(window);
            for k in lo..items.len() {
                if items[k].barrier || tokens[items[k].from].entry != tokens[i].entry {
                    continue;
                }
                let mut covered = 0; // トークン数
                let mut bytes = 0;
                let mut depth = 0;
                let mut m = k;
                while m < items.len() && !items[m].barrier {
                    let it = &items[m];
                    let span = it.to - it.from;
                    if i + covered + span > tokens.len() {
                        break;
                    }
                    let same = (0..span).all(|x| {
                        let a = &tokens[it.from + x];
                        let b = &tokens[i + covered + x];
                        !b.barrier && a.bytes == b.bytes
                    });
                    if !same {
                        break;
                    }
                    depth = depth.max(it.depth);
                    if depth + 1 > MAX_REF_DEPTH {
                        break;
                    }
                    covered += span;
                    bytes += it.len;
                    m += 1;
                    let dist = out.len() - items[k].offset;
                    let cost = 1 + varint_len(dist as u32) + varint_len(bytes as u32);
                    if bytes > cost && covered >= 2 {
                        let save = bytes - cost;
                        if best.is_none_or(|b| save > b.0) {
                            best = Some((save, k, m - k, covered));
                        }
                    }
                }
            }
        }
        let offset = out.len();
        match best {
            Some((_, k, count, covered)) => {
                let start = items[k].offset;
                let last = &items[k + count - 1];
                let len = last.offset + last.len - start;
                let depth = 1 + items[k..k + count]
                    .iter()
                    .map(|x| x.depth)
                    .max()
                    .unwrap_or(0);
                out.push(ext_byte(ext::REF));
                varint(&mut out, (offset - start) as u32);
                varint(&mut out, len as u32);
                items.push(Item {
                    from: i,
                    to: i + covered,
                    offset,
                    len: out.len() - offset,
                    depth,
                    barrier: false,
                });
                i += covered;
            }
            None => {
                out.extend_from_slice(&tokens[i].bytes);
                items.push(Item {
                    from: i,
                    to: i + 1,
                    offset,
                    len: tokens[i].bytes.len(),
                    depth: 0,
                    barrier: tokens[i].barrier,
                });
                i += 1;
            }
        }
    }
    out
}
