//! pikopiko コマンドラインツール。
//!
//! 終了コード: 0 = 成功、1 = MMLにエラーがある、2 = 使い方や入出力の誤り。
//!
//! 引数の解析と使い方（`--help`）・使い方の誤りは clap（形は `pikopiko_cli::args::Cli`）。その文と
//! 表示の文言は、このクレートの `locales/<言語>/cli.ftl`（英語と日本語。lingokit が検査して埋め込む）。
//! 診断・エラー・音源の説明は、`pikopiko_cli::text::Texts` で表示の言語の文を作る（`cli.ftl` に
//! 同じキーを書けば上書きできる。`to_string()` は既定の言語なので使わない）。
//! `--json` のキーと形は言語で変えない（`message` と説明だけが表示の言語）。
//!
//! このファイルは入口（引数の読み取り・値の確かめ・サブコマンドの振り分け）だけを持ち、
//! サブコマンドの中身は `commands`（サブコマンドごとのファイル）に置く。

use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::OnceLock;

use pikopiko::lang::Arg;
use pikopiko::report::{synth_catalog_with, BuildSizes, CheckReport};
use pikopiko::synth::Scope;
use pikopiko::{compile_with, CompileOptions, Diagnostic, Dialect, Severity};
use pikopiko_cli::args::{Cli, Command, Input};
use pikopiko_cli::inline::{parse_size, Inline};
use pikopiko_cli::text::Texts;

mod commands;

use commands::{
    build, check, dx7, fmt, info, library, library_check, play, render, synths, tone, ToneArgs,
    ToneReference,
};

/// 文言。言語は `main` の最初に一度だけ決める（`--lang`、環境変数、OS の言語設定の順。決め方は
/// `pikopiko_cli::text::requested`）。`main` を通らずに使われたときは `--lang` なしの決め方。
static I18N: OnceLock<Texts> = OnceLock::new();

fn i18n() -> &'static Texts {
    I18N.get_or_init(|| Texts::for_lang(pikopiko_cli::text::detect_lang()))
}

fn t(key: &str) -> String {
    i18n().tr(key)
}

fn ta(key: &str, args: &[(&str, Arg)]) -> String {
    i18n().tr_args(key, args)
}

/// エラーの型の文を、表示の言語で（`to_string()` は既定の言語なので使わない）。
fn err_text<E: pikopiko::text::Localized + ?Sized>(e: &E) -> String {
    i18n().error(e)
}

/// 利用者の音色集を読めなかった理由の文（表示の言語）。
fn tones_error_text(e: pikopiko_cli::tones::TonesError) -> String {
    use pikopiko_cli::tones::TonesError;
    match e {
        TonesError::Read(p, e) => ta(
            "cli-err-tones-read",
            &[
                ("path", p.display().to_string().into()),
                ("error", i18n().io_error(&e).into()),
            ],
        ),
        TonesError::BadToml(p) => ta(
            "cli-err-tones-toml",
            &[("path", p.display().to_string().into())],
        ),
        TonesError::Field(p, f) => ta(
            "cli-err-tones-field",
            &[
                ("path", p.display().to_string().into()),
                ("field", f.into()),
            ],
        ),
        TonesError::BadName(p, n) => ta(
            "cli-err-tones-name",
            &[("path", p.display().to_string().into()), ("name", n.into())],
        ),
    }
}

/// `--tones` と環境変数 `PIKOPIKO_TONES` の利用者の音色集を読む。組み込みと名前が重なるものは、
/// 組み込みが優先されて読めないことを知らせる。
fn load_user_libraries(
    args: &[String],
) -> Result<Vec<pikopiko::synth::tones::user::UserLibrary>, String> {
    use pikopiko_cli::tones::load_all;
    let env = std::env::var_os("PIKOPIKO_TONES");
    let libs = load_all(args, env.as_deref()).map_err(tones_error_text)?;
    for l in &libs {
        if l.clashes(pikopiko::synth::all()) {
            eprintln!(
                "{}",
                ta("cli-warn-tones-clash", &[("name", l.name.clone().into())])
            );
        }
    }
    Ok(libs)
}

/// `--synth-def` と環境変数 `PIKOPIKO_SYNTHS` の定義ファイルから派生音源を登録する。音源の一覧が
/// 使われはじめる前（`run` より前）に行う。
fn register_synth_defs(args: &[String]) -> Result<(), String> {
    let env = std::env::var_os("PIKOPIKO_SYNTHS");
    pikopiko_cli::synthdefs::register_all(args, env.as_deref()).map_err(|e| {
        let (key, vals) = e.parts(|io| i18n().io_error(io));
        let args: Vec<(&str, Arg)> = vals
            .iter()
            .map(|(k, v)| (*k, Arg::from(v.as_str())))
            .collect();
        ta(&format!("cli-err-synthdef-{key}"), &args)
    })
}

fn main() -> ExitCode {
    // 言語を先に決め、使い方と使い方の誤りもその言語で出す（誤りなら clap の側で終わる）
    let (cli, texts) = pikopiko_cli::args::parse::<Cli>(pikopiko_cli::args::command);
    let _ = I18N.set(texts);
    if let Err(msg) = register_synth_defs(&cli.synth_def) {
        eprintln!("pikopiko: {msg}");
        return ExitCode::from(2);
    }
    match run(cli.command) {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("pikopiko: {msg}");
            ExitCode::from(2)
        }
    }
}

/// サブコマンドに渡す設定（値は確かめたもの）。
struct Opts {
    file: Option<String>,
    json: bool,
    out: Option<String>,
    rate: u32,
    dialect: Dialect,
    /// `--tones`・`PIKOPIKO_TONES` で読んだ利用者の音色集。
    libs: Vec<pikopiko::synth::tones::user::UserLibrary>,
    track: Option<String>,
    from: Option<f64>,
    looping: bool,
    loops: Option<u32>,
    max_size: Option<usize>,
    /// `build` で、バイナリを文字列でも出す書き方（`--inline`）。
    inline: Option<Inline>,
    /// `play` の出力のバッファの大きさ（フレーム数）。`None` は OS の既定。
    /// 読むのは音声デバイスを開く `audio` 機能のときだけなので、機能がなければ持たない。
    #[cfg(feature = "audio")]
    buffer: Option<u32>,
    /// `render` で書き出す前にかける出力の EQ（`rate` で係数を作ったもの）。
    eq: Option<pikopiko::runtime::output::EqSettings>,
    /// `render` の最後にかけるフェードアウトの長さ（秒）。
    fade: Option<f64>,
    /// `render` で書き出す音の統合ラウドネスの目標（LUFS。`--lufs`）。
    lufs: Option<f64>,
    /// `render` がトラックごとの WAV を書くフォルダー。
    stems: Option<String>,
    /// `render` が区間ごとの数値（`report::song`）を出すか（`--report`。`json` なら JSON）。
    report: bool,
    /// `render` の VGM（`.vgm`）を gzip にするか（`--vgm-gzip`。`.vgz` の名前なら指定なしでも圧縮する）。
    #[cfg_attr(not(feature = "vgm"), allow(dead_code))]
    vgm_gzip: bool,
    /// `play` で、ファイルが変わったら読み込み直して鳴らし直すか（`--watch`）。
    watch: bool,
    /// `--watch` の見張りの間隔（ミリ秒）。
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    watch_interval: u64,
}

impl Opts {
    fn new(input: &Input) -> Result<Self, String> {
        Ok(Opts {
            file: Some(input.file.clone()),
            json: false,
            out: None,
            rate: 44_100,
            dialect: match input.dialect.as_deref() {
                Some(v) => parse_dialect(v)?,
                None => Dialect::PIKOPIKO,
            },
            libs: load_user_libraries(&input.tones)?,
            track: None,
            from: None,
            looping: false,
            loops: None,
            max_size: None,
            inline: None,
            #[cfg(feature = "audio")]
            buffer: None,
            eq: None,
            fade: None,
            lufs: None,
            stems: None,
            report: false,
            vgm_gzip: false,
            watch: false,
            watch_interval: 250,
        })
    }
}

fn parse_dialect(v: &str) -> Result<Dialect, String> {
    Dialect::builtin(v).ok_or_else(|| {
        let names: Vec<&str> = Dialect::BUILTIN.iter().map(|d| d.name).collect();
        ta(
            "cli-err-unknown-dialect",
            &[("name", v.into()), ("names", names.join(", ").into())],
        )
    })
}

/// 範囲つきの整数（`--loops`・`--buffer`・`--rate`）。範囲の外や読めない値は `key` の文の誤り。
fn parse_in<T: std::str::FromStr + PartialOrd>(
    v: Option<&str>,
    range: std::ops::RangeInclusive<T>,
    key: &str,
) -> Result<Option<T>, String> {
    v.map(|v| {
        v.parse()
            .ok()
            .filter(|n| range.contains(n))
            .ok_or_else(|| t(key))
    })
    .transpose()
}

/// `--eq` の文字を係数にする（書き方は `pikopiko_cli::eq`）。
fn parse_eq(text: &str, rate: u32) -> Result<pikopiko::runtime::output::EqSettings, String> {
    use pikopiko_cli::eq::{self, EqTextError};
    eq::parse(text, rate).map_err(|e| match e {
        EqTextError::Item(item) => ta(
            "cli-err-eq-item",
            &[("item", item.into()), ("names", eq::names().into())],
        ),
        EqTextError::TooMany => ta(
            "cli-err-eq-too-many",
            &[(
                "max",
                pikopiko::runtime::output::MAX_BANDS.to_string().into(),
            )],
        ),
    })
}

/// `90`、`1:30`、`1:30.5`、`0.5` を秒にする。
fn parse_time(s: &str) -> Option<f64> {
    let (m, sec) = match s.split_once(':') {
        Some((m, sec)) => (m.parse::<u32>().ok()?, sec),
        None => (0, s),
    };
    let sec: f64 = sec.parse().ok()?;
    if !sec.is_finite() || sec < 0.0 || (s.contains(':') && sec >= 60.0) {
        return None;
    }
    Some(m as f64 * 60.0 + sec)
}

fn read_source(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut s = String::new();
        std::io::stdin().read_to_string(&mut s).map_err(|e| {
            ta(
                "cli-err-read-stdin",
                &[("error", i18n().io_error(&e).into())],
            )
        })?;
        Ok(s)
    } else {
        std::fs::read_to_string(path).map_err(|e| {
            ta(
                "cli-err-read-file",
                &[("path", path.into()), ("error", i18n().io_error(&e).into())],
            )
        })
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    /// 曲を読むサブコマンド。
    enum Kind {
        Check,
        Info,
        Render,
        Build,
        Play,
    }
    let (kind, o, input) = match command {
        Command::Spec => {
            // 文法仕様も表示の言語に合わせる（日本語版が正本、ほかの言語では英語版）
            print!("{}", pikopiko::spec_for(i18n().lang()));
            return Ok(ExitCode::SUCCESS);
        }
        Command::Synths { json } => {
            synths(json);
            return Ok(ExitCode::SUCCESS);
        }
        Command::Library {
            library: name,
            json,
            tones,
            check,
        } => {
            if let Some(dir) = check {
                let lib = pikopiko_cli::tones::load_dir(std::path::Path::new(&dir))
                    .map_err(tones_error_text)?;
                return library_check(&lib, json);
            }
            let libs = load_user_libraries(&tones)?;
            library(name.as_deref(), json, &libs)?;
            return Ok(ExitCode::SUCCESS);
        }
        Command::Dx7 {
            file,
            voice,
            list,
            name,
        } => {
            dx7(&file, voice.as_deref(), list, name.as_deref())?;
            return Ok(ExitCode::SUCCESS);
        }
        Command::Tone {
            category,
            file,
            synth,
            output,
            json,
            alias,
            reference,
            ref_from,
            ref_to,
            ref_release,
            ref_note,
        } => {
            let src = file.as_deref().map(read_source).transpose()?;
            let secs = |v: Option<String>| -> Result<Option<f64>, String> {
                v.map(|v| {
                    parse_time(&v)
                        .ok_or_else(|| ta("cli-err-ref-seconds", &[("value", v.as_str().into())]))
                })
                .transpose()
            };
            let reference = match reference {
                Some(path) => Some(ToneReference {
                    path,
                    cut: pikopiko_cli::reference::Cut {
                        from: secs(ref_from)?,
                        to: secs(ref_to)?,
                        release: secs(ref_release)?,
                        note: ref_note,
                    },
                }),
                None => None,
            };
            return tone(ToneArgs {
                category: &category,
                src: src.as_deref(),
                synth: synth.as_deref(),
                out: output.as_deref(),
                json,
                alias,
                reference,
            });
        }
        Command::Fmt {
            input,
            write,
            check,
            width,
            normalize,
        } => {
            let width = parse_in(width.as_deref(), 0..=1000, "cli-err-fmt-width-range")?
                .map_or(100, |w| w as usize);
            if write && input.file == "-" {
                return Err(t("cli-err-fmt-stdin-write"));
            }
            let o = Opts::new(&input)?;
            let src = read_source(&input.file)?;
            return fmt(&src, &input.file, &o, width, normalize, write, check);
        }
        Command::Check { input, json } => {
            let o = Opts {
                json,
                ..Opts::new(&input)?
            };
            (Kind::Check, o, input)
        }
        Command::Info { input, json } => {
            let o = Opts {
                json,
                ..Opts::new(&input)?
            };
            (Kind::Info, o, input)
        }
        Command::Render {
            input,
            output,
            rate,
            loops,
            eq,
            fade,
            lufs,
            stems,
            report,
            json,
            vgm_gzip,
        } => {
            let rate =
                parse_in(rate.as_deref(), 8_000..=192_000, "cli-err-rate-range")?.unwrap_or(44_100);
            let o = Opts {
                out: Some(output),
                rate,
                loops: parse_in(loops.as_deref(), 1..=1000, "cli-err-loops-range")?,
                eq: eq.as_deref().map(|e| parse_eq(e, rate)).transpose()?,
                fade: fade
                    .as_deref()
                    .map(|v| {
                        v.parse::<f64>()
                            .ok()
                            .filter(|s| (0.1..=60.0).contains(s))
                            .ok_or_else(|| t("cli-err-fade-range"))
                    })
                    .transpose()?,
                lufs: lufs
                    .as_deref()
                    .map(|v| {
                        v.parse::<f64>()
                            .ok()
                            .filter(|l| (-40.0..=-5.0).contains(l))
                            .ok_or_else(|| t("cli-err-lufs-range"))
                    })
                    .transpose()?,
                stems,
                report,
                json,
                vgm_gzip,
                ..Opts::new(&input)?
            };
            (Kind::Render, o, input)
        }
        Command::Build {
            input,
            output,
            json,
            max_size,
            inline,
        } => {
            let inline = match inline {
                Some(v) => Some(Inline::from_name(&v).ok_or_else(|| {
                    ta(
                        "cli-err-bad-inline",
                        &[
                            ("value", v.as_str().into()),
                            ("names", pikopiko_cli::inline::NAMES.join(", ").into()),
                        ],
                    )
                })?),
                None => None,
            };
            let max_size = match max_size {
                Some(v) => Some(
                    parse_size(&v)
                        .ok_or_else(|| ta("cli-err-bad-size", &[("value", v.as_str().into())]))?,
                ),
                None => None,
            };
            let o = Opts {
                out: Some(output),
                json,
                max_size,
                inline,
                ..Opts::new(&input)?
            };
            (Kind::Build, o, input)
        }
        Command::Play {
            input,
            track,
            from,
            looping,
            loops,
            buffer,
            watch,
            watch_interval,
        } => {
            let from = match from {
                Some(v) => Some(
                    parse_time(&v)
                        .ok_or_else(|| ta("cli-err-bad-time", &[("value", v.as_str().into())]))?,
                ),
                None => None,
            };
            // 機能がなくても範囲の誤りは同じように知らせる（値は使わない）
            #[cfg_attr(not(feature = "audio"), allow(unused_variables))]
            let buffer = parse_in(buffer.as_deref(), 16..=16_384, "cli-err-buffer-range")?;
            let watch_interval = parse_in(
                watch_interval.as_deref(),
                50..=5_000,
                "cli-err-watch-interval-range",
            )?
            .unwrap_or(250);
            if watch && input.file == "-" {
                return Err(t("cli-err-watch-stdin"));
            }
            let o = Opts {
                track,
                from,
                watch,
                watch_interval,
                looping,
                loops: parse_in(loops.as_deref(), 1..=1000, "cli-err-loops-range")?,
                #[cfg(feature = "audio")]
                buffer,
                ..Opts::new(&input)?
            };
            (Kind::Play, o, input)
        }
    };
    let path = input.file;
    let src = read_source(&path)?;
    match kind {
        Kind::Check => Ok(check(&src, &path, &o)),
        Kind::Info => info(&src, &path, &o),
        Kind::Render => render(&src, &path, &o),
        Kind::Build => build(&src, &path, &o),
        Kind::Play => play(&src, &path, &o),
    }
}

#[cfg(test)]
mod time_tests {
    use super::{parse_size, parse_time};

    #[test]
    fn sizes() {
        assert_eq!(parse_size("4096"), Some(4096));
        assert_eq!(parse_size("16k"), Some(16384));
        assert_eq!(parse_size("2K"), Some(2048));
        assert_eq!(parse_size("0"), None);
        assert_eq!(parse_size("k"), None);
        assert_eq!(parse_size("-1"), None);
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("90"), Some(90.0));
        assert_eq!(parse_time("1:30"), Some(90.0));
        assert_eq!(parse_time("1:30.5"), Some(90.5));
        assert_eq!(parse_time("0.25"), Some(0.25));
        assert_eq!(parse_time("1:60"), None);
        assert_eq!(parse_time("-1"), None);
        assert_eq!(parse_time("x"), None);
    }
}
