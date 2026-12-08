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
//! WAV と一致しない。ショットとバスは、そのトラックの音源の一部として鳴る。

use super::*;

/// 最後の `secs` 秒をコサイン形の曲線で小さくして、最後を無音にする。曲が `secs` より短ければ、
/// 曲の長さ全体にかける。
pub(crate) fn fade_out(samples: &mut [[f32; 2]], rate: u32, secs: f64) {
    let len = ((secs * rate as f64) as usize).min(samples.len());
    if len == 0 {
        return;
    }
    let start = samples.len() - len;
    for (i, frame) in samples[start..].iter_mut().enumerate() {
        let x = (i as f64 + 1.0) / len as f64;
        let gain = (x * std::f64::consts::FRAC_PI_2).cos() as f32;
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

/// `--lufs` のゲインを掛けたあとの最大値の上限（-1 dBFS）。これを超えるなら、ゲインを抑える。
const LUFS_PEAK_CEILING: f32 = 0.891_250_9;

/// `--lufs` で掛けるゲインと、その決まり方。
pub(crate) struct LufsGain {
    /// 測った統合ラウドネス（LUFS）。
    pub measured: f32,
    /// 掛ける倍率（振幅）。
    pub gain: f32,
    /// 最大値の上限で、目標までは上げなかった（または下げなかった）か。
    pub limited: bool,
}

/// `samples` の統合ラウドネスを測り、`target`（LUFS）にする倍率を求める。最大値が上限を超えるときは
/// 倍率を抑える。無音（測れない）なら `None`。
pub(crate) fn loudness_gain(samples: &[[f32; 2]], rate: u32, target: f64) -> Option<LufsGain> {
    let left: Vec<f32> = samples.iter().map(|f| f[0]).collect();
    let right: Vec<f32> = samples.iter().map(|f| f[1]).collect();
    let mut meter = pikopiko_visualizer::Loudness::new(rate);
    meter.process(&left, &right);
    let measured = meter.levels().integrated;
    if !measured.is_finite() {
        return None;
    }
    let mut gain = 10f64.powf((target - measured as f64) / 20.0) as f32;
    let peak = samples
        .iter()
        .flat_map(|f| f.iter())
        .fold(0.0f32, |m, x| m.max(x.abs()));
    let mut limited = false;
    if peak > 0.0 && peak * gain > LUFS_PEAK_CEILING {
        gain = LUFS_PEAK_CEILING / peak;
        limited = true;
    }
    Some(LufsGain {
        measured,
        gain,
        limited,
    })
}

/// 全サンプルに倍率を掛ける。
pub(crate) fn apply_gain(samples: &mut [[f32; 2]], gain: f32) {
    for frame in samples {
        frame[0] *= gain;
        frame[1] *= gain;
    }
}

/// 曲を書き出す音にする（`solo` ならそのトラックだけ）。出力の EQ とフェードもここでかける。
fn render_samples(song: &pikopiko::Song, o: &Opts, solo: Option<u8>) -> Vec<[f32; 2]> {
    use pikopiko::Command;
    let synth = create_synth(song, o.rate);
    let mut samples = match solo {
        None => pikopiko::render_to_vec_looped_with(song, o.rate, synth, o.loops.unwrap_or(0)),
        Some(track) => {
            let mut p =
                pikopiko::Player::with_synth(std::sync::Arc::new(song.clone()), o.rate, synth);
            p.handle(Command::SetSolo(Some(track)));
            if let Some(n) = o.loops {
                p.handle(Command::SetLooping(true));
                p.handle(Command::SetLoopLimit(Some(n)));
            }
            let mut out = Vec::new();
            let mut buf = [[0.0f32; 2]; 1024];
            while !p.is_finished() {
                let n = p.render_counted(&mut buf);
                out.extend_from_slice(&buf[..n]);
            }
            out
        }
    };
    if let Some(eq) = o.eq {
        pikopiko::runtime::output::OutputEq::new(eq).process_block(&mut samples);
    }
    if let Some(secs) = o.fade {
        fade_out(&mut samples, o.rate, secs);
    }
    samples
}

/// `-o` の名前から、ステムのファイル名の頭（拡張子を除いたファイル名）を求める。
fn stem_prefix(out: &str) -> String {
    std::path::Path::new(out)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("out")
        .to_string()
}

/// ファイル名に使えない文字を `_` にする（トラック名は `A`・`B` などだが、念のため）。
fn safe_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// 区間ごとの数値（`pikopiko::report::song`）を標準出力に出す。`--json` なら JSON、そうでなければ表。
/// 数値は書き出した音（出力の EQ・フェード・`--lufs` をかけた後）を測ったもの。
fn print_report(
    song: &pikopiko::Song,
    samples: &[[f32; 2]],
    o: &Opts,
    lufs_gain: Option<f32>,
) -> Result<(), String> {
    use pikopiko::report::song::{analyze, track_level, NoteKind};
    let mut r = analyze(song, samples, o.rate);
    // トラックごとの数値：そのトラックだけを鳴らして（`--stems` と同じ）測る。複数のトラックがあるときだけ
    for (i, track) in song.tracks.iter().enumerate() {
        if song.events.iter().any(|e| usize::from(e.track) == i) {
            let mut solo = render_samples(song, o, Some(i as u8));
            if let Some(g) = lufs_gain {
                apply_gain(&mut solo, g);
            }
            r.tracks.push(track_level(track, &solo, o.rate));
        }
    }
    if o.json {
        println!("{}", serde_json::to_string_pretty(&r).map_err(json_error)?);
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
    Ok(())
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
    use std::io::Write;
    let bytes = pikopiko::export::vgm::encode_vgm(song)
        .map_err(|e| ta("cli-err-vgm", &[("error", err_text(&e).into())]))?;
    let gzip = o.vgm_gzip
        || std::path::Path::new(out)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("vgz"));
    let bytes = if gzip {
        let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        enc.write_all(&bytes)
            .and_then(|_| enc.finish())
            .map_err(|e| write_error(out, e))?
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
    let mut samples = render_samples(&song, o, None);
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
        for (i, track) in song.tracks.iter().enumerate() {
            // 名前を飛ばして書いたときに入る空のトラック（イベントがない）は書き出さない
            if !song.events.iter().any(|e| usize::from(e.track) == i) {
                continue;
            }
            let file = std::path::Path::new(dir).join(format!("{prefix}_{}.wav", safe_name(track)));
            let file = file.to_string_lossy().into_owned();
            let mut stem = render_samples(&song, o, Some(i as u8));
            if let Some(g) = lufs_gain {
                apply_gain(&mut stem, g);
            }
            let bytes = pikopiko::export::wav::encode_pcm16_with_meta(&stem, o.rate, &song.meta);
            std::fs::write(&file, bytes).map_err(|e| write_error(&file, e))?;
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
