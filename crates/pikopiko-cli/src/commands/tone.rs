//! `tone`：1 つの音色を、種類（`lead`・`pad` など）ごとに決めた試聴フレーズで鳴らして測り、
//! 目安から外れた項目と、目安の音量にそろえるための倍率を出す。
//!
//! 音色をまとめて調整するときや、AI が作った音色を確かめるときに、聴かずに数値で並べるための
//! コマンド。測り方と目安は `pikopiko::report::tone`（MCP の `measure_tone` と同じ）。
//! `-o` で、測るために鳴らした音を WAV に書き出せる（人が聴いて確かめる用）。名前が `.mp3` で
//! 終われば MP3（`pikopiko_cli::audio_file`。WAV を読めない再生アプリでも聴けるように）。
//!
//! 同じ種類の音色集の音色とプリセットのうち近いものも出し、似すぎ（`report::tone::TOO_CLOSE`）なら
//! 知らせる（終了コードは変えない）。
//!
//! 音色のファイルの最後の行に `@n %…` の並び（`$名前 = …` のマクロの行でもよい）を書く。その前に、
//! 音色が使う定義（`@env 名前 = …` など。`basic`・AY の音色は定義を名前で呼ぶ）や `#include` の行を
//! 置ける。`pcm` の録音を選ぶ `#sample` の行も置ける（パスは音色のファイルのフォルダーから。
//! 組み込みのドラムキット `"@pcm/kick"` はファイルなしで読める）。音色集の音色は `$名前` だけでよい
//! （読み込みの行は足す。`synth::tones::includes_for`）。空の行・`;` で始まる行・`#include`・`#sample`
//! 以外の `#` で始まる行（`#synth` は `--synth` で選ぶ）は飛ばす。
//!
//! 時間の動き・クリックも出す。`--alias` で折り返し雑音も測る（試聴を 4 倍のレートでも鳴らすので重い）。
//!
//! 試聴はトラック A で鳴らす（音色集の音色を名前だけで測るときは、その音色のトラックと高さ）。
//! `--track`（`D` など）・`--octave`（-4〜4）で選べる：チップの音源のノイズはトラック D でしか鳴らず、
//! `sn76489` は o2a より低い音が出ないため。
//!
//! `--ref` で参照音（WAV）を渡すと、同じ物差しで測って比べる（`pikopiko::report::tone::compare`）：
//! 表に「参照」「差」の列を足し、距離と違いの大きい項目、帯域ごとの差を出す。参照音の切り出しは
//! `--ref-from`・`--ref-to`・`--ref-release`（秒）と基音 `--ref-note`（`pikopiko_cli::reference`）。
//! 音色のファイルを渡さず `--ref` だけなら、参照音だけを測る。

use super::*;
use pikopiko::report::tone::{self, AuditionOptions, Category, ToneMetrics};
use pikopiko_cli::reference::{self, Cut};

/// 試聴の音を書き出すサンプルレート。
const RATE: u32 = 44_100;
/// 近い音色をいくつまで出すか。
const SIMILAR: usize = 3;
/// 参照音と比べたとき、違いの大きい項目をいくつまで出すか。
const TOP_DIFFS: usize = 5;

/// `tone` の引数（`main.rs` で読んだもの）。
pub(crate) struct ToneArgs<'a> {
    pub category: &'a str,
    /// 音色のファイルの中身（`None` なら参照音だけを測る）。
    pub src: Option<&'a str>,
    /// 音色のファイルのパス（`#sample` の録音をそのフォルダーから読む。標準入力なら今いるフォルダー）。
    pub file: Option<&'a str>,
    pub synth: Option<&'a str>,
    pub out: Option<&'a str>,
    pub json: bool,
    pub alias: bool,
    /// 試聴を鳴らすトラック（`--track`。`None` なら A か、音色集の音色のトラック）。
    pub track: Option<&'a str>,
    /// 試聴フレーズをずらすオクターブ（`--octave`。`None` なら 0 か、音色集の音色の値）。
    pub octave: Option<&'a str>,
    pub reference: Option<ToneReference>,
}

/// `--ref` の参照音と切り出し方。
pub(crate) struct ToneReference {
    pub path: String,
    pub cut: Cut,
}

pub(crate) fn tone(args: ToneArgs<'_>) -> Result<ExitCode, String> {
    let category = args.category;
    let Some(cat) = Category::from_name(category) else {
        let names: Vec<&str> = tone::ALL.iter().map(|c| c.name()).collect();
        return Err(ta(
            "cli-err-unknown-category",
            &[
                ("name", category.into()),
                ("names", names.join(", ").into()),
            ],
        ));
    };
    // 参照音を先に読む（読めなければ、音色を鳴らす前に止める）
    let reference = match &args.reference {
        Some(r) => Some((r.path.as_str(), read_reference(r)?)),
        None => None,
    };
    let Some(src) = args.src else {
        // 参照音だけを測る
        let Some((path, m)) = reference else {
            return Err(t("cli-err-tone-nothing"));
        };
        if args.json {
            let v = serde_json::json!({ "reference": m });
            println!("{}", serde_json::to_string_pretty(&v).map_err(json_error)?);
            return Ok(ExitCode::SUCCESS);
        }
        println!(
            "{}",
            ta("cli-tone-reference-header", &[("path", path.into())])
        );
        print_rows(&m, None);
        return Ok(ExitCode::SUCCESS);
    };
    let timbre: Vec<&str> = src
        .lines()
        .map(str::trim)
        .filter(|l| {
            !l.is_empty()
                && !l.starts_with(';')
                && (!l.starts_with('#') || l.starts_with("#include") || l.starts_with("#sample"))
        })
        .collect();
    let timbre = timbre.join("\n");
    let synth = args.synth.unwrap_or("va");
    let spec = pikopiko::synth::find(pikopiko::synth::all(), synth);
    let options = audition_options(spec, &timbre, &args)?;
    let mml = match spec {
        Some(spec) => pikopiko::synth::tones::audition_mml_for_with(spec, cat, &timbre, &options),
        None => tone::audition_mml_with(cat, synth, &timbre, &options),
    };
    // `#sample` の録音は音色のファイルのフォルダーから（標準入力なら今いるフォルダーから）読む
    let files = match args.file {
        Some(p) if p != "-" => pikopiko::compiler::include::Files::beside(p),
        _ => pikopiko::compiler::include::Files::new("."),
    };
    let opts = pikopiko::CompileOptions::default()
        .with_synths(pikopiko::synth::all())
        .with_include(Some(&files));
    let (song, diags) = pikopiko::compile_with(&mml, &opts);
    let Some(song) = song else {
        print_diagnostics(&mml, "<tone>", &diags);
        return Ok(ExitCode::from(1));
    };
    let mut report = tone::report_with(cat, &song, mml, RATE, options);
    if let Some(spec) = spec {
        pikopiko::synth::tones::compare(&mut report, spec, RATE, SIMILAR);
    }
    if let Some(path) = args.out {
        use pikopiko_cli::audio_file::{encode, AudioFormat};
        let bytes = encode(&report.samples, RATE, AudioFormat::from_path(path))
            .map_err(|e| ta(&format!("cli-err-{}", e.key()), &[("path", path.into())]))?;
        std::fs::write(path, bytes).map_err(|e| write_error(path, e))?;
    }
    let comparison = reference
        .as_ref()
        .map(|(_, m)| tone::compare_audition(&report, m));
    if args.json {
        let mut v = serde_json::to_value(&report).map_err(json_error)?;
        if let (Some((_, m)), Some(c), Some(obj)) = (&reference, &comparison, v.as_object_mut()) {
            obj.insert(
                "reference".into(),
                serde_json::to_value(m).map_err(json_error)?,
            );
            obj.insert(
                "comparison".into(),
                serde_json::to_value(c).map_err(json_error)?,
            );
        }
        println!("{}", serde_json::to_string_pretty(&v).map_err(json_error)?);
        return Ok(ExitCode::SUCCESS);
    }
    println!(
        "{}",
        ta(
            "cli-tone-header",
            &[("category", cat.name().into()), ("synth", synth.into())]
        )
    );
    if let Some((path, _)) = &reference {
        println!(
            "{}",
            ta("cli-tone-reference-header", &[("path", (*path).into())])
        );
    }
    print_rows(&report.metrics, reference.as_ref().map(|(_, m)| m));
    if report.deviations.is_empty() {
        println!("{}", t("cli-tone-ok"));
    } else {
        for d in &report.deviations {
            let range = format!(
                "{}〜{}",
                d.min.map_or(String::new(), |v| v.to_string()),
                d.max.map_or(String::new(), |v| v.to_string())
            );
            println!(
                "{}",
                ta(
                    "cli-tone-out",
                    &[
                        ("metric", d.metric.name().into()),
                        ("value", d.value.to_string().into()),
                        ("range", range.into()),
                    ]
                )
            );
        }
    }
    match (report.gain_db, report.gain_factor, report.gain) {
        (Some(db), Some(factor), Some(gain)) => println!(
            "{}",
            ta(
                "cli-tone-gain",
                &[
                    ("db", format!("{db:+.1}").into()),
                    ("gain", gain.to_string().into()),
                    ("factor", format!("{factor:.2}").into()),
                ]
            )
        ),
        _ => println!("{}", t("cli-tone-gain-none")),
    }
    for l in &report.layer_gains {
        println!(
            "{}",
            ta(
                "cli-tone-layer-gain",
                &[
                    ("layer", l.layer.to_string().into()),
                    ("gain", l.gain.to_string().into()),
                ]
            )
        );
    }
    for s in &report.similar {
        let key = if s.too_close {
            "cli-tone-too-close"
        } else {
            "cli-tone-similar"
        };
        println!(
            "{}",
            ta(
                key,
                &[
                    ("name", s.name.clone().into()),
                    ("distance", format!("{:.3}", s.distance).into()),
                ]
            )
        );
    }
    if let Some(c) = &comparison {
        print_comparison(c);
    }
    if let Some(path) = args.out {
        eprintln!("{}", ta("cli-tone-wrote", &[("path", path.into())]));
    }
    Ok(ExitCode::SUCCESS)
}

/// 参照音を読んで測る。読めなければ表示の言語の文の誤り。
fn read_reference(r: &ToneReference) -> Result<ToneMetrics, String> {
    let path = r.path.as_str();
    let bytes = std::fs::read(path).map_err(|e| {
        ta(
            "cli-err-read-file",
            &[("path", path.into()), ("error", i18n().io_error(&e).into())],
        )
    })?;
    reference::measure_reference(&bytes, &r.cut).map_err(|e| {
        let (key, mut vals) = e.parts();
        vals.push(("path", path.to_string()));
        i18n().tr_parts("cli-err-ref-", key, &vals)
    })
}

/// 測った数値の表。参照があれば「参照」「差」の列を足す。測っていない項目は `-`。
fn print_rows(m: &ToneMetrics, reference: Option<&ToneMetrics>) {
    let rows = |m: &ToneMetrics| -> Vec<(&'static str, Option<f64>, usize)> {
        let o = |v: Option<f32>| v.map(f64::from);
        vec![
            ("loud_db", Some(f64::from(m.loud_db)), 1),
            ("lufs", Some(f64::from(m.lufs)), 1),
            ("peak_db", Some(f64::from(m.peak_db)), 1),
            ("attack_ms", Some(f64::from(m.attack_ms)), 0),
            ("sustain", Some(f64::from(m.sustain)), 2),
            ("tail_s", Some(f64::from(m.tail_s)), 2),
            ("low", Some(f64::from(m.low)), 2),
            ("high", Some(f64::from(m.high)), 2),
            ("harm", o(m.harm), 2),
            ("mono_loss_db", Some(f64::from(m.mono_loss_db)), 1),
            ("width", Some(f64::from(m.width)), 2),
            ("motion", o(m.motion), 2),
            ("flux", o(m.flux), 2),
            ("amp_mod", o(m.amp_mod), 2),
            ("click_db", o(m.click_db), 1),
            ("alias_db", o(m.alias_db), 1),
            ("rate_diff", o(m.rate_diff), 2),
        ]
    };
    let show =
        |v: Option<f64>, digits: usize| v.map_or("-".to_string(), |v| format!("{v:.digits$}"));
    let ours = rows(m);
    let Some(r) = reference else {
        for (name, v, d) in ours {
            // 折り返しは選んだときだけ測るので、測っていなければ行を出さない
            if v.is_none() && matches!(name, "alias_db" | "rate_diff") {
                continue;
            }
            println!("  {name:<13} {}", show(v, d));
        }
        return;
    };
    println!(
        "  {:<13} {:>9} {:>9} {:>9}",
        "",
        t("cli-tone-col-ours"),
        t("cli-tone-col-reference"),
        t("cli-tone-col-diff")
    );
    for ((name, a, d), (_, b, _)) in ours.into_iter().zip(rows(r)) {
        if a.is_none() && b.is_none() && matches!(name, "alias_db" | "rate_diff") {
            continue;
        }
        let diff = a.zip(b).map(|(a, b)| a - b);
        let diff = diff.map_or("-".to_string(), |v| format!("{v:+.d$}"));
        println!(
            "  {name:<13} {:>9} {:>9} {:>9}",
            show(a, d),
            show(b, d),
            diff
        );
    }
}

/// 参照音との比較：距離と音量の差、違いの大きい項目、帯域ごとの差の文字のグラフ。
fn print_comparison(c: &tone::Comparison) {
    println!(
        "{}",
        ta(
            "cli-tone-distance",
            &[
                ("distance", format!("{:.3}", c.distance).into()),
                ("gain", format!("{:+.1}", c.gain_db).into()),
            ]
        )
    );
    println!("{}", t("cli-tone-top-diffs"));
    for d in c.diffs.iter().take(TOP_DIFFS) {
        println!("  {:<13} {:+.2} ({:.2})", d.metric, d.diff, d.score);
    }
    println!("{}", t("cli-tone-bands-diff"));
    // 1 文字 = 2dB、片側 15 文字で止める
    for (i, db) in c.bands_db.iter().enumerate() {
        let hz = tone::band_hz(i);
        let label = if hz >= 1000.0 {
            format!("{:.1}k", hz / 1000.0)
        } else {
            format!("{hz:.0}")
        };
        let n = ((db.abs() / 2.0).round() as usize).min(15);
        let bar = if *db < 0.0 {
            "-".repeat(n)
        } else {
            "+".repeat(n)
        };
        println!("  {label:>6} {db:+6.1} {bar}");
    }
}

/// 試聴の設定（鳴らすトラックと高さ・折り返し雑音）。決め方は MCP の `measure_tone` と同じ
/// [`pikopiko_cli::options::audition_options`]。範囲の外は誤りの文を返す。
fn audition_options(
    spec: Option<&pikopiko::synth::SynthSpec>,
    timbre: &str,
    args: &ToneArgs<'_>,
) -> Result<AuditionOptions, String> {
    pikopiko_cli::options::audition_options(spec, timbre, args.alias, args.track, args.octave)
        .map_err(|e| {
            let (key, vals) = e.parts();
            i18n().tr_parts("cli-err-tone-", key, &vals)
        })
}
