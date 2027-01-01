//! # pikopiko-wasm：JavaScript（WebAssembly）から pikopiko を使う口
//!
//! ## Overview (English)
//!
//! The JavaScript (WebAssembly) interface of pikopiko for browser games and editors: compile MML
//! with diagnostics ([`compile`]) and play it in an AudioWorklet ([`Player`]), or play an
//! event-stream binary ([`Sequencer`]). The documentation below is written in Japanese.
//!
//! ブラウザのゲームやエディタで、MML の翻訳（診断つき）と再生を使うための `wasm-bindgen` の層。
//! 判断はすべて [`core`]（wasm-bindgen を使わない部分）にあり、ここは JS の値との受け渡しだけ。
//!
//! JS から見た形：
//!
//! ```js
//! import init, { compile } from "./pikopiko_wasm.js";
//! await init();
//! const out = compile("A t120 o4 l4 c d e f", '{"lang":"ja"}');
//! const report = JSON.parse(out.diagnostics);        // CLI の check --json と同じ形
//! if (out.ok) {
//!   const song = out.takeSong();
//!   const player = song.createPlayer(sampleRate);    // AudioWorklet の sampleRate
//!   player.render(left, right);                      // Float32Array を埋める（128 フレームなど）
//!   player.command("seek", 0, 0);
//! }
//! ```
//!
//! 翻訳を持ち込まずにバイナリ（`encodeBinary`・CLI の `build`）だけを鳴らすなら、`sequencer`：
//!
//! ```js
//! const seq = sequencer(bytes, sampleRate, "ay-3-8912", "en");  // 音源の名前。空ならヘッダーの番号で選ぶ
//! seq.render(left, right);                                      // 命令・通知は Player と同じ
//! ```
//!
//! 音を出す層（`AudioWorklet`）の例は `js/pikopiko-worklet.js`。
//!
//! `unsafe`：このクレートはワークスペースの約束（`unsafe` を使わない）の例外で、`wasm-bindgen` が
//! 作るコードの境界のためだけに許す（自分では `unsafe` を書かない）。

#![allow(unsafe_code)]

pub mod core;

use std::sync::Arc;

use wasm_bindgen::prelude::*;

/// 翻訳の結果。`diagnostics` は JSON の文字列（CLI の `check --json` と同じ形）。
#[wasm_bindgen]
pub struct Compiled {
    diagnostics: String,
    song: Option<pikopiko::Song>,
}

#[wasm_bindgen]
impl Compiled {
    /// 診断の JSON。`errors`・`warnings` の数と `diagnostics` の配列。
    #[wasm_bindgen(getter)]
    pub fn diagnostics(&self) -> String {
        self.diagnostics.clone()
    }

    /// 曲にできたか（誤りがなかったか）。
    #[wasm_bindgen(getter)]
    pub fn ok(&self) -> bool {
        self.song.is_some()
    }

    /// 曲を取り出す（1 回だけ。できていなければ `undefined`）。
    #[wasm_bindgen(js_name = takeSong)]
    pub fn take_song(&mut self) -> Option<Song> {
        self.song.take().map(|s| Song(Arc::new(s)))
    }
}

/// Compiles MML text from JavaScript. `options` is JSON (dialect, language, include texts; all optional). Returns the song and its diagnostics; bad options throw.
///
/// MML を翻訳する。`options` は JSON（`{"dialect":…, "lang":"ja", "includes":{"名前":"本文"}}`。
/// すべて省ける。空の文字列で既定）。オプションの誤りは例外。
#[wasm_bindgen]
pub fn compile(src: &str, options: &str) -> Result<Compiled, JsError> {
    let options = core::parse_options(options).map_err(|e| JsError::new(&e))?;
    let c = core::compile(src, &options).map_err(|e| JsError::new(&e))?;
    Ok(Compiled {
        diagnostics: c.diagnostics_json,
        song: c.song,
    })
}

/// Lists the notes of MML text as JSON, for piano-roll editors (`options` as in [`compile`]).
///
/// 音符の一覧（JSON の配列。形は [`core::notes_json`]）。オプションの誤りは例外。
#[wasm_bindgen]
pub fn notes(src: &str, options: &str) -> Result<String, JsError> {
    let options = core::parse_options(options).map_err(|e| JsError::new(&e))?;
    core::notes_json(src, &options).map_err(|e| JsError::new(&e))
}

/// Edits one note of MML text and returns the new text; the notes after it do not move.
///
/// 音符 1 つを書き換えた新しいテキスト（`op` は JSON。形は [`core::NoteOp`]）。繰り返し・マクロの中の音符など、
/// 書き換えられないときは理由の文（`options` の `lang`）の例外。
#[wasm_bindgen(js_name = editNote)]
pub fn edit_note(src: &str, op: &str, options: &str) -> Result<String, JsError> {
    let options = core::parse_options(options).map_err(|e| JsError::new(&e))?;
    core::edit_note(src, op, &options).map_err(|e| JsError::new(&e))
}

/// Returns the highlighting tokens of MML text as JSON.
///
/// 色付けの字句（JSON の配列。形は [`core::tokens_json`]）。エディタの色付けに使う。
#[wasm_bindgen]
pub fn tokens(src: &str) -> String {
    core::tokens_json(src)
}

/// Lists the timbre places (macros and track heads) of MML text and their current timbres as JSON.
///
/// 音色の置き場所と今の音色（JSON の配列。形は [`core::timbres_json`]）。オプションの誤りは例外。
#[wasm_bindgen]
pub fn timbres(src: &str, options: &str) -> Result<String, JsError> {
    let options = core::parse_options(options).map_err(|e| JsError::new(&e))?;
    core::timbres_json(src, &options).map_err(|e| JsError::new(&e))
}

/// Sets `%name=value` parameters of one timbre place and returns the new text; other lines are kept.
///
/// 音色の置き場所 `target`（JSON）の `%名前=値` を `changes`（JSON のオブジェクト）にした新しいテキスト
/// （[`core::set_timbre_params`]）。`#include` のマクロを値に展開せずに、つまみを動かせる。誤りは例外。
#[wasm_bindgen(js_name = setTimbreParams)]
pub fn set_timbre_params(
    src: &str,
    target: &str,
    changes: &str,
    options: &str,
) -> Result<String, JsError> {
    let options = core::parse_options(options).map_err(|e| JsError::new(&e))?;
    core::set_timbre_params(src, target, changes, &options).map_err(|e| JsError::new(&e))
}

/// 翻訳できた曲。
#[wasm_bindgen]
pub struct Song(Arc<pikopiko::Song>);

#[wasm_bindgen]
impl Song {
    /// 曲が選んだ音源で鳴らす再生役を作る（`sampleRate` は AudioWorklet の `sampleRate`）。
    #[wasm_bindgen(js_name = createPlayer)]
    pub fn create_player(&self, sample_rate: u32) -> Player {
        Player(core::CorePlayer::new(self.0.clone(), sample_rate))
    }

    /// 曲の概要（`pikopiko info --json` と同じ形）の JSON。
    pub fn info(&self) -> String {
        core::info_json(&self.0)
    }

    /// イベント列バイナリにする（マイコン向け）。書けない曲は例外（文は `lang` の言語）。
    #[wasm_bindgen(js_name = encodeBinary)]
    pub fn encode_binary(&self, lang: &str) -> Result<Vec<u8>, JsError> {
        core::encode_binary(&self.0, lang).map_err(|e| JsError::new(&e))
    }
}

/// Plays a song from JavaScript (for example in an AudioWorklet).
///
/// 曲を鳴らす再生役。`render` は AudioWorklet の `process` の中で呼ぶ。
#[wasm_bindgen]
pub struct Player(core::CorePlayer);

#[wasm_bindgen]
impl Player {
    /// `left`・`right` を埋める（短い方の長さまで）。
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.0.render(left, right);
    }

    /// 命令を送る（名前と 2 つの数。表は [`core::CorePlayer::command`]）。分からない名前・範囲の外は
    /// `false`。
    pub fn command(&mut self, name: &str, a: f64, b: f64) -> bool {
        self.0.command(name, a, b)
    }

    /// 受け取る通知を選ぶ（`"marker,bar,beat,loop,jump,finished,transpose"` から `,` で並べる）。
    pub fn notify(&mut self, names: &str) -> bool {
        self.0.notify(names)
    }

    /// 溜まった通知を 1 つ（JSON の文字列。なければ `undefined`）。
    #[wasm_bindgen(js_name = pollNotice)]
    pub fn poll_notice(&mut self) -> Option<String> {
        self.0.poll_notice()
    }

    /// 今の再生位置（tick）。
    #[wasm_bindgen(getter)]
    pub fn position(&self) -> f64 {
        self.0.position() as f64
    }

    /// 曲が終わったか。
    #[wasm_bindgen(getter, js_name = isFinished)]
    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }
}

/// Plays an event-stream binary from JavaScript.
///
/// バイナリだけを鳴らす再生役（翻訳なし）。命令・通知は [`Player`] と同じ。効果音の割り込みはない。
#[wasm_bindgen]
pub struct Sequencer(core::CoreSequencer);

/// イベント列バイナリを検査して再生役を作る。`synth` は音源の名前（空ならバイナリのヘッダーの番号で
/// 選ぶ）、`lang` は誤りの文の言語。曲のトラックは 26 まで。誤りは例外。
#[wasm_bindgen]
pub fn sequencer(
    bytes: &[u8],
    sample_rate: u32,
    synth: &str,
    lang: &str,
) -> Result<Sequencer, JsError> {
    core::CoreSequencer::new(bytes.to_vec(), sample_rate, synth, lang)
        .map(Sequencer)
        .map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
impl Sequencer {
    /// `left`・`right` を埋める（短い方の長さまで）。
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        self.0.render(left, right);
    }

    /// 命令を送る（[`Player::command`] と同じ表）。
    pub fn command(&mut self, name: &str, a: f64, b: f64) -> bool {
        self.0.command(name, a, b)
    }

    /// 受け取る通知を選ぶ。
    pub fn notify(&mut self, names: &str) -> bool {
        self.0.notify(names)
    }

    /// 溜まった通知を 1 つ（JSON の文字列。なければ `undefined`）。
    #[wasm_bindgen(js_name = pollNotice)]
    pub fn poll_notice(&mut self) -> Option<String> {
        self.0.poll_notice()
    }

    /// 今の再生位置（tick）。
    #[wasm_bindgen(getter)]
    pub fn position(&self) -> f64 {
        self.0.position() as f64
    }

    /// 曲が終わったか。
    #[wasm_bindgen(getter, js_name = isFinished)]
    pub fn is_finished(&self) -> bool {
        self.0.is_finished()
    }
}
