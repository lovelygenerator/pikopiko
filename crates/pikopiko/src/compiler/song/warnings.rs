//! 展開のあとで出す警告：使っていない定義（`unused_definition_warnings`）、音程を持たない音色
//! （ノイズだけ・ブザー音）で音程を書いたとき（`unpitched_warnings`）や、トラックの長さのずれ。
//! 音源ごとの検査（その音源で効かない書き方。`synth_warnings` にまとめ、展開は音源ごとにそれを呼ぶ）。
//! 診断の文に入れる音長の書き方（`notation_ticks`・`rest_text`）もここに置く。
//!
//! 警告は曲を作ることを止めない（`Song` は返る）。

use super::*;

/// バズ音とみなすエンベロープの繰り返しの速さの下限（Hz）。これより遅い繰り返しは音量の揺れ
/// （トレモロ）として聞こえ、音の高さは周期レジスタで決まるので、音程エフェクトは効く。
pub(super) const BUZZ_MIN_HZ: u64 = 20;

/// ハードウェアエンベロープのパラメータ（`%env` `%env_shape` `%env_period`）の番号と既定値。
/// この 3 つを持つ音源（AY-3-8912・YM2149）でだけ、バズ音を見分ける。
pub(super) struct BuzzParams {
    pub(super) env: u8,
    pub(super) shape: u8,
    pub(super) period: u8,
    pub(super) shape_default: u32,
    pub(super) period_default: u32,
    pub(super) clock: u64,
}

impl BuzzParams {
    pub(super) fn new(spec: &SynthSpec, config: &SynthConfig) -> Option<Self> {
        let env = spec.param_index("env")?;
        let shape = spec.param_index("env_shape")?;
        let period = spec.param_index("env_period")?;
        let clock = config.get_u32("clock")?;
        Some(BuzzParams {
            env: env as u8,
            shape: shape as u8,
            period: period as u8,
            shape_default: spec.params[shape].default,
            period_default: spec.params[period].default,
            clock: u64::from(clock.max(1)),
        })
    }

    /// 形 `shape`・周期 `period` のエンベロープが、バズ音になる速さで繰り返すなら、その速さ（Hz）。
    /// 1 回の上がり下がりは 256 × 周期 ÷ クロック 秒。のこぎり形（8・12）はそれで 1 周期、
    /// 往復形（10・14）は 2 回で 1 周期。繰り返さない形（ほかの値）は `None`。
    pub(super) fn buzz_hz(&self, shape: u32, period: u32) -> Option<u64> {
        let ramps = match shape {
            8 | 12 => 1,
            10 | 14 => 2,
            _ => return None,
        };
        let hz = self.clock / (256 * u64::from(period.max(1)) * ramps);
        (hz >= BUZZ_MIN_HZ).then_some(hz)
    }
}

/// 音程エフェクトが音の高さに効かない音を、トラックごとに最初の1つだけ警告する（W0106）。
/// `events` は tick 順に並べたもの。効かないのは次の 2 つ。
///
/// - 音の高さを持たない音色（[`SynthSpec::unpitched_tones`]。AY / YM のノイズのみ `@1` など）
/// - バズ音：`%env=1` のトラックで、ハードウェアエンベロープが繰り返し形（`%env_shape` 8・10・12・14）
///   かつ音として聞こえる速さ（[`BUZZ_MIN_HZ`] 以上）で繰り返すとき。音の高さはエンベロープの
///   周期で決まり、ビブラートなどが動かす周期レジスタの音はほとんど聞こえない
fn unpitched_warnings(
    spec: &SynthSpec,
    config: &SynthConfig,
    events: &[Event],
    tracks: usize,
    diags: &mut Vec<Diagnostic>,
) {
    let buzz = BuzzParams::new(spec, config);
    if spec.unpitched_tones.is_empty() && buzz.is_none() {
        return;
    }
    // エンベロープの形と周期は音源全体で 1 つ（どのトラックで書いても、そこから全体に効く）
    let (mut shape, mut period) = buzz
        .as_ref()
        .map_or((0, 1), |b| (b.shape_default, b.period_default));
    // (音色, ビブラートあり, デチューンあり, %env=1, 警告済み, アルペジオあり)
    let mut st = vec![(spec.default_tone, false, false, false, false, false); tracks];
    for e in events {
        if let (Some(b), EventKind::Param { id, value }) = (&buzz, e.kind) {
            if id == u16::from(b.shape) {
                shape = value;
            } else if id == u16::from(b.period) {
                period = value;
            }
        }
        let Some(t) = st.get_mut(e.track as usize) else {
            continue;
        };
        let what = match e.kind {
            EventKind::Tone(v) => {
                t.0 = v;
                None
            }
            EventKind::Vibrato(v) => {
                t.1 = v.is_some();
                None
            }
            EventKind::Detune(v) => {
                t.2 = v.is_some();
                None
            }
            EventKind::Arp(v) => {
                t.5 = v.is_some();
                None
            }
            EventKind::Param { id, value } => {
                if buzz.as_ref().is_some_and(|b| id == u16::from(b.env)) {
                    t.3 = value == 1;
                }
                None
            }
            EventKind::NoteOn { .. } | EventKind::Chord { .. } if t.1 || t.2 || t.5 => {
                Some(match (t.1, t.2, t.5) {
                    (true, true, false) => term("vibrato-and-detune"),
                    (true, false, false) => term("vibrato"),
                    (false, true, false) => term("detune"),
                    (false, false, true) => term("arpeggio"),
                    _ => term("pitch-effects"),
                })
            }
            EventKind::Portamento { .. } => Some(term("portamento")),
            _ => None,
        };
        let (Some(what), false) = (what, t.4) else {
            continue;
        };
        let message = if spec.is_unpitched(t.0) {
            msg!(
                "W0106-unpitched",
                synth = spec.name,
                tone = t.0,
                tone_desc =
                    DiagArg::term_in(crate::synth::text_key::tone(spec.name, t.0), spec.texts),
                what = what
            )
        } else if let Some(hz) = buzz
            .as_ref()
            .filter(|_| t.3)
            .and_then(|b| b.buzz_hz(shape, period))
        {
            msg!(
                "W0106-buzz",
                hz = hz,
                shape = shape,
                period = period,
                what = what
            )
        } else {
            continue;
        };
        t.4 = true;
        diags.push(Diagnostic::warning(
            codes::PITCH_EFFECT_ON_UNPITCHED,
            e.span,
            message,
        ));
    }
}

/// 音源ごとの検査をまとめて行う（音源を組み合わせた曲では、`events` はその音源のトラックだけ）。
/// どれも音を変えない警告で、音源の性質（[`SynthSpec`]）と設定から、その音源で効かない書き方を知らせる。
/// 新しい音源ごとの警告はここに並べる。
pub(super) fn synth_warnings(
    spec: &SynthSpec,
    config: &SynthConfig,
    events: &[Event],
    tracks: usize,
    diags: &mut Vec<Diagnostic>,
) {
    unpitched_warnings(spec, config, events, tracks, diags);
    duty_warnings(spec, events, diags);
    wave_warnings(spec, events, diags);
    fm_warnings(spec, events, diags);
    empty_sample_slot_warnings(spec, config, events, diags);
    pcm_slot_warnings(spec, config, events, diags);
    reverse_reverb_warnings(spec, config, events, diags);
}

/// 曲で最初に `hit` に当たったイベントの位置に、警告を 1 つだけ出す（同じ注意を何度も並べない。
/// 動作は変えない警告のための共通の形）。文は当たったときだけ作る。
fn warn_first(
    events: &[Event],
    hit: impl Fn(&EventKind) -> bool,
    code: &'static str,
    message: impl FnOnce() -> crate::compiler::diagnostic::Message,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(e) = events.iter().find(|e| hit(&e.kind)) {
        diags.push(Diagnostic::warning(code, e.span, message()));
    }
}

/// 音色の番号がデューティ比・波形の選択ではない音源（[`SynthSpec::duty_tones`] が `false`）で
/// 音色エンベロープ `@duty` を選んだとき、曲で最初の 1 か所だけ警告する（W0114）。
/// `@duty off` は警告しない。
fn duty_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.duty_tones {
        return;
    }
    warn_first(
        events,
        |k| matches!(k, EventKind::Duty(Some(_))),
        codes::DUTY_ON_TONE_SYNTH,
        || msg!("W0114-duty", synth = spec.name),
        diags,
    );
}

/// 波形メモリを持たない音源（[`SynthSpec::wave_memory`] が `false`）で `@wave` を選んだとき、
/// 曲で最初の 1 か所だけ警告する（W0116）。動作は変えない（音源は波形を受け取らず、音は変わらない）。
fn wave_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.wave_memory {
        return;
    }
    warn_first(
        events,
        |k| matches!(k, EventKind::Wave(_)),
        codes::WAVE_WITHOUT_MEMORY,
        || msg!("W0116-wave", synth = spec.name),
        diags,
    );
}

/// FM 音源の音色（`@fm`）を受け取らない音源（`SynthSpec::fm_patches` が偽）で `@fm` を使ったとき、
/// 曲で最初の 1 か所だけ警告する（W0116）。動作は変えない（音源は音色を受け取らず、音は変わらない）。
fn fm_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.fm_patches {
        return;
    }
    warn_first(
        events,
        |k| matches!(k, EventKind::FmPatch(_)),
        codes::WAVE_WITHOUT_MEMORY,
        || msg!("W0116-fm", synth = spec.name),
        diags,
    );
}

/// 録音を鳴らす音源 `pcm` で、音色（`@n`）が `#sample` のないスロットを選んだとき、スロットごとに最初の
/// 1 か所だけ警告する（W0115）。空のスロットを選んだチャンネルは鳴らない。
fn pcm_slot_warnings(
    spec: &SynthSpec,
    config: &SynthConfig,
    events: &[Event],
    diags: &mut Vec<Diagnostic>,
) {
    if spec.name != "pcm" {
        return;
    }
    let mut seen = [false; 256];
    for e in events {
        let EventKind::Tone(t) = e.kind else {
            continue;
        };
        if seen[usize::from(t)] || config.samples.iter().any(|a| a.slot == t) {
            continue;
        }
        seen[usize::from(t)] = true;
        diags.push(Diagnostic::warning(
            codes::EMPTY_SAMPLE_SLOT,
            e.span,
            msg!("W0115-pcm", tone = t),
        ));
    }
}

/// 粒を読む録音のスロット（`%gr_src`。1〜 が `#sample` のスロット番号 + 1）を選んだのに、
/// そのスロットに `#sample` がないとき、スロットごとに最初の 1 か所だけ警告する（W0115）。
/// 空のスロットを読むグラニュラーは何も鳴らさず元の音だけを通す。
/// `gr_src` を持たない音源では何もしない。
fn empty_sample_slot_warnings(
    spec: &SynthSpec,
    config: &SynthConfig,
    events: &[Event],
    diags: &mut Vec<Diagnostic>,
) {
    let Some(id) = spec.param_index("gr_src") else {
        return;
    };
    let mut seen = [false; 256];
    for e in events {
        let EventKind::Param { id: pid, value } = e.kind else {
            continue;
        };
        if usize::from(pid) != id || value == 0 {
            continue;
        }
        let slot = value - 1;
        if slot > 255 || seen[slot as usize] {
            continue;
        }
        if config.samples.iter().any(|a| u32::from(a.slot) == slot) {
            continue;
        }
        seen[slot as usize] = true;
        diags.push(Diagnostic::warning(
            codes::EMPTY_SAMPLE_SLOT,
            e.span,
            msg!("W0115-slot", value = value, slot = slot),
        ));
    }
}

/// 逆再生リバーブの量（`%rrev`）を 0 より大きくしたのに、音源のオプション `rrev_lead`（先読みの長さ）が
/// ない・0 のとき、曲で最初の 1 か所だけ警告する（W0126）。先読みがないと逆再生リバーブの仕組みは作られず、
/// `%rrev` は何もしない。動作は変えない（書いた曲の音はそのまま）。
///
/// 対象は `rrev_lead` をオプションに持つ音源だけ（`va`）。`rrev` を受け取るだけで働かせない音源
/// （効果音の音源）は、取扱説明書に「働かない」と書いてあるので出さない。
fn reverse_reverb_warnings(
    spec: &SynthSpec,
    config: &SynthConfig,
    events: &[Event],
    diags: &mut Vec<Diagnostic>,
) {
    if !spec.options.iter().any(|o| o.name == "rrev_lead")
        || config.get_u32("rrev_lead").unwrap_or(0) > 0
    {
        return;
    }
    let Some(id) = spec.param_index("rrev") else {
        return;
    };
    warn_first(
        events,
        |k| matches!(*k, EventKind::Param { id: pid, value } if usize::from(pid) == id && value > 0),
        codes::REVERSE_REVERB_WITHOUT_LEAD,
        || msg!("W0126-rrev", synth = spec.name),
        diags,
    );
}

/// 内部の tick を、MML に書く tick（全音符 = 1920）で表した文字列にする（診断の文用）。
/// 7 連符などで割り切れないときは小数第 2 位まで。
pub(crate) fn notation_ticks(ticks: u64) -> String {
    let s = NOTATION_SCALE as u64;
    if ticks % s == 0 {
        (ticks / s).to_string()
    } else {
        format!("{:.2}", ticks as f64 / s as f64)
    }
}

/// `ticks` の長さの休符を、`^` でつないだ文字列（例：`r2^8`）にする（W0107 の修正の案内）。
/// 全音符を超える分は `1` を並べ、残りはつなぐ数がいちばん少なくなる音長の組み合わせにする
/// （同じ数なら 2 の累乗の音長、次に 3 連符の音長を選ぶ）。
pub(super) fn rest_text(ticks: u64) -> String {
    let whole = WHOLE_TICKS as u64;
    // 使える音長（n 分音符の n）と、その好ましさ（小さいほうがよい）
    let lens: Vec<(u32, u64, u64)> = (1..=MAX_LENGTH_NUMBER)
        .filter(|n| WHOLE_TICKS % n == 0)
        .map(|n| {
            let penalty = if n.is_power_of_two() {
                0
            } else if n % 3 == 0 && (n / 3).is_power_of_two() {
                1
            } else if NOTATION_WHOLE % n == 0 {
                2
            } else {
                // 7 連符などは、ほかで書けないときだけ使う
                3
            };
            (n, (WHOLE_TICKS / n) as u64, penalty)
        })
        .collect();
    let rem = (ticks % whole) as usize;
    // best[t] = (費用, 最後に使った音長の添字)。費用 = 個数 × 100 + 好ましさの和
    let mut best: Vec<(u64, usize)> = vec![(u64::MAX, 0); rem + 1];
    best[0] = (0, 0);
    for t in 1..=rem {
        for (i, &(_, len, pen)) in lens.iter().enumerate() {
            let len = len as usize;
            if len <= t && best[t - len].0 != u64::MAX {
                let c = best[t - len].0 + 100 + pen;
                if c < best[t].0 {
                    best[t] = (c, i);
                }
            }
        }
    }
    if best[rem].0 == u64::MAX {
        // 音長の組み合わせで書けない半端な長さは、tick で書く（`r%n`、表記上の tick）
        let mut out = String::from("r");
        for _ in 0..ticks / whole {
            out.push_str("1^");
        }
        out.push_str(&format!(
            "%{}",
            (rem as u64).div_ceil(NOTATION_SCALE as u64)
        ));
        return out;
    }
    let mut parts: Vec<u32> = vec![1; (ticks / whole) as usize];
    let mut t = rem;
    while t > 0 {
        let (n, len, _) = lens[best[t].1];
        parts.push(n);
        t -= len as usize;
    }
    parts.sort_unstable();
    let mut out = String::from("r");
    for (i, n) in parts.iter().enumerate() {
        if i > 0 {
            out.push('^');
        }
        out.push_str(&n.to_string());
    }
    out
}

/// 使っていない定義（マクロ・エンベロープ・ビブラート・デチューン・アルペジオ・ショット）を知らせる。
///
/// ショットの中身で使っている定義も、使ったことにする。読み込んだ定義（`#include`・共有の定義）は、
/// 使っていなくても知らせない（ほかの曲のための定義が入っているのは普通のため）。
pub(super) fn unused_definition_warnings(ex: &mut Expander<'_>) {
    let ast = ex.ast;
    for (i, l) in ast.layers.iter().enumerate() {
        if !ex.layer_used[i] && l.span.is_main() {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_LAYER,
                l.span,
                msg!("W0118-unused", name = l.name),
            ));
        }
    }
    let mut in_shots = ShotRefs::default();
    for s in &ast.shots {
        in_shots.collect(ast, &s.nodes);
    }
    for (i, m) in ast.macros.iter().enumerate() {
        if !ex.used[i] && m.span.is_main() && !in_shots.macros.contains(&m.name) {
            // マクロ同士の参照も見る
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_MACRO,
                m.span,
                msg!("W0101-unused", name = m.name),
            ));
        }
    }
    let diags = &mut ex.diags;
    warn_unused(
        diags,
        &ast.envelopes,
        |i| ex.env_map[i].is_some(),
        &in_shots.envelopes,
        codes::UNUSED_ENVELOPE,
        |name| msg!("W0104-unused", name = name),
    );
    warn_unused(
        diags,
        &ast.vibratos,
        |i| ex.vib_map[i].is_some(),
        &in_shots.vibratos,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-vib", name = name),
    );
    warn_unused(
        diags,
        &ast.detunes,
        |i| ex.detune_map[i].is_some(),
        &in_shots.detunes,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-detune", name = name),
    );
    warn_unused(
        diags,
        &ast.arps,
        |i| ex.arp_map[i].is_some(),
        &in_shots.arps,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-arp", name = name),
    );
    warn_unused(
        diags,
        &ast.duties,
        |i| ex.duty_map[i].is_some(),
        &in_shots.duties,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-duty", name = name),
    );
    // 使った `@wavetable` に並べた波形は、`@wave` で選ばなくても使ったことにする
    warn_unused(
        diags,
        &ast.waves,
        |i| ex.wave_map[i].is_some() || ex.waves_in_tables[i],
        &in_shots.waves,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-wave", name = name),
    );
    // 帰還 7 の FM 音色は雑音が多く、音割れのように聞こえる（W0123）。曲に書いたものだけ（音色集の
    // スネアなど、わざと雑音にするものは読み込んだ側なので出さない）
    for e in &ast.fm_defs {
        if e.span.is_main() && e.values[1] == 7 {
            diags.push(Diagnostic::warning(
                codes::FM_FEEDBACK_NOISE,
                e.span,
                msg!("W0123-fm", name = e.name),
            ));
        }
    }
    warn_unused(
        diags,
        &ast.fm_defs,
        |i| ex.fm_map[i].is_some(),
        &in_shots.fms,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-fm", name = name),
    );
    warn_unused(
        diags,
        &ast.wavetable_defs,
        |i| ex.wavetable_used[i],
        &in_shots.wavetables,
        codes::UNUSED_EFFECT,
        |name| msg!("W0105-unused-wavetable", name = name),
    );
    for (i, s) in ast.shots.iter().enumerate() {
        if ex.shot_map[i].is_none() && s.span.is_main() {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_SHOT,
                s.span,
                msg!("W0111-unused", name = s.name),
            ));
        }
    }
}

/// 曲の本文に書いたのに使っていない定義の警告を、定義の書いた順に出す。`used(i)` が偽で、読み込んだ
/// 定義ではなく（`#include` の音色集の使わない定義は普通なので）、ショットの中からも参照していない
/// （`in_shot` に名前がない）定義だけ。文は種類ごとに違うので `message(名前)` で作る。
fn warn_unused<D: NamedDef>(
    diags: &mut Vec<Diagnostic>,
    defs: &[D],
    used: impl Fn(usize) -> bool,
    in_shot: &[String],
    code: &'static str,
    message: impl Fn(&str) -> crate::compiler::diagnostic::Message,
) {
    for (i, d) in defs.iter().enumerate() {
        if !used(i) && d.span().is_main() && !in_shot.iter().any(|n| n == d.name()) {
            diags.push(Diagnostic::warning(code, d.span(), message(d.name())));
        }
    }
}
