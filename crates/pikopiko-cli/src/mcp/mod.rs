//! # MCP サーバー（`mcp` 機能、実行ファイル `pikopiko-mcp`）
//!
//! 生成AIが pikopiko の MML を「書く → 検査する → 直す → 確かめる」ループを自分で回すための
//! MCP（Model Context Protocol）サーバー。標準入出力（stdio）で動く。
//!
//! | ツール | 内容 |
//! | --- | --- |
//! | `get_spec` | MML 文法仕様（`docs/spec.md` の全文） |
//! | `list_synths` | 使える音源とその音色・パラメータ・オプション・プリセット |
//! | `check_mml` | 検査して診断（コード、位置、メッセージ、修正候補）を返す |
//! | `describe_mml` | 演奏時間、テンポ、推定した調、トラックごとの音数・音域・音色・エンベロープを数値で返す |
//! | `build_mml` | イベント列バイナリ（マイコン・Wasm 用）に変換し、大きさの内訳を返す |
//! | `render_mml` | WAV に書き出し、波形の統計（最大振幅、無音、割れ）とトラックごとの数値を返す（`stems` でトラックごとの WAV も、`format` で VGM・VGZ も） |
//! | `format_mml` | MML を整形する（空白と折り返し。`normalize` で省略記法を `@` の形に）。整形の前後で曲の中身は同じ（`pikopiko fmt` と同じ） |
//! | `transpose_mml` | 音符を半音単位で移調する（全トラック、または `tracks` で選んだトラック）。書いた後の曲が読めることを確かめる（`pikopiko transpose` と同じ） |
//! | `edit_timbre` | 曲の音色の置き場所を一覧するか、音色の差し替え・つまみ（大まかな物差し）・パラメータで書き換えた MML を検査の報告と一緒に返す |
//! | `get_tones` | 組み込みの音色集の 1 ファイルの本文と、中の音色（名前・種類・中身・説明） |
//! | `measure_tone` | 音色を種類ごとの試聴フレーズで鳴らして測り、目安から外れた項目と音量の倍率を返す（試聴の WAV も書く）。参照音（WAV、`--ref-dir` の直下）とも比べられる |
//!
//! 診断と曲の概要の JSON は、CLI の `--json` と同じ形（`pikopiko::report`、`pikopiko::SongInfo`）。
//! 耳で確かめられないAIのために、音の内容は数値で返す。
//!
//! AI が読む文のうち、ツールの結果（文法仕様・ツールのエラーの文・診断の `message`・音源の説明）は
//! [`Config::lang`] で英語か日本語を選ぶ（診断のキーと値・音源の表から、その言語の文を作る）。
//! ツールの説明・引数の説明・使い方の案内は既定では英語で、[`schema_localization_enabled`]
//! （環境変数 `PIKOPIKO_MCP_LOCALIZE_SCHEMA`）のときだけ [`Config::lang`] にする。
//!
//! ## ファイルの分け方
//!
//! 公開している形（設定 [`Config`]・ツールの引数・[`PikoServer`]・[`serve_stdio`]・上限の定数）は
//! このファイルに置き、パスは変えない。中身は役目ごとの非公開の部品に分けてある。
//!
//! | 部品 | 役目 |
//! | --- | --- |
//! | `common` | ツールに共通の部品（検査・ツールのエラー・報告の JSON・base64 などの小さな関数） |
//! | `tools` | ツールの処理の本体（`do_check`・`do_edit_timbre` など。同期の関数でテストしやすくしてある） |
//! | `render` | `render_mml` の本体（`do_render`。WAV・ステム・VGM の書き出しと数値。音の作り方は CLI と共有の [`crate::finish`]） |
//! | `resources` | resources（仕様・音源・音色集）と prompts（`compose` など） |
//! | `router` | MCP の口（`#[tool_router]` のツールの宣言、言語に合わせた説明の差し替え、`ServerHandler`） |
//! | `tests` | 単体テスト |
//!
//! 部品の項目は `pub(super)` にし、名前は下の `use 部品::*` と各部品の `use super::*` で共有する。

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use pikopiko::report::{synth_catalog_with, BuildSizes, CheckReport};
use pikopiko::{CompileOptions, Dialect, Song};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{
    schemars, tool, tool_handler, tool_router, ErrorData as McpError, ServerHandler, ServiceExt,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};

mod common;
#[cfg(feature = "mcp-http")]
pub mod http;
mod render;
mod resources;
mod router;
mod tools;

use common::*;
use router::*;

/// 1回の呼び出しで受け付ける MML の大きさ（バイト）。
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;

/// `render_mml` の `sample_rate` の範囲。
pub const SAMPLE_RATE_RANGE: std::ops::RangeInclusive<u32> = 8_000..=48_000;

/// `render_mml` の `loops` の上限。
pub const MAX_LOOPS: u32 = 8;

/// `render_mml` の `fade`（秒）の範囲。コマンドラインの `--fade` と同じ値（[`crate::options`] の出し直し）。
pub use crate::options::FADE_RANGE;

/// `render_mml` の `lufs`（目標の統合ラウドネス）の範囲。コマンドラインの `--lufs` と同じ値
/// （[`crate::options`] の出し直し）。
pub use crate::options::LUFS_RANGE;

/// `transpose_mml` の `semitones` に渡せる範囲。CLI の `transpose --by` と同じ値（[`crate::options`] の出し直し）。
pub use crate::options::TRANSPOSE_RANGE;

/// `render_mml` で `include_audio` のとき、WAV を返事に埋め込める大きさ（バイト）。
pub const AUDIO_EMBED_LIMIT: usize = 1024 * 1024;

/// `build_mml` で `inline`（`include_hex` を含む）のとき、バイナリを文字列で返せる大きさ（バイト）の
/// 既定。`--max-inline` で変えられる（[`Config::max_inline`]）。
pub const INLINE_LIMIT: usize = 32 * 1024;

/// サーバーの設定。
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Config {
    /// `render_mml` が WAV を書くフォルダ。ここ以外には書かない。
    pub out_dir: PathBuf,
    /// `render_mml` で書き出す長さの上限（秒）。長すぎる曲でメモリを使い切らないため。
    pub max_render_secs: f64,
    /// AI が読む文の言語（`ja` なら日本語、それ以外は英語）。既定は `PIKOPIKO_LANG`、OS の言語設定の順
    /// （[`detect_lang`]）。
    pub lang: &'static str,
    /// `build_mml` の `inline` で文字列にして返せるバイナリの大きさ（バイト）。
    pub max_inline: usize,
    /// 利用者の音色集（`--tones`・`PIKOPIKO_TONES`）。`#include "@名前/種類"` で読め、`list_synths` と
    /// `get_tones` にも出る（`measure_tone` の `timbre` に `#include` の行を付けても測れる）。
    pub tones: Vec<pikopiko::synth::tones::user::UserLibrary>,
    /// `measure_tone` の `reference` で読める参照音（WAV）のフォルダー（`--ref-dir`・
    /// `PIKOPIKO_MCP_REF_DIR`）。この直下のファイルだけを読む（生成AI が任意のファイルを読む口に
    /// しないため。試聴の書き出し先 `out_dir` とも分ける）。`None` なら `reference` はエラー。
    pub ref_dir: Option<PathBuf>,
    /// `#sample`・`#wavetable` の録音（WAV）を読むフォルダー（`--sample-dir`・`PIKOPIKO_MCP_SAMPLE_DIR`）。
    /// 曲に書いたパスはこのフォルダーからの相対で、中のサブフォルダーまでは読める（`..`・絶対パス・
    /// フォルダーの外へ出るリンクは拒否）。`None` なら `#sample` は読めない（E0601）。
    pub sample_dir: Option<PathBuf>,
    /// `render_mml` がファイルを書くか。`false`（HTTP のとき）なら何も書かず、音（WAV）は
    /// 結果に埋めて返す（大きすぎればツールのエラー）。VGM も埋め込み（Base64）で返す。
    pub write_files: bool,
}

pikopiko::runtime::with_setters!(impl Config {
    with_out_dir => out_dir: PathBuf,
    with_max_render_secs => max_render_secs: f64,
    with_lang => lang: &'static str,
    with_max_inline => max_inline: usize,
    with_tones => tones: Vec<pikopiko::synth::tones::user::UserLibrary>,
    with_ref_dir => ref_dir: Option<PathBuf>,
    with_sample_dir => sample_dir: Option<PathBuf>,
    with_write_files => write_files: bool,
});

impl Default for Config {
    fn default() -> Self {
        Config {
            out_dir: std::env::temp_dir().join("pikopiko-mcp"),
            max_render_secs: 120.0,
            lang: detect_lang(),
            max_inline: INLINE_LIMIT,
            tones: Vec::new(),
            ref_dir: None,
            sample_dir: None,
            write_files: true,
        }
    }
}

/// 文言の言語を決める：環境変数 `PIKOPIKO_LANG`・`LC_ALL`・`LC_MESSAGES`・`LANG`、OS の言語設定の
/// 順。対応する言語がなければ英語（[`crate::text::requested`]）。
pub fn detect_lang() -> &'static str {
    crate::text::detect_lang()
}

/// ツールと引数の説明・使い方の案内（AI が最初に読む文）を表示の言語にするか。
///
/// 既定では英語のまま（どの言語のクライアントからも同じツールの定義に見え、AI が英語の説明で
/// 一番よく動くため）。環境変数 `PIKOPIKO_MCP_LOCALIZE_SCHEMA` が `true`・`1`・`yes`・`on` の
/// ときだけ [`Config::lang`] にする（lingokit の約束）。ツールの結果とエラーの文は、これによらず
/// いつも [`Config::lang`]。
pub fn schema_localization_enabled() -> bool {
    lingokit::rmcp::schema_localization_enabled(&crate::LOCALES)
}

/// `describe_mml` / `build_mml` の入力。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct MmlArgs {
    /// 検査する MML の全文。
    pub mml: String,
    /// 既定の方言（`pikopiko` / `classic` / `classic-reversed`）。省略すると `pikopiko`（厳密）。
    /// 曲の先頭の `#dialect` があればそちらが優先される。
    #[serde(default)]
    pub dialect: Option<String>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。サーバーはファイルを読まないので、
    /// 読ませたいものはここに渡す。渡していない名前を `#include` すると E0601。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
}

/// `check_mml` の入力（[`MmlArgs`] に、書き出して音割れを調べるかを足したもの）。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct CheckArgs {
    /// 検査する MML の全文。
    pub mml: String,
    /// 既定の方言（`pikopiko` / `classic` / `classic-reversed`）。省略すると `pikopiko`（厳密）。
    /// 曲の先頭の `#dialect` があればそちらが優先される。
    #[serde(default)]
    pub dialect: Option<String>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
    /// `true` なら曲を書き出し、音割れしている（しそうな）区間も警告にする（W0124）。省略すると `false`。
    #[serde(default)]
    pub peak: Option<bool>,
}

/// `format_mml` の入力。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct FormatArgs {
    /// 整形する MML の全文。
    pub mml: String,
    /// 既定の方言（`pikopiko` / `classic` / `classic-reversed`）。省略すると `pikopiko`（厳密）。
    #[serde(default)]
    pub dialect: Option<String>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
    /// 折り返す幅（文字数、0〜1000）。0 で折り返さない。省略すると 100。
    #[serde(default)]
    pub width: Option<u32>,
    /// `true` で省略記法（`mp`・`ep`・`en` など）を `@vib`・`@detune`・`@arp` の形に書き換える。省略すると `false`。
    #[serde(default)]
    pub normalize: Option<bool>,
}

/// `transpose_mml` の入力。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct TransposeArgs {
    /// 移調する MML の全文。
    pub mml: String,
    /// 移調する半音の数（-48〜48、負は下げる）。
    pub semitones: i32,
    /// 移調するトラック名（`["A", "B"]` など）。省略すると全トラックとマクロの定義。
    #[serde(default)]
    pub tracks: Option<Vec<String>>,
    /// 既定の方言（`pikopiko` / `classic` / `classic-reversed`）。省略すると `pikopiko`（厳密）。
    #[serde(default)]
    pub dialect: Option<String>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
}

/// `build_mml` の入力。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct BuildArgs {
    /// 変換する MML の全文。
    pub mml: String,
    /// 既定の方言。省略すると `pikopiko`。
    #[serde(default)]
    pub dialect: Option<String>,
    /// `true` なら、バイナリを16進数の文字列でも返す（`inline: "hex"` と同じ。`inline` があればそちらが優先）。
    #[serde(default)]
    pub include_hex: Option<bool>,
    /// バイナリを文字列でも返す書き方：`hex`・`base64`・`rust`（`pub static SONG: [u8; N]`。ゲームの
    /// ソースに貼る用）。バイナリが大きすぎるとき（既定で 32 KiB 超）は返さず、理由を添える。
    #[serde(default)]
    pub inline: Option<String>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。サーバーはファイルを読まないので、
    /// 読ませたいものはここに渡す。渡していない名前を `#include` すると E0601。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
}

/// `render_mml` の入力。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct RenderArgs {
    /// 書き出す MML の全文。
    pub mml: String,
    /// 既定の方言。省略すると `pikopiko`。
    #[serde(default)]
    pub dialect: Option<String>,
    /// サンプルレート（Hz、8000〜48000）。省略すると 44100。
    #[serde(default)]
    pub sample_rate: Option<u32>,
    /// ループ点（`*`、なければ頭）へ戻る回数（0〜8）。BGM の試聴用。省略すると 0（1回だけ）。
    #[serde(default)]
    pub loops: Option<u32>,
    /// ファイル名（拡張子なし、英数字・`_`・`-` の 64 文字まで）。省略すると入力から決まる名前
    /// （同じ入力なら同じファイルに書く）。
    #[serde(default)]
    pub name: Option<String>,
    /// `true` なら、WAV を返事にも埋め込む（1 MiB まで。音声を扱えるクライアント向け）。
    #[serde(default)]
    pub include_audio: Option<bool>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。サーバーはファイルを読まないので、
    /// 読ませたいものはここに渡す。渡していない名前を `#include` すると E0601。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
    /// 書き出す前にかける出力の EQ（`small-speaker`、`subsonic,highshelf:8000:-3` など。書き方は
    /// [`crate::eq`]）。ゲームの再生側でかける補正と同じ係数で、補正した後の `stats` を確かめるため。
    /// 省略すると補正なし。
    #[serde(default)]
    pub eq: Option<String>,
    /// 最後の何秒をフェードアウトして無音で終えるか（0.1〜60）。`loops` で回した BGM の終わり方を
    /// 確かめるため。省略するとフェードなし。
    #[serde(default)]
    pub fade: Option<f64>,
    /// 書き出す音の統合ラウドネスをこの値（LUFS、-40〜-5）に合わせる。最大値が -1 dBFS を超えるなら
    /// そこで止める（返事の `lufs` に測った値と掛けた倍率を載せる）。EQ・フェードの後にかける。
    /// 省略すると合わせない。
    #[serde(default)]
    pub lufs: Option<f64>,
    /// 書き出すファイルの形式。`wav`（既定）、`vgm`、`vgz`（gzip した VGM）。VGM は AY-3-8912 / YM2149
    /// の曲だけ（レジスタの書き込みの記録なので、音を作らず `stats` と `sections` は返さない。
    /// `sample_rate`・`loops`・`eq`・`fade`・`lufs`・`include_audio` は使わない）。
    #[serde(default)]
    pub format: Option<String>,
    /// `true` なら、トラックごとの WAV（ステム。そのトラックだけを鳴らし、曲全体と同じマスターの処理・
    /// EQ・フェード・ラウドネスの倍率を通した音）も書き、`render.stems` に 1 トラックずつ返す。
    /// 書き出し先は曲全体と同じフォルダーの `<name>_<トラック名>.wav`（コマンドラインの `render --stems` と
    /// 同じ名前の付け方）。パスは受け取らない。省略すると `false`。`format` が `vgm`・`vgz` なら使えない。
    #[serde(default)]
    pub stems: Option<bool>,
}

/// `get_tones` の入力。
///
/// 生成AI が音色を作るとき、組み込みの音色集の中身（`@n %…`）を手本として読むためのもの。
/// `list_synths` の `library` は名前・種類・説明だけで中身を載せない（長くなりすぎるため）ので、
/// 読みたいファイルだけをここで引く。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct GetTonesArgs {
    /// 音色集の名前（`@va/bass` など。`list_synths` の `library` の `file`）。
    pub file: String,
    /// この楽器の音色だけを返す（`piano`・「ピアノ」など。`list_synths` の `library` の `instrument`）。
    /// `@va/all` と合わせると、音色集の全部からその楽器のバリエーションを探せる。返事を小さくするため、
    /// 本文（`text`）は返さない。
    #[serde(default)]
    pub instrument: Option<String>,
}

/// `list_synths` の入力。
///
/// 全部の音源の一覧は大きい（`va` だけでパラメータが 100 を超え、全体で 80KB ほど）ので、使う音源が
/// 決まっていれば `only` で 1 つだけ返し、生成AI の文脈を節約する。
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct ListSynthsArgs {
    /// 返す音源の名前か別名（`va`・`ay` など）。省けば全部。
    #[serde(default)]
    pub only: Option<String>,
}

/// `measure_tone` の入力。
///
/// AI が作った音色（`@n %…`）を、種類ごとの試聴フレーズで鳴らして数値で確かめるためのもの
/// （耳で聴けない代わり）。測り方と目安は本体の `pikopiko::report::tone`（CLI の `pikopiko tone` と同じ）。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct MeasureToneArgs {
    /// 音色の種類（`lead`・`pluck`・`pad`・`chord`・`bell`・`keys`・`vocal`・`strings`・`guitar`・`bass`・`kick`・`snare`・
    /// `hat`・`crash`・`tom`・`fx`）。試聴フレーズと目安がこれで決まる。
    pub category: String,
    /// 音色の中身（`@n %名前=値 …`。`$名前 = …` のマクロの行でもよい）。
    pub timbre: String,
    /// 鳴らす音源。省略すると `va`。
    #[serde(default)]
    pub synth: Option<String>,
    /// 試聴のファイル名（拡張子なし、英数字・`_`・`-` の 64 文字まで）。省略すると入力から
    /// 決まる名前。
    #[serde(default)]
    pub name: Option<String>,
    /// 試聴のファイルの形式（`wav`・`mp3`）。省略すると `wav`。WAV を読めない再生アプリで聴くときは
    /// `mp3`（`pikopiko_cli::audio_file`）。
    #[serde(default)]
    pub format: Option<String>,
    /// `true` なら折り返し雑音（`alias_db`・`rate_diff`）も測る（試聴を 4 倍のレートでも鳴らすので重い）。
    #[serde(default)]
    pub alias: Option<bool>,
    /// 試聴を鳴らすトラック（`A`・`D` など、英字 1 文字）。省略すると `A`（音色集の音色を名前だけで
    /// 測るときはその音色のトラック）。チップの音源のノイズはトラック D でしか鳴らないため。
    #[serde(default)]
    pub track: Option<String>,
    /// 試聴フレーズをずらすオクターブ（-4〜4）。省略すると 0（音色集の音色を名前だけで測るときはその値）。
    #[serde(default)]
    pub octave: Option<i8>,
    /// 比べる参照音（WAV）のファイル名。サーバーの起動時に指定した参照音のフォルダー
    /// （[`Config::ref_dir`]）の直下の名前だけを受け付ける（区切り文字・`..`・絶対パスは拒否）。
    #[serde(default)]
    pub reference: Option<String>,
    /// 参照音の使う部分の始め（ファイルの頭からの秒）。
    #[serde(default)]
    pub reference_from: Option<f64>,
    /// 参照音の使う部分の終わり（ファイルの頭からの秒）。
    #[serde(default)]
    pub reference_to: Option<f64>,
    /// 参照音で音を離した位置（ファイルの頭からの秒）。省略すると使う部分の終わり。
    #[serde(default)]
    pub reference_release: Option<f64>,
    /// 参照音の基音の音名（`c5`・`f+4` など）。省略すると倍音（`harm`）を比べない。
    #[serde(default)]
    pub reference_note: Option<String>,
}

/// `edit_timbre` の入力。
///
/// 生成した曲の音色を、AI が数値の物差し（音源の大まかなつまみ）で直すためのもの。`%名前=値` を
/// 手で書き換えるより、テキストの位置・マクロの上書き・値の範囲を間違えにくい。処理は本体の
/// `pikopiko::composer::edit`（`timbres`・`replace_timbre`・`set_timbre_params`）とつまみの計算 `Knob::values`。
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[non_exhaustive]
pub struct EditTimbreArgs {
    /// MML の全文。
    pub mml: String,
    /// 既定の方言。省略すると `pikopiko`。
    #[serde(default)]
    pub dialect: Option<String>,
    /// 直す場所：トラック名（`A`）か、音色のマクロ（`$名前`）。省略すると、直せる場所と今の音色の一覧を返す
    /// （書き換えない）。
    #[serde(default)]
    pub target: Option<String>,
    /// 音源のプリセットの名前。直す場所の音色（`@n`・`%`・`$名前`）をその中身に差し替える（つまみ・params より先）。
    #[serde(default)]
    pub preset: Option<String>,
    /// つまみの名前 → 段（-5〜+5）。今の音色（preset を渡せば差し替えた後）を元にした相対。
    #[serde(default)]
    pub knobs: Option<std::collections::BTreeMap<String, i32>>,
    /// パラメータの名前 → 値（`%名前=値` の値）。つまみの後に書くので、同じ名前ならこちらが勝つ。
    #[serde(default)]
    pub params: Option<std::collections::BTreeMap<String, u32>>,
    /// `#include "名前"` で読ませる共有の定義（名前 → MML の本文）。
    #[serde(default)]
    pub includes: Option<std::collections::BTreeMap<String, String>>,
}

/// MCP サーバー本体。
#[derive(Debug, Clone)]
pub struct PikoServer {
    config: Arc<Config>,
    /// 説明を差し替えたツールの一覧（英語か、[`schema_localization_enabled`] なら表示の言語）。
    router: Arc<ToolRouter<PikoServer>>,
    /// ツールのエラー・診断の文・音源の説明を言語に合わせる。
    i18n: Arc<crate::text::Texts>,
}

impl PikoServer {
    pub fn new(config: Config) -> Self {
        let router = Arc::new(localized_router(schema_lang(config.lang)));
        let i18n = Arc::new(crate::text::Texts::for_lang(config.lang));
        PikoServer {
            config: Arc::new(config),
            router,
            i18n,
        }
    }

    /// AI が読むツールのエラーと注記の文（`locales/<言語>/mcp.ftl` の `mcp-tool-…`）。
    fn tr(&self, key: &str, args: &[(&str, String)]) -> String {
        tool_text(&self.i18n, key, args)
    }

    pub fn config(&self) -> &Config {
        &self.config
    }
}

impl Default for PikoServer {
    fn default() -> Self {
        Self::new(Config::default())
    }
}

/// 標準入出力で MCP サーバーとして動く。クライアントが接続を閉じるまで戻らない。
///
/// 標準出力はプロトコルだけに使うので、ログは標準エラー出力へ出すこと。
pub async fn serve_stdio(config: Config) -> Result<(), Box<dyn std::error::Error>> {
    let service = PikoServer::new(config)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}

pub use pikopiko::report::{audio_stats, AudioStats};

#[cfg(test)]
mod tests;
