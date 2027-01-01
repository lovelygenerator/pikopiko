//! `render`：WAV に書き出す（`--loops` でループ点へ戻る回数、`--eq` で書き出す前にかける出力の EQ、
//! `--fade` で最後のフェードアウト、`--stems` でトラックごとの WAV）。
//!
//! `--eq` は、ゲームの再生側（ミキサー・ランタイム）でかける出力の EQ と同じ係数を、書き出す前の音に
//! かける。曲は変えずに、補正した後の鳴り方を耳で確かめるため。
//!
//! `--fade` は書き出すサンプル列の最後にかける（曲のイベントは変えない）。曲全体と `--stems` の
//! すべてのファイルに同じかけ方をする。
//!
//! `--lufs` は、書き出す音の統合ラウドネス（`pikopiko-visualizer` の `Loudness`、ITU-R BS.1770 の K 特性と
//! ゲートつき）を測り、目標の LUFS になるように全体のゲインをかける。曲ごとの音量をそろえるため。
//! リミッターではない（形は変えない）：かけた結果、最大値が -1 dBFS を超えるときは、そこで止めて知らせる。
//! `--stems` のファイルにも同じゲインをかける。
//!
//! `--stems` は、トラックごとにそのトラックだけを鳴らして（ソロ）、曲全体と同じマスターの処理を
//! 通した音を書く。マスターの処理（コンプ・リミッターなど）は非線形なので、ステムを足した音は曲全体の
//! WAV と一致しない。ショットは、そのトラックの音源の一部として鳴る。バスへ送ったトラックは、送り先のエフェクトも通す。

use super::*;

use pikopiko_cli::finish::{
    apply_gain, loudness_gain, map_stems, stem_file_name, track_levels, RenderSettings,
};
use pikopiko_cli::mix::{self, HintKind, MixReport};

/// 書き出しの設定を、MCP の `render_mml` と共有する形（`pikopiko_cli::finish`）にする。
fn settings(o: &Opts) -> RenderSettings {
    RenderSettings::default()
        .with_rate(o.rate)
        .with_loops(o.loops)
        .with_eq(o.eq)
        .with_fade(o.fade)
}

/// `-o` の名前から、ステムのファイル名の頭（拡張子を除いたファイル名）を求める。
fn stem_prefix(out: &str) -> String {
    std::path::Path::new(out)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("out")
        .to_string()
}

/// 区間ごとの数値（`pikopiko::report::song`）を標準出力に出す。`--json` なら JSON、そうでなければ表。
/// 数値は書き出した音（出力の EQ・フェード・`--lufs` をかけた後）を測ったもの。
fn print_report(
    song: &pikopiko::Song,
    samples: &[[f32; 2]],
    o: &Opts,
    lufs_gain: Option<f32>,
) -> Result<(), String> {
    use pikopiko::report::song::{analyze, NoteKind};
    let mut r = analyze(song, samples, o.rate);
    // トラックごとの数値：そのトラックだけを鳴らして（`--stems` と同じ音で）測る。表は複数のトラックがあるときだけ
    r.tracks = track_levels(song, &settings(o), lufs_gain);
    let mix = mix::analyze(song, samples, o.rate, &r);
    if o.json {
        let value = mix::report_json(&r, &mix).map_err(json_error)?;
        println!(
            "{}",
            serde_json::to_string_pretty(&value).map_err(json_error)?
        );
        return Ok(());
    }
    println!("{}", t("cli-render-report-header"));
    for s in &r.sections {
        println!(
            "{:<12} {:>5} {:>7.1} {:>7.1} {:>7.1} {:>5.2} {:>5.2} {:>6.2}",
            s.name,
            s.start_bar,
            s.start_secs,
            s.metrics.loud_db,
            s.metrics.peak_db,
            s.metrics.low,
            s.metrics.high,
            s.metrics.width
        );
    }
    println!(
        "{:<12} {:>5} {:>7} {:>7.1} {:>7.1} {:>5.2} {:>5.2} {:>6.2}",
        t("cli-render-report-total"),
        "",
        "",
        r.total.loud_db,
        r.total.peak_db,
        r.total.low,
        r.total.high,
        r.total.width
    );
    if r.tracks.len() > 1 {
        println!();
        println!("{}", t("cli-render-report-tracks-header"));
        for tr in &r.tracks {
            println!(
                "{:<12} {:>7.1} {:>7.1} {:>7.1} {:>5.2} {:>5.2} {:>6.2}",
                tr.name,
                tr.rms_db,
                tr.metrics.loud_db,
                tr.metrics.peak_db,
                tr.metrics.low,
                tr.metrics.high,
                tr.metrics.width
            );
        }
        println!();
    }
    for n in &r.notes {
        let key = match n.kind {
            NoteKind::LoudJump => "cli-render-report-loud-jump",
            NoteKind::NearClipping => "cli-render-report-near-clipping",
            NoteKind::LowHeavy => "cli-render-report-low-heavy",
            // 新しい種類の気づき（まだ文を持たない）
            _ => continue,
        };
        println!(
            "{}",
            ta(
                key,
                &[
                    ("section", r.sections[n.section].name.as_str().into()),
                    ("value", format!("{:.1}", n.value).into()),
                ]
            )
        );
    }
    print_mix(&mix);
    Ok(())
}

/// 曲の仕上がりの数値 1 行と、気づき（聴いて確かめる所）を出す。
fn print_mix(mix: &MixReport) {
    let number = |x: Option<f32>| x.map_or("-".to_string(), |x| format!("{x:.1}"));
    let args = [
        ("lufs", number(mix.lufs).into()),
        ("peak", number(Some(mix.true_peak_db)).into()),
        ("side", number(mix.side_db).into()),
        ("contrast", number(Some(mix.contrast_db)).into()),
    ];
    println!("{}", ta("cli-render-mix-summary", &args));
    for h in &mix.hints {
        let (key, digits) = match h.kind {
            HintKind::TruePeakOver => ("cli-render-mix-true-peak-over", 1),
            HintKind::Narrow => ("cli-render-mix-narrow", 1),
            HintKind::FlatSections => ("cli-render-mix-flat-sections", 1),
            HintKind::LingeringTone => ("cli-render-mix-lingering-tone", 0),
            HintKind::FlatVelocity => ("cli-render-mix-flat-velocity", 0),
            HintKind::RepeatedBars => ("cli-render-mix-repeated-bars", 0),
            // 新しい種類の気づき（まだ文を持たない）
            _ => continue,
        };
        let args = [
            ("target", h.target.as_deref().unwrap_or_default().into()),
            ("value", format!("{:.digits$}", h.value).into()),
        ];
        println!("{}", ta(key, &args));
    }
}

/// `-o` の拡張子が VGM（`.vgm`・`.vgz`）か。
fn is_vgm(out: &str) -> bool {
    std::path::Path::new(out)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("vgm") || e.eq_ignore_ascii_case("vgz"))
}

/// 曲を VGM（AY-3-8912 / YM2149 のレジスタの書き込みの記録）にして書く。`.vgz` か `--vgm-gzip` なら gzip にする。
#[cfg(feature = "vgm")]
fn write_vgm(song: &pikopiko::Song, out: &str, o: &Opts) -> Result<(), String> {
    let bytes = pikopiko::export::vgm::encode_vgm(song)
        .map_err(|e| ta("cli-err-vgm", &[("error", err_text(&e).into())]))?;
    let gzip = o.vgm_gzip
        || std::path::Path::new(out)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("vgz"));
    let bytes = if gzip {
        pikopiko_cli::finish::gzip(&bytes).map_err(|e| write_error(out, e))?
    } else {
        bytes
    };
    std::fs::write(out, &bytes).map_err(|e| write_error(out, e))?;
    eprintln!(
        "{}",
        ta(
            "cli-render-vgm-done",
            &[
                ("path", out.into()),
                ("bytes", bytes.len().to_string().into()),
            ]
        )
    );
    Ok(())
}

pub(crate) fn render(src: &str, path: &str, o: &Opts) -> Result<ExitCode, String> {
    // `-o` は clap が必須にしている
    let out = o.out.as_deref().unwrap_or_default();
    let (song, diags) = compile(src, o);
    print_diagnostics(src, path, &diags);
    let Some(song) = song else {
        return Ok(ExitCode::from(1));
    };
    if is_vgm(out) {
        #[cfg(feature = "vgm")]
        {
            write_vgm(&song, out, o)?;
            return Ok(ExitCode::SUCCESS);
        }
        #[cfg(not(feature = "vgm"))]
        return Err(t("cli-err-vgm-disabled"));
    }
    let mut samples = pikopiko_cli::finish::render(&song, &settings(o), None);
    // `--lufs`：測って全体にゲインをかける（ステムにも同じゲインをかけるので、覚えておく）
    let mut lufs_gain = None;
    if let Some(target) = o.lufs {
        match loudness_gain(&samples, o.rate, target) {
            Some(g) => {
                apply_gain(&mut samples, g.gain);
                let args = [
                    ("measured", format!("{:.1}", g.measured).into()),
                    ("gain", format!("{:+.1}", 20.0 * g.gain.log10()).into()),
                    ("target", format!("{target:.1}").into()),
                ];
                eprintln!("{}", ta("cli-render-lufs-done", &args));
                if g.limited {
                    eprintln!("{}", t("cli-render-lufs-limited"));
                }
                lufs_gain = Some(g.gain);
            }
            None => eprintln!("{}", t("cli-render-lufs-silent")),
        }
    }
    let bytes = pikopiko::export::wav::encode_pcm16_with_meta(&samples, o.rate, &song.meta);
    std::fs::write(out, bytes).map_err(|e| write_error(out, e))?;
    eprintln!(
        "{}",
        ta(
            "cli-render-done",
            &[
                ("path", out.into()),
                (
                    "secs",
                    format!("{:.2}", samples.len() as f64 / o.rate as f64).into()
                ),
                ("rate", o.rate.to_string().into()),
            ]
        )
    );
    if o.report {
        print_report(&song, &samples, o, lufs_gain)?;
    }
    if let Some(dir) = &o.stems {
        std::fs::create_dir_all(dir).map_err(|e| write_error(dir, e))?;
        let prefix = stem_prefix(out);
        let written = map_stems(&song, &settings(o), lufs_gain, |track, stem| {
            let file = std::path::Path::new(dir).join(stem_file_name(&prefix, track));
            let file = file.to_string_lossy().into_owned();
            let bytes = pikopiko::export::wav::encode_pcm16_with_meta(stem, o.rate, &song.meta);
            std::fs::write(&file, bytes)
                .map(|()| (track.to_string(), file.clone()))
                .map_err(|e| write_error(&file, e))
        });
        for stem in written {
            let (track, file) = stem?;
            eprintln!(
                "{}",
                ta(
                    "cli-render-stem-done",
                    &[
                        ("track", track.as_str().into()),
                        ("path", file.as_str().into())
                    ]
                )
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}
