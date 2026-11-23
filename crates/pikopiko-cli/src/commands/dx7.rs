//! `dx7`：Yamaha DX7 のパッチ（SysEx）を、`va` の多オペレーター FM（`@15`）の音色（MML のマクロ 1 行）に変える。
//!
//! 変換の中身は `pikopiko::synth::va::dx7`（近似の取り込みで、取り込む項目と取り込まない項目はそちらに書いてある）。
//! 32 ボイスのバンクは、`--list` で名前を並べ、`--voice N` で 1 つ選べる（選ばなければ全部を出す）。出た行は曲に貼り、
//! 音量は `pikopiko tone` で測って `%gain` を直す。標準入力からは読まない（バイナリなので、ファイルで渡す）。

use super::*;

/// `--voice` の値を 1 から始まる番号として読む（`count` 個のうち）。
fn voice_number(v: &str, count: usize) -> Result<usize, String> {
    match v.trim().parse::<usize>() {
        Ok(n) if (1..=count).contains(&n) => Ok(n),
        _ => Err(ta("cli-err-dx7-voice", &[("max", (count as i64).into())])),
    }
}

#[cfg(feature = "va")]
pub(crate) fn dx7(
    file: &str,
    voice: Option<&str>,
    list: bool,
    name: Option<&str>,
) -> Result<(), String> {
    use pikopiko::synth::va::dx7 as conv;
    let bytes = std::fs::read(file).map_err(|e| {
        ta(
            "cli-err-read-file",
            &[("path", file.into()), ("error", i18n().io_error(&e).into())],
        )
    })?;
    let voices = conv::parse_sysex(&bytes).map_err(|e| err_text(&e))?;
    if list {
        for (i, v) in voices.iter().enumerate() {
            println!(
                "{}",
                ta(
                    "cli-dx7-list-line",
                    &[
                        ("n", ((i + 1) as i64).into()),
                        ("name", v.name.as_str().into()),
                        ("algorithm", ((v.algorithm + 1) as i64).into()),
                    ],
                )
            );
        }
        return Ok(());
    }
    let chosen: Vec<&conv::Dx7Voice> = match voice {
        Some(v) => vec![&voices[voice_number(v, voices.len())? - 1]],
        None => voices.iter().collect(),
    };
    if name.is_some() && chosen.len() != 1 {
        return Err(t("cli-err-dx7-name-needs-voice"));
    }
    let mut used: Vec<String> = Vec::new();
    for v in chosen {
        let mut m = name.map_or_else(|| conv::macro_name(&v.name), str::to_string);
        // 同じ名前のボイスが続くバンクでは、後ろに番号を付けて重ならないようにする
        let base = m.clone();
        let mut k = 2;
        while used.contains(&m) {
            m = format!("{base}_{k}");
            k += 1;
        }
        used.push(m.clone());
        print!("{}", conv::to_mml(v, &m));
    }
    Ok(())
}

#[cfg(not(feature = "va"))]
pub(crate) fn dx7(
    _file: &str,
    _voice: Option<&str>,
    _list: bool,
    _name: Option<&str>,
) -> Result<(), String> {
    let _ = voice_number;
    Err(t("cli-err-dx7-no-va"))
}
