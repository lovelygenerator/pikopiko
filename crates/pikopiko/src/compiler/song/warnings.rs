//! 展開のあとで出す警告：使っていない定義（`unused_definition_warnings`）、音程を持たない音色
//! （ノイズだけ・ブザー音）で音程を書いたとき（`unpitched_warnings`）や、トラックの長さのずれ。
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
pub(super) fn unpitched_warnings(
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

/// 音色の番号がデューティ比・波形の選択ではない音源（[`SynthSpec::duty_tones`] が `false`）で
/// 音色エンベロープ `@duty` を選んだとき、曲で最初の 1 か所だけ警告する（W0114）。
/// `@duty off` は警告しない。
pub(super) fn duty_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.duty_tones {
        return;
    }
    let first = events
        .iter()
        .find(|e| matches!(e.kind, EventKind::Duty(Some(_))));
    if let Some(e) = first {
        diags.push(Diagnostic::warning(
            codes::DUTY_ON_TONE_SYNTH,
            e.span,
            msg!("W0114-duty", synth = spec.name),
        ));
    }
}

/// 波形メモリを持たない音源（[`SynthSpec::wave_memory`] が `false`）で `@wave` を選んだとき、
/// 曲で最初の 1 か所だけ警告する（W0116）。動作は変えない（音源は波形を受け取らず、音は変わらない）。
pub(super) fn wave_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.wave_memory {
        return;
    }
    let first = events.iter().find(|e| matches!(e.kind, EventKind::Wave(_)));
    if let Some(e) = first {
        diags.push(Diagnostic::warning(
            codes::WAVE_WITHOUT_MEMORY,
            e.span,
            msg!("W0116-wave", synth = spec.name),
        ));
    }
}

/// FM 音源の音色（`@fm`）を受け取らない音源（`SynthSpec::fm_patches` が偽）で `@fm` を使ったとき、
/// 曲で最初の 1 か所だけ警告する（W0116）。動作は変えない（音源は音色を受け取らず、音は変わらない）。
pub(super) fn fm_warnings(spec: &SynthSpec, events: &[Event], diags: &mut Vec<Diagnostic>) {
    if spec.fm_patches {
        return;
    }
    let first = events
        .iter()
        .find(|e| matches!(e.kind, EventKind::FmPatch(_)));
    if let Some(e) = first {
        diags.push(Diagnostic::warning(
            codes::WAVE_WITHOUT_MEMORY,
            e.span,
            msg!("W0116-fm", synth = spec.name),
        ));
    }
}

/// 録音を鳴らす音源 `pcm` で、音色（`@n`）が `#sample` のないスロットを選んだとき、スロットごとに最初の
/// 1 か所だけ警告する（W0115）。空のスロットを選んだチャンネルは鳴らない。
pub(super) fn pcm_slot_warnings(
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
pub(super) fn empty_sample_slot_warnings(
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
    for (i, e) in ast.envelopes.iter().enumerate() {
        if ex.env_map[i].is_none() && e.span.is_main() && !in_shots.envelopes.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_ENVELOPE,
                e.span,
                msg!("W0104-unused", name = e.name),
            ));
        }
    }
    for (i, e) in ast.vibratos.iter().enumerate() {
        if ex.vib_map[i].is_none() && e.span.is_main() && !in_shots.vibratos.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-vib", name = e.name),
            ));
        }
    }
    for (i, e) in ast.detunes.iter().enumerate() {
        if ex.detune_map[i].is_none() && e.span.is_main() && !in_shots.detunes.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-detune", name = e.name),
            ));
        }
    }
    for (i, e) in ast.arps.iter().enumerate() {
        if ex.arp_map[i].is_none() && e.span.is_main() && !in_shots.arps.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-arp", name = e.name),
            ));
        }
    }
    for (i, e) in ast.duties.iter().enumerate() {
        if ex.duty_map[i].is_none() && e.span.is_main() && !in_shots.duties.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-duty", name = e.name),
            ));
        }
    }
    for (i, e) in ast.waves.iter().enumerate() {
        if ex.wave_map[i].is_none()
            && !ex.waves_in_tables[i]
            && e.span.is_main()
            && !in_shots.waves.contains(&e.name)
        {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-wave", name = e.name),
            ));
        }
    }
    // 帰還 7 の FM 音色は雑音が多く、音割れのように聞こえる（W0123）。曲に書いたものだけ（音色集の
    // スネアなど、わざと雑音にするものは読み込んだ側なので出さない）
    for e in &ast.fm_defs {
        if e.span.is_main() && e.values[1] == 7 {
            ex.diags.push(Diagnostic::warning(
                codes::FM_FEEDBACK_NOISE,
                e.span,
                msg!("W0123-fm", name = e.name),
            ));
        }
    }
    for (i, e) in ast.fm_defs.iter().enumerate() {
        if ex.fm_map[i].is_none() && e.span.is_main() && !in_shots.fms.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-fm", name = e.name),
            ));
        }
    }
    for (i, e) in ast.wavetable_defs.iter().enumerate() {
        if !ex.wavetable_used[i] && e.span.is_main() && !in_shots.wavetables.contains(&e.name) {
            ex.diags.push(Diagnostic::warning(
                codes::UNUSED_EFFECT,
                e.span,
                msg!("W0105-unused-wavetable", name = e.name),
            ));
        }
    }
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
