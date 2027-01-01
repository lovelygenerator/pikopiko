//! バイナリを文字列にする（`build --inline`・MCP `build_mml` の `inline`）。
//!
//! イベント列バイナリをそのまま返せない場所（AI との会話、ゲームのソースへの貼り付け）のために、
//! 3 つの書き方を用意する：`hex`（小文字の 16 進）、`base64`、`rust`（`pub static SONG: [u8; N]`。
//! 1 行 16 バイト）。どれも同じバイト列を表し、入れ替えても意味は変わらない。

/// 文字列にする書き方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Inline {
    Hex,
    Base64,
    Rust,
}

/// 使える書き方の名前（指定の文字列）。
pub const NAMES: [&str; 3] = ["hex", "base64", "rust"];

impl Inline {
    /// 名前（`hex`・`base64`・`rust`）から。
    pub fn from_name(name: &str) -> Option<Inline> {
        match name {
            "hex" => Some(Inline::Hex),
            "base64" => Some(Inline::Base64),
            "rust" => Some(Inline::Rust),
            _ => None,
        }
    }

    /// 書き方の名前。
    pub fn name(self) -> &'static str {
        match self {
            Inline::Hex => "hex",
            Inline::Base64 => "base64",
            Inline::Rust => "rust",
        }
    }

    /// `bytes` をこの書き方の文字列にする。
    pub fn render(self, bytes: &[u8]) -> String {
        match self {
            Inline::Hex => hex(bytes),
            Inline::Base64 => base64(bytes),
            Inline::Rust => rust(bytes),
        }
    }
}

/// バイト数（`4096`、`16k` = 16384）。1 以上。
pub fn parse_size(s: &str) -> Option<usize> {
    let (num, mul) = match s.strip_suffix(['k', 'K']) {
        Some(n) => (n, 1024),
        None => (s, 1),
    };
    let n: usize = num.parse().ok()?;
    n.checked_mul(mul).filter(|&n| n > 0)
}

/// 小文字の 16 進。
pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

/// 標準の Base64（`=` で埋める）。
pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Rust のソース `pub static SONG: [u8; N] = [ … ];`（1 行 16 バイト、末尾に改行）。
pub fn rust(data: &[u8]) -> String {
    let mut s = format!("pub static SONG: [u8; {}] = [\n", data.len());
    for line in data.chunks(16) {
        s.push_str("   ");
        for b in line {
            s.push_str(&format!(" 0x{b:02x},"));
        }
        s.push('\n');
    }
    s.push_str("];\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_known_values() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(
            rust(&[1, 2]),
            "pub static SONG: [u8; 2] = [\n    0x01, 0x02,\n];\n"
        );
        assert_eq!(rust(&[0; 17]).lines().count(), 2 + 2);
    }

    #[test]
    fn names_round_trip() {
        for n in NAMES {
            assert_eq!(Inline::from_name(n).unwrap().name(), n);
        }
        assert!(Inline::from_name("octal").is_none());
    }

    #[test]
    fn sizes() {
        assert_eq!(parse_size("4096"), Some(4096));
        assert_eq!(parse_size("16k"), Some(16384));
        assert_eq!(parse_size("2K"), Some(2048));
        assert_eq!(parse_size("0"), None);
        assert_eq!(parse_size("k"), None);
        assert_eq!(parse_size("-1"), None);
    }
}
