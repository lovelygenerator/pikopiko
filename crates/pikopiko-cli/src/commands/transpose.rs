//! `transpose`：曲の音符を半音単位で移調する（全トラック、または選んだトラックだけ）。
//!
//! 移調そのものは `pikopiko::composer::edit::{transpose, transpose_tracks}`（書いた後の曲が
//! 読めることも確かめる）。ここはファイルの読み書きを受け持つ：既定は標準出力に移調後を出し、
//! `--write` は変わるときだけ上書きする。`--tracks` に曲にないトラック名があれば誤り。
//! 移調しなかったマクロの呼び出し（`--tracks` のときの `$名前`）は位置を標準エラーに知らせる。
//! 誤りのある曲は移調せず、診断を出して終了コード 1。

use super::*;

pub(crate) fn transpose(
    src: &str,
    path: &str,
    o: &Opts,
    by: i32,
    tracks: Option<&str>,
    write: bool,
) -> Result<ExitCode, String> {
    use pikopiko::composer::edit::{transpose as transpose_all, transpose_tracks};
    let files = match path {
        "-" => pikopiko::compiler::include::Files::new("."),
        p => pikopiko::compiler::include::Files::beside(p),
    };
    let opts = CompileOptions::default()
        .with_dialect(o.dialect)
        .with_synths(pikopiko::synth::all())
        .with_include(Some(&files));
    let names: Option<Vec<&str>> = tracks.map(|t| {
        t.split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .collect()
    });
    if let Some(names) = &names {
        let (song, diags) = pikopiko::compile_with(src, &opts);
        let Some(song) = song else {
            print_diagnostics(src, path, &diags);
            return Ok(ExitCode::from(1));
        };
        if names.is_empty() {
            return Err(t("cli-err-transpose-no-tracks"));
        }
        if let Some(bad) = names.iter().find(|n| !song.tracks.iter().any(|t| t == *n)) {
            return Err(ta(
                "cli-err-no-track",
                &[
                    ("name", (*bad).into()),
                    ("names", song.tracks.join(", ").into()),
                ],
            ));
        }
    }
    let result = match &names {
        Some(names) => transpose_tracks(src, names, by, &opts),
        None => transpose_all(src, 0..usize::MAX, by, &opts),
    };
    let out = match result {
        Ok(t) => t,
        Err(diags) => {
            // 移調した後の曲が読めないとき（音域の外など）も、診断は元の位置で出る
            print_diagnostics(src, path, &diags);
            return Ok(ExitCode::from(1));
        }
    };
    // 曲全体のときはマクロの定義も移調するので、呼び出しを知らせるのは --tracks のときだけ
    let skipped = if names.is_some() {
        &out.skipped_macro_refs[..]
    } else {
        &[]
    };
    for s in skipped {
        eprintln!(
            "{}",
            ta(
                "cli-transpose-skipped-macro",
                &[
                    ("path", path.into()),
                    ("line", s.line.into()),
                    ("col", s.col.into()),
                ],
            )
        );
    }
    if write {
        if out.text != src {
            std::fs::write(path, &out.text).map_err(|e| write_error(path, e))?;
            eprintln!(
                "{}",
                ta(
                    "cli-transpose-written",
                    &[("path", path.into()), ("notes", out.notes.into())],
                )
            );
        } else {
            eprintln!(
                "{}",
                ta("cli-transpose-unchanged", &[("path", path.into())])
            );
        }
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", out.text);
    Ok(ExitCode::SUCCESS)
}
