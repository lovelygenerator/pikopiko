//! 音色集（音源の組み込みの [`ToneFile`]）に入っている音色の一覧と、名前での探し方。
//!
//! 音色集のファイルは `#include "@<音源>/<ファイル>"` で読む。ここでは、人（CLI の `library`）・
//! 生成AI（MCP の `list_synths`）・エディタ（補完と音色の候補）・コンパイラ（`$名前` の補い）が
//! 「どのファイルにどの音色があるか」を同じ形で引けるよう、ファイルを音色ごとの [`LibraryTone`] に開く。
//!
//! 音色を試聴フレーズで鳴らして測る部分は [`super::measure`]（測るには音を鳴らすので、
//! 引くだけのここと分けてある）。
//!
//! ```
//! # #[cfg(feature = "va")] {
//! use pikopiko::synth::tones;
//!
//! let t = tones::find(&pikopiko::synth::va::VA, "pluck_bass").unwrap();
//! assert_eq!(t.kind, "bass");
//! assert_eq!(t.include_line(), "#include \"@va/bass\"");
//! # }
//! ```

use crate::report::tone::{AuditionOptions, Category};
use crate::synth::{text_key, SynthSpec, ToneFile};

/// 音色集の音色 1 つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LibraryTone {
    /// 音源の名前（`va`）。
    pub synth: &'static str,
    /// 読み込むときの音源の名前（[`SynthSpec::library_prefix`]。`ay-3-8912` なら `ay`）。
    pub prefix: &'static str,
    /// 入っているファイルの名前（`bass`）。
    pub file: &'static str,
    /// 種類（ファイルの種類。測る種類 [`Category`] の名前）。
    pub kind: &'static str,
    /// マクロの名前（`$` の後ろ）。
    pub name: &'static str,
    /// 中身（`@n %…`）。
    pub body: &'static str,
    /// 鳴らすトラック（ファイルの [`ToneFile::track`]。試聴フレーズもこのトラックで鳴らす）。
    pub track: char,
    /// 試聴フレーズの高さをずらすオクターブ（ファイルの [`ToneFile::octave`]）。
    pub octave: i8,
    /// 楽器の名前（`piano` など。種類より細かい分け方）。楽器に分けていない音色集では `None`。
    pub instrument: Option<&'static str>,
}

impl LibraryTone {
    /// `#include` に書く名前（`@va/bass`）。
    pub fn path(&self) -> String {
        format!("@{}/{}", self.prefix, self.file)
    }

    /// 曲の先頭に書く読み込みの行（`#include "@va/bass"`）。
    pub fn include_line(&self) -> String {
        format!("#include \"{}\"", self.path())
    }

    /// 説明の文のキー（[`text_key::library`]）。
    pub fn text_key(&self) -> String {
        text_key::library(self.synth, self.name)
    }

    /// 試聴フレーズで測るときの設定（鳴らすトラックと高さ）。
    pub fn audition_options(&self) -> AuditionOptions {
        AuditionOptions::default()
            .with_track(self.track)
            .with_octave(self.octave)
    }

    /// 測る種類（種類の名前が [`Category`] にないときは `None`）。
    pub fn category(&self) -> Option<Category> {
        Category::from_name(self.kind)
    }
}

/// 音源 `spec` の音色集の音色（ファイルの順、ファイルの中は書いた順）。まとめて読むだけのファイルは開かない。
pub fn tones(spec: &SynthSpec) -> Vec<LibraryTone> {
    spec.tone_files
        .iter()
        .flat_map(|f| of_file(spec, f))
        .collect()
}

/// 音源 `spec` の曲で読める音色集から名前で音色を探す。音色集を自分で持たない音源（YM2149）は、
/// 同じ音色集を読む音源（[`library_spec`]）の音色集から探す。読み込みの行の案内（[`includes_for`]・
/// 解析の E0401 の修正候補）に使うので、「その曲に `#include` すれば呼べるか」で探す。
pub fn find(spec: &SynthSpec, name: &str) -> Option<LibraryTone> {
    tones(library_spec(spec)?)
        .into_iter()
        .find(|t| t.name == name)
}

/// 音源 `spec` の音色集にある楽器の名前（音色の順に、重ならない）。楽器に分けていなければ空。
pub fn instruments(spec: &SynthSpec) -> Vec<&'static str> {
    let mut out = Vec::new();
    for (_, i) in spec.tone_files.iter().flat_map(|f| f.instruments) {
        if !out.contains(i) {
            out.push(*i);
        }
    }
    out
}

/// Tones of the synth's library that belong to the instrument `query` (an instrument id such as
/// `piano`, or its display name in any language). Falls back to a partial match.
///
/// 音源 `spec` の音色集から、楽器 `query` の音色（バリエーション）を探す。
///
/// **何のためか**：種類（`keys` など）は測り方の分け方なので、「ピアノを何種類か聴き比べたい」には広すぎる。
/// 楽器の名前（`piano`）か、どれかの言語の表示名（「ピアノ」）で引けるようにする。大文字小文字と、語の間の
/// 空白・`-`・`_` の違いは見ない。ちょうど同じ名前の楽器があればそれだけを、なければ名前の一部に含む楽器の
/// 音色を全部返す（`piano` は `electric_piano` を混ぜない。`guitar` は `electric_guitar` と
/// `acoustic_guitar` を返す）。見つからなければ空。
pub fn by_instrument(spec: &SynthSpec, query: &str) -> Vec<LibraryTone> {
    let norm = |s: &str| s.to_lowercase().replace([' ', '-'], "_");
    let query = norm(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    let names = |i: &str| -> Vec<String> {
        crate::lang::LANGUAGES
            .iter()
            .map(|(l, _)| norm(spec.instrument_label(i, l)))
            .chain([norm(i)])
            .collect()
    };
    let all = instruments(spec);
    let pick = |hit: &dyn Fn(&String) -> bool| -> Vec<&str> {
        let matched = all.iter().filter(|i| names(i).iter().any(hit));
        matched.copied().collect()
    };
    let mut found = pick(&|n| *n == query);
    if found.is_empty() {
        found = pick(&|n| n.contains(&query));
    }
    tones(spec)
        .into_iter()
        .filter(|t| t.instrument.is_some_and(|i| found.contains(&i)))
        .collect()
}

/// 音色集のファイル `name`（`bass`・`all` など。`@` と音源の名前は付けない）の音色。まとめて読むだけの
/// ファイルは、中の `#include "@<音源>/…"` をたどって（同じ音源の音色集だけ）全部を返す。
/// そのファイルがなければ `None`。
///
/// 生成AI（MCP の `get_tones`）が「`#include` したら何が呼べるか」を中身つきで確かめるためのもの。
pub fn tones_in(spec: &SynthSpec, name: &str) -> Option<Vec<LibraryTone>> {
    fn walk(
        spec: &SynthSpec,
        f: &'static ToneFile,
        seen: &mut Vec<&'static str>,
        out: &mut Vec<LibraryTone>,
    ) {
        if seen.contains(&f.name) {
            return;
        }
        seen.push(f.name);
        out.extend(of_file(spec, f));
        for line in f.text.lines() {
            let Some(rest) = line.trim().strip_prefix("#include") else {
                continue;
            };
            // 音色集の中では短い名前（`@ay/lead`）で書くので、正式名でも別名でも同じ音源とみなす
            let path = rest.trim().trim_matches('"');
            let g = path
                .strip_prefix('@')
                .and_then(|p| p.split_once('/'))
                .filter(|(synth, _)| spec.matches(synth))
                .and_then(|(_, n)| spec.tone_file(n));
            if let Some(g) = g {
                walk(spec, g, seen, out);
            }
        }
    }
    let f = spec.tone_file(name)?;
    let mut out = Vec::new();
    walk(spec, f, &mut Vec::new(), &mut out);
    Some(out)
}

/// 音色集のファイル `file`（音源 `spec` のもの）の本文を、言語 `lang` のコメントにして返す。
///
/// **何のためか**：音色集のファイルは `#include` で読む MML なので、コメント（`;` で始まる行）は
/// 日本語で書いてある。生成AI（MCP の `get_tones`）や人に本文をそのまま見せると、英語の表示でも
/// 日本語が混ざる。コメントの行だけを、`n` 番目（1 から）のコメントの文
/// （[`text_key::tone_file_comment`]、音源の説明の表）に差し替える。音色の行は変えない（測った値・
/// 似すぎの判定・曲で読んだときの音と同じものを見せるため）。
///
/// 文の表にない行（表を持たない音源など）は元のまま。日本語の表の文はファイルのコメントと同じに
/// してある（テストが見張る）ので、日本語ではファイルの本文と同じになる。
pub fn file_text(spec: &SynthSpec, file: &ToneFile, lang: &str) -> String {
    let mut n = 0;
    let mut out = String::with_capacity(file.text.len());
    for line in file.text.lines() {
        if line.trim_start().starts_with(';') {
            n += 1;
            let t = spec.text(&text_key::tone_file_comment(spec.name, file.name, n), lang);
            if !t.is_empty() {
                out.push_str("; ");
                out.push_str(t);
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// 音色集のファイル `file` のコメントの行（`;` を除いて前後の空白を落とした文）を書いた順に返す。
/// [`file_text`] が差し替える行と同じ数え方。
pub fn file_comments(file: &ToneFile) -> impl Iterator<Item = &'static str> {
    let text: &'static str = file.text;
    text.lines()
        .filter_map(|l| l.trim_start().strip_prefix(';').map(str::trim))
}

/// ファイル `file` の音色。
fn of_file(spec: &SynthSpec, file: &'static ToneFile) -> impl Iterator<Item = LibraryTone> {
    let synth = spec.name;
    let prefix = spec.library_prefix();
    file.tones().map(move |(name, body)| LibraryTone {
        synth,
        prefix,
        file: file.name,
        kind: file.kind.unwrap_or(""),
        name,
        body,
        track: file.track,
        octave: file.octave,
        instrument: file.instrument(name),
    })
}

/// `text`（音色や曲の一部）の中で呼んでいて、`text` の中では定義していない `$名前` のうち、
/// 音源 `spec` の音色集にあるものを読み込む行（`#include "@va/pluck"`。ファイルごとに 1 つ、
/// 最初に出た順）。
///
/// 生成AI が音色集の音色を名前だけで測ったり（MCP の `measure_tone` の `timbre` に `$kawaii_pluck`）、
/// 手本の音色を呼んで重ねたりできるようにするため。名前の文字は MML のマクロと同じ（英数字と `_`）。
///
/// 音色集を自分で持たない音源は、同じ音色集を読む音源（[`library_spec`]。YM2149 なら AY の
/// `@ay/…`）から探す（[`find`]）。
pub fn includes_for(spec: &SynthSpec, text: &str) -> Vec<String> {
    let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let defined: Vec<&str> = text
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix('$')?;
            let (name, after) = rest.split_at(rest.find(|c| !is_name(c)).unwrap_or(rest.len()));
            after.trim_start().starts_with('=').then_some(name)
        })
        .collect();
    let mut out: Vec<String> = Vec::new();
    for (i, _) in text.match_indices('$') {
        let rest = &text[i + 1..];
        let name = &rest[..rest.find(|c| !is_name(c)).unwrap_or(rest.len())];
        if name.is_empty() || defined.contains(&name) {
            continue;
        }
        if let Some(t) = find(spec, name) {
            let line = t.include_line();
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

/// 音源 `spec` の曲で使う音色集を持つ音源。`spec` が音色集を持てば `spec`、持たなければ、
/// 音色（`@番号`）とパラメータ（`%名前`）の並びが `spec` と同じで音色集を持つ音源
/// （[`crate::synth::ALL`] の順で最初のもの）。どれもなければ `None`。
///
/// **何のためか**：YM2149 は AY-3-8912 と波形とパラメータが同じなので、音色集は AY のものを
/// `@ay/…` で読む（同じ一覧を 2 つ持つと説明も 2 重になるので、YM2149 自身は持たない）。
/// 「この音源の曲で名前だけ書いた音色がどの音色集にあるか」（[`includes_for`]）を探すとき、
/// YM2149 の曲でも AY の音色集を見るようにする。音色とパラメータが同じなら、音色集の音色は
/// そのまま鳴らせる（解析で誤りにならない）。
pub fn library_spec(spec: &SynthSpec) -> Option<&SynthSpec> {
    if !spec.tone_files.is_empty() {
        return Some(spec);
    }
    let same = |a: &SynthSpec, b: &SynthSpec| {
        a.tones
            .iter()
            .map(|t| t.id)
            .eq(b.tones.iter().map(|t| t.id))
            && a.params
                .iter()
                .map(|p| p.name)
                .eq(b.params.iter().map(|p| p.name))
    };
    crate::synth::all()
        .iter()
        .copied()
        .find(|s| !s.tone_files.is_empty() && same(s, spec))
}
