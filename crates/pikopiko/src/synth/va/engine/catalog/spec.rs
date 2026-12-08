//! `va` 音源の説明：音色・オプション・つまみの一覧と、一覧にまとめた `SynthSpec`（`VA`）。
//!
//! 音を作る実体（`VaSynth`）は `engine/mod.rs`。ここは静的な説明だけで、音は作らない。
//! パラメータの表（`PARAMS`）と番号は `params.rs` の 1 つの一覧から作る（新しいパラメータはそこの末尾に足す）。

use super::*;

/// 音色の一覧（番号順）。中身は音色の一覧（`ids.rs` の `tones!`）の番号だけなので、そこから作る。
const TONES: [ToneInfo; tone::COUNT] = {
    let mut list = [ToneInfo { id: 0 }; tone::COUNT];
    let mut i = 0;
    while i < tone::COUNT {
        list[i].id = i as u8;
        i += 1;
    }
    list
};

/// `#synth va` のオプション。テンポは `Synth::set_tempo` で曲から受け取るので、`bpm` は持たない
/// （曲の `t` と二重に書かずに済み、食い違わない）。
const OPTIONS: [OptionInfo; 1] = [OptionInfo {
    name: "rrev_lead",
    kind: crate::synth::OptionKind::Range {
        min: 0,
        max: crate::mixer::rrev::MAX_LEAD_MS,
    },
    default: "0",
}];

/// 大まかなつまみ（[`crate::synth::Knob`]）。生成 AI が作った音色を人が画面で寄せるための 10 個。
///
/// 変化量は「5 段（端）で、そのつまみの効き目がはっきり分かるが、音が壊れない」を目安にした暫定の値
/// （聴いて見直す）。どれも音源の計算は変えず、`%名前=値` の値を動かすだけ。
/// - `bright`（明るさ）：フィルターの開き具合と、音の頭でフィルターが開く量。
/// - `thick`（厚み）：スーパーソウのずれ・声の数と、コーラス。
/// - `attack`（立ち上がりの遅さ）：音量の立ち上がり。上げるほど柔らかく、下げるほど鋭い。
/// - `tail`（余韻）：音を離してからの消え方と、鳴っている間の減り方。
/// - `space`（広がり）：左右の広がりとリバーブ。
/// - `drive`（歪み）：歪み。FM の音が「綺麗すぎて浮く」ときに倍音を足す用途も想定する。
/// - `tape`（テープ）、`fold`（折り返し）、`rot`（ロータリー）、`comb`（コム）：後から足したエフェクトの量
///   （既定は 0 で何もしない。下げても 0 で止まる）。細かい調整は同じ名前で始まるパラメータで行う。
const KNOBS: [crate::synth::Knob; 10] = [
    crate::synth::Knob {
        name: "bright",
        targets: &[("cutoff", 8), ("fenv", 4)],
    },
    crate::synth::Knob {
        name: "thick",
        targets: &[("detune", 6), ("voices", 1), ("cho", 6)],
    },
    crate::synth::Knob {
        name: "attack",
        targets: &[("attack", 10)],
    },
    crate::synth::Knob {
        name: "tail",
        targets: &[("release", 15), ("decay", 8)],
    },
    crate::synth::Knob {
        name: "space",
        targets: &[("width", 8), ("rev", 8)],
    },
    crate::synth::Knob {
        name: "drive",
        targets: &[("drive", 10)],
    },
    crate::synth::Knob {
        name: "tape",
        targets: &[("tape", 12)],
    },
    crate::synth::Knob {
        name: "fold",
        targets: &[("fold", 12)],
    },
    crate::synth::Knob {
        name: "rot",
        targets: &[("rot", 12)],
    },
    crate::synth::Knob {
        name: "comb",
        targets: &[("comb", 12)],
    },
];

/// 音の高さを持たない音色（`SynthSpec::unpitched_tones` と、再生中の移調の対象外）。
pub(in crate::synth::va::engine) const UNPITCHED_TONES: [u8; 10] = [
    tone::NOISE,
    tone::CLAP,
    tone::HAT,
    tone::SNARE,
    tone::CYMBAL,
    tone::RIM,
    tone::COWBELL,
    tone::SHAKER,
    tone::TAMBOURINE,
    tone::RIDE,
];

/// `va` 音源の説明。`#synth va` で選ぶ。
pub const VA: SynthSpec = SynthSpec {
    texts: crate::synth::va::text_table::CATALOGS,
    name: "va",
    aliases: &["trance"],
    max_tracks: 26,
    polyphony: POLYPHONY as u8,
    tones: &TONES,
    default_tone: tone::SUPERSAW,
    unpitched_tones: &UNPITCHED_TONES,
    duty_tones: false,
    wave_memory: true,
    fm_patches: false,
    params: &PARAMS,
    options: &OPTIONS,
    presets: crate::synth::va::presets::PRESETS,
    knobs: &KNOBS,
    tone_files: crate::synth::tones::va::FILES,
    check_sample: Some(crate::synth::va::sample::check_wav),
    check_wavetable: Some(crate::synth::va::engine::check_wavetable),
    key_range: |_| (0, 127),
    create: |cfg, sr, n| Box::new(VaSynth::new(cfg, sr, n)),
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// `params.rs` の一覧の `名前: 型 = 数 => …` の行と、`mod param { … }` の中の `pub const 名前: 型 = 数;` を
    /// (名前, 数) で読む。数が数字だけの行だけを読む（一覧の約束：番号は数字で書く）。
    fn id_consts() -> Vec<(String, usize)> {
        let src = include_str!("params.rs");
        let body = &src[src.find("va_params! {").expect("一覧")..];
        body.lines()
            .filter_map(|l| {
                let l = l.trim();
                let l = l.strip_prefix("pub const ").unwrap_or(l);
                let (name, rest) = l.split_once(':')?;
                if name.is_empty()
                    || !name
                        .chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                {
                    return None;
                }
                let (_, num) = rest.split_once('=')?;
                let num = num.split("=>").next()?.trim();
                let num = num.strip_suffix(';').unwrap_or(num).trim().parse().ok()?;
                Some((name.to_string(), num))
            })
            .collect()
    }

    /// 番号の定数ではない（個数・オフセットで、名前が `PARAMS` の名前と対応しない）もの。
    /// `FMX_*` はオペレーターごとの並びの中の位置（`fmxN_ratio` などの N を除いた部分）。
    const NOT_IDS: &[&str] = &[
        "COUNT",
        "TRACK_COUNT",
        "FMX_OP_BASE",
        "FMX_OP_PARAMS",
        "FMX_RATIO",
        "FMX_LEVEL",
        "FMX_ENV",
        "FMX_DECAY",
        "FMX_DET",
        "MACRO1",
        "MC1_DST1",
    ];

    /// 定数の名前と `PARAMS` の名前が違うもの（定数名 → パラメータ名）。
    const RENAMED: &[(&str, &str)] = &[("NOISE_AMT", "noise")];

    /// 一覧の番号の定数は、`PARAMS` の同じ番号の名前（小文字）と一致する。
    /// 並びをずらしたり、途中に足したりしたときの取り違えを見つける。
    #[test]
    fn id_consts_match_param_names() {
        let mut wrong = Vec::new();
        for (name, id) in id_consts() {
            if NOT_IDS.contains(&name.as_str()) {
                continue;
            }
            let want = RENAMED
                .iter()
                .find(|(c, _)| *c == name)
                .map_or_else(|| name.to_lowercase(), |(_, p)| (*p).to_string());
            match PARAMS.get(id) {
                Some(info) if info.name == want => {}
                other => wrong.push(format!(
                    "{name} = {id}: PARAMS の名前は {:?}（{want} のはず）",
                    other.map(|i| i.name)
                )),
            }
        }
        assert!(
            wrong.is_empty(),
            "番号と名前が合わない:\n{}",
            wrong.join("\n")
        );
    }

    /// 番号の定数が重ならない（別の名前で同じ番号を指さない）。
    #[test]
    fn id_consts_are_unique() {
        let mut seen: HashMap<usize, String> = HashMap::new();
        for (name, id) in id_consts() {
            if NOT_IDS.contains(&name.as_str()) {
                continue;
            }
            if let Some(prev) = seen.insert(id, name.clone()) {
                panic!("番号 {id} を {prev} と {name} が指している");
            }
        }
    }

    /// 定数のない `PARAMS` の名前は、番号を計算で求める組（`fmxN_*`・`stpN`・`mseg_lN`・`mseg_tN`・
    /// `macroN`・`mcN_dstM`・`mcN_amtM`）だけ。新しいパラメータに定数の名前を付け忘れたときに気づく。
    #[test]
    fn params_without_const_are_computed_groups() {
        let has_const: std::collections::HashSet<usize> = id_consts()
            .into_iter()
            .filter(|(n, _)| !NOT_IDS.contains(&n.as_str()))
            .map(|(_, id)| id)
            .collect();
        let computed = |n: &str| {
            let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
            n.strip_prefix("fmx")
                .and_then(|r| r.split_once('_'))
                .is_some_and(|(d, _)| digits(d))
                || n.strip_prefix("stp").is_some_and(digits)
                || n.strip_prefix("mseg_l").is_some_and(digits)
                || n.strip_prefix("mseg_t").is_some_and(digits)
                || n.strip_prefix("macro").is_some_and(digits)
                || n.strip_prefix("mc").is_some_and(|r| {
                    r.split_once('_').is_some_and(|(d, rest)| {
                        digits(d)
                            && (rest.strip_prefix("dst").is_some_and(digits)
                                || rest.strip_prefix("amt").is_some_and(digits))
                    })
                })
        };
        let missing: Vec<String> = PARAMS
            .iter()
            .enumerate()
            .filter(|(i, info)| !has_const.contains(i) && !computed(info.name))
            .map(|(i, info)| format!("{i}: {}", info.name))
            .collect();
        assert!(
            missing.is_empty(),
            "一覧に番号の定数がない（計算で求める組でもない）:\n{}",
            missing.join("\n")
        );
    }

    /// パラメータの名前が重ならない（`%名前` が 1 つに決まる）。
    #[test]
    fn param_names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for info in &PARAMS {
            assert!(seen.insert(info.name), "名前 {} が重なっている", info.name);
        }
    }
}
