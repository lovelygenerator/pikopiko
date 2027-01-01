//! 1 行ずつの振り分け：行の頭の文字で、指示・マクロの定義・`@` の定義・エンベロープの定義・
//! トラックの行に分け、それぞれの字句を集める（`LineReader`）。
//!
//! 構文解析（`Parser`）は全部の行を読み終えてから行う（`LineReader::finish`）。マクロやショットの
//! 定義は使う行より後に書いてもよく、トラックは同じ名前の行をつないでから解析するため。
//! 指示（`#dialect` など）は本文（トラック・マクロ・定義）より前にだけ書け、`#dialect` は
//! それより後の行の読み方を変える。

use super::*;
use crate::compiler::ast::MacroParam;

/// マクロの定義 1 行分（構文解析の前）。
struct MacroLine {
    name: String,
    span: Span,
    /// 仮引数。`$名前 = …` なら `None`。
    params: Option<Params>,
    toks: Vec<Tok>,
}

/// 定義の `(仮引数, …)` を読んだ結果。
struct Params {
    list: Vec<MacroParam>,
    /// 形に誤りがある（知らせ済み）。
    broken: bool,
}

/// ショットの定義の字句：(名前, duck, 音源, 音源の位置, 定義の位置, 字句)。
type ShotToks = (String, bool, String, Span, Span, Vec<Tok>);

/// 1 行ずつ読む間の状態。全部の行を読んだら [`LineReader::finish`] で構文木にする。
pub(super) struct LineReader {
    mode: Mode,
    /// 今の方言（`#dialect` で変わる）。
    dialect: Dialect,
    dialect_set: Option<Span>,
    synths: Vec<SynthDirective>,
    meta: crate::compiler::song::SongMeta,
    meta_set: Vec<(&'static str, Span)>,
    frame: Option<(u8, Span)>,
    meter: Option<((u8, u8), Span)>,
    swing: Option<(crate::compiler::ast::Swing, Span)>,
    buses: Vec<crate::compiler::ast::BusDef>,
    /// `#sample` で読み込んだ録音（書いた順）。
    samples: Vec<crate::synth::SampleAsset>,
    /// `#wavetable` で読み込んだ表（書いた順）。
    wavetables: Vec<crate::synth::WavetableAsset>,
    /// `#lyrics` の歌詞（書いた順）。
    lyrics: Vec<crate::compiler::ast::LyricLine>,
    /// トラック行かマクロ行が現れたら、それ以降の指令は誤り
    body_started: bool,
    /// それまでに読んだ定義（読み込んだもの（`#include`）の定義を含む）。
    defs: Defs,
    /// トラック名 → トークン列（現れた順）
    track_toks: Vec<(char, Span, Vec<Tok>)>,
    macro_lines: Vec<MacroLine>,
    shot_toks: Vec<ShotToks>,
    /// 層の定義 `@layer 名前 = 音色`：(名前, 定義の位置, 中身の字句)。
    layer_toks: Vec<(String, Span, Vec<Tok>)>,
    diags: Vec<Diagnostic>,
}

impl LineReader {
    /// `seed` はそれまでに読んだ定義（共有の定義や、読み込む側の定義）。
    pub(super) fn new(dialect: Dialect, mode: Mode, seed: Defs) -> Self {
        LineReader {
            mode,
            dialect,
            dialect_set: None,
            synths: Vec::new(),
            meta: crate::compiler::song::SongMeta::default(),
            meta_set: Vec::new(),
            frame: None,
            meter: None,
            swing: None,
            buses: Vec::new(),
            samples: Vec::new(),
            lyrics: Vec::new(),
            wavetables: Vec::new(),
            body_started: false,
            defs: seed,
            track_toks: Vec::new(),
            macro_lines: Vec::new(),
            shot_toks: Vec::new(),
            layer_toks: Vec::new(),
            diags: Vec::new(),
        }
    }

    /// 1 行を読む（`line` は 1 始まり）。`;` から行末は注釈。
    pub(super) fn line(&mut self, line: u32, raw: &str, inc: &mut Includes<'_>) {
        let mut chars: Vec<char> = raw.chars().collect();
        if let Some(p) = chars.iter().position(|&c| c == ';') {
            chars.truncate(p);
        }
        let Some(start) = chars.iter().position(|c| !c.is_whitespace()) else {
            return;
        };
        let first = chars[start];

        // 指令： `#名前 引数...`
        if first == '#'
            && chars
                .get(start + 1)
                .is_some_and(|c| c.is_ascii_alphabetic())
        {
            self.directive_line(&chars, start, line, inc);
            return;
        }
        // マクロ定義： `$名前 = ...`（`=` がなければ下のトラックなしの行として扱う）
        if first == '$' && self.macro_line(&chars, start, line) {
            return;
        }
        // `@コマンド` で始まる行。`@env` は下のエンベロープの定義へ（名前の位置を受け取る）
        let at_command =
            first == '@' && chars.get(start + 1).is_some_and(|c| c.is_ascii_lowercase());
        let mut name_at = start + 1;
        if at_command {
            match self.at_command_line(&chars, start, line) {
                Some(at) => name_at = at,
                None => return,
            }
        }
        // 音量エンベロープの定義： `@env 名前 = 値 …`（旧記法 `~名前 = 値 …`）
        if first == '~' || at_command {
            self.envelope_line(&chars, start, name_at, line);
            return;
        }
        // トラック指定： 行頭の大文字の並び + 空白
        if first.is_ascii_uppercase() {
            self.track_line(&chars, start, line);
            return;
        }
        let rest: String = chars[start..].iter().collect();
        self.diags.push(
            Diagnostic::error(
                codes::NO_TRACK,
                Span::new(line, start as u32 + 1, (chars.len() - start) as u32),
                msg!("E0201-no-track"),
            )
            .with_suggestion(format!("A {}", rest)),
        );
    }

    /// `#名前 …` の行。`#include` はここで読み込み、ほかの指示は `directive` へ。
    fn directive_line(&mut self, chars: &[char], start: usize, line: u32, inc: &mut Includes<'_>) {
        let mut head_end = start + 1;
        while head_end < chars.len() && !chars[head_end].is_whitespace() {
            head_end += 1;
        }
        let head: String = chars[start + 1..head_end].iter().collect();
        let head_span = Span::new(line, start as u32 + 1, (head_end - start) as u32);
        if head == "include" {
            if self.body_started {
                self.diags.push(Diagnostic::error(
                    codes::DIRECTIVE_NOT_AT_TOP,
                    head_span,
                    msg!("E0217-include-position"),
                ));
                return;
            }
            include_directive(
                chars,
                head_end,
                head_span,
                &self.dialect,
                inc,
                &mut self.defs,
                &mut self.diags,
            );
            return;
        }
        if self.mode == Mode::Included
            && !(head == "sample" && builtin_sample_path(chars, head_end))
        {
            let msg = if head == "sample" {
                msg!("E0603-sample")
            } else {
                msg!("E0603-directive", head = head)
            };
            self.diags.push(Diagnostic::error(
                codes::BAD_INCLUDED_CONTENT,
                head_span,
                msg,
            ));
            return;
        }
        if head == "sample" {
            if self.body_started {
                self.diags.push(Diagnostic::error(
                    codes::DIRECTIVE_NOT_AT_TOP,
                    head_span,
                    msg!("E0217-sample-position"),
                ));
                return;
            }
            sample_directive(
                chars,
                head_end,
                head_span,
                inc,
                &mut self.samples,
                &mut self.diags,
            );
            return;
        }
        if head == "lyrics" {
            // 歌詞は本文の途中にも書ける（旋律の近くに置けるように）
            if let Some(l) = lyrics_directive(chars, head_end, head_span, &mut self.diags) {
                self.lyrics.push(l);
            }
            return;
        }
        if head == "wavetable" {
            if self.body_started {
                self.diags.push(Diagnostic::error(
                    codes::DIRECTIVE_NOT_AT_TOP,
                    head_span,
                    msg!("E0217-wavetable-position"),
                ));
                return;
            }
            wavetable_directive(
                chars,
                head_end,
                head_span,
                inc,
                &mut self.wavetables,
                &mut self.diags,
            );
            return;
        }
        let mut st = DirectiveState {
            body_started: self.body_started,
            dialect: &mut self.dialect,
            dialect_set: &mut self.dialect_set,
            synths: &mut self.synths,
            meta: &mut self.meta,
            meta_set: &mut self.meta_set,
            frame: &mut self.frame,
            meter: &mut self.meter,
            swing: &mut self.swing,
            buses: &mut self.buses,
            diags: &mut self.diags,
        };
        directive(chars, start, line, &mut st);
    }

    /// `$名前 = …`・`$名前(仮引数, …) = …` の行。`=` がなくマクロの定義でなければ `false`（読んでいない）。
    fn macro_line(&mut self, chars: &[char], start: usize, line: u32) -> bool {
        let mut j = start + 1;
        while j < chars.len() && is_name_char(chars[j]) {
            j += 1;
        }
        let name: String = chars[start + 1..j].iter().collect();
        let Some(head_end) = macro_head_end(chars, j) else {
            return false;
        };
        let mut k = head_end;
        while k < chars.len() && chars[k].is_whitespace() {
            k += 1;
        }
        if k >= chars.len() || chars[k] != '=' {
            return false;
        }
        let name_span = Span::new(line, start as u32 + 1, (j - start) as u32);
        if name.is_empty() {
            self.diags.push(Diagnostic::error(
                codes::BAD_MACRO_NAME,
                name_span,
                msg!("E0209-macro-name-missing"),
            ));
            return true;
        }
        let mut toks = Vec::new();
        lex(
            chars,
            k + 1,
            line,
            &self.dialect,
            &mut toks,
            &mut self.diags,
        );
        let params = (head_end > j).then(|| self.params(&name, &chars[j..head_end], j, line));
        self.macro_lines.push(MacroLine {
            name,
            span: name_span,
            params,
            toks,
        });
        self.body_started = true;
        true
    }

    /// 定義の `(x, y)`（`head`。行の `at` 文字目から）を読む。誤りは E0237 を 1 つだけ出し、読めた仮引数を返す。
    fn params(&mut self, name: &str, head: &[char], at: usize, line: u32) -> Params {
        let whole = Span::new(line, at as u32 + 1, head.len() as u32);
        let inner = &head[1..head.len() - usize::from(head.ends_with(&[')']))];
        let mut list: Vec<MacroParam> = Vec::new();
        let mut error =
            (!head.ends_with(&[')'])).then(|| (whole, msg!("E0237-def-unclosed", name = name)));
        if error.is_none() && inner.iter().all(|c| c.is_whitespace()) {
            error = Some((whole, msg!("E0237-def-empty", name = name)));
        }
        let mut from = at + 1;
        for part in inner.split(|&c| c == ',') {
            if error.is_some() {
                break;
            }
            let lead = part.iter().take_while(|c| c.is_whitespace()).count();
            let text: String = part.iter().collect();
            let word = text.trim();
            let len = word.chars().count();
            let span = Span::new(line, (from + lead) as u32 + 1, len.max(1) as u32);
            from += part.len() + 1;
            if word.is_empty() || !word.chars().all(is_name_char) {
                error = Some((span, msg!("E0237-def-name", name = name, param = word)));
            } else if list.iter().any(|p| p.name == word) {
                error = Some((span, msg!("E0237-def-twice", name = name, param = word)));
            } else if list.len() == MAX_PARAMS {
                error = Some((
                    whole,
                    msg!("E0237-def-too-many", name = name, max = MAX_PARAMS),
                ));
            } else {
                list.push(MacroParam::new(word, span));
            }
        }
        let broken = error.is_some();
        if let Some((span, message)) = error {
            self.diags
                .push(Diagnostic::error(codes::BAD_MACRO_ARGS, span, message));
        }
        Params { list, broken }
    }

    /// `@コマンド` で始まる行（`@shot`・`@vib`・`@detune`・`@arp` の定義）。
    /// `@env` だけは読まずに、名前の始まりの位置を返す（エンベロープの定義は旧記法と同じ処理）。
    fn at_command_line(&mut self, chars: &[char], start: usize, line: u32) -> Option<usize> {
        let mut j = start + 1;
        while j < chars.len() && chars[j].is_ascii_lowercase() {
            j += 1;
        }
        let word: String = chars[start + 1..j].iter().collect();
        if word == "shot" {
            self.body_started = true;
            if let Some(def) = shot_head(chars, start, j, line, &mut self.diags) {
                let (name, duck, synth, synth_span, span, body_at) = def;
                let mut toks = Vec::new();
                lex(
                    chars,
                    body_at,
                    line,
                    &self.dialect,
                    &mut toks,
                    &mut self.diags,
                );
                self.shot_toks
                    .push((name, duck, synth, synth_span, span, toks));
            }
            return None;
        }
        if word == "layer" {
            self.body_started = true;
            self.layer_line(chars, start, j, line);
            return None;
        }
        if !is_at_word(&word) {
            self.body_started = true;
            self.diags.push(Diagnostic::error(
                codes::UNKNOWN_CHAR,
                Span::new(line, start as u32 + 1, (j - start) as u32),
                msg!("E0101-unknown-at-command", word = word),
            ));
            return None;
        }
        while j < chars.len() && chars[j].is_whitespace() {
            j += 1;
        }
        let name_at = j;
        if word == "env" {
            return Some(name_at);
        }
        self.body_started = true;
        let diags = &mut self.diags;
        if word == "duty" {
            // 音色のエンベロープ `@duty 名前 = 値 …`（段の書き方は音量エンベロープと同じ）
            if let Some(def) = duty_def(chars, start, name_at, line, diags) {
                if let Some(prev) = self.defs.duties.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect("@duty", &def.name, def.span, prev.span.line));
                } else {
                    self.defs.duties.push(def);
                }
            }
            return None;
        }
        if word == "wavetable" {
            // ウェーブテーブル `@wavetable 名前 [lofi] = 波形の名前 …`
            if let Some(def) = wavetable_def(chars, start, name_at, line, diags) {
                if let Some(prev) = self.defs.wavetable_defs.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect(
                        "@wavetable",
                        &def.name,
                        def.span,
                        prev.span.line,
                    ));
                } else {
                    self.defs.wavetable_defs.push(def);
                }
            }
            return None;
        }
        if word == "fm" {
            // FM 音源の音色 `@fm 名前 = ALG FB / AR DR SR RR SL TL KS ML DT AM / …`
            if let Some(def) = fm_def(chars, start, name_at, line, diags) {
                if let Some(prev) = self.defs.fm_defs.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect("@fm", &def.name, def.span, prev.span.line));
                } else {
                    self.defs.fm_defs.push(def);
                }
            }
            return None;
        }
        if word == "wave" {
            // 波形メモリの波形 `@wave 名前 = 値×32`
            if let Some(def) = wave_def(chars, start, name_at, line, diags) {
                if let Some(prev) = self.defs.waves.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect("@wave", &def.name, def.span, prev.span.line));
                } else {
                    self.defs.waves.push(def);
                }
            }
            return None;
        }
        if word == "vib" {
            if let Some(def) = vibrato_def(chars, start, name_at, line, diags) {
                if let Some(prev) = self.defs.vibratos.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect("@vib", &def.name, def.span, prev.span.line));
                } else {
                    self.defs.vibratos.push(def);
                }
            }
        } else {
            let kind = if word == "arp" {
                StepKind::Arp
            } else {
                StepKind::Detune
            };
            let list = if kind == StepKind::Arp {
                &mut self.defs.arps
            } else {
                &mut self.defs.detunes
            };
            if let Some(def) = steps_def(kind, chars, start, name_at, line, diags) {
                if let Some(prev) = list.iter().find(|e| e.name == def.name) {
                    diags.push(dup_effect(kind.cmd(), &def.name, def.span, prev.span.line));
                } else {
                    list.push(def);
                }
            }
        }
        None
    }

    /// 層の定義 `@layer 名前 = 音色`。`word_end` は `@layer` の直後。中身は字句にして集め、
    /// 全部の行を読んだあとで構文解析する（マクロと同じ。中身からマクロを呼べるように）。
    fn layer_line(&mut self, chars: &[char], start: usize, word_end: usize, line: u32) {
        let skip = |mut k: usize| {
            while k < chars.len() && chars[k].is_whitespace() {
                k += 1;
            }
            k
        };
        let k = skip(word_end);
        let mut m = k;
        while m < chars.len() && is_name_char(chars[m]) {
            m += 1;
        }
        if m == k || !chars[k].is_ascii_lowercase() {
            self.diags.push(Diagnostic::error(
                codes::BAD_LAYER,
                Span::new(line, start as u32 + 1, (m.max(word_end) - start) as u32),
                msg!("E0232-def-name"),
            ));
            return;
        }
        let name: String = chars[k..m].iter().collect();
        let span = Span::new(line, start as u32 + 1, (m - start) as u32);
        if name == "off" {
            self.diags.push(Diagnostic::error(
                codes::RESERVED_EFFECT_NAME,
                span,
                msg!("E0224-reserved"),
            ));
            return;
        }
        let p = skip(m);
        if chars.get(p) != Some(&'=') {
            self.diags.push(Diagnostic::error(
                codes::BAD_LAYER,
                span,
                msg!("E0232-eq-missing", name = name),
            ));
            return;
        }
        let mut toks = Vec::new();
        lex(
            chars,
            p + 1,
            line,
            &self.dialect,
            &mut toks,
            &mut self.diags,
        );
        self.layer_toks.push((name, span, toks));
    }

    /// 音量エンベロープの定義 `@env 名前 = 値 …`。旧記法 `~名前 = 値 …` は誤りにして書き換え先を
    /// 出し、定義としても読む（続く誤りを減らすため）。`name_at` は名前の始まり。
    fn envelope_line(&mut self, chars: &[char], start: usize, mut name_at: usize, line: u32) {
        self.body_started = true;
        if chars[start] == '~' {
            name_at = start + 1;
            let mut e = name_at;
            while e < chars.len() && is_name_char(chars[e]) {
                e += 1;
            }
            if e > name_at {
                let rest: String = chars[name_at..].iter().collect();
                self.diags.push(
                    Diagnostic::error(
                        codes::OLD_ENVELOPE_SYNTAX,
                        Span::new(line, start as u32 + 1, (e - start) as u32),
                        msg!("E0222-tilde-removed"),
                    )
                    .with_suggestion(format!("@env {}", rest.trim_end())),
                );
            }
        }
        if let Some(def) = envelope_def(chars, start, name_at, line, &mut self.diags) {
            if let Some(prev) = self.defs.envelopes.iter().find(|e| e.name == def.name) {
                self.diags.push(Diagnostic::error(
                    codes::DUPLICATE_ENVELOPE,
                    def.span,
                    msg!("E0408-duplicate", name = def.name, line = prev.span.line),
                ));
            } else {
                self.defs.envelopes.push(def);
            }
        }
    }

    /// トラックの行 `AB 本文`。行頭の大文字の並びのどのトラックにも同じ字句を足す。
    /// 名前と本文の間に空白がなければ誤り（E0214）。
    fn track_line(&mut self, chars: &[char], start: usize, line: u32) {
        let mut j = start;
        while j < chars.len() && chars[j].is_ascii_uppercase() {
            j += 1;
        }
        if j < chars.len() && !chars[j].is_whitespace() {
            self.diags.push(
                Diagnostic::error(
                    codes::TRACK_NAME_SPACE,
                    Span::new(line, start as u32 + 1, (j - start) as u32),
                    msg!("E0214-space"),
                )
                .with_suggestion(format!(
                    "{} {}",
                    chars[start..j].iter().collect::<String>(),
                    chars[j..].iter().collect::<String>()
                )),
            );
            return;
        }
        self.body_started = true;
        if self.mode == Mode::Included {
            self.diags.push(Diagnostic::error(
                codes::BAD_INCLUDED_CONTENT,
                Span::new(line, start as u32 + 1, (j - start) as u32),
                msg!("E0603-track"),
            ));
            return;
        }
        let mut toks = Vec::new();
        lex(chars, j, line, &self.dialect, &mut toks, &mut self.diags);
        for (p, &name) in chars[start..j].iter().enumerate() {
            // 同じ行に同じ名前が並んでいても1回だけ追加する。
            if chars[start..start + p].contains(&name) {
                continue;
            }
            let idx = match self.track_toks.iter().position(|(n, _, _)| *n == name) {
                Some(i) => i,
                None => {
                    let sp = Span::new(line, (start + p) as u32 + 1, 1);
                    self.track_toks.push((name, sp, Vec::new()));
                    self.track_toks.len() - 1
                }
            };
            self.track_toks[idx].2.extend(toks.iter().cloned());
        }
    }

    /// 全部の行を読んだあと、集めた字句を構文解析して構文木にする（ショット → マクロ → トラックの順）。
    pub(super) fn finish(self) -> (Ast, Calls, Vec<Diagnostic>) {
        let LineReader {
            dialect,
            synths,
            meta,
            frame,
            meter,
            swing,
            buses,
            mut samples,
            wavetables,
            lyrics,
            mut defs,
            track_toks,
            macro_lines,
            shot_toks,
            layer_toks,
            mut diags,
            ..
        } = self;
        // 読み込んだものの組み込みの録音を先に並べ、同じスロット・同じ渡し先を本文（このファイル）で
        // 書いていればそちらを使う。音色集の録音を、曲が自分の録音で差し替えられるようにするため
        defs.samples
            .retain(|d| !samples.iter().any(|s| s.slot == d.slot && s.on == d.on));
        defs.samples.append(&mut samples);
        let samples = defs.samples;
        let mut ast = Ast {
            dialect: dialect.name.to_string(),
            synths,
            envelopes: defs.envelopes,
            vibratos: defs.vibratos,
            detunes: defs.detunes,
            arps: defs.arps,
            duties: defs.duties,
            waves: defs.waves,
            fm_defs: defs.fm_defs,
            wavetable_defs: defs.wavetable_defs,
            meta,
            frame: frame.map(|(f, _)| f),
            meter: meter.map(|(m, _)| m),
            swing: swing.map(|(s, _)| s),
            buses,
            macros: defs.macros,
            shots: defs.shots,
            layers: defs.layers,
            samples,
            wavetables,
            lyrics,
            ..Ast::default()
        };
        let mut calls = defs.calls;
        calls.begin_file();
        // 引数つきマクロは、呼び出しを読む前に全部の定義をそろえる（使う行より後に定義してもよい）。
        // ふつうのマクロの本文は、その中の呼び出しも読めるように後で解析する
        let mut bodies: Vec<(Option<usize>, Vec<Tok>)> = Vec::new();
        for def in macro_lines {
            let duplicate = ast.macros.iter().any(|m| m.name == def.name);
            if duplicate {
                diags.push(Diagnostic::error(
                    codes::DUPLICATE_MACRO,
                    def.span,
                    msg!("E0403-duplicate", name = def.name),
                ));
            }
            let params = match def.params {
                None => {
                    bodies.push(((!duplicate).then_some(ast.macros.len()), def.toks));
                    Vec::new()
                }
                Some(p) => {
                    if !duplicate {
                        calls.define(&def.name, &p.list, p.broken, def.toks, dialect, &mut diags);
                    }
                    p.list
                }
            };
            if !duplicate {
                ast.macros.push(MacroDef {
                    name: def.name,
                    params,
                    nodes: Vec::new(),
                    span: def.span,
                });
            }
        }
        for (name, duck, synth, synth_span, span, toks) in shot_toks {
            let nodes = Parser::new(&toks, &dialect, &mut diags, &mut calls).parse_all();
            if let Some(prev) = ast.shots.iter().find(|s| s.name == name) {
                diags.push(Diagnostic::error(
                    codes::DUPLICATE_SHOT,
                    span,
                    msg!("E0416-duplicate", name = name, line = prev.span.line),
                ));
                continue;
            }
            ast.shots.push(ShotDef {
                name,
                duck,
                synth,
                synth_span,
                nodes,
                span,
            });
        }
        for (name, span, toks) in layer_toks {
            let nodes = Parser::new(&toks, &dialect, &mut diags, &mut calls).parse_all();
            if let Some(prev) = ast.layers.iter().find(|l| l.name == name) {
                diags.push(Diagnostic::error(
                    codes::DUPLICATE_LAYER,
                    span,
                    msg!("E0420-duplicate", name = name, line = prev.span.line),
                ));
                continue;
            }
            ast.layers.push(LayerDef { name, nodes, span });
        }
        for (index, toks) in bodies {
            let nodes = Parser::new(&toks, &dialect, &mut diags, &mut calls).parse_all();
            if let Some(i) = index {
                ast.macros[i].nodes = nodes;
            }
        }
        for (name, span, toks) in track_toks {
            let nodes = Parser::new(&toks, &dialect, &mut diags, &mut calls).parse_all();
            ast.tracks.push(Track {
                name: name.to_string(),
                nodes,
                span,
            });
        }
        diags.sort_by_key(|d| (d.span.source, d.span.line, d.span.col));
        (ast, calls, diags)
    }
}

/// `$名前`（`j` はその直後）の後ろの `(仮引数, …)` の終わり。`(` がなければ `j`。`(` があっても引数つき
/// マクロの定義に見えなければ `None`（トラック名を書き忘れた `$riff(e)d4` など）。`)` を書き忘れた
/// 定義 `$f(x = …` は、`=` の手前まで。
fn macro_head_end(chars: &[char], j: usize) -> Option<usize> {
    if chars.get(j) != Some(&'(') {
        return Some(j);
    }
    let end = j + chars[j..].iter().position(|&c| c == ')' || c == '=')?;
    if chars[end] == ')' {
        return Some(end + 1);
    }
    let names = chars[j + 1..end]
        .iter()
        .all(|&c| is_name_char(c) || c == ',' || c.is_whitespace());
    let trimmed = chars[..end].iter().rposition(|c| !c.is_whitespace())?;
    names.then_some(trimmed + 1)
}

/// `#sample` の行のパス（`"…"` の中）が `@` で始まる組み込みの録音か。読み込まれる側に書けるのはこれだけ
/// （ファイルのパスは読み込む側のフォルダーからの相対になり、どのファイルの録音か分かりにくいため）。
fn builtin_sample_path(chars: &[char], head_end: usize) -> bool {
    let rest: String = chars[head_end.min(chars.len())..].iter().collect();
    rest.split_once('"')
        .is_some_and(|(_, path)| path.starts_with('@'))
}
