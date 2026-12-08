//! 方言（解析モード）。字句と構文のゆるさを切り替える。
//!
//! 既定の `pikopiko` は「1つの意味に1つの書き方」を守る厳密な方言。
//! ほかの方言は、既存のMMLを読み込むために書き方の幅を広げる。どの方言で読んでも
//! 結果は同じ `Ast` になるので、展開と再生は方言を知らない。
//!
//! 曲の先頭に `#dialect 名前` を書くと、その方言で読む（API で渡した方言より優先）。

/// 方言の設定。フィールドを組み合わせて独自の方言も作れる。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[non_exhaustive]
pub struct Dialect {
    /// `#dialect` で指定する名前。
    pub name: &'static str,
    /// 行頭以外の大文字のコマンドを小文字と同じに扱う（行頭の大文字の並び + 空白は常にトラック名）。
    pub case_insensitive: bool,
    /// `#` をシャープとして受け付ける（`+` と同じ）。
    pub hash_sharp: bool,
    /// コマンドと数値の間の空白を許す（`c 4` を `c4` と読む）。
    pub spaced_args: bool,
    /// `>` と `<` の向きを入れ替える（`<` でオクターブが上がる）。
    pub octave_reversed: bool,
    /// `[ … ]` の回数を省いたときの回数。`None` なら省略はエラー（E0203）。
    pub default_loop_count: Option<u16>,
}

pikopiko_runtime::with_setters!(impl Dialect {
    with_name => name: &'static str,
    with_case_insensitive => case_insensitive: bool,
    with_hash_sharp => hash_sharp: bool,
    with_spaced_args => spaced_args: bool,
    with_octave_reversed => octave_reversed: bool,
    with_default_loop_count => default_loop_count: Option<u16>,
});

impl Dialect {
    /// 厳密な標準の方言（既定）。
    pub const PIKOPIKO: Dialect = Dialect {
        name: "pikopiko",
        case_insensitive: false,
        hash_sharp: false,
        spaced_args: false,
        octave_reversed: false,
        default_loop_count: None,
    };

    /// 一般的なMMLに近い、ゆるい方言。
    pub const CLASSIC: Dialect = Dialect {
        name: "classic",
        case_insensitive: true,
        hash_sharp: true,
        spaced_args: true,
        octave_reversed: false,
        default_loop_count: Some(2),
    };

    /// `classic` の `>` `<` を逆にしたもの（`<` で上がる方言向け）。
    pub const CLASSIC_REVERSED: Dialect = Dialect {
        name: "classic-reversed",
        octave_reversed: true,
        ..Dialect::CLASSIC
    };

    /// 内蔵の方言の一覧。
    pub const BUILTIN: &'static [Dialect] = &[
        Dialect::PIKOPIKO,
        Dialect::CLASSIC,
        Dialect::CLASSIC_REVERSED,
    ];

    /// 名前で内蔵の方言を探す。
    pub fn builtin(name: &str) -> Option<Dialect> {
        Dialect::BUILTIN.iter().copied().find(|d| d.name == name)
    }
}

impl Default for Dialect {
    fn default() -> Self {
        Dialect::PIKOPIKO
    }
}
