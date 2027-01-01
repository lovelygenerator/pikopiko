//! ライブラリの誤りの種類が、どれも実行ファイルの文（`.ftl` のキー）を持つことを確かめるテスト。
//!
//! 何のためにあるか：誤りの型は `#[non_exhaustive]` なので、実行ファイル（`pikopiko`・`pikopiko-lsp`。
//! ライブラリとは別のクレート）は種類で `match` せず、型の `parts`・`key` が返すキーに前置きを付けて文を引く。
//! MCP サーバー（ライブラリの中の `mcp`）も同じ形で引く（`mcp-tool-`・`mcp-tool-ref-`・`mcp-tool-bad-`・`mcp-err-` の
//! 前置き）。
//! 例外は `render_mml` の EQ の誤りで、キーの名前が型の返すキーと合わない（`mcp-tool-bad-eq`）ので種類で
//! 選ぶ（同じクレートの中の `match` なので、種類を足せばコンパイルで知らせる）。種類を足したときは `parts` の
//! `match` がコンパイルで知らせるが、文の書き忘れは知らせないので、ここで全部の種類のキーが全部の言語の
//! `.ftl` にあるかを見る。
//!
//! 種類の一覧（`*_samples`）は、同じクレートの中の網羅した `match`（`witness`）で守る：種類を足すと
//! `witness` がコンパイルで止まり、一覧に足すことを思い出させる。

/// 言語ごとの `cli.ftl`・`mcp.ftl`・`lsp.ftl`。
const FILES: [(&str, &str, &str, &str); 2] = [
    (
        "en",
        include_str!("../locales/en/cli.ftl"),
        include_str!("../locales/en/mcp.ftl"),
        include_str!("../locales/en/lsp.ftl"),
    ),
    (
        "ja",
        include_str!("../locales/ja/cli.ftl"),
        include_str!("../locales/ja/mcp.ftl"),
        include_str!("../locales/ja/lsp.ftl"),
    ),
];

/// どの実行ファイルの文か（機能を外したビルドでは使わないものがある）。
#[derive(Clone, Copy)]
#[cfg_attr(not(feature = "defs"), allow(dead_code))]
enum Bin {
    Cli,
    Mcp,
    Lsp,
}

/// `key` が全部の言語のその実行ファイルの `.ftl` にあるか（ないものを返す）。
fn missing(bin: Bin, key: &str) -> Vec<String> {
    FILES
        .iter()
        .filter(|(_, cli, mcp, lsp)| {
            let text = match bin {
                Bin::Cli => cli,
                Bin::Mcp => mcp,
                Bin::Lsp => lsp,
            };
            !text
                .lines()
                .any(|l| l.split_once(" =").is_some_and(|(k, _)| k.trim() == key))
        })
        .map(|(lang, ..)| format!("{lang}: {key}"))
        .collect()
}

/// 全部のキーを確かめ、ないものをまとめて報告する。
fn check(keys: impl IntoIterator<Item = (Bin, String)>) {
    let gone: Vec<String> = keys.into_iter().flat_map(|(b, k)| missing(b, &k)).collect();
    assert!(gone.is_empty(), "文のない誤りの種類：{gone:?}");
}

fn eq_samples() -> Vec<crate::eq::EqTextError> {
    use crate::eq::EqTextError;
    fn witness(e: &EqTextError) {
        match e {
            EqTextError::Item(_) | EqTextError::TooMany => {}
        }
    }
    let v = vec![EqTextError::Item("x".into()), EqTextError::TooMany];
    v.iter().for_each(witness);
    v
}

fn encode_samples() -> Vec<crate::audio_file::EncodeError> {
    use crate::audio_file::EncodeError;
    fn witness(e: &EncodeError) {
        match e {
            EncodeError::Mp3Unavailable | EncodeError::Mp3Failed => {}
        }
    }
    let v = vec![EncodeError::Mp3Unavailable, EncodeError::Mp3Failed];
    v.iter().for_each(witness);
    v
}

fn reference_samples() -> Vec<crate::reference::ReferenceError> {
    use crate::reference::{ReferenceError, WavError};
    fn witness(e: &ReferenceError) {
        match e {
            ReferenceError::Wav(WavError::NotWav)
            | ReferenceError::Wav(WavError::Truncated)
            | ReferenceError::Wav(WavError::Unsupported { .. })
            | ReferenceError::BadNote(_)
            | ReferenceError::BadRange => {}
        }
    }
    let v = vec![
        ReferenceError::Wav(WavError::NotWav),
        ReferenceError::Wav(WavError::Truncated),
        ReferenceError::Wav(WavError::Unsupported { format: 2, bits: 4 }),
        ReferenceError::BadNote("x".into()),
        ReferenceError::BadRange,
    ];
    v.iter().for_each(witness);
    v
}

#[cfg(any(feature = "cli", feature = "mcp"))]
fn audition_samples() -> Vec<crate::options::AuditionOptionError> {
    use crate::options::AuditionOptionError;
    fn witness(e: &AuditionOptionError) {
        match e {
            AuditionOptionError::Track(_) | AuditionOptionError::Octave(_) => {}
        }
    }
    let v = vec![
        AuditionOptionError::Track("x".into()),
        AuditionOptionError::Octave("x".into()),
    ];
    v.iter().for_each(witness);
    v
}

#[test]
fn cli_only_errors_have_texts() {
    let mut keys = Vec::new();
    for e in eq_samples() {
        keys.push((Bin::Cli, format!("cli-err-eq-{}", e.parts().0)));
    }
    for e in encode_samples() {
        keys.push((Bin::Cli, format!("cli-err-{}", e.key())));
    }
    for e in reference_samples() {
        keys.push((Bin::Cli, format!("cli-err-ref-{}", e.parts().0)));
    }
    #[cfg(any(feature = "cli", feature = "mcp"))]
    for e in audition_samples() {
        keys.push((Bin::Cli, format!("cli-err-tone-{}", e.parts().0)));
    }
    check(keys);
}

/// MCP の `measure_tone` の書き出し（`mcp-tool-` + `key`）・参照音（`mcp-tool-ref-` + `parts` のキー）・
/// 試聴の設定（`mcp-tool-bad-` + `parts` のキー）の誤り。
#[test]
fn mcp_tool_errors_have_texts() {
    let mut keys = Vec::new();
    for e in encode_samples() {
        keys.push((Bin::Mcp, format!("mcp-tool-{}", e.key())));
    }
    for e in reference_samples() {
        keys.push((Bin::Mcp, format!("mcp-tool-ref-{}", e.parts().0)));
    }
    #[cfg(any(feature = "cli", feature = "mcp"))]
    for e in audition_samples() {
        keys.push((Bin::Mcp, format!("mcp-tool-bad-{}", e.parts().0)));
    }
    check(keys);
}

#[cfg(feature = "defs")]
fn tones_samples() -> Vec<crate::tones::TonesError> {
    use crate::tones::TonesError;
    use std::path::PathBuf;
    fn witness(e: &TonesError) {
        match e {
            TonesError::Read(..)
            | TonesError::BadToml(_)
            | TonesError::Field(..)
            | TonesError::BadName(..) => {}
        }
    }
    let p = PathBuf::from("x");
    let v = vec![
        TonesError::Read(p.clone(), std::io::Error::other("x")),
        TonesError::BadToml(p.clone()),
        TonesError::Field(p.clone(), "f"),
        TonesError::BadName(p, "n".into()),
    ];
    v.iter().for_each(witness);
    v
}

/// 派生音源の定義の誤り。`Derive` の文は本体の文の表の `DeriveError` の文を差し込むので、種類は 1 つで足りる
/// （`DeriveError` の文は本体の `error_texts` のテストが見る）。
#[cfg(feature = "defs")]
fn synthdef_samples() -> Vec<crate::synthdefs::SynthDefsError> {
    use crate::synthdefs::SynthDefsError;
    use pikopiko::synth::derived::DeriveError;
    use std::path::PathBuf;
    fn witness(e: &SynthDefsError) {
        match e {
            SynthDefsError::Read(..)
            | SynthDefsError::BadToml(_)
            | SynthDefsError::Field(..)
            | SynthDefsError::Derive(..) => {}
        }
    }
    let p = PathBuf::from("x");
    let v = vec![
        SynthDefsError::Read(p.clone(), std::io::Error::other("x")),
        SynthDefsError::BadToml(p.clone()),
        SynthDefsError::Field(p.clone(), "f"),
        SynthDefsError::Derive(p, "n".into(), DeriveError::TooLate),
    ];
    v.iter().for_each(witness);
    v
}

#[cfg(feature = "defs")]
#[test]
fn shared_errors_have_texts_in_every_binary() {
    let io = |e: &std::io::Error| e.kind().to_string();
    let mut keys = Vec::new();
    for e in tones_samples() {
        let k = e.parts(io).0;
        for (b, pre) in [(Bin::Cli, "cli"), (Bin::Mcp, "mcp"), (Bin::Lsp, "lsp")] {
            keys.push((b, format!("{pre}-err-tones-{k}")));
        }
    }
    let derive = |d: &pikopiko::synth::derived::DeriveError| d.to_string();
    let suffixes: Vec<&str> = synthdef_samples()
        .iter()
        .map(|e| e.parts(io, derive).0)
        .collect();
    for k in suffixes {
        for (b, pre) in [(Bin::Cli, "cli"), (Bin::Mcp, "mcp"), (Bin::Lsp, "lsp")] {
            keys.push((b, format!("{pre}-err-synthdef-{k}")));
        }
    }
    check(keys);
}

#[cfg(feature = "mcp-http")]
#[test]
fn http_errors_have_texts() {
    use crate::mcp::http::HttpOptionsError;
    fn witness(e: &HttpOptionsError) {
        match e {
            HttpOptionsError::TokenRequired
            | HttpOptionsError::EmptyToken
            | HttpOptionsError::BadConcurrency => {}
        }
    }
    let v = [
        HttpOptionsError::TokenRequired,
        HttpOptionsError::EmptyToken,
        HttpOptionsError::BadConcurrency,
    ];
    v.iter().for_each(witness);
    check(v.iter().map(|e| (Bin::Mcp, format!("mcp-err-{}", e.key()))));
}
