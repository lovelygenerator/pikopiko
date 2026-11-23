//! `check`：検査して診断を表示する（`--json` なら報告の JSON）。終了コードはエラーの有無で決まる。

use super::*;

pub(crate) fn check(src: &str, path: &str, o: &Opts) -> ExitCode {
    let json = o.json;
    let (song, diags) = compile(src, o);
    let (errors, warnings) = counts(&diags);
    if json {
        // `message` は表示の言語に合わせる（`key`・`args` は言語によらない）
        let r = CheckReport::new(diags.clone())
            .in_lang(i18n().lang())
            .with_messages(|d| i18n().diagnostic(d));
        println!("{}", serde_json::to_string_pretty(&r).unwrap_or_default());
    } else {
        print_diagnostics(src, path, &diags);
        if song.is_some() {
            eprintln!("{}", ta("cli-check-ok", &[("warnings", warnings.into())]));
        } else {
            eprintln!(
                "{}",
                ta(
                    "cli-check-failed",
                    &[("errors", errors.into()), ("warnings", warnings.into())]
                )
            );
        }
    }
    if song.is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
