//! 診断の文の型。文は `locales/msg-<言語>.ftl` の `diag-<キー>`（ビルドのときに表になる）。
//!
//! キーは `コード-短い名前`（`E0301-value` など）。`{ $名前 }` が値の場所で、値は
//! [`super::Diagnostic::args`] に入る。どの言語も同じキーを持つ（ビルドで確かめる）。
//! キーの意味は変えない。文を直すときは同じキーのまま直し、意味が変わるなら新しいキーにする。

use crate::text::{self, Seg};

/// キーの文の型（`lang` になければ基準の英語）。
pub fn template(lang: &str, key: &str) -> Option<&'static [Seg]> {
    text::find(crate::text_table::CATALOGS, lang, &format!("diag-{key}"))
}

/// 型のある全部のキー（`E0301-value` など。キーの順）。
pub fn keys() -> impl Iterator<Item = &'static str> {
    crate::text_table::CATALOGS
        .iter()
        .find(|c| c.lang == text::BASE_LANG)
        .into_iter()
        .flat_map(|c| c.entries.iter())
        .filter_map(|(k, _)| k.strip_prefix("diag-"))
}

/// 型の中の値の名前（重なりは除く、出てくる順）。
pub fn vars(segs: &[Seg]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for s in segs {
        if let Seg::Var(n) = s {
            if !v.contains(n) {
                v.push(n);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_start_with_a_code() {
        let mut n = 0;
        for k in keys() {
            let code = &k[..5];
            assert!(
                crate::compiler::diagnostic::codes::ALL.contains(&code) && k.as_bytes()[5] == b'-',
                "{k}"
            );
            n += 1;
        }
        assert!(n > 100, "{n}");
    }
}
