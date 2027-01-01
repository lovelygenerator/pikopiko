//! Compiling: MML text to a playable song (parsing, dialects, `#include`, diagnostics, expansion).
//!
//! # 翻訳（MML のテキスト → 曲）
//!
//! MML のテキストを読んで、再生や書き出しに使う曲（[`Song`](song::Song)）にするまでの部品を
//! まとめる。流れは「方言で字句・構文を読む（`parser`）→ 構造だけの木（[`ast`]）→ 定義の
//! 読み込み（[`include`](mod@include)）→ ループ・マクロ・状態を解いた平らなイベント列（[`song`]）」で、
//! 途中の誤りはすべて [`diagnostic`] の診断として位置つきで集める。
//!
//! ここにあるのは、曲を作るときに一度だけ動く処理である。オーディオスレッドで繰り返し
//! 呼ばれる処理（再生）は [`crate::player`]、曲を別の形にする処理は [`crate::export`] に置き、
//! 「作る」と「鳴らす」を分けておく（鳴らす側だけを読めば、確保やロックをしない約束を
//! 確かめられるようにするため）。
//!
//! よく使う型（`Song`・`Diagnostic`・`Dialect` など）はクレートの最上位からも使える。
//!
//! モジュールの名前を `compile` でなく `compiler` にしたのは、最上位の関数 [`crate::compile()`]
//! （MML を曲にする入口）と同じ名前にしないため（同じ名前だと、使う側の文書のリンクと読む人の
//! 頭の中で、関数とモジュールのどちらを指すかがあいまいになる）。

pub mod ast;
pub(crate) mod commands;
pub mod diagnostic;
pub mod dialect;
pub mod include;
pub(crate) mod parser;
pub mod song;
