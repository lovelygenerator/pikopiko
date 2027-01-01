//! JS 向けの口の中身（wasm-bindgen を使わない部分）。ホストの Rust で試験できるように分けてある。
//!
//! 何のためにあるか：`lib.rs` の wasm-bindgen の層は、JS の値と Rust の値を行き来させるだけにして、
//! 判断（オプションの読み方・診断の JSON・コマンドの対応・ブロックの描き出し）はここに置く。
//! こうしておくと、WASM のビルド環境がなくても `cargo test` で動きを確かめられる。
//!
//! 約束：
//! - 診断の JSON は CLI の `check --json` と同じ形（`pikopiko::report::CheckReport`）。文の言語は
//!   オプションの `lang`（対応しない言語は英語）。
//! - [`CorePlayer::render`] は、ブロックの大きさが変わらない限り確保しない（`Player::render` を呼ぶだけ。
//!   左右のバッファへ分けるための作業用の配列を、最大のブロックの大きさで持ち回る）。

use std::collections::BTreeMap;
use std::sync::Arc;

use pikopiko::compiler::include::Sources;
use pikopiko::report::CheckReport;
use pikopiko::{Command, CompileOptions, Dialect, Notice, Player, Song};
use serde::Deserialize;

/// `compile` に渡すオプション（JSON）。どの項目も省ける。
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Options {
    /// 既定の方言（`pikopiko`・`classic`・`classic-reversed`）。曲の先頭の `#dialect` が優先される。
    pub dialect: Option<String>,
    /// 診断の文の言語（`en`・`ja`）。省くと英語。
    pub lang: Option<String>,
    /// `#include "名前"` で読ませる定義（名前 → 本文）。ブラウザにはファイルがないので、ここで渡す。
    pub includes: Option<BTreeMap<String, String>>,
}

pikopiko::runtime::with_setters!(impl Options {
    with_dialect => dialect: Option<String>,
    with_lang => lang: Option<String>,
    with_includes => includes: Option<BTreeMap<String, String>>,
});

/// オプションの JSON を読む。空の文字列は「すべて既定」。
pub fn parse_options(json: &str) -> Result<Options, String> {
    if json.trim().is_empty() {
        return Ok(Options::default());
    }
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// 翻訳の結果：診断（JSON）と、できていれば曲。
#[non_exhaustive]
pub struct Compiled {
    pub diagnostics_json: String,
    pub song: Option<Song>,
}

/// オプションから翻訳の設定を作って `f` に渡す（読み込む定義の表を `f` の間だけ持つため）。
fn with_compile_options<T>(
    options: &Options,
    f: impl FnOnce(&CompileOptions<'_>) -> T,
) -> Result<T, String> {
    let dialect = match options.dialect.as_deref() {
        None => Dialect::PIKOPIKO,
        Some(n) => Dialect::builtin(n).ok_or_else(|| format!("unknown dialect: {n}"))?,
    };
    let sources = Sources::new(
        options
            .includes
            .iter()
            .flatten()
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    let opts = CompileOptions::default()
        .with_dialect(dialect)
        .with_synths(pikopiko::synth::all())
        .with_include(Some(&sources));
    Ok(f(&opts))
}

/// MML を翻訳する。診断は言語に合わせた JSON（`{ "diagnostics": […], "errors": n, … }`）。
pub fn compile(src: &str, options: &Options) -> Result<Compiled, String> {
    let (song, diags) = with_compile_options(options, |opts| pikopiko::compile_with(src, opts))?;
    let lang = pikopiko::lang::resolve(options.lang.as_deref().unwrap_or("en"));
    let report = CheckReport::new(diags).in_lang(lang);
    Ok(Compiled {
        diagnostics_json: serde_json::to_string(&report).map_err(|e| e.to_string())?,
        song,
    })
}

/// 曲の音符の一覧（`pikopiko::composer::edit::notes`）の JSON の配列。テキストに誤りがあれば空の配列。
///
/// 各要素は `{"track":0,"track_name":"A","tick":0,"ticks":2520,"key":60,"span":{…},"editable":true}`
/// （`tick`・`ticks` は内部の tick。`span` は [`edit_note`] にそのまま渡す）。
pub fn notes_json(src: &str, options: &Options) -> Result<String, String> {
    let notes = with_compile_options(options, |opts| pikopiko::composer::edit::notes(src, opts))?;
    serde_json::to_string(&notes).map_err(|e| e.to_string())
}

/// 音符 1 つの書き換えの指示（[`edit_note`] の JSON）。
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
#[non_exhaustive]
pub enum NoteOp {
    /// `{"op":"length","span":{…},"ticks":5040}`：長さを変える。
    Length { span: pikopiko::Span, ticks: u64 },
    /// `{"op":"delete","span":{…}}`：休符にする。
    Delete { span: pikopiko::Span },
    /// `{"op":"pitch","span":{…},"key":64}`：高さだけを変える（長さと時刻はそのまま）。
    Pitch { span: pikopiko::Span, key: u8 },
    /// `{"op":"insert","track":"A","tick":0,"key":60,"ticks":5040}`：休符を割って置く。
    Insert {
        track: String,
        tick: u64,
        key: u8,
        ticks: u64,
    },
}

/// 音符 1 つを書き換えた新しいテキストを返す（`pikopiko::composer::edit` の `set_note_length`・`set_note_pitch`・
/// `delete_note`・`insert_note`。後ろをずらさない）。`op` は [`NoteOp`] の JSON。断った理由は `options.lang` の言語の文。
pub fn edit_note(src: &str, op: &str, options: &Options) -> Result<String, String> {
    use pikopiko::composer::edit;
    let op: NoteOp = serde_json::from_str(op).map_err(|e| e.to_string())?;
    let lang = pikopiko::lang::resolve(options.lang.as_deref().unwrap_or("en"));
    with_compile_options(options, |opts| match op {
        NoteOp::Length { span, ticks } => edit::set_note_length(src, span, ticks, opts),
        NoteOp::Delete { span } => edit::delete_note(src, span, opts),
        NoteOp::Pitch { span, key } => edit::set_note_pitch(src, span, key, opts),
        NoteOp::Insert {
            track,
            tick,
            key,
            ticks,
        } => edit::insert_note(src, &track, tick, key, ticks, opts),
    })?
    .map_err(|e| pikopiko::text::InLang(&e, lang).to_string())
}

/// 色付けの字句（`pikopiko::language::tokens`）の JSON の配列。各要素は
/// `{"kind":"note","bytes":{"start":0,"end":1},"span":{…}}`（`bytes` は UTF-8 のバイト位置）。
pub fn tokens_json(src: &str) -> String {
    serde_json::to_string(&pikopiko::language::tokens(src)).unwrap_or_else(|_| "[]".into())
}

/// 音色の置き場所と今の音色（`pikopiko::composer::edit::timbres`）の JSON の配列。各要素は
/// `{"target":{"track":"A"},"tone":0,"params":[["duty",50]],"macros":["lead"]}`。
pub fn timbres_json(src: &str, options: &Options) -> Result<String, String> {
    let t = with_compile_options(options, |opts| pikopiko::composer::edit::timbres(src, opts))?;
    serde_json::to_string(&t).map_err(|e| e.to_string())
}

/// 置き場所 `target`（JSON。`{"track":"A"}`・`{"macro":"lead"}`）の `%名前=値` を `changes`（JSON のオブジェクト
/// `{"duty":25}`）の値にした新しいテキスト（`pikopiko::composer::edit::set_timbre_params`）。本文の他の行は変えない。
/// 置き場所がない・結果に誤りがあるときは、`options.lang` の言語の診断の文（改行でつなぐ）の誤り。
pub fn set_timbre_params(
    src: &str,
    target: &str,
    changes: &str,
    options: &Options,
) -> Result<String, String> {
    let target: pikopiko::composer::edit::TimbreTarget =
        serde_json::from_str(target).map_err(|e| e.to_string())?;
    let changes: BTreeMap<String, u32> =
        serde_json::from_str(changes).map_err(|e| e.to_string())?;
    let list: Vec<(&str, u32)> = changes.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let lang = pikopiko::lang::resolve(options.lang.as_deref().unwrap_or("en"));
    with_compile_options(options, |opts| {
        pikopiko::composer::edit::set_timbre_params(src, &target, &list, opts)
    })?
    .map_err(|diags| {
        if diags.is_empty() {
            "timbre target not found".to_string()
        } else {
            diags
                .iter()
                .map(|d| d.message_in(lang))
                .collect::<Vec<_>>()
                .join("\n")
        }
    })
}

/// 曲の概要（`pikopiko info --json` と同じ形）の JSON。
pub fn info_json(song: &Song) -> String {
    serde_json::to_string(&pikopiko::describe_with(song, pikopiko::synth::all()))
        .unwrap_or_else(|_| "{}".into())
}

/// 曲をイベント列バイナリにする。書けない曲の理由は `lang`（`en`・`ja`。対応しない言語は英語）の文。
pub fn encode_binary(song: &Song, lang: &str) -> Result<Vec<u8>, String> {
    pikopiko::export::binary::encode(song)
        .map_err(|e| pikopiko::text::InLang(&e, pikopiko::lang::resolve(lang)).to_string())
}

/// 1 つの曲を鳴らす再生役と、左右に分けるための作業用の配列。
pub struct CorePlayer {
    player: Player,
    scratch: Vec<[f32; 2]>,
}

/// AudioWorklet が 1 回に求めるフレーム数（Web Audio の既定は 128）。作業用の配列の初めの大きさ。
pub const WORKLET_BLOCK: usize = 128;

impl CorePlayer {
    /// 曲が選んだ音源で鳴らす再生役を作る（拡張音源も、機能で入れてあれば使える）。
    pub fn new(song: Arc<Song>, sample_rate: u32) -> Self {
        CorePlayer {
            player: pikopiko::synth::player(song, sample_rate),
            scratch: vec![[0.0; 2]; WORKLET_BLOCK],
        }
    }

    /// 左右のバッファを埋める（長さの短い方まで）。リアルタイム安全：ブロックが今までより大きいとき
    /// だけ作業用の配列を広げる。
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let frames = scratch(&mut self.scratch, left.len().min(right.len()));
        self.player.render(frames);
        split(frames, left, right);
    }

    /// 命令を送る。名前と 2 つの数で指定する（JS から送りやすい形）。分からない名前・範囲の外は `false`。
    ///
    /// | 名前 | `a` | `b` |
    /// | --- | --- | --- |
    /// | `play` `pause` `stop` | | |
    /// | `volume` | 音量（0〜、1 が等倍） | |
    /// | `tempo` | テンポ倍率（0.01〜100） | |
    /// | `loop` | 0 か 1 | |
    /// | `loop_limit` | 回数（負なら無限） | |
    /// | `seek` | tick | |
    /// | `mute` | トラック | 0 か 1 |
    /// | `solo` | トラック（負で解除） | |
    /// | `range` | 始まりの tick | 終わりの tick（負なら曲の終わりまで） |
    /// | `transpose` | 半音 | |
    /// | `jump` | マーカーの番号 | 0 すぐ・1 拍の頭・2 小節の頭・3 曲の終わり |
    /// | `cancel_jump` | | |
    pub fn command(&mut self, name: &str, a: f64, b: f64) -> bool {
        match parse_command(name, a, b) {
            Some(cmd) => {
                self.player.handle(cmd);
                true
            }
            None => false,
        }
    }

    /// 受け取る通知を選ぶ（`marker` `bar` `beat` `loop` `jump` `finished` `transpose` を `,` で並べる。
    /// 分からない名前があれば `false` で、何も変えない）。
    pub fn notify(&mut self, names: &str) -> bool {
        match parse_notice_mask(names) {
            Some(mask) => {
                self.player.handle(Command::SetNotify(mask));
                true
            }
            None => false,
        }
    }

    /// 溜まった通知を 1 つ取り出す（JSON。`{"type":"bar","bar":3}` など）。なければ `None`。
    pub fn poll_notice(&mut self) -> Option<String> {
        self.player.poll_notice().map(|n| notice_json(&n))
    }

    /// 今の再生位置（tick）。
    pub fn position(&self) -> u64 {
        self.player.position()
    }

    /// 曲が終わったか。
    pub fn is_finished(&self) -> bool {
        self.player.is_finished()
    }
}

/// 命令の名前と 2 つの数を [`Command`] にする（[`CorePlayer::command`] の表）。分からない名前・
/// 範囲の外は `None`。[`CoreSequencer`] も同じ表を使う。
fn parse_command(name: &str, a: f64, b: f64) -> Option<Command> {
    use pikopiko::JumpAt;
    Some(match name {
        "play" => Command::Play,
        "pause" => Command::Pause,
        "stop" => Command::Stop,
        "volume" if a.is_finite() && a >= 0.0 => Command::SetVolume(a as f32),
        "tempo" if a.is_finite() && (0.01..=100.0).contains(&a) => Command::SetTempoScale(a as f32),
        "loop" => Command::SetLooping(a != 0.0),
        "loop_limit" => Command::SetLoopLimit((a >= 0.0).then_some(a as u32)),
        "seek" if a >= 0.0 => Command::Seek(a as u64),
        "mute" if (0.0..=255.0).contains(&a) => Command::SetMute {
            track: a as u8,
            muted: b != 0.0,
        },
        "solo" => Command::SetSolo((0.0..=255.0).contains(&a).then_some(a as u8)),
        "range" if a >= 0.0 => Command::SetRange {
            start: a as u64,
            end: (b >= 0.0).then_some(b as u64),
        },
        "transpose" if a.is_finite() => Command::SetTranspose(a.clamp(-24.0, 24.0) as i8),
        "jump" if (0.0..=255.0).contains(&a) => Command::JumpToMarker {
            marker: a as u8,
            at: match b as i64 {
                0 => JumpAt::Now,
                1 => JumpAt::Beat,
                2 => JumpAt::Bar,
                3 => JumpAt::End,
                _ => return None,
            },
        },
        "cancel_jump" => Command::CancelJump,
        _ => return None,
    })
}

/// 通知の名前（`,` 区切り）を [`NoticeMask`](pikopiko::NoticeMask) にする。分からない名前があれば `None`。
fn parse_notice_mask(names: &str) -> Option<pikopiko::NoticeMask> {
    use pikopiko::NoticeMask;
    let mut bits = 0u8;
    for n in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        bits |= match n {
            "marker" => NoticeMask::MARKER.0,
            "bar" => NoticeMask::BAR.0,
            "beat" => NoticeMask::BEAT.0,
            "loop" => NoticeMask::LOOP.0,
            "jump" => NoticeMask::JUMP.0,
            "finished" => NoticeMask::FINISHED.0,
            "transpose" => NoticeMask::TRANSPOSE.0,
            _ => return None,
        };
    }
    Some(NoticeMask(bits))
}

/// イベント列バイナリだけを鳴らす再生役（[`pikopiko::runtime::binary::Sequencer`] の版）。
///
/// 何のためにあるか：翻訳（`compile`）を持ち込まず、ほかの場所で作ったバイナリ（`encodeBinary` や
/// CLI の `build`）だけを、ブラウザで軽く鳴らしたいとき（ゲームに同梱した BGM など）。音源は曲の
/// 翻訳結果からは分からない（バイナリは音源の名前を持たない）ので、`new` で名前を渡す。
///
/// 約束：
/// - `render` は確保しない（`Sequencer` の曲データの付け外し `bind`・`unbind` は確保せず、
///   付けるたびに曲データの指紋を数える。曲データは数 KB〜数十 KB で、1 ブロックあたりの数十 µs 以下）。
/// - 命令と通知の名前・範囲は [`CorePlayer`] と同じ表。効果音の割り込みはない。
/// - 音は `pikopiko::Player` と同じ（`tests/binary.rs` と同じ、サンプル単位の一致）。
pub struct CoreSequencer {
    data: Vec<u8>,
    seq: Option<pikopiko::runtime::binary::Sequencer<'static, SEQ_TRACKS>>,
    synth: Box<dyn pikopiko::synth::Synth>,
    scratch: Vec<[f32; 2]>,
    muted: u32,
    solo: Option<u8>,
}

/// [`CoreSequencer`] が扱えるトラックの数の上限。
pub const SEQ_TRACKS: usize = 26;

impl CoreSequencer {
    /// バイナリを検査して再生役を作る。`synth` は音源の名前（`basic`・`ay-3-8912`・`ym2149`・`buzzer`、
    /// 機能で入れた音源）。空なら、バイナリのヘッダーの音源の番号（1 = `ay-3-8912`、2 = `ym2149`、
    /// それ以外は `basic`）。誤りの文は `lang` の言語。
    pub fn new(data: Vec<u8>, sample_rate: u32, synth: &str, lang: &str) -> Result<Self, String> {
        use pikopiko::runtime::binary::Sequencer;
        let lang = pikopiko::lang::resolve(lang);
        let seq = Sequencer::<SEQ_TRACKS>::new(&data, sample_rate)
            .map_err(|e| pikopiko::text::InLang(&e, lang).to_string())?;
        let header = *seq.header();
        let name = if synth.is_empty() {
            use pikopiko::runtime::binary::synth_id;
            match header.synth {
                synth_id::AY_3_8912 => "ay-3-8912",
                synth_id::YM2149 => "ym2149",
                _ => "basic",
            }
        } else {
            synth
        };
        let spec = pikopiko::synth::find(pikopiko::synth::ALL, name)
            .ok_or_else(|| format!("unknown synth: {name}"))?;
        // 既定のオプションは付けない（バイナリの曲は音源の既定で鳴らす）
        let mut config = pikopiko::SynthConfig::defaults(spec);
        config.options.clear();
        let synth = (spec.create)(&config, sample_rate, header.tracks as usize);
        let seq = seq.unbind();
        Ok(CoreSequencer {
            data,
            seq: Some(seq),
            synth,
            scratch: vec![[0.0; 2]; WORKLET_BLOCK],
            muted: 0,
            solo: None,
        })
    }

    /// 左右のバッファを埋める（長さの短い方まで）。
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let n = left.len().min(right.len());
        split(self.render_frames(n), left, right);
    }

    /// 左右を交互に並べたバッファ（`[l, r, l, r, …]`）を埋める。C の口（`pikopiko-ffi`）が使う。
    /// 長さは偶数に切り捨てる（最後の半端な 1 つは触らない）。確保しない（作業用の配列は
    /// [`CoreSequencer::render`] と同じで、ブロックが今までより大きいときだけ広げる）。
    pub fn render_interleaved(&mut self, out: &mut [f32]) {
        let frames = self.render_frames(out.len() / 2);
        for (pair, f) in out.chunks_exact_mut(2).zip(frames) {
            pair.copy_from_slice(f);
        }
    }

    /// `n` フレームを作業用の配列に書き出して返す（[`render`](Self::render)・[`render_interleaved`](Self::render_interleaved)
    /// が共有する）。曲データを付けられなければ無音。
    fn render_frames(&mut self, n: usize) -> &[[f32; 2]] {
        let frames = scratch(&mut self.scratch, n);
        match self.seq.take().and_then(|s| s.bind(&self.data)) {
            Some(mut seq) => {
                seq.render(self.synth.as_mut(), frames);
                self.seq = Some(seq.unbind());
            }
            None => frames.fill([0.0; 2]),
        }
        frames
    }

    /// 命令を送る（[`CorePlayer::command`] と同じ名前の表）。分からない名前・範囲の外は `false`。
    pub fn command(&mut self, name: &str, a: f64, b: f64) -> bool {
        let Some(cmd) = parse_command(name, a, b) else {
            return false;
        };
        let Some(seq) = self.seq.as_mut() else {
            return false;
        };
        match cmd {
            Command::Play => {
                if seq.is_finished() {
                    seq.restart();
                }
                seq.set_paused(false);
            }
            Command::Pause => seq.set_paused(true),
            Command::Stop => {
                seq.restart();
                seq.set_paused(true);
            }
            Command::SetVolume(v) => seq.set_volume(v),
            Command::SetTempoScale(s) => seq.set_tempo_scale((s as f64 * 1000.0).round() as u32),
            Command::SetLooping(on) => seq.set_looping(on),
            Command::SetLoopLimit(n) => seq.set_loop_limit(n),
            Command::Seek(t) => seq.seek(t),
            Command::SetMute { track, muted } => {
                if (track as usize) < SEQ_TRACKS {
                    let bit = 1u32 << track;
                    self.muted = if muted {
                        self.muted | bit
                    } else {
                        self.muted & !bit
                    };
                    seq.set_audible(audible(self.muted, self.solo));
                }
            }
            Command::SetSolo(s) => {
                self.solo = s.filter(|t| (*t as usize) < SEQ_TRACKS);
                seq.set_audible(audible(self.muted, self.solo));
            }
            Command::SetRange { start, end } => seq.set_range(start, end),
            Command::SetTranspose(s) => seq.set_transpose(s.clamp(-24, 24)),
            Command::JumpToMarker { marker, at } => {
                seq.jump_to_marker(marker, at);
            }
            Command::CancelJump => seq.cancel_jump(),
            // 効果音・通知の選び方は、この再生役では別の口（`notify`）か、ない
            Command::SetNotify(_)
            | Command::PlaySfx { .. }
            | Command::StopSfx(_)
            | Command::StopAllSfx => return false,
            // 新しい操作（この再生役ではまだ扱わない）
            _ => return false,
        }
        true
    }

    /// 受け取る通知を選ぶ（[`CorePlayer::notify`] と同じ）。
    pub fn notify(&mut self, names: &str) -> bool {
        match (parse_notice_mask(names), self.seq.as_mut()) {
            (Some(mask), Some(seq)) => {
                seq.set_notify(mask);
                true
            }
            _ => false,
        }
    }

    /// 溜まった通知を 1 つ取り出す（JSON。[`CorePlayer::poll_notice`] と同じ形）。
    pub fn poll_notice(&mut self) -> Option<String> {
        use pikopiko::runtime::notice::SeqNotice;
        let n = match self.seq.as_mut()?.poll_notice()? {
            SeqNotice::Marker { index } => Notice::Marker { index },
            SeqNotice::Bar(b) => Notice::Bar(b),
            SeqNotice::Beat { bar, beat } => Notice::Beat { bar, beat },
            SeqNotice::Looped(n) => Notice::Looped(n),
            SeqNotice::Jumped { marker } => Notice::Jumped { marker },
            SeqNotice::Finished => Notice::Finished,
            SeqNotice::Transposed { track } => Notice::Transposed { track },
            // 新しい通知（この再生役ではまだ伝えない）
            _ => return None,
        };
        Some(notice_json(&n))
    }

    /// 今の再生位置（tick）。
    pub fn position(&self) -> u64 {
        self.seq.as_ref().map_or(0, |s| s.position())
    }

    /// 曲が終わったか。
    pub fn is_finished(&self) -> bool {
        self.seq.as_ref().is_none_or(|s| s.is_finished())
    }
}

/// 作業用の配列の頭 `n` フレーム。足りなければ広げる（ブロックが今までより大きいときだけ確保する）。
fn scratch(buf: &mut Vec<[f32; 2]>, n: usize) -> &mut [[f32; 2]] {
    if buf.len() < n {
        buf.resize(n, [0.0; 2]);
    }
    &mut buf[..n]
}

/// 左右の組の並びを、左と右のバッファに分けて書く（AudioWorklet の形）。
fn split(frames: &[[f32; 2]], left: &mut [f32], right: &mut [f32]) {
    for ((f, l), r) in frames.iter().zip(left).zip(right) {
        *l = f[0];
        *r = f[1];
    }
}

/// ミュートとソロから、鳴らすトラックのビット（ソロがあればそのトラックだけ）。
fn audible(muted: u32, solo: Option<u8>) -> u32 {
    match solo {
        Some(t) => 1u32 << t,
        None => !muted,
    }
}

/// 通知を JSON にする。
fn notice_json(n: &Notice) -> String {
    use serde_json::json;
    match n {
        Notice::Marker { index } => json!({ "type": "marker", "index": index }),
        Notice::Bar(bar) => json!({ "type": "bar", "bar": bar }),
        Notice::Beat { bar, beat } => json!({ "type": "beat", "bar": bar, "beat": beat }),
        Notice::Looped(n) => json!({ "type": "looped", "count": n }),
        Notice::Jumped { marker } => json!({ "type": "jumped", "marker": marker }),
        Notice::Finished => json!({ "type": "finished" }),
        Notice::Transposed { track } => json!({ "type": "transposed", "track": track }),
        Notice::SfxFinished(_) => json!({ "type": "sfx_finished" }),
        Notice::SfxRejected(_) => json!({ "type": "sfx_rejected" }),
        // 新しい通知（種類の名前だけ伝える）
        _ => json!({ "type": "other" }),
    }
    .to_string()
}
