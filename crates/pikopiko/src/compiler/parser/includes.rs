//! 定義の読み込み（`#include`）：読み込むファイルの文字列を探し（`include_text`）、その中の定義
//! （マクロ・エンベロープ・効果の定義など）だけを本文の前に読む（`include_directive`）。
//!
//! 読み込んだものの位置は `Span::source` で本文と分け、誤りには読み込んだファイルの名前を付ける。
//! 同じファイルを二度読む・ループする読み込みは診断にする。
//!
//! `@` で始まる名前（`#include "@va/bass"`）はファイルではなく、音源の組み込みの音色集
//! （`SynthSpec::tone_files`）から読む（`library_text`）。読み込みの口（`Include`）を渡さなくても
//! 使えるので、ファイルを読まない環境（MCP など）でも同じ曲が通る。組み込みにない名前は、読み込みの口の
//! `load_library`（利用者の音色集）に任せる。

use super::*;

/// 読み込んだテキストを定義だけのものとして読み、`defs` に足す。位置は読み込んだものの番号にする。
pub(super) fn include_text(
    name: String,
    text: &str,
    dialect: &Dialect,
    inc: &mut Includes<'_>,
    defs: &mut Defs,
    diags: &mut Vec<Diagnostic>,
) {
    inc.sources.push(name.clone());
    let id = inc.sources.len().min(u16::MAX as usize) as u16;
    inc.stack.push(name);
    let (sub, mut calls, mut d) =
        parse_impl(text, dialect, Mode::Included, inc, std::mem::take(defs));
    inc.stack.pop();
    let set = |sp: &mut Span| sp.set_source(id);
    for x in &mut d {
        set(&mut x.span);
        if let Some(call) = &mut x.call {
            set(&mut call.span);
        }
    }
    diags.extend(d);
    calls.set_source(id);
    let Ast {
        mut macros,
        mut envelopes,
        mut vibratos,
        mut detunes,
        mut arps,
        mut duties,
        mut waves,
        mut fm_defs,
        mut wavetable_defs,
        mut shots,
        mut layers,
        mut samples,
        ..
    } = sub;
    samples.iter_mut().for_each(|s| set(&mut s.span));
    for m in &mut macros {
        set(&mut m.span);
        m.params.iter_mut().for_each(|p| set(&mut p.span));
        m.nodes.iter_mut().for_each(|n| n.set_source(id));
    }
    envelopes.iter_mut().for_each(|e| set(&mut e.span));
    vibratos.iter_mut().for_each(|e| set(&mut e.span));
    detunes.iter_mut().for_each(|e| set(&mut e.span));
    arps.iter_mut().for_each(|e| set(&mut e.span));
    duties.iter_mut().for_each(|e| set(&mut e.span));
    waves.iter_mut().for_each(|e| set(&mut e.span));
    fm_defs.iter_mut().for_each(|e| set(&mut e.span));
    for t in &mut wavetable_defs {
        set(&mut t.span);
        t.waves.iter_mut().for_each(|(_, sp)| set(sp));
    }
    for s in &mut shots {
        set(&mut s.span);
        set(&mut s.synth_span);
        s.nodes.iter_mut().for_each(|n| n.set_source(id));
    }
    for l in &mut layers {
        set(&mut l.span);
        l.nodes.iter_mut().for_each(|n| n.set_source(id));
    }
    *defs = Defs {
        macros,
        calls,
        envelopes,
        vibratos,
        detunes,
        arps,
        duties,
        waves,
        fm_defs,
        wavetable_defs,
        shots,
        layers,
        samples,
    };
}

/// `#include "パス"` の行を処理する。
pub(super) fn include_directive(
    chars: &[char],
    head_end: usize,
    head_span: Span,
    dialect: &Dialect,
    inc: &mut Includes<'_>,
    defs: &mut Defs,
    diags: &mut Vec<Diagnostic>,
) {
    let rest: String = chars[head_end.min(chars.len())..].iter().collect();
    let rest = rest.trim();
    let path = rest
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .filter(|p| !p.is_empty() && !p.contains('"'));
    let Some(path) = path else {
        diags.push(
            Diagnostic::error(
                codes::BAD_DIRECTIVE_VALUE,
                head_span,
                msg!("E0228-include-path"),
            )
            .with_suggestion("#include \"common.mml\""),
        );
        return;
    };
    // 組み込みの音色集は読み込みの口を使わない。音色集は標準の方言で書いてあるので、
    // 読み込む側の方言に関わらず標準の方言で読む
    let library = path.strip_prefix('@');
    if inc.stack.len() >= crate::compiler::include::MAX_DEPTH {
        diags.push(Diagnostic::error(
            codes::INCLUDE_CYCLE,
            head_span,
            msg!("E0602-too-deep", max = crate::compiler::include::MAX_DEPTH),
        ));
        return;
    }
    let loaded = match (library, inc.loader) {
        (Some(name), loader) => match library_text(name, inc.synths) {
            Ok(text) => Ok((path.to_string(), text.to_string(), Dialect::PIKOPIKO)),
            // 組み込みにない名前は、利用者の音色集（読み込みの口が持つもの）を探す
            Err(e) => match loader.and_then(|l| l.load_library(name)) {
                Some(r) => r.map(|l| (l.name, l.text, Dialect::PIKOPIKO)),
                None => Err(e),
            },
        },
        (None, Some(loader)) => loader
            .load(path, inc.stack.last().map(String::as_str))
            .map(|l| (l.name, l.text, *dialect)),
        (None, None) => Err(msg!("E0601-unavailable", path = path)),
    };
    let (name, text, dialect) = match loaded {
        Ok(l) => l,
        Err(e) => {
            diags.push(Diagnostic::error(codes::INCLUDE_FAILED, head_span, e));
            return;
        }
    };
    if inc.stack.contains(&name) {
        diags.push(Diagnostic::error(
            codes::INCLUDE_CYCLE,
            head_span,
            msg!("E0602-self", path = path),
        ));
        return;
    }
    // 同じものは 1 回だけ読む（菱形の読み込みで定義が重複しないように）
    if inc.sources.contains(&name) {
        return;
    }
    include_text(name, &text, &dialect, inc, defs, diags);
}

/// `#wavetable スロット "パス" [キー=値 …]`：1 周期の波形を並べた WAV を、音源のウェーブテーブルとして
/// 読み込む（`#sample` と同じく、使う側の `Include::load_bytes` で読む）。キーは `frame=N`（1 周期の
/// 点の数）・`morph=1|2|4|8`（列の間に作る中間の列の割合）・`extract=N`（録音から N 列を取り出す、2〜256）・
/// `norm=0|1`（列ごとに最大値をそろえるか）。表にできるかは音源が調べる（E0605）。
pub(super) fn wavetable_directive(
    chars: &[char],
    head_end: usize,
    head_span: Span,
    inc: &Includes<'_>,
    tables: &mut Vec<crate::synth::WavetableAsset>,
    diags: &mut Vec<Diagnostic>,
) {
    let rest: String = chars[head_end.min(chars.len())..].iter().collect();
    let rest = rest.trim();
    let bad = |diags: &mut Vec<Diagnostic>| {
        diags.push(
            Diagnostic::error(
                codes::BAD_DIRECTIVE_VALUE,
                head_span,
                msg!("E0228-wavetable"),
            )
            .with_suggestion("#wavetable 0 \"growl.wav\""),
        );
    };
    let Some((slot, path, tail)) = slot_and_path(rest) else {
        return bad(diags);
    };
    let mut frame = None;
    let mut morph = 1u8;
    let mut extract = None;
    let mut norm = true;
    for kv in tail.split_whitespace() {
        let ok = match kv.split_once('=') {
            Some(("frame", v)) => v.parse::<u32>().map(|n| frame = Some(n)).is_ok(),
            Some(("extract", v)) => v
                .parse::<u16>()
                .ok()
                .filter(|n| (2..=crate::synth::WAVETABLE_EXTRACT_MAX).contains(n))
                .map(|n| extract = Some(n))
                .is_some(),
            Some(("morph", v @ ("1" | "2" | "4" | "8"))) => {
                morph = v.parse().unwrap_or(1);
                true
            }
            Some(("norm", "0")) => {
                norm = false;
                true
            }
            Some(("norm", "1")) => {
                norm = true;
                true
            }
            _ => false,
        };
        if !ok {
            diags.push(Diagnostic::error(
                codes::BAD_DIRECTIVE_VALUE,
                head_span,
                msg!("E0228-wavetable-key", key = kv),
            ));
            return;
        }
    }
    if slot >= crate::synth::WAVETABLE_SLOTS {
        diags.push(Diagnostic::error(
            codes::BAD_DIRECTIVE_VALUE,
            head_span,
            msg!(
                "E0228-wavetable-slot",
                max = crate::synth::WAVETABLE_SLOTS - 1
            ),
        ));
        return;
    }
    let Some(loader) = inc.loader else {
        diags.push(Diagnostic::error(
            codes::INCLUDE_FAILED,
            head_span,
            msg!("E0601-wavetable-unavailable", path = path),
        ));
        return;
    };
    match loader.load_bytes(path) {
        Ok(data) => {
            // 同じスロットに書き直したら、あとの指定が優先
            tables.retain(|t| t.slot != slot);
            tables.push(crate::synth::WavetableAsset {
                slot,
                source: crate::synth::WavetableSource::Wav {
                    path: path.to_string(),
                    frame,
                    morph,
                    extract,
                    data,
                },
                norm,
                span: head_span,
            });
        }
        Err(e) => diags.push(Diagnostic::error(codes::INCLUDE_FAILED, head_span, e)),
    }
}

/// `#sample スロット "パス" [元の高さ] [loop=…] [on=トラック]` の行を処理する。録音は読み込みの口
/// （[`Include::load_bytes`]）で読む（`@` で始まるパスは組み込みの録音）。
pub(super) fn sample_directive(
    chars: &[char],
    head_end: usize,
    head_span: Span,
    inc: &Includes<'_>,
    samples: &mut Vec<crate::synth::SampleAsset>,
    diags: &mut Vec<Diagnostic>,
) {
    let rest: String = chars[head_end.min(chars.len())..].iter().collect();
    let rest = rest.trim();
    let bad = |diags: &mut Vec<Diagnostic>| {
        diags.push(
            Diagnostic::error(codes::BAD_DIRECTIVE_VALUE, head_span, msg!("E0228-sample"))
                .with_suggestion("#sample 0 \"kick.wav\" 60"),
        );
    };
    // 空のパスも、後ろの値の誤りと同じ E0228 なので、先に断ってよい
    let Some((slot, path, tail)) = slot_and_path(rest) else {
        return bad(diags);
    };
    // パスの後ろ：元の高さ（数）と `loop=…`（どちらも省略できる）
    let mut root_key = None;
    let mut looping = crate::synth::SampleLoop::Auto;
    let mut on = None;
    for word in tail.split_whitespace() {
        if let Some(v) = word.strip_prefix("on=") {
            // 渡す音源を、それが受け持つトラックの名前（A〜Z）で指す
            match v.as_bytes() {
                [c @ b'A'..=b'Z'] if on.is_none() => on = Some(c - b'A'),
                _ => return bad(diags),
            }
        } else if let Some(v) = word.strip_prefix("loop=") {
            looping = match parse_loop(v) {
                Some(l) => l,
                None => return bad(diags),
            };
        } else {
            match word.parse::<u8>() {
                Ok(k) if k <= 127 && root_key.is_none() => root_key = Some(k),
                _ => return bad(diags),
            }
        }
    }
    if slot >= crate::synth::SAMPLE_SLOTS {
        diags.push(Diagnostic::error(
            codes::BAD_DIRECTIVE_VALUE,
            head_span,
            msg!("E0228-sample-slot", max = crate::synth::SAMPLE_SLOTS - 1),
        ));
        return;
    }
    // `@` で始まるパスは組み込みの録音（`@pcm/kick`）。読み込みの口がなくても使える
    let loaded = if let Some(name) = path.strip_prefix('@') {
        builtin_sample(name, path)
    } else {
        let Some(loader) = inc.loader else {
            diags.push(Diagnostic::error(
                codes::INCLUDE_FAILED,
                head_span,
                msg!("E0601-sample-unavailable", path = path),
            ));
            return;
        };
        loader.load_bytes(path)
    };
    match loaded {
        Ok(data) => {
            // 同じスロット・同じ渡し先に書き直したら、あとの指定が優先（渡し先の違うものは残し、
            // 音源ごとに後に書いたものを使う）
            samples.retain(|s| !(s.slot == slot && s.on == on));
            samples.push(crate::synth::SampleAsset {
                slot,
                path: path.to_string(),
                root_key,
                data,
                looping,
                on,
                span: head_span,
            });
        }
        Err(e) => diags.push(Diagnostic::error(codes::INCLUDE_FAILED, head_span, e)),
    }
}

/// `#sample`・`#wavetable` の頭 `スロット "パス" 残り` を読み、(スロット, パス, パスの後ろ) を返す。
/// スロットが 0〜255 の数でない・パスが `"` で囲まれていない・空のときは `None`（どちらの指定も E0228 で
/// 書き方を案内する）。スロットの上限は指定ごとに違うので、呼ぶ側で確かめる。
fn slot_and_path(rest: &str) -> Option<(u8, &str, &str)> {
    let (slot, after) = rest.split_once(char::is_whitespace)?;
    let body = after.trim().strip_prefix('"')?;
    let (path, tail) = body.split_once('"')?;
    let slot = slot.parse::<u8>().ok()?;
    (!path.is_empty()).then_some((slot, path, tail))
}

/// `loop=` の値：`off`・`始まり`・`始まり,終わり`（元の WAV のサンプルの位置。終わりは含まず、始まりより後ろ）。
fn parse_loop(v: &str) -> Option<crate::synth::SampleLoop> {
    use crate::synth::SampleLoop;
    if v == "off" {
        return Some(SampleLoop::Off);
    }
    let (a, b) = match v.split_once(',') {
        Some((a, b)) => (a, Some(b)),
        None => (v, None),
    };
    let start = a.parse::<u32>().ok()?;
    let end = match b {
        Some(b) => {
            let e = b.parse::<u32>().ok()?;
            (e > start).then_some(e)?;
            Some(e)
        }
        None => None,
    };
    Some(SampleLoop::Frames { start, end })
}

/// 組み込みの録音 `音源/名前`（`@` の後ろ。今は `pcm/kick` などのドラムキット）の WAV のバイト列。
/// 見つからなければ理由の文（E0601）。
fn builtin_sample(name: &str, path: &str) -> Result<std::sync::Arc<[u8]>, Message> {
    #[cfg(feature = "pcm")]
    {
        let kit = crate::synth::pcm::kit::NAMES;
        if let Some(wav) = name
            .strip_prefix("pcm/")
            .and_then(crate::synth::pcm::kit::wav)
        {
            return Ok(wav);
        }
        let names: Vec<String> = kit.iter().map(|n| format!("@pcm/{n}")).collect();
        Err(msg!(
            "E0601-sample-builtin",
            path = path,
            names = names.join(", ")
        ))
    }
    #[cfg(not(feature = "pcm"))]
    {
        let _ = name;
        Err(msg!("E0601-sample-builtin", path = path, names = "-"))
    }
}

/// 組み込みの音色集 `音源/名前`（`@` の後ろ）の本文。見つからなければ理由の文（E0601）。
fn library_text(name: &str, synths: &[&SynthSpec]) -> Result<&'static str, Message> {
    let path = format!("@{name}");
    let (synth, file) = name.split_once('/').unwrap_or((name, ""));
    let with_files: Vec<&SynthSpec> = synths
        .iter()
        .copied()
        .filter(|s| !s.tone_files.is_empty())
        .collect();
    let Some(spec) = with_files.iter().find(|s| s.matches(synth)) else {
        if with_files.is_empty() {
            return Err(msg!("E0601-library-none", path = path));
        }
        let names: Vec<String> = with_files
            .iter()
            .map(|s| format!("@{}", s.library_prefix()))
            .collect();
        return Err(msg!(
            "E0601-library-synth",
            path = path,
            names = names.join(", ")
        ));
    };
    match spec.tone_file(file) {
        Some(f) => Ok(f.text),
        None => {
            let names: Vec<String> = spec
                .tone_files
                .iter()
                .map(|f| format!("@{}/{}", spec.library_prefix(), f.name))
                .collect();
            Err(msg!(
                "E0601-library-file",
                path = path,
                names = names.join(", ")
            ))
        }
    }
}
