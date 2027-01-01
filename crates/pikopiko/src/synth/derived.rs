//! 定義から作る音源（派生音源）：既存の音源の上に、チャンネル数・使える音色・パラメータの範囲を
//! 絞った「型紙」の音源を足す部品。
//!
//! 何のためにあるか：ゲームの独自の音源の制約（チャンネル数・使える波形・パラメータの範囲）を、
//! Rust を組み立て直さずに（配布済みの CLI・MCP で）試聴できるようにするため。**信号処理は足さない**：
//! 鳴らす実体は土台の音源の `create` そのままで、音は土台と同じ。変えるのは、検査で受け付ける範囲だけ
//! （範囲の外は、土台の音源と同じ診断で誤りになる）。定義の形式（TOML など）は使う側が持ち、
//! ここは作られた [`SynthDef`] を [`SynthSpec`] にして [`register`] で一覧（[`super::all`]）へ入れる。
//!
//! 約束：
//! - 土台にできるのは、機能で入れた静的な一覧（[`super::ALL`]）の音源だけ（派生の上に派生は作らない）。
//! - パラメータの並びは土台と同じにする（コンパイラは `%名前` を並びの位置で音源へ渡すため）。
//!   `params` を書いたときは、書かなかったパラメータを土台の既定値に固定する（範囲を 1 点にする）。
//!   書いた範囲は土台の範囲の内側でなければならない。既定値は一覧に見せるだけで、音は変えない。
//! - 名前は既存の音源の名前・別名と重ならない。登録は一覧が使われはじめる前（プログラムの最初）に行う。
//! - 作った [`SynthSpec`] は `Box::leak` で `&'static` にする（プロセスの間だけ残る。1 回読むだけの
//!   CLI・MCP のための割り切りで、何度も作り直す用途には向かない）。

use std::sync::Mutex;

use super::{text_key, ParamInfo, SynthConfig, SynthSpec, ToneInfo};
use crate::synth::Synth;
use crate::text::{Catalog, Seg};

/// 定義のパラメータ 1 つ。省いた項目は土台のものを使う。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct ParamDef {
    pub name: String,
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub default: Option<u32>,
}

pikopiko_runtime::with_setters!(impl ParamDef {
    with_name => name: String,
    with_min => min: Option<u32>,
    with_max => max: Option<u32>,
    with_default => default: Option<u32>,
});

/// 派生音源の定義。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct SynthDef {
    /// `#synth` で指定する名前（英小文字で始まり、英小文字・数字・`-`・`_`）。
    pub name: String,
    /// 土台の音源の名前（別名でもよい）。
    pub base: String,
    /// チャンネル数（トラック数の上限）。省くと土台と同じ。土台の上限を超えられない。
    pub channels: Option<usize>,
    /// 使える音色（`@n` の番号）。省くと土台と同じ。土台にない番号は誤り。
    pub tones: Option<Vec<u8>>,
    /// 使えるパラメータ。省くと土台と同じ。書くと、ここにないパラメータは土台の既定値に固定される。
    pub params: Option<Vec<ParamDef>>,
    /// 説明（言語, 文）。
    pub description: Vec<(String, String)>,
}

pikopiko_runtime::with_setters!(impl SynthDef {
    with_name => name: String,
    with_base => base: String,
    with_channels => channels: Option<usize>,
    with_tones => tones: Option<Vec<u8>>,
    with_params => params: Option<Vec<ParamDef>>,
    with_description => description: Vec<(String, String)>,
});

/// 定義から音源を作れなかった理由（表示の文は使う側が作る）。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeriveError {
    /// 名前が使えない。
    BadName(String),
    /// 名前が既存の音源の名前・別名・登録済みの派生音源と重なる。
    NameTaken(String),
    /// 土台の音源がない（静的な一覧にない）。
    UnknownBase(String),
    /// チャンネル数が 1 未満、または土台の上限（`max`）を超える。
    BadChannels { value: usize, max: usize },
    /// 使える音色に土台にない番号がある、または空。
    UnknownTone(u8),
    /// 土台にないパラメータ。
    UnknownParam(String),
    /// パラメータの範囲が土台の範囲の外、または `min <= default <= max` でない。
    BadParamRange(String),
    /// 一覧（[`super::all`]）が使われはじめたあとで、登録できない。
    TooLate,
}

impl crate::text::Localized for DeriveError {
    fn text_key(&self) -> &'static str {
        match self {
            DeriveError::BadName(_) => "err-derive-bad-name",
            DeriveError::NameTaken(_) => "err-derive-name-taken",
            DeriveError::UnknownBase(_) => "err-derive-unknown-base",
            DeriveError::BadChannels { .. } => "err-derive-bad-channels",
            DeriveError::UnknownTone(_) => "err-derive-unknown-tone",
            DeriveError::UnknownParam(_) => "err-derive-unknown-param",
            DeriveError::BadParamRange(_) => "err-derive-bad-param-range",
            DeriveError::TooLate => "err-derive-too-late",
        }
    }

    fn text_args(&self, f: &mut dyn FnMut(&'static str, crate::text::TextArg<'_>)) {
        use crate::text::TextArg::{Int, Str};
        match self {
            DeriveError::BadName(n) | DeriveError::NameTaken(n) => f("name", Str(n)),
            DeriveError::UnknownBase(b) => f("base", Str(b)),
            DeriveError::BadChannels { value, max } => {
                f("value", Int(*value as i64));
                f("max", Int(*max as i64));
            }
            DeriveError::UnknownTone(t) => f("tone", Int(i64::from(*t))),
            DeriveError::UnknownParam(p) | DeriveError::BadParamRange(p) => f("param", Str(p)),
            DeriveError::TooLate => {}
        }
    }

    fn catalogs(&self) -> &'static [crate::text::Catalog] {
        crate::text_table::CATALOGS
    }
}

impl core::fmt::Display for DeriveError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        crate::text::write_localized(f, self, crate::text::DEFAULT_LANG)
    }
}

impl std::error::Error for DeriveError {}

/// 派生音源の名前から、土台の音源と、チャンネル数の上限を引く表（`create`・`key_range` が使う）。
static DERIVED: Mutex<Vec<(&'static str, &'static SynthSpec)>> = Mutex::new(Vec::new());
/// 登録された派生音源（[`super::all`] が [`super::ALL`] の後ろに並べる）。
pub(super) static EXTRA: Mutex<Vec<&'static SynthSpec>> = Mutex::new(Vec::new());

fn leak<T>(v: Vec<T>) -> &'static [T] {
    Box::leak(v.into_boxed_slice())
}

fn leak_str(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

fn valid_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// 派生音源の土台（名前で引く）。派生音源でなければ `None`。
fn base_of(name: &str) -> Option<&'static SynthSpec> {
    DERIVED
        .lock()
        .ok()?
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, b)| *b)
}

/// 土台の音源が読む設定（名前を土台のものにする）。
fn base_config(base: &SynthSpec, config: &SynthConfig) -> SynthConfig {
    SynthConfig {
        name: base.name.to_string(),
        ..config.clone()
    }
}

fn derived_create(config: &SynthConfig, sample_rate: u32, channels: usize) -> Box<dyn Synth> {
    // 登録のない名前は作られない（`find` が派生音源の `SynthSpec` を返したときだけ呼ばれる）。
    let base = base_of(&config.name).unwrap_or(super::basic::FALLBACK);
    (base.create)(&base_config(base, config), sample_rate, channels)
}

fn derived_key_range(config: &SynthConfig) -> (u8, u8) {
    let base = base_of(&config.name).unwrap_or(super::basic::FALLBACK);
    (base.key_range)(&base_config(base, config))
}

/// 定義から [`SynthSpec`] を作る（登録はしない。呼び出しごとに 1 つ `Box::leak` する）。
/// 名前の重なりは `taken`（すでにある音源の一覧）で調べる。
fn derive(def: &SynthDef, taken: &[&SynthSpec]) -> Result<&'static SynthSpec, DeriveError> {
    if !valid_name(&def.name) {
        return Err(DeriveError::BadName(def.name.clone()));
    }
    if taken.iter().any(|s| s.matches(&def.name)) {
        return Err(DeriveError::NameTaken(def.name.clone()));
    }
    let base: &'static SynthSpec = super::registry::ALL
        .iter()
        .copied()
        .find(|s| s.matches(&def.base))
        .ok_or_else(|| DeriveError::UnknownBase(def.base.clone()))?;
    let channels = match def.channels {
        None => base.max_tracks,
        Some(n) if n >= 1 && n <= base.max_tracks => n,
        Some(n) => {
            return Err(DeriveError::BadChannels {
                value: n,
                max: base.max_tracks,
            })
        }
    };
    let tones: Vec<ToneInfo> = match &def.tones {
        None => base.tones.to_vec(),
        Some(ids) => {
            let mut v = Vec::new();
            for &id in ids {
                let t = base
                    .tones
                    .iter()
                    .find(|t| t.id == id)
                    .ok_or(DeriveError::UnknownTone(id))?;
                if !v.contains(t) {
                    v.push(*t);
                }
            }
            if v.is_empty() {
                return Err(DeriveError::UnknownTone(0));
            }
            v
        }
    };
    let default_tone = if tones.iter().any(|t| t.id == base.default_tone) {
        base.default_tone
    } else {
        tones[0].id
    };
    let mut params: Vec<ParamInfo> = base.params.to_vec();
    if let Some(defs) = &def.params {
        for d in defs {
            if !base.params.iter().any(|p| p.name == d.name) {
                return Err(DeriveError::UnknownParam(d.name.clone()));
            }
        }
        for p in &mut params {
            match defs.iter().find(|d| d.name == p.name) {
                Some(d) => {
                    let (min, max) = (d.min.unwrap_or(p.min), d.max.unwrap_or(p.max));
                    let default = d.default.unwrap_or(p.default.clamp(min.min(max), max));
                    if min < p.min || max > p.max || min > max || default < min || default > max {
                        return Err(DeriveError::BadParamRange(d.name.clone()));
                    }
                    (p.min, p.max, p.default) = (min, max, default);
                }
                // 書かなかったものは、土台の既定値に固定する
                None => (p.min, p.max) = (p.default, p.default),
            }
        }
    }
    let name = leak_str(&def.name);
    let texts = texts(def, base, name, &tones, &params);
    Ok(Box::leak(Box::new(SynthSpec {
        name,
        aliases: &[],
        texts,
        max_tracks: channels,
        polyphony: base.polyphony,
        tones: leak(tones),
        default_tone,
        unpitched_tones: base.unpitched_tones,
        duty_tones: base.duty_tones,
        wave_memory: base.wave_memory,
        fm_patches: base.fm_patches,
        params: leak(params),
        options: base.options,
        presets: &[],
        knobs: &[],
        tone_files: &[],
        check_sample: base.check_sample,
        check_wavetable: base.check_wavetable,
        key_range: derived_key_range,
        create: derived_create,
    })))
}

/// 説明の表を作る：音源の説明は定義の `description`、音色・パラメータ・オプションの説明は土台のものを
/// 派生音源の名前のキーで引けるようにする。言語は英語・日本語と定義にあるもの。
fn texts(
    def: &SynthDef,
    base: &'static SynthSpec,
    name: &'static str,
    tones: &[ToneInfo],
    params: &[ParamInfo],
) -> &'static [Catalog] {
    let mut langs: Vec<&str> = vec!["en", "ja"];
    for (l, _) in &def.description {
        if !langs.contains(&l.as_str()) {
            langs.push(l);
        }
    }
    let mut out = Vec::new();
    for lang in langs {
        let mut entries: Vec<(&'static str, &'static [Seg])> = Vec::new();
        let mut add = |key: String, text: &str| {
            if !text.is_empty() {
                let seg: &'static [Seg] = Box::leak(Box::new([Seg::Lit(leak_str(text))]));
                entries.push((leak_str(&key), seg));
            }
        };
        let own = def
            .description
            .iter()
            .find(|(l, _)| l == lang)
            .or_else(|| def.description.iter().find(|(l, _)| l == "en"))
            .or_else(|| def.description.first())
            .map(|(_, t)| t.as_str())
            .unwrap_or_else(|| base.description(lang));
        add(text_key::synth(name), own);
        for t in tones {
            add(
                text_key::tone(name, t.id),
                base.tone_description(t.id, lang),
            );
        }
        for p in params {
            add(
                text_key::param(name, p.name),
                base.param_description(p.name, lang),
            );
        }
        for o in base.options {
            add(
                text_key::option(name, o.name),
                base.option_description(o.name, lang),
            );
        }
        entries.sort_by(|a, b| a.0.cmp(b.0));
        out.push(Catalog::new(leak_str(lang), leak(entries)));
    }
    leak(out)
}

/// 定義から音源を作って、一覧（[`super::all`]）へ登録する。一覧が使われはじめたあとは
/// [`DeriveError::TooLate`]。作った音源を返す。
pub fn register(def: &SynthDef) -> Result<&'static SynthSpec, DeriveError> {
    let mut extra = EXTRA.lock().map_err(|_| DeriveError::TooLate)?;
    if super::registry::frozen() {
        return Err(DeriveError::TooLate);
    }
    let mut taken: Vec<&SynthSpec> = super::registry::ALL.to_vec();
    taken.extend(extra.iter().copied());
    let spec = derive(def, &taken)?;
    let base = super::registry::ALL
        .iter()
        .copied()
        .find(|s| s.matches(&def.base))
        .unwrap_or(super::basic::FALLBACK);
    if let Ok(mut d) = DERIVED.lock() {
        d.push((spec.name, base));
    }
    extra.push(spec);
    Ok(spec)
}

/// `name` の音源が定義から作った派生音源なら、その土台の音源。
pub fn base_spec(name: &str) -> Option<&'static SynthSpec> {
    base_of(name)
}
