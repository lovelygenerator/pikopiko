//! `synths`：使える音源と、その音色・パラメータ・オプション・プリセットの一覧を表示する。
//!
//! 一覧は `pikopiko::synth::all()`（ビルドで入れた機能の音源）。`--json` の形は MCP の `list_synths` と同じ。

use super::*;

/// 使える音源の一覧を出す（`va` 機能つきのビルドでは `va` も）。
pub(crate) fn synths(json: bool) {
    // `--json` の説明も表示の言語に合わせる
    if json {
        let list = synth_catalog_with(pikopiko::synth::all(), i18n().lang(), &mut |k| {
            i18n().override_text(k)
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&list).unwrap_or_default()
        );
        return;
    }
    // 表示は言語に合わせる（音源の説明は、音源の表からその言語の文を引く）
    let tr = i18n();
    let list = synth_catalog_with(pikopiko::synth::all(), tr.lang(), &mut |k| {
        tr.override_text(k)
    });
    for c in &list {
        println!("{}  — {}", c.name, c.description);
        if !c.aliases.is_empty() {
            println!(
                "  {}",
                ta(
                    "cli-synths-aliases",
                    &[("aliases", c.aliases.join(", ").into())]
                )
            );
        }
        println!(
            "  {}",
            ta(
                "cli-synths-summary",
                &[
                    ("tracks", c.max_tracks.to_string().into()),
                    ("polyphony", c.polyphony.to_string().into()),
                    ("tone", c.default_tone.to_string().into()),
                ]
            )
        );
        for t in &c.tones {
            println!("  @{}: {}", t.id, t.description);
        }
        for p in &c.params {
            let scope = match p.scope {
                Scope::Track => t("cli-synths-scope-track"),
                Scope::Synth => t("cli-synths-scope-synth"),
            };
            println!(
                "  {}",
                ta(
                    "cli-synths-param",
                    &[
                        ("name", p.name.to_string().into()),
                        ("min", p.min.to_string().into()),
                        ("max", p.max.to_string().into()),
                        ("default", p.default.to_string().into()),
                        ("scope", scope.into()),
                        ("description", p.description.to_string().into()),
                    ]
                )
            );
        }
        for o in &c.options {
            println!(
                "  {}",
                ta(
                    "cli-synths-option",
                    &[
                        ("synth", c.name.to_string().into()),
                        ("name", o.name.to_string().into()),
                        ("values", o.values.to_string().into()),
                        ("default", o.default.to_string().into()),
                        ("description", o.description.to_string().into()),
                    ]
                )
            );
        }
        if !c.presets.is_empty() {
            println!("  {}", t("cli-synths-presets"));
            for p in &c.presets {
                println!("    [{}] {}: {}", p.kind, p.name, p.description);
                for d in &p.defs {
                    println!("      {d}");
                }
                println!("      {}", p.macro_line);
            }
        }
        if !c.knobs.is_empty() {
            println!("  {}", t("cli-synths-knobs"));
            for k in &c.knobs {
                let targets: Vec<String> = k
                    .targets
                    .iter()
                    .map(|x| format!("{} {:+}", x.param, x.per_step))
                    .collect();
                println!("    {} ({}): {}", k.name, k.label, k.description);
                println!("      {}", targets.join(", "));
            }
        }
        println!();
    }
}
