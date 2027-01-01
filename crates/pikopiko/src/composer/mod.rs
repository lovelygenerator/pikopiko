//! Composition helpers: editing (transpose and so on), presets, key and chord analysis, the energy curve and completion.
//!
//! # 作曲支援
//!
//! MML を書く人（エディタなどの使う側や生成AI）を助ける部品をまとめる。どれも再生には
//! 関わらず、テキストか曲を受け取って、書き換えた結果や候補・推定を返す。
//!
//! - [`edit`]：テキストの書き換え（移調、鍵盤入力の文字列、音色の書き換え）。
//! - [`presets`]：定番の `@env`・`@vib`・`@detune`・`@arp` の定義。
//! - [`analysis`]：調（スケール）と和音の推定。
//! - [`energy`]：曲のエネルギー曲線（楽譜から盛り上がりを拍ごとに求める。先読みができる）。
//! - [`complete`]：入力補助（カーソルの手前で書けるものの候補）。
//!
//! 音色集（`#include "@va/bass"` の一覧・探し方・測る口と、利用者の自作の音色集）は音源の部品なので、
//! [`crate::synth::tones`] にある（入力補助の [`complete`] はそこから候補を引く）。
//!
//! 結果を画面やテストでそのまま比べられるよう、どれも決定的にし、整数だけで計算する
//! （浮動小数点の誤差で機種ごとに結果が変わらないようにするため）。

pub mod analysis;
pub mod complete;
pub mod edit;
pub mod energy;
pub mod presets;
