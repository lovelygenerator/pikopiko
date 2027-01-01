//! 機械可読の報告（`serde` 機能）。CLI の `--json` と MCP サーバーが同じ JSON を返すための共通部品。

use std::borrow::Cow;

use serde::Serialize;

use crate::compiler::diagnostic::{Diagnostic, Severity};
use crate::synth::{OptionKind, Scope, SynthSpec};

/// 検査の結果（`pikopiko check --json`、MCP の `check_mml`）。
///
/// JSON は `ok`・`errors`・`warnings`・`diagnostics` の順。診断の `message` は `lang` の言語
/// （[`CheckReport::in_lang`]、既定は英語）。`lang` そのものは JSON に出さない。
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct CheckReport {
    /// エラーがなく、曲として鳴らせる。
    pub ok: bool,
    pub errors: usize,
    pub warnings: usize,
    pub diagnostics: Vec<Diagnostic>,
    /// 診断の `message` の言語。
    pub lang: &'static str,
    /// 使う側が作った診断の文（[`CheckReport::with_messages`]）。空なら `lang` の言語で表から作る。
    pub messages: Vec<String>,
}

impl CheckReport {
    /// 診断から報告を作る。`ok` は「エラーが1つもない」こと。`message` は言語を指定しないときの
    /// 言語（英語）。表示の言語にするには [`CheckReport::in_lang`]。
    pub fn new(diagnostics: Vec<Diagnostic>) -> Self {
        let errors = diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count();
        CheckReport {
            ok: errors == 0,
            errors,
            warnings: diagnostics.len() - errors,
            diagnostics,
            lang: crate::text::DEFAULT_LANG,
            messages: Vec::new(),
        }
    }

    /// 診断の `message` を `lang` の言語にする（`key`・`args` は言語によらない）。
    pub fn in_lang(mut self, lang: &'static str) -> Self {
        self.lang = lang;
        self
    }

    /// 診断の `message` を `f` で作る（使う側の訳で上書きするとき。`key`・`args` は言語によらない）。
    pub fn with_messages(mut self, mut f: impl FnMut(&Diagnostic) -> String) -> Self {
        self.messages = self.diagnostics.iter().map(&mut f).collect();
        self
    }
}

impl Serialize for CheckReport {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::{SerializeSeq, SerializeStruct};
        struct Diags<'a>(&'a [Diagnostic], &'a str, &'a [String]);
        impl Serialize for Diags<'_> {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let mut seq = s.serialize_seq(Some(self.0.len()))?;
                for (i, d) in self.0.iter().enumerate() {
                    let l = d.in_lang(self.1);
                    match self.2.get(i) {
                        Some(m) => seq.serialize_element(&l.with_message(m))?,
                        None => seq.serialize_element(&l)?,
                    }
                }
                seq.end()
            }
        }
        let mut st = s.serialize_struct("CheckReport", 4)?;
        st.serialize_field("ok", &self.ok)?;
        st.serialize_field("errors", &self.errors)?;
        st.serialize_field("warnings", &self.warnings)?;
        st.serialize_field(
            "diagnostics",
            &Diags(&self.diagnostics, self.lang, &self.messages),
        )?;
        st.end()
    }
}

/// 音源の説明（`pikopiko synths --json`、MCP の `list_synths`）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct SynthDescription {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: Cow<'static, str>,
    pub max_tracks: usize,
    /// 1 トラックで同時に鳴らせる音の数（和音 `'c e g'` の音の数の上限）。
    pub polyphony: u8,
    pub default_tone: u8,
    pub tones: Vec<ToneDescription>,
    pub params: Vec<ParamDescription>,
    pub options: Vec<OptionDescription>,
    /// 音色のプリセット（`$名前` のマクロとして使う）。
    pub presets: Vec<PresetDescription>,
    /// 音色を大まかに寄せるつまみ（[`crate::synth::Knob`]）。なければ空。
    pub knobs: Vec<KnobDescription>,
    /// 組み込みの音色集の音色（`#include` の `file` を書き、トラックで `$名前` と呼ぶ）。なければ空。
    pub library: Vec<LibraryToneDescription>,
}

/// 音色集（`#include "@va/bass"`）の音色 1 つ。
///
/// 中身（`@n %…`）は載せない：音色集が育つと一覧が長くなりすぎ、AI は名前と種類と説明で選んで
/// `#include` と `$名前` を書けば足りるため（中身はファイルを開けば読める）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct LibraryToneDescription {
    pub name: &'static str,
    pub kind: &'static str,
    /// `#include` に書く名前（`@va/bass`）。
    pub file: String,
    /// 楽器の名前（`piano` など）。同じ値の音色が同じ楽器のバリエーション。楽器に分けていない音色集では出さない。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instrument: Option<&'static str>,
    pub description: Cow<'static, str>,
}

/// 音源の大まかなつまみ（[`crate::synth::Knob`]）。
///
/// AI（MCP の `list_synths`）と人（CLI の `synths`）に、つまみの意味と中身を同じ形で見せる。
/// `targets` を載せるのは、AI が `%名前=値` を自分で書くときにも、どのパラメータをどの向きに
/// 動かせばよいかが分かるようにするため（つまみで直すときは `edit_timbre` が計算する）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct KnobDescription {
    pub name: &'static str,
    /// 表示名（「明るさ」など）。
    pub label: Cow<'static, str>,
    /// 何を動かすか。
    pub description: Cow<'static, str>,
    /// 動かすパラメータと 1 段あたりの変化量。段は `-steps`〜`+steps`。
    pub targets: Vec<KnobTarget>,
    /// 段の最大（[`crate::synth::KNOB_STEPS`]）。
    pub steps: i32,
}

/// つまみが動かすパラメータ 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KnobTarget {
    pub param: &'static str,
    pub per_step: i32,
}

/// 音源の音色のプリセット。`macro` の行を曲の先頭に書き、トラックで `$名前` と呼ぶ。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct PresetDescription {
    pub name: &'static str,
    pub kind: &'static str,
    pub description: Cow<'static, str>,
    /// 曲の先頭に書くマクロの定義（`$名前 = 中身`）。
    #[serde(rename = "macro")]
    pub macro_line: String,
    /// マクロの中身が使う定義の行（マクロの行より前に書く）。空なら JSON に出さない。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub defs: Vec<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ToneDescription {
    pub id: u8,
    pub description: Cow<'static, str>,
    /// この音色を選んだときのパラメータの値（名前 → 値。JSON ではオブジェクト）。音色がパラメータの組で決まる音源
    /// （`sfx`）だけが持ち、ほかの音源では JSON に出さない。つまみの画面が音色ごとの既定値を読むため。
    #[serde(skip_serializing_if = "ToneParams::is_empty")]
    pub params: ToneParams,
}

/// 音色ごとのパラメータの値（[`ToneDescription::params`]）。並びは音源のパラメータの順で、JSON ではオブジェクトにする。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ToneParams(pub Vec<(&'static str, u32)>);

impl ToneParams {
    /// 値がないか。
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for ToneParams {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut m = s.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            m.serialize_entry(k, v)?;
        }
        m.end()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ParamDescription {
    pub name: &'static str,
    pub min: u32,
    pub max: u32,
    pub default: u32,
    pub scope: Scope,
    pub description: Cow<'static, str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct OptionDescription {
    pub name: &'static str,
    /// 使える値（範囲なら `0〜16`、選択肢なら `a / b / c`）。
    pub values: String,
    pub default: &'static str,
    pub description: Cow<'static, str>,
}

fn option_values(k: &OptionKind, range: &str) -> String {
    match k {
        OptionKind::Range { min, max } => format!("{min}{range}{max}"),
        OptionKind::Choice(c) => c.join(" / "),
    }
}

/// 音源の一覧を報告の形にする（説明は既定の言語）。
pub fn synth_catalog(synths: &[&SynthSpec]) -> Vec<SynthDescription> {
    synth_catalog_in(synths, crate::text::DEFAULT_LANG)
}

/// 音源の一覧を報告の形にする。説明は `lang` の文（各音源の表。なければ基準の英語）。
/// 範囲の区切りも表の `term-range` で引く。
pub fn synth_catalog_in(synths: &[&SynthSpec], lang: &str) -> Vec<SynthDescription> {
    synth_catalog_with(synths, lang, &mut |_| None)
}

/// [`synth_catalog_in`] で、説明の文をキー（`synth::text_key` の形）で先に `text` から引く。`text` が
/// `None` を返したキーは音源の表の文。使う側が自分の訳で上書き・追加するときに使う。
pub fn synth_catalog_with(
    synths: &[&SynthSpec],
    lang: &str,
    text: &mut dyn FnMut(&str) -> Option<String>,
) -> Vec<SynthDescription> {
    let range: Cow<'static, str> = match text("term-range") {
        Some(t) => Cow::Owned(t),
        None => match crate::compiler::diagnostic::lookup(lang, "term-range") {
            Some([crate::text::Seg::Lit(t)]) => Cow::Borrowed(t),
            _ => Cow::Borrowed("-"),
        },
    };
    use crate::synth::text_key;
    let mut pick = |key: String, own: &'static str| -> Cow<'static, str> {
        match text(&key) {
            Some(t) => Cow::Owned(t),
            None => Cow::Borrowed(own),
        }
    };
    synths
        .iter()
        .map(|c| SynthDescription {
            name: c.name,
            aliases: c.aliases,
            description: pick(text_key::synth(c.name), c.description(lang)),
            max_tracks: c.max_tracks,
            polyphony: c.polyphony,
            default_tone: c.default_tone,
            tones: c
                .tones
                .iter()
                .map(|t| ToneDescription {
                    id: t.id,
                    description: pick(text_key::tone(c.name, t.id), c.tone_description(t.id, lang)),
                    params: ToneParams(
                        c.params
                            .iter()
                            .zip(t.params)
                            .map(|(p, &v)| (p.name, u32::from(v)))
                            .collect(),
                    ),
                })
                .collect(),
            params: c
                .params
                .iter()
                .map(|p| ParamDescription {
                    name: p.name,
                    min: p.min,
                    max: p.max,
                    default: p.default,
                    scope: p.scope,
                    description: pick(
                        text_key::param(c.name, p.name),
                        c.param_description(p.name, lang),
                    ),
                })
                .collect(),
            options: c
                .options
                .iter()
                .map(|o| OptionDescription {
                    name: o.name,
                    values: option_values(&o.kind, &range),
                    default: o.default,
                    description: pick(
                        text_key::option(c.name, o.name),
                        c.option_description(o.name, lang),
                    ),
                })
                .collect(),
            presets: c
                .presets
                .iter()
                .map(|p| PresetDescription {
                    name: p.name,
                    kind: p.kind,
                    description: pick(
                        c.preset_text_key(p.name),
                        c.preset_description(p.name, lang),
                    ),
                    macro_line: p.macro_line(),
                    defs: p.defs.to_vec(),
                })
                .collect(),
            knobs: c
                .knobs
                .iter()
                .map(|k| KnobDescription {
                    name: k.name,
                    label: pick(text_key::knob(c.name, k.name), c.knob_label(k.name, lang)),
                    description: pick(
                        text_key::knob_help(c.name, k.name),
                        c.knob_description(k.name, lang),
                    ),
                    targets: k
                        .targets
                        .iter()
                        .map(|&(param, per_step)| KnobTarget { param, per_step })
                        .collect(),
                    steps: crate::synth::KNOB_STEPS,
                })
                .collect(),
            library: crate::synth::tones::tones(c)
                .into_iter()
                .map(|t| LibraryToneDescription {
                    name: t.name,
                    kind: t.kind,
                    file: t.path(),
                    instrument: t.instrument,
                    description: pick(t.text_key(), c.library_description(t.name, lang)),
                })
                .collect(),
        })
        .collect()
}

/// イベント列バイナリの大きさの内訳（`pikopiko build --json`、MCP の `build_mml`）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct BuildSizes {
    pub total: usize,
    pub header: usize,
    /// ヘッダーのうちエンベロープ表のバイト数。
    pub envelopes: usize,
    /// トラック名とバイト数。
    pub tracks: Vec<(String, usize)>,
    /// 後方参照を使わなかった場合のバイト数。
    pub uncompressed: usize,
}

impl BuildSizes {
    pub fn new(song: &crate::Song, stats: &crate::export::binary::EncodeStats) -> Self {
        BuildSizes {
            total: stats.total,
            header: stats.header,
            envelopes: stats.envelopes,
            tracks: song
                .tracks
                .iter()
                .cloned()
                .zip(stats.tracks.iter().copied())
                .collect(),
            uncompressed: stats.header + stats.uncompressed.iter().sum::<usize>(),
        }
    }
}

/// 書き出した波形の統計。耳で確かめられないAIが、無音や割れに気づくためのもの。
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[non_exhaustive]
pub struct AudioStats {
    /// 最大振幅（0.0〜1.0）。
    pub peak: f32,
    /// 全体の実効値（RMS）。
    pub rms: f32,
    /// ±1.0 に張り付いた（割れた）フレームの数。
    pub clipped_frames: usize,
    /// まったく鳴っていない。
    pub silent: bool,
    /// 最初に音が出るまでの無音（秒）。
    pub silent_head_secs: f64,
    /// 最後に音が消えてからの無音（秒）。
    pub silent_tail_secs: f64,
}

/// 無音とみなす振幅。
const SILENCE: f32 = 1e-3;

/// 波形の統計を取る。
pub fn audio_stats(samples: &[[f32; 2]], sample_rate: u32) -> AudioStats {
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut clipped = 0usize;
    let mut first: Option<usize> = None;
    let mut last = 0usize;
    for (i, f) in samples.iter().enumerate() {
        let m = f[0].abs().max(f[1].abs());
        peak = peak.max(m);
        sum_sq += f64::from(f[0]).powi(2) + f64::from(f[1]).powi(2);
        if m >= 1.0 {
            clipped += 1;
        }
        if m > SILENCE {
            first.get_or_insert(i);
            last = i;
        }
    }
    let rms = if samples.is_empty() {
        0.0
    } else {
        (sum_sq / (samples.len() as f64 * 2.0)).sqrt() as f32
    };
    let sr = f64::from(sample_rate.max(1));
    match first {
        None => AudioStats {
            peak,
            rms,
            clipped_frames: clipped,
            silent: true,
            silent_head_secs: samples.len() as f64 / sr,
            silent_tail_secs: 0.0,
        },
        Some(f) => AudioStats {
            peak,
            rms,
            clipped_frames: clipped,
            silent: false,
            silent_head_secs: f as f64 / sr,
            silent_tail_secs: (samples.len() - 1 - last) as f64 / sr,
        },
    }
}

/// AI に渡すツールの説明文と使い方の案内。MCP サーバー（`pikopiko-mcp`）が使い、
/// AI と連携する他のツールも同じ文を使える。文は `locales/tools-<言語>.ftl` にある
/// （ビルドのときに表になる）。言語で選ぶときは [`tools::for_lang`]。
pub mod tools {
    /// ツールの説明文と案内の一揃い（1 つの言語の分）。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[non_exhaustive]
    pub struct Texts {
        pub get_spec: &'static str,
        pub list_synths: &'static str,
        pub check_mml: &'static str,
        pub describe_mml: &'static str,
        pub build_mml: &'static str,
        pub render_mml: &'static str,
        /// 音色を直す（置き場所の一覧・候補への差し替え・つまみ・パラメータ）。
        pub edit_timbre: &'static str,
        /// 音色を試聴フレーズで鳴らして測る。
        pub measure_tone: &'static str,
        /// 組み込みの音色集の 1 ファイルの中身を読む。
        pub get_tones: &'static str,
        /// MML を整形する。
        pub format_mml: &'static str,
        /// MML を移調する。
        pub transpose_mml: &'static str,
        /// 使い方の案内（MCP サーバーの instructions）。
        pub guide: &'static str,
    }

    /// 表のキーの文（値の場所のない文。`lang` になければ基準の英語、それもなければ空）。
    fn get(key: &str, lang: &str) -> &'static str {
        match crate::compiler::diagnostic::lookup(lang, key) {
            Some([crate::text::Seg::Lit(t)]) => t,
            _ => "",
        }
    }

    /// 言語タグ（`en`・`ja` など）に合う一揃い（言語の部分で選ぶ。表にない言語は英語）。
    pub fn for_lang(lang: &str) -> Texts {
        let lang = if crate::is_japanese(lang) { "ja" } else { "en" };
        Texts {
            get_spec: get("tool-get-spec", lang),
            list_synths: get("tool-list-synths", lang),
            check_mml: get("tool-check-mml", lang),
            describe_mml: get("tool-describe-mml", lang),
            build_mml: get("tool-build-mml", lang),
            render_mml: get("tool-render-mml", lang),
            edit_timbre: get("tool-edit-timbre", lang),
            measure_tone: get("tool-measure-tone", lang),
            get_tones: get("tool-get-tones", lang),
            format_mml: get("tool-format-mml", lang),
            transpose_mml: get("tool-transpose-mml", lang),
            guide: get("tool-guide", lang),
        }
    }

    /// ツールの引数 `name`（`mml`・`include_hex` など）の説明。表になければ `None`。
    pub fn param(name: &str, lang: &str) -> Option<&'static str> {
        let lang = if crate::is_japanese(lang) { "ja" } else { "en" };
        let t = get(&format!("tool-param-{}", name.replace('_', "-")), lang);
        (!t.is_empty()).then_some(t)
    }
}
