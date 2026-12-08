//! `check`：検査して診断を表示する（`--json` なら報告の JSON）。終了コードはエラーの有無で決まる。
//! `--peak` では曲を書き出し、音割れしている（しそうな）区間も警告にする（`report::song::peak_warnings`）。

use super::*;

pub(crate) fn check(src: &str, path: &str, o: &Opts) -> ExitCode {
    let json = o.json;
    let (song, mut diags) = compile(src, o);
    // `--peak`：書き出して、最大値が音割れの手前を超える区間を警告にする（W0124）
    if o.peak {
        if let Some(song) = &song {
            const RATE: u32 = 44_100;
            let samples = pikopiko::render_to_vec_with(song, RATE, super::create_synth(song, RATE));
            diags.extend(pikopiko::report::song::peak_warnings(song, &samples, RATE));
        }
    }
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
