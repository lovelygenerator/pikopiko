//! Reports: describing songs with numbers and JSON (song info, diagnostics as JSON, tone measurement).
//!
//! # 報告（曲を数値と JSON で説明する）
//!
//! 耳で確かめられない利用者（生成AI、CLI のスクリプト、テスト）が、曲や検査の結果を
//! 数値で確かめるための部品をまとめる。
//!
//! - [`info`]：曲の概要（長さ・トラック・調・マーカーなど）。
//! - [`song`]：書き出した曲を区間（`@mark`、なければ 8 小節）ごとに測り、音量差・最大値・低域の偏りを注意する。
//! - [`tone`]：1 つの音色を種類ごとの試聴フレーズで鳴らし、音量・立ち上がり・余韻・帯域などを
//!   測って目安と比べる。
//! - JSON の報告（`serde` 機能）：CLI の `--json` と MCP サーバーが同じ形の JSON を返すための
//!   共通部品（`CheckReport` など。`tools` はツールの説明の文）。キーの名前と順序は
//!   `tests/integration/report.rs` が見張るので、変えるときは使う側への影響を確かめる。
//!
//! JSON の部品は `json` に置き、`serde` 機能があるときだけこのモジュールの直下に出す
//! （`pikopiko::report::CheckReport` のように短く書けるようにするため）。

pub mod info;
#[cfg(feature = "serde")]
mod json;
pub mod song;
pub mod tone;
#[cfg(feature = "serde")]
pub use json::*;
