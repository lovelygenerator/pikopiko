//! `pikopiko-lsp`：pikopiko の言語サーバー（LSP、標準入出力）。
//!
//! 標準出力はプロトコルだけに使う。メッセージは標準エラー出力へ出す。
//! 終了コード: 0 = 正常終了、2 = 使い方の誤り、1 = 実行中のエラー。
//!
//! 引数は少ない（`--stdio`・`--lang`・`--tones`・`--synth-def`・`--help`・`--version`）ので、clap を使わずに読む（`lsp` 機能を
//! コマンドラインの部品に依存させないため）。文言はこのクレートの `locales/<言語>/lsp.ftl`。

use std::process::ExitCode;

use pikopiko::lang::Arg;
use pikopiko::synth::tones::user::UserLibrary;
use pikopiko_cli::lsp::{serve_stdio, Config};
use pikopiko_cli::text::{detect_lang, parse_lang, supported_list, Texts};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = parse(&args);
    // 文の言語：`--lang` の値が正しければそれ（誤りの文も使い方もその言語）、なければ環境変数・OS の言語
    let texts = Texts::for_lang(parsed.lang.unwrap_or_else(detect_lang));
    if let Some(e) = parsed.error {
        let msg = match e {
            ArgError::Unknown(arg) => {
                texts.tr_args("lsp-err-unknown-arg", &[("arg", Arg::from(arg))])
            }
            ArgError::MissingValue(opt) => {
                texts.tr_args("lsp-err-missing-value", &[("option", Arg::from(opt))])
            }
            ArgError::BadLang(value) => texts.tr_args(
                "lsp-err-bad-lang",
                &[
                    ("value", Arg::from(value)),
                    ("langs", supported_list().into()),
                ],
            ),
        };
        eprintln!("pikopiko-lsp: {msg}");
        return ExitCode::from(2);
    }
    match parsed.action {
        Action::Help => println!("{}", texts.tr("lsp-help")),
        Action::Version => println!("pikopiko-lsp {}", env!("CARGO_PKG_VERSION")),
        Action::Serve => {
            // 派生音源は、音源の一覧が使われはじめる前（サーバーを始める前）に登録する
            let tones = match load_defs(&parsed, &texts) {
                Ok(t) => t,
                Err(msg) => {
                    eprintln!("pikopiko-lsp: {msg}");
                    return ExitCode::from(2);
                }
            };
            let tone_dirs = pikopiko_cli::tones::resolve_dirs(
                &parsed.tones,
                std::env::var_os("PIKOPIKO_TONES").as_deref(),
            );
            let config = Config {
                lang: parsed.lang,
                tones,
                tone_dirs,
            };
            if let Err(e) = serve_stdio(config) {
                let detail = match e.downcast_ref::<std::io::Error>() {
                    Some(io) => texts.io_error(io),
                    None => e.to_string(),
                };
                eprintln!(
                    "pikopiko-lsp: {}",
                    texts.tr_args("lsp-err-serve", &[("error", detail.into())])
                );
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}

/// 引数を読んだ結果。
struct Parsed<'a> {
    action: Action,
    /// 正しい `--lang` の値（最後のもの）。
    lang: Option<&'static str>,
    /// `--tones` で渡した音色集のフォルダー（順に）。
    tones: Vec<String>,
    /// `--synth-def` で渡した定義ファイル（順に）。
    synth_defs: Vec<String>,
    /// 最初の誤り（文は言語が決まってから作る）。
    error: Option<ArgError<'a>>,
}

enum Action {
    Serve,
    Help,
    Version,
}

enum ArgError<'a> {
    Unknown(&'a str),
    BadLang(&'a str),
    /// 値が要るオプションに値がない。
    MissingValue(&'static str),
}

/// 引数を 1 回だけ読む。`--help`・`--version` は、ほかの引数（`--lang`）を読み終えてから表示する。
fn parse(args: &[String]) -> Parsed<'_> {
    let mut p = Parsed {
        action: Action::Serve,
        lang: None,
        tones: Vec::new(),
        synth_defs: Vec::new(),
        error: None,
    };
    let mut it = args.iter().map(String::as_str);
    while let Some(a) = it.next() {
        let value = match a {
            "--stdio" => continue,
            "-h" | "--help" => {
                p.action = Action::Help;
                continue;
            }
            "-V" | "--version" => {
                p.action = Action::Version;
                continue;
            }
            "--tones" | "--synth-def" => {
                let name = if a == "--tones" {
                    "--tones"
                } else {
                    "--synth-def"
                };
                match it.next() {
                    Some(v) => p.push_path(name, v),
                    None => {
                        p.error.get_or_insert(ArgError::MissingValue(name));
                    }
                }
                continue;
            }
            "--lang" => it.next().unwrap_or(""),
            other => {
                if let Some(v) = other.strip_prefix("--tones=") {
                    p.push_path("--tones", v);
                    continue;
                }
                if let Some(v) = other.strip_prefix("--synth-def=") {
                    p.push_path("--synth-def", v);
                    continue;
                }
                match other.strip_prefix("--lang=") {
                    Some(v) => v,
                    None => {
                        p.error.get_or_insert(ArgError::Unknown(other));
                        continue;
                    }
                }
            }
        };
        match parse_lang(value) {
            Ok(lang) => p.lang = Some(lang),
            Err(_) => {
                p.error.get_or_insert(ArgError::BadLang(value));
            }
        }
    }
    p
}

impl Parsed<'_> {
    fn push_path(&mut self, option: &str, value: &str) {
        if option == "--tones" {
            self.tones.push(value.to_string());
        } else {
            self.synth_defs.push(value.to_string());
        }
    }
}

/// `--synth-def`・`PIKOPIKO_SYNTHS` の定義ファイルを登録し、`--tones`・`PIKOPIKO_TONES` の音色集を
/// 読む。読めなければ、表示の言語の文（終了コード 2）。音色集が組み込みと名前が重なるときは、
/// 組み込みが優先されることを標準エラー出力で知らせる。
fn load_defs(parsed: &Parsed<'_>, texts: &Texts) -> Result<Vec<UserLibrary>, String> {
    let synths_env = std::env::var_os("PIKOPIKO_SYNTHS");
    pikopiko_cli::synthdefs::register_all(&parsed.synth_defs, synths_env.as_deref()).map_err(
        |e| {
            let (key, vals) = e.parts(|io| texts.io_error(io));
            let args: Vec<(&str, Arg)> = vals
                .iter()
                .map(|(k, v)| (*k, Arg::from(v.as_str())))
                .collect();
            texts.tr_args(&format!("lsp-err-synthdef-{key}"), &args)
        },
    )?;
    let env = std::env::var_os("PIKOPIKO_TONES");
    let libs = pikopiko_cli::tones::load_all(&parsed.tones, env.as_deref()).map_err(|e| {
        use pikopiko_cli::tones::TonesError;
        let path = |p: &std::path::Path| Arg::from(p.display().to_string());
        match e {
            TonesError::Read(p, e) => texts.tr_args(
                "lsp-err-tones-read",
                &[("path", path(&p)), ("error", texts.io_error(&e).into())],
            ),
            TonesError::BadToml(p) => texts.tr_args("lsp-err-tones-toml", &[("path", path(&p))]),
            TonesError::Field(p, f) => texts.tr_args(
                "lsp-err-tones-field",
                &[("path", path(&p)), ("field", f.into())],
            ),
            TonesError::BadName(p, n) => texts.tr_args(
                "lsp-err-tones-name",
                &[("path", path(&p)), ("name", n.into())],
            ),
        }
    })?;
    for l in &libs {
        if l.clashes(pikopiko::synth::all()) {
            eprintln!(
                "pikopiko-lsp: {}",
                texts.tr_args("lsp-warn-tones-clash", &[("name", l.name.clone().into())])
            );
        }
    }
    Ok(libs)
}
